use std::sync::OnceLock;
use std::time::Duration;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use domain::User;
use moka::future::Cache;
use sha2::{Digest, Sha256};

use crate::http::auth_extractor::Authenticated;
use crate::state::AppState;

const REALM: &str = "Manga Vault";
const CREDENTIAL_CACHE_TTL: Duration = Duration::from_secs(300);

pub struct OpdsUser {
	pub user: User,
}

pub struct OpdsRejection(Response);

impl IntoResponse for OpdsRejection {
	fn into_response(self) -> Response {
		self.0
	}
}

fn challenge() -> OpdsRejection {
	let mut response = (StatusCode::UNAUTHORIZED, "authentication required").into_response();
	response.headers_mut().insert(
		header::WWW_AUTHENTICATE,
		HeaderValue::from_str(&format!("Basic realm=\"{REALM}\", charset=\"UTF-8\"")).expect("static header"),
	);
	OpdsRejection(response)
}

fn too_many_attempts(retry_after: Duration) -> OpdsRejection {
	let mut response = (StatusCode::TOO_MANY_REQUESTS, "too many failed sign-ins").into_response();
	if let Ok(value) = HeaderValue::from_str(&retry_after.as_secs().max(1).to_string()) {
		response.headers_mut().insert(header::RETRY_AFTER, value);
	}
	OpdsRejection(response)
}

fn credential_cache() -> &'static Cache<String, User> {
	static CACHE: OnceLock<Cache<String, User>> = OnceLock::new();
	CACHE.get_or_init(|| Cache::builder().max_capacity(256).time_to_live(CREDENTIAL_CACHE_TTL).build())
}

fn cache_key(username: &str, password: &str) -> String {
	let mut hasher = Sha256::new();
	hasher.update(username.as_bytes());
	hasher.update([0]);
	hasher.update(password.as_bytes());
	hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn parse_basic(header_value: &str) -> Option<(String, String)> {
	let encoded = header_value.strip_prefix("Basic ")?.trim();
	let decoded = STANDARD.decode(encoded).ok()?;
	let text = String::from_utf8(decoded).ok()?;
	let (username, password) = text.split_once(':')?;
	Some((username.to_owned(), password.to_owned()))
}

impl FromRequestParts<AppState> for OpdsUser {
	type Rejection = OpdsRejection;

	async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
		if let Ok(session) = Authenticated::from_request_parts(parts, state).await {
			return Ok(Self { user: session.user });
		}

		let (username, password) = parts
			.headers
			.get(header::AUTHORIZATION)
			.and_then(|value| value.to_str().ok())
			.and_then(parse_basic)
			.ok_or_else(challenge)?;

		let key = cache_key(&username, &password);
		if let Some(user) = credential_cache().get(&key).await {
			return Ok(Self { user });
		}

		match state.vault.verify_credentials(&username, &password).await {
			Ok(user) => {
				credential_cache().insert(key, user.clone()).await;
				Ok(Self { user })
			}
			Err(application::VaultError::TooManyAttempts { retry_after }) => Err(too_many_attempts(retry_after)),
			Err(_) => Err(challenge()),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn basic_credentials_are_decoded() {
		let header = format!("Basic {}", STANDARD.encode("dewn:pa:ss word"));

		assert_eq!(parse_basic(&header), Some(("dewn".into(), "pa:ss word".into())));
	}

	#[test]
	fn other_schemes_and_garbage_are_rejected() {
		assert_eq!(parse_basic("Bearer abc"), None);
		assert_eq!(parse_basic("Basic !!!"), None);
		assert_eq!(parse_basic(&format!("Basic {}", STANDARD.encode("no-colon"))), None);
	}

	#[test]
	fn the_cache_key_separates_username_from_password() {
		assert_ne!(cache_key("ab", "c"), cache_key("a", "bc"));
	}
}
