use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::http::auth_extractor::Authenticated;
use crate::http::cache;
use crate::http::error::{ApiError, ApiResult};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ImportRequest {
	pub source_id: String,
	pub remote_url: String,
}

pub async fn import(
	State(state): State<AppState>,
	_auth: Authenticated,
	Json(payload): Json<ImportRequest>,
) -> ApiResult<domain::Work> {
	let work = state.vault.import_work(&payload.source_id, &payload.remote_url).await?;
	Ok(Json(work))
}

pub async fn get_work(
	State(state): State<AppState>,
	Path(work_id): Path<Uuid>,
	auth: Authenticated,
	headers: axum::http::HeaderMap,
) -> Result<Response, ApiError> {
	let (work, chapters) = state.vault.get_work(work_id).await?;
	let read_ids = state.vault.read_chapter_ids(auth.user.id, work_id).await?;
	let library_entry = state.vault.library_entry(auth.user.id, work_id).await?;
	Ok(cache::cached_json(
		&headers,
		&json!({
			"work": work,
			"chapters": chapters,
			"read_chapter_ids": read_ids,
			"library_entry": library_entry,
		}),
		0,
	))
}

pub async fn request_refresh(
	State(state): State<AppState>,
	_auth: Authenticated,
	Path(work_id): Path<Uuid>,
) -> Result<Response, ApiError> {
	let queued = state.vault.request_refresh(work_id).await?;
	Ok((StatusCode::ACCEPTED, Json(json!({ "queued": queued }))).into_response())
}

pub async fn chapter_content(
	State(state): State<AppState>,
	_auth: Authenticated,
	Path(chapter_id): Path<Uuid>,
) -> ApiResult<domain::ChapterContent> {
	Ok(Json(state.vault.chapter_content(chapter_id).await?))
}
