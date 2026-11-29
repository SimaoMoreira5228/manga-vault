use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteSession {
	pub cookies: String,
	pub user_agent: String,
}

fn sessions() -> &'static RwLock<HashMap<String, SiteSession>> {
	static SESSIONS: OnceLock<RwLock<HashMap<String, SiteSession>>> = OnceLock::new();
	SESSIONS.get_or_init(|| RwLock::new(HashMap::new()))
}

fn normalized_host(host: &str) -> String {
	let lowered = host.to_ascii_lowercase();
	lowered.strip_prefix("www.").unwrap_or(&lowered).to_owned()
}

pub fn store(host: &str, session: SiteSession) {
	let mut guard = sessions().write().unwrap_or_else(|poisoned| poisoned.into_inner());
	guard.insert(normalized_host(host), session);
}

pub fn clear(host: &str) {
	let mut guard = sessions().write().unwrap_or_else(|poisoned| poisoned.into_inner());
	guard.remove(&normalized_host(host));
}

pub fn lookup(url: &str) -> Option<SiteSession> {
	let host = normalized_host(url::Url::parse(url).ok()?.host_str()?);
	let guard = sessions().read().unwrap_or_else(|poisoned| poisoned.into_inner());
	let mut candidate = host.as_str();
	loop {
		if let Some(session) = guard.get(candidate) {
			return Some(session.clone());
		}
		candidate = candidate.split_once('.')?.1;
		if !candidate.contains('.') {
			return None;
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn session(cookie: &str) -> SiteSession {
		SiteSession {
			cookies: cookie.into(),
			user_agent: "Mozilla/5.0 test".into(),
		}
	}

	#[test]
	fn a_session_applies_to_its_host_and_subdomains_but_not_lookalikes() {
		store("sessions-a.example", session("cf_clearance=a"));

		assert!(lookup("https://sessions-a.example/manga/1").is_some());
		assert!(lookup("https://www.sessions-a.example/manga/1").is_some());
		assert!(lookup("https://cdn.sessions-a.example/img.jpg").is_some());
		assert!(lookup("https://notsessions-a.example/").is_none());
		assert!(lookup("https://sessions-a.example.evil.test/").is_none());
	}

	#[test]
	fn clearing_a_session_stops_it_applying() {
		store("sessions-b.example", session("cf_clearance=b"));
		clear("www.sessions-b.example");

		assert!(lookup("https://sessions-b.example/").is_none());
	}

	#[test]
	fn an_unparseable_url_has_no_session() {
		assert!(lookup("not a url").is_none());
	}
}
