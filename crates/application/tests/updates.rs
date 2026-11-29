use std::sync::Arc;

use application::Vault;
use application::sync::{SyncState, SyncedWork};
use chrono::{Duration, Utc};
use domain::{Chapter, ChapterContentKind, Work, WorkKind};
use source_sdk::WorkKindTag;
use uuid::Uuid;

async fn seeded_vault(tag: &str, late_chapters: usize) -> (Vault, Uuid, Vec<Uuid>) {
	let root = std::env::temp_dir().join(format!("mv-updates-{tag}-{}", std::process::id()));
	std::fs::create_dir_all(&root).unwrap();
	let db_url = format!("sqlite://{}/vault.db?mode=rwc", root.display());
	let store = persistence::SeaStore::new(persistence::connect(&persistence::DatabaseConfig::new(db_url)).await.unwrap());
	let sources = Arc::new(source_manager::SourceManager::new(None).unwrap());
	let vault = Vault::new(sources, Arc::new(store), root.join("downloads"));
	let user = vault.ensure_local_profile().await.unwrap().id;

	let imported_at = Utc::now() - Duration::days(3);
	let work = Work {
		id: Uuid::now_v7(),
		kind: WorkKind::Manga,
		source_id: "local".into(),
		remote_url: format!("local://work/{}", Uuid::now_v7()),
		title: "Updates Test".into(),
		cover_url: None,
		alternative_names: vec![],
		authors: vec![],
		artists: vec![],
		status: None,
		release_date: None,
		description: None,
		genres: vec![],
		created_at: imported_at,
		updated_at: imported_at,
	};

	let mut chapters = Vec::new();
	for index in 0..(2 + late_chapters) as i64 {
		let found_late = index >= 2;
		chapters.push(Chapter {
			id: Uuid::now_v7(),
			work_id: work.id,
			title: format!("Chapter {}", index + 1),
			remote_url: format!("local://chapter/{index}"),
			sort_index: index,
			content_kind: ChapterContentKind::Images,
			scanlation_group: None,
			released_at: None,
			created_at: if found_late {
				imported_at + Duration::hours(index)
			} else {
				imported_at
			},
		});
	}
	let late_ids = chapters.iter().skip(2).map(|chapter| chapter.id).collect();

	vault
		.apply_sync_state(
			user,
			SyncState {
				sources: vec![source_sdk::SourceInfo {
					id: "local".into(),
					name: "Local".into(),
					version: "0.1.0".into(),
					kind: WorkKindTag::Manga,
					icon_url: None,
					referer_url: None,
					base_url: None,
				}],
				works: vec![SyncedWork {
					work: work.clone(),
					chapters,
				}],
				categories: vec![],
				entries: vec![domain::LibraryEntry {
					id: Uuid::now_v7(),
					user_id: user,
					work_id: work.id,
					category_id: None,
					created_at: imported_at,
					updated_at: imported_at,
					removed_at: None,
				}],
				progress: vec![],
				positions: vec![],
			},
		)
		.await
		.unwrap();

	(vault, user, late_ids)
}

#[tokio::test]
async fn chapters_from_the_import_batch_are_not_updates() {
	let (vault, user, late_ids) = seeded_vault("batch", 1).await;

	let page = vault.updates_page(user, 0, 10).await.unwrap();

	assert_eq!(page.items.len(), 1);
	assert_eq!(page.items[0].chapter.id, late_ids[0]);
	assert!(!page.has_more);
}

#[tokio::test]
async fn updates_page_reports_when_more_remain() {
	let (vault, user, late_ids) = seeded_vault("paging", 3).await;

	let first = vault.updates_page(user, 0, 2).await.unwrap();
	let second = vault.updates_page(user, 2, 2).await.unwrap();

	assert_eq!(first.items.len(), 2);
	assert!(first.has_more);
	assert_eq!(second.items.len(), 1);
	assert!(!second.has_more);

	let mut seen: Vec<Uuid> = first.items.iter().chain(&second.items).map(|item| item.chapter.id).collect();
	seen.sort();
	let mut expected = late_ids;
	expected.sort();
	assert_eq!(seen, expected);
}

#[tokio::test]
async fn read_chapters_are_flagged() {
	let (vault, user, late_ids) = seeded_vault("read", 1).await;
	vault.mark_read(user, late_ids[0]).await.unwrap();

	let page = vault.updates_page(user, 0, 10).await.unwrap();

	assert!(page.items[0].read);
}
