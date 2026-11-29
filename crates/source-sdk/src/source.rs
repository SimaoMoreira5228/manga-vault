use std::fmt;

use domain::ChapterContent;

use crate::{RemoteWorkDetails, RemoteWorkSummary};

#[derive(Debug)]
pub enum SourceError {
	Network(String),
	Parse(String),
	NotFound,
	RateLimited,
	Challenge(String),
	Capability(String),
	Internal(String),
}

pub const CHALLENGE_PREFIX: &str = "browser verification required: ";

impl SourceError {
	pub fn challenge_in(message: &str) -> Option<Self> {
		let start = message.find(CHALLENGE_PREFIX)? + CHALLENGE_PREFIX.len();
		let url = message[start..].split_whitespace().next()?;
		Some(Self::Challenge(url.to_owned()))
	}
}

impl fmt::Display for SourceError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Network(m) => write!(f, "network error: {m}"),
			Self::Parse(m) => write!(f, "parse error: {m}"),
			Self::NotFound => write!(f, "not found"),
			Self::RateLimited => write!(f, "rate limited"),
			Self::Challenge(url) => write!(f, "{CHALLENGE_PREFIX}{url}"),
			Self::Capability(c) => write!(f, "unsupported capability: {c}"),
			Self::Internal(m) => write!(f, "internal error: {m}"),
		}
	}
}

impl std::error::Error for SourceError {}

pub type SourceResult<T> = Result<T, SourceError>;

#[async_trait::async_trait]
pub trait Source: Send + Sync {
	fn info(&self) -> &crate::SourceInfo;

	async fn search(&self, query: &str, page: u32) -> SourceResult<Vec<RemoteWorkSummary>>;
	async fn latest(&self, page: u32) -> SourceResult<Vec<RemoteWorkSummary>>;
	async fn trending(&self, page: u32) -> SourceResult<Vec<RemoteWorkSummary>>;
	async fn fetch_work(&self, url: &str) -> SourceResult<RemoteWorkDetails>;
	async fn fetch_chapter(&self, url: &str) -> SourceResult<ChapterContent>;

	async fn remap_url(&self, url: &str) -> String {
		url.to_owned()
	}
}

#[cfg(test)]
mod challenge_tests {
	use super::*;

	#[test]
	fn the_url_is_recovered_from_a_plugin_error_message() {
		let error = SourceError::challenge_in("network error: browser verification required: https://a.example/x trailing")
			.expect("a challenge");

		assert!(matches!(error, SourceError::Challenge(url) if url == "https://a.example/x"));
	}

	#[test]
	fn unrelated_messages_are_not_challenges() {
		assert!(SourceError::challenge_in("HTTP 500").is_none());
	}

	#[test]
	fn a_challenge_displays_with_the_prefix_the_app_looks_for() {
		let text = SourceError::Challenge("https://a.example".into()).to_string();

		assert_eq!(text, "browser verification required: https://a.example");
	}
}
