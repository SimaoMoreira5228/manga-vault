use std::sync::Arc;

use crate::Vault;

fn write_manga_source(dir: &std::path::Path) {
	let bundle = dir.join("mangafixture");
	std::fs::create_dir_all(&bundle).unwrap();
	std::fs::write(
		bundle.join("plugin.toml"),
		"id = \"mangafixture\"\nbackend = \"lua\"\nentrypoint = \"init.lua\"\nplugin_api = \"1\"\ncapabilities = []\n",
	)
	.unwrap();
	std::fs::write(
		bundle.join("init.lua"),
		r#"
function info()
	return { id = "mangafixture", name = "Fixture", version = "0.1.0", kind = "manga" }
end

function search(query, page)
	return {
		{ title = "Alpha Extra", remote_url = "fx://alpha-extra" },
		{ title = "ALPHA", remote_url = "fx://alpha" },
	}
end

function latest(page) return {} end
function trending(page) return {} end

function fetch_work(url)
	return {
		title = "Alpha",
		remote_url = url,
		status = "Ongoing",
		description = "d",
		chapters = {
			{ title = "Chapter 1", remote_url = url .. "/1" },
			{ title = "Chapter 2.5", remote_url = url .. "/2" },
		},
	}
end

function fetch_chapter(url) return { "https://img.test/1.jpg" } end
"#,
	)
	.unwrap();
}

async fn vault(tag: &str) -> Vault {
	let root = std::env::temp_dir().join(format!("mv-tachi-{tag}-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&root);
	let plugins = root.join("plugins");
	std::fs::create_dir_all(&plugins).unwrap();
	write_manga_source(&plugins);

	let db_url = format!("sqlite://{}/vault.db?mode=rwc", root.display());
	let store = persistence::SeaStore::new(persistence::connect(&persistence::DatabaseConfig::new(db_url)).await.unwrap());
	let manager = Arc::new(source_manager::SourceManager::new(None).unwrap());
	manager.load_dir(&plugins).await;
	let vault = Vault::new(manager, Arc::new(store), root.join("downloads"));
	vault.sync_source_registry().await.unwrap();

	vault
}

#[tokio::test]
async fn a_backup_lands_in_the_library_with_categories_and_read_chapters() {
	let vault = vault("flow").await;
	let user = vault.ensure_local_profile().await.unwrap().id;

	let report = vault
		.import_tachiyomi_backup(user, &crate::tachiyomi::backup::tests::sample_bytes(), "mangafixture")
		.await
		.unwrap();

	assert_eq!(report.total, 1);
	assert_eq!(report.imported, 1, "{:?}", report.skipped);
	assert_eq!(report.chapters_marked_read, 1);
	let library = vault.library(user).await.unwrap();
	assert_eq!(library.len(), 1);
	assert_eq!(library[0].1.remote_url, "fx://alpha", "only the exact title is trusted");
	let categories = vault.categories(user).await.unwrap();
	assert_eq!(categories.len(), 1);
	assert_eq!(categories[0].name, "Later");
	assert_eq!(library[0].0.category_id, Some(categories[0].id));
}

#[tokio::test]
async fn importing_twice_does_not_duplicate_anything() {
	let vault = vault("twice").await;
	let user = vault.ensure_local_profile().await.unwrap().id;
	let bytes = crate::tachiyomi::backup::tests::sample_bytes();

	vault.import_tachiyomi_backup(user, &bytes, "mangafixture").await.unwrap();
	vault.import_tachiyomi_backup(user, &bytes, "mangafixture").await.unwrap();

	assert_eq!(vault.library(user).await.unwrap().len(), 1);
	assert_eq!(vault.categories(user).await.unwrap().len(), 1);
}

#[tokio::test]
async fn an_unknown_source_and_a_broken_file_are_refused() {
	let vault = vault("refuse").await;
	let user = vault.ensure_local_profile().await.unwrap().id;

	assert!(vault.import_tachiyomi_backup(user, b"nope", "mangafixture").await.is_err());
	assert!(
		vault
			.import_tachiyomi_backup(user, &crate::tachiyomi::backup::tests::sample_bytes(), "missing")
			.await
			.is_err()
	);
}
