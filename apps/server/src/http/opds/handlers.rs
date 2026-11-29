use application::LibraryFilterQuery;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use domain::{ChapterContent, Work};
use serde::Deserialize;
use uuid::Uuid;

use super::auth::OpdsUser;
use super::feed::{Entry, Feed, FeedKind, Link, OPENSEARCH_MIME, opensearch_description};
use crate::http::error::ApiError;
use crate::http::proxy_handler::serve_image;
use crate::state::AppState;

const DEFAULT_PAGE: u64 = 50;
const MAX_PAGE: u64 = 200;
const PAGE_PLACEHOLDER: &str = "{pageNumber}";

#[derive(Deserialize, Default)]
pub struct ListQuery {
	pub after: Option<String>,
	pub offset: Option<u64>,
	pub limit: Option<u64>,
	pub q: Option<String>,
	pub category_id: Option<Uuid>,
}

impl ListQuery {
	fn limit(&self) -> u64 {
		self.limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE)
	}

	fn filters(&self) -> String {
		let mut query = String::new();
		if let Some(text) = self.q.as_deref().filter(|text| !text.is_empty()) {
			query.push_str(&format!("&q={}", urlencode(text)));
		}
		if let Some(category) = self.category_id {
			query.push_str(&format!("&category_id={category}"));
		}
		query
	}
}

fn urlencode(text: &str) -> String {
	url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

fn atom(feed: Feed) -> Response {
	let mime = feed.kind.mime();
	([(header::CONTENT_TYPE, mime)], feed.render()).into_response()
}

fn not_found(what: &str) -> ApiError {
	ApiError {
		status: StatusCode::NOT_FOUND,
		code: crate::http::error::ErrorCode::NotFound,
		message: format!("{what} not found"),
	}
}

fn feed_links(feed: Feed, self_href: &str, kind: FeedKind) -> Feed {
	feed.with_link(Link::feed("self", kind, self_href))
		.with_link(Link::feed("start", FeedKind::Navigation, "/opds"))
		.with_link(Link::new("search", OPENSEARCH_MIME, "/opds/opensearch.xml").titled("Search the library"))
}

fn navigation_entry(id: &str, title: &str, summary: &str, href: &str, kind: FeedKind) -> Entry {
	Entry::new(format!("urn:manga-vault:{id}"), title, Utc::now())
		.with_summary(Some(summary.to_owned()))
		.with_link(Link::subsection(kind, href))
}

pub async fn root(_user: OpdsUser) -> Response {
	let feed = feed_links(
		Feed::new("urn:manga-vault:root", "Manga Vault", FeedKind::Navigation),
		"/opds",
		FeedKind::Navigation,
	)
	.with_entry(navigation_entry(
		"library",
		"Library",
		"Everything you follow",
		"/opds/library",
		FeedKind::Acquisition,
	))
	.with_entry(navigation_entry(
		"continue",
		"Continue reading",
		"Pick up where you left off",
		"/opds/continue",
		FeedKind::Acquisition,
	))
	.with_entry(navigation_entry(
		"updates",
		"New chapters",
		"Chapters found after you added each work",
		"/opds/updates",
		FeedKind::Acquisition,
	))
	.with_entry(navigation_entry(
		"categories",
		"Categories",
		"Your library by category",
		"/opds/categories",
		FeedKind::Navigation,
	));

	atom(feed)
}

pub async fn opensearch(_user: OpdsUser) -> Response {
	(
		[(header::CONTENT_TYPE, OPENSEARCH_MIME)],
		opensearch_description("/opds/library?q={searchTerms}"),
	)
		.into_response()
}

fn work_entry(work: &Work) -> Entry {
	let mut entry = Entry::new(format!("urn:manga-vault:work:{}", work.id), &work.title, work.updated_at)
		.with_summary(work.description.clone())
		.with_link(Link::subsection(FeedKind::Acquisition, format!("/opds/works/{}", work.id)));
	entry.authors = work.authors.clone();
	entry.categories = work.genres.clone();
	if work.cover_url.is_some() {
		let cover = format!("/opds/works/{}/cover", work.id);
		entry = entry.with_link(Link::image(&cover)).with_link(Link::thumbnail(cover));
	}
	entry
}

pub async fn library(
	State(state): State<AppState>,
	user: OpdsUser,
	Query(query): Query<ListQuery>,
) -> Result<Response, ApiError> {
	let limit = query.limit();
	let cursor = match query.after.as_deref().filter(|raw| !raw.is_empty()) {
		None => None,
		Some(raw) => {
			Some(persistence::LibraryCursor::decode(raw).ok_or_else(|| ApiError::bad_request("invalid page cursor"))?)
		}
	};
	let filter = LibraryFilterQuery {
		kind: None,
		category_id: query.category_id,
		q: query.q.clone().filter(|text| !text.is_empty()),
		sort: None,
	}
	.resolve()
	.map_err(ApiError::bad_request)?;
	let page = state.vault.library_page(user.user.id, &filter, cursor, limit).await?;

	let filters = query.filters();
	let self_href = format!("/opds/library?limit={limit}{filters}");
	let title = if query.q.is_some() { "Search results" } else { "Library" };
	let mut feed = feed_links(
		Feed::new(format!("urn:manga-vault:library{filters}"), title, FeedKind::Acquisition),
		&self_href,
		FeedKind::Acquisition,
	)
	.with_link(Link::feed(
		"first",
		FeedKind::Acquisition,
		format!("/opds/library?limit={limit}{filters}"),
	));
	if let Some(next) = page.next_cursor.as_deref() {
		feed = feed.with_link(Link::feed(
			"next",
			FeedKind::Acquisition,
			format!("/opds/library?after={next}&limit={limit}{filters}"),
		));
	}
	feed.updated = page
		.items
		.iter()
		.map(|(_, work)| work.updated_at)
		.max()
		.unwrap_or_else(Utc::now);
	for (_, work) in &page.items {
		feed = feed.with_entry(work_entry(work));
	}

	Ok(atom(feed))
}

pub async fn categories(State(state): State<AppState>, user: OpdsUser) -> Result<Response, ApiError> {
	let categories = state.vault.categories(user.user.id).await?;
	let mut feed = feed_links(
		Feed::new("urn:manga-vault:categories", "Categories", FeedKind::Navigation),
		"/opds/categories",
		FeedKind::Navigation,
	);
	for category in categories {
		feed = feed.with_entry(
			Entry::new(
				format!("urn:manga-vault:category:{}", category.id),
				&category.name,
				category.created_at,
			)
			.with_link(Link::subsection(
				FeedKind::Acquisition,
				format!("/opds/library?category_id={}", category.id),
			)),
		);
	}

	Ok(atom(feed))
}

fn chapter_entry(chapter: &domain::Chapter, work_title: &str, summary: Option<String>) -> Entry {
	let title = if work_title.is_empty() {
		chapter.title.clone()
	} else {
		format!("{work_title} · {}", chapter.title)
	};
	let mut entry = Entry::new(format!("urn:manga-vault:chapter:{}", chapter.id), title, chapter.created_at)
		.with_summary(summary)
		.with_link(Link::subsection(
			FeedKind::Acquisition,
			format!("/opds/chapters/{}", chapter.id),
		));
	entry.published = chapter.released_at;
	entry
}

pub async fn updates(
	State(state): State<AppState>,
	user: OpdsUser,
	Query(query): Query<ListQuery>,
) -> Result<Response, ApiError> {
	let limit = query.limit();
	let offset = query.offset.unwrap_or(0);
	let page = state.vault.updates_page(user.user.id, offset, limit).await?;

	let mut feed = feed_links(
		Feed::new("urn:manga-vault:updates", "New chapters", FeedKind::Acquisition),
		&format!("/opds/updates?offset={offset}&limit={limit}"),
		FeedKind::Acquisition,
	);
	if page.has_more {
		feed = feed.with_link(Link::feed(
			"next",
			FeedKind::Acquisition,
			format!("/opds/updates?offset={}&limit={limit}", offset + page.items.len() as u64),
		));
	}
	for item in &page.items {
		let summary = if item.read { "Read" } else { "Unread" };
		feed = feed.with_entry(chapter_entry(&item.chapter, &item.work.title, Some(summary.into())));
	}

	Ok(atom(feed))
}

pub async fn continue_reading(State(state): State<AppState>, user: OpdsUser) -> Result<Response, ApiError> {
	let items = state.vault.continue_reading(user.user.id).await?;
	let mut feed = feed_links(
		Feed::new("urn:manga-vault:continue", "Continue reading", FeedKind::Acquisition),
		"/opds/continue",
		FeedKind::Acquisition,
	);
	for item in &items {
		let chapter = item.next_chapter.as_ref().unwrap_or(&item.last_read);
		let summary = format!("{} of {} chapters read", item.chapters_read, item.chapters_total);
		feed = feed.with_entry(chapter_entry(chapter, &item.work.title, Some(summary)));
	}

	Ok(atom(feed))
}

pub async fn work(State(state): State<AppState>, user: OpdsUser, Path(work_id): Path<Uuid>) -> Result<Response, ApiError> {
	let (work, chapters) = state.vault.get_work(work_id).await?;
	let read: std::collections::HashSet<Uuid> = state
		.vault
		.read_chapter_ids(user.user.id, work_id)
		.await?
		.into_iter()
		.collect();

	let mut feed = feed_links(
		Feed::new(format!("urn:manga-vault:work:{work_id}"), &work.title, FeedKind::Acquisition),
		&format!("/opds/works/{work_id}"),
		FeedKind::Acquisition,
	);
	feed.updated = work.updated_at;
	if work.cover_url.is_some() {
		feed = feed.with_link(Link::image(format!("/opds/works/{work_id}/cover")));
	}
	for chapter in &chapters {
		let summary = if read.contains(&chapter.id) { "Read" } else { "Unread" };
		feed = feed.with_entry(chapter_entry(chapter, "", Some(summary.into())));
	}

	Ok(atom(feed))
}

pub async fn cover(State(state): State<AppState>, user: OpdsUser, Path(work_id): Path<Uuid>) -> Result<Response, ApiError> {
	let (work, _) = state.vault.get_work(work_id).await?;
	let url = work.cover_url.ok_or_else(|| not_found("cover"))?;

	serve_image(&state, user.user.id, &url, Some(&work.remote_url)).await
}

struct ChapterPages {
	chapter: domain::Chapter,
	work_title: String,
	content: ChapterContent,
}

async fn load_chapter(state: &AppState, chapter_id: Uuid) -> Result<ChapterPages, ApiError> {
	let chapter = state.vault.chapter(chapter_id).await?;
	let (work, _) = state.vault.get_work(chapter.work_id).await?;
	let content = state.vault.chapter_content(chapter_id).await?;

	Ok(ChapterPages {
		chapter,
		work_title: work.title,
		content,
	})
}

pub async fn chapter(
	State(state): State<AppState>,
	user: OpdsUser,
	Path(chapter_id): Path<Uuid>,
) -> Result<Response, ApiError> {
	let loaded = load_chapter(&state, chapter_id).await?;
	let chapter = &loaded.chapter;

	let mut entry = Entry::new(
		format!("urn:manga-vault:chapter:{chapter_id}"),
		&chapter.title,
		chapter.created_at,
	)
	.with_summary(Some(loaded.work_title.clone()));
	entry.published = chapter.released_at;

	match &loaded.content {
		ChapterContent::Images(pages) => {
			let positions = state.vault.positions_for_work(user.user.id, chapter.work_id).await?;
			let last_read = positions
				.iter()
				.find(|position| position.chapter_id == chapter_id)
				.map(|position| position.page);
			entry = entry.with_link(Link::page_stream(
				format!("/opds/chapters/{chapter_id}/pages/{PAGE_PLACEHOLDER}"),
				pages.len() as u32,
				last_read,
			));
		}
		ChapterContent::Html(_) => {
			entry = entry.with_link(Link::download("text/html", format!("/opds/chapters/{chapter_id}/content")));
		}
	}

	let mut feed = feed_links(
		Feed::new(
			format!("urn:manga-vault:chapter:{chapter_id}"),
			&chapter.title,
			FeedKind::Acquisition,
		),
		&format!("/opds/chapters/{chapter_id}"),
		FeedKind::Acquisition,
	)
	.with_entry(entry);
	feed.updated = chapter.created_at;

	Ok(atom(feed))
}

pub async fn page(
	State(state): State<AppState>,
	user: OpdsUser,
	Path((chapter_id, index)): Path<(Uuid, usize)>,
) -> Result<Response, ApiError> {
	let loaded = load_chapter(&state, chapter_id).await?;
	let ChapterContent::Images(pages) = &loaded.content else {
		return Err(not_found("page"));
	};
	let url = pages.get(index).ok_or_else(|| not_found("page"))?;

	let response = serve_image(&state, user.user.id, url, Some(&loaded.chapter.remote_url)).await?;
	record_progress(&state, user.user.id, chapter_id, index, pages.len()).await;

	Ok(response)
}

async fn record_progress(state: &AppState, user_id: Uuid, chapter_id: Uuid, index: usize, total: usize) {
	let page = (index + 1) as u32;
	if let Err(error) = state.vault.save_position(user_id, chapter_id, page).await {
		tracing::warn!(%error, %chapter_id, "opds position save failed");
	}
	if index + 1 == total
		&& let Err(error) = state.vault.mark_read(user_id, chapter_id).await
	{
		tracing::warn!(%error, %chapter_id, "opds mark read failed");
	}
}

pub async fn content(
	State(state): State<AppState>,
	_user: OpdsUser,
	Path(chapter_id): Path<Uuid>,
) -> Result<Response, ApiError> {
	let loaded = load_chapter(&state, chapter_id).await?;
	let ChapterContent::Html(html) = loaded.content else {
		return Err(not_found("text content"));
	};
	let document = format!(
		"<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body><h1>{}</h1>{html}</body></html>",
		super::feed::escape(&loaded.chapter.title),
		super::feed::escape(&loaded.chapter.title),
	);

	Ok(([(header::CONTENT_TYPE, "text/html; charset=utf-8")], document).into_response())
}
