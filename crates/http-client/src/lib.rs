use std::sync::OnceLock;

use reqwest::{Certificate, Client, ClientBuilder};

static ROOTS: OnceLock<Vec<Certificate>> = OnceLock::new();

pub fn builder() -> ClientBuilder {
	let roots = ROOTS.get_or_init(|| {
		webpki_root_certs::TLS_SERVER_ROOT_CERTS
			.iter()
			.filter_map(|der| Certificate::from_der(der.as_ref()).ok())
			.collect()
	});

	Client::builder().tls_certs_only(roots.iter().cloned())
}

pub fn client() -> Client {
	builder().build().expect("http client")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_bundled_roots_all_parse_and_a_client_builds() {
		let client = builder().build();

		assert!(client.is_ok());

		let parsed = ROOTS.get().map_or(0, Vec::len);

		assert_eq!(parsed, webpki_root_certs::TLS_SERVER_ROOT_CERTS.len());
		assert!(parsed > 100);
	}
}
