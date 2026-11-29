use application::PageQuery;
use axum::Json;
use axum::extract::{Path, State};
use domain::ReadingProgress;
use serde_json::json;
use uuid::Uuid;

use crate::http::auth_extractor::Authenticated;
use crate::http::error::{ApiError, ApiResult};
use crate::state::AppState;

pub async fn mark_read(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(chapter_id): Path<Uuid>,
) -> ApiResult<ReadingProgress> {
	let progress = state.vault.mark_read(auth.user.id, chapter_id).await?;
	if let Ok(read) = state.vault.read_chapter_ids(auth.user.id, progress.work_id).await {
		push_trackers(&state, auth.user.id, progress.work_id, read.len() as f64).await;
	}
	Ok(Json(progress))
}

pub async fn reading_stats(State(state): State<AppState>, auth: Authenticated) -> ApiResult<serde_json::Value> {
	let stats = state.vault.reading_stats(auth.user.id).await?;
	Ok(Json(
		serde_json::to_value(&stats).map_err(|e| ApiError::bad_request(e.to_string()))?,
	))
}

pub async fn library_overview(State(state): State<AppState>, auth: Authenticated) -> ApiResult<serde_json::Value> {
	let rows = state.vault.library_overview(auth.user.id).await?;
	let entries: Vec<serde_json::Value> = rows
		.into_iter()
		.map(|(work_id, read, total)| json!({ "work_id": work_id, "chapters_read": read, "chapters_total": total }))
		.collect();
	Ok(Json(json!({ "overview": entries })))
}

pub async fn history(
	State(state): State<AppState>,
	auth: Authenticated,
	axum::extract::Query(page): axum::extract::Query<PageQuery>,
) -> ApiResult<serde_json::Value> {
	let (offset, limit) = page.resolve();
	let page = state.vault.history_page(auth.user.id, offset, limit).await?;
	let entries: Vec<serde_json::Value> = page
		.items
		.into_iter()
		.map(|(progress, chapter, work)| {
			json!({
				"read_at": progress.read_at.to_rfc3339(),
				"chapter_id": chapter.id,
				"chapter_title": chapter.title,
				"work_id": work.id,
				"work_title": work.title,
				"kind": work.kind,
			})
		})
		.collect();
	Ok(Json(json!({
		"history": entries,
		"total": page.total,
		"offset": page.offset,
		"limit": page.limit,
	})))
}

pub async fn updates(
	State(state): State<AppState>,
	auth: Authenticated,
	axum::extract::Query(page): axum::extract::Query<PageQuery>,
) -> ApiResult<application::updates::UpdatesPage> {
	let (offset, limit) = page.resolve();
	Ok(Json(state.vault.updates_page(auth.user.id, offset, limit).await?))
}

async fn push_trackers(state: &AppState, user_id: Uuid, work_id: Uuid, chapters_read: f64) {
	let Some(secret_key) = state.secret_key.as_deref() else {
		return;
	};
	let links = match state.vault.tracker_links_for_work(user_id, work_id).await {
		Ok(links) => links,
		Err(_) => return,
	};
	for mut link in links {
		if link.last_chapters_synced.is_some_and(|synced| synced >= chapters_read) {
			continue;
		}
		link.last_chapters_synced = Some(chapters_read);
		let account = state
			.vault
			.get_tracker_account(user_id, &link.tracker_id)
			.await
			.ok()
			.flatten();
		if let Err(error) =
			crate::http::tracker_handlers::push_progress(state, user_id, &link, account.as_ref(), secret_key).await
		{
			tracing::warn!(
				"tracker push failed for {} on {}: {error}",
				link.tracker_id,
				link.remote_title
			);
			continue;
		}
		let _ = state.vault.upsert_tracker_link(&link).await;
	}
}

pub async fn mark_unread(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(chapter_id): Path<Uuid>,
) -> ApiResult<serde_json::Value> {
	state.vault.mark_unread(auth.user.id, chapter_id).await?;
	Ok(Json(json!({ "ok": true })))
}

#[derive(serde::Deserialize)]
pub struct BulkMark {
	pub chapter_ids: Vec<Uuid>,
	pub read: bool,
}

pub async fn mark_bulk(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(work_id): Path<Uuid>,
	Json(payload): Json<BulkMark>,
) -> ApiResult<serde_json::Value> {
	state
		.vault
		.mark_chapters(auth.user.id, work_id, payload.chapter_ids, payload.read)
		.await?;
	let read_count = state
		.vault
		.read_chapter_ids(auth.user.id, work_id)
		.await
		.map(|ids| ids.len())
		.unwrap_or(0);
	push_trackers(&state, auth.user.id, work_id, read_count as f64).await;
	Ok(Json(json!({ "ok": true, "chapters_read": read_count })))
}

pub async fn progress_for_work(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(work_id): Path<Uuid>,
) -> ApiResult<serde_json::Value> {
	let read_ids = state.vault.read_chapter_ids(auth.user.id, work_id).await?;
	Ok(Json(json!({ "read_chapter_ids": read_ids })))
}

#[derive(serde::Deserialize)]
pub struct PositionPayload {
	pub page: u32,
}

pub async fn save_position(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(chapter_id): Path<Uuid>,
	Json(payload): Json<PositionPayload>,
) -> ApiResult<serde_json::Value> {
	let position = state.vault.save_position(auth.user.id, chapter_id, payload.page).await?;
	Ok(Json(json!({ "chapter_id": position.chapter_id, "page": position.page })))
}

pub async fn clear_position(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(chapter_id): Path<Uuid>,
) -> ApiResult<serde_json::Value> {
	let cleared = state.vault.clear_position(auth.user.id, chapter_id).await?;
	Ok(Json(json!({ "chapter_id": chapter_id, "cleared": cleared })))
}

pub async fn positions_for_work(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(work_id): Path<Uuid>,
) -> ApiResult<serde_json::Value> {
	let positions = state.vault.positions_for_work(auth.user.id, work_id).await?;
	Ok(Json(json!({ "positions": positions })))
}

pub async fn furthest_position(
	State(state): State<AppState>,
	auth: Authenticated,
	Path(work_id): Path<Uuid>,
) -> ApiResult<serde_json::Value> {
	let position = state.vault.furthest_position(auth.user.id, work_id).await?;
	Ok(Json(json!(position)))
}

pub async fn continue_reading(
	State(state): State<AppState>,
	auth: Authenticated,
) -> ApiResult<Vec<application::reading::ContinueReadingItem>> {
	Ok(Json(state.vault.continue_reading(auth.user.id).await?))
}
