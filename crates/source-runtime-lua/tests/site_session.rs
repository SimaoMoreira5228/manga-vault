use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use source_runtime_lua::LuaRuntime;
use source_sdk::site_session::{self, SiteSession};
use source_sdk::{Source, SourceError};

fn fixture(name: &str) -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join(format!("tests/fixtures/{name}"))
		.canonicalize()
		.unwrap()
}

fn echo_request_server() -> String {
	let listener = TcpListener::bind("127.0.0.1:0").unwrap();
	let address = listener.local_addr().unwrap();
	std::thread::spawn(move || {
		for stream in listener.incoming().flatten() {
			let mut stream = stream;
			let mut buffer = [0u8; 4096];
			let read = stream.read(&mut buffer).unwrap_or(0);
			let request = String::from_utf8_lossy(&buffer[..read]).to_string();
			let response = format!(
				"HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{request}",
				request.len()
			);
			if stream.write_all(response.as_bytes()).is_err() {
				break;
			}
		}
	});
	format!("http://{address}")
}

#[tokio::test]
async fn without_flaresolverr_a_protected_page_asks_for_browser_verification() {
	let plugin = LuaRuntime::new(None).load(&fixture("protected")).unwrap();

	let error = plugin.fetch_chapter("https://protected.example/novel/1").await.unwrap_err();

	match error {
		SourceError::Challenge(url) => assert_eq!(url, "https://protected.example/novel/1"),
		other => panic!("expected a challenge, got {other}"),
	}
}

#[tokio::test]
async fn a_stored_browser_session_rides_along_on_plugin_requests() {
	let base = echo_request_server();
	site_session::store(
		"127.0.0.1",
		SiteSession {
			cookies: "cf_clearance=abc123".into(),
			user_agent: "Mozilla/5.0 (verified browser)".into(),
		},
	);
	let plugin = LuaRuntime::new(None).load(&fixture("echo_headers")).unwrap();

	let content = plugin.fetch_chapter(&format!("{base}/chapter/1")).await.unwrap();
	site_session::clear("127.0.0.1");

	let domain::ChapterContent::Html(echoed) = content else {
		panic!("novel chapter must yield html");
	};
	let echoed = echoed.to_ascii_lowercase();
	assert!(echoed.contains("cookie: cf_clearance=abc123"), "{echoed}");
	assert!(echoed.contains("user-agent: mozilla/5.0 (verified browser)"), "{echoed}");
}
