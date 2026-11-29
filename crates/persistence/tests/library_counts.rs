use chrono::Utc;
use domain::{Chapter, ChapterContentKind, ReadingProgress, Work};
use persistence::{
	LibraryRepository, ProgressRepository, SeaStore, SourceRecord, SourceRepository, UserRepository, WorkRepository,
};
use uuid::Uuid;

async fn store_with_source() -> SeaStore {
	let db = persistence::connect(&persistence::DatabaseConfig::new("sqlite::memory:"))
		.await
		.unwrap();
	let store = SeaStore::new(db);
	SourceRepository::upsert_source(
		&store,
		&SourceRecord {
			id: "src".into(),
			name: "Src".into(),
			version: "1".into(),
			kind: domain::WorkKind::Manga,
			icon_url: None,
			referer_url: None,
			base_url: None,
		},
	)
	.await
	.unwrap();
	store
}

async fn work_with_chapters(store: &SeaStore, label: &str, count: i64) -> (Uuid, Vec<Uuid>) {
	let now = Utc::now();
	let work = Work {
		id: Uuid::now_v7(),
		kind: domain::WorkKind::Manga,
		source_id: "src".into(),
		remote_url: format!("https://example.com/{label}"),
		title: label.into(),
		cover_url: None,
		alternative_names: vec![],
		authors: vec![],
		artists: vec![],
		status: None,
		release_date: None,
		description: None,
		genres: vec![],
		created_at: now,
		updated_at: now,
	};
	let chapters: Vec<Chapter> = (0..count)
		.map(|index| Chapter {
			id: Uuid::now_v7(),
			work_id: work.id,
			title: format!("Chapter {index}"),
			remote_url: format!("https://example.com/{label}/{index}"),
			sort_index: index,
			content_kind: ChapterContentKind::Images,
			scanlation_group: None,
			released_at: None,
			created_at: now,
		})
		.collect();
	store.save_work_snapshot(&work, &chapters).await.unwrap();
	(work.id, chapters.iter().map(|chapter| chapter.id).collect())
}

fn progress(user_id: Uuid, work_id: Uuid, chapter_id: Uuid) -> ReadingProgress {
	let now = Utc::now();
	ReadingProgress {
		id: Uuid::now_v7(),
		user_id,
		work_id,
		chapter_id,
		read_at: now,
		updated_at: now,
		removed_at: None,
	}
}

#[tokio::test]
async fn counts_cover_every_library_work_and_skip_unread_marks() {
	let store = store_with_source().await;
	let user = store.create_user("reader", "hash").await.unwrap();
	let (started, started_chapters) = work_with_chapters(&store, "started", 3).await;
	let (untouched, _) = work_with_chapters(&store, "untouched", 5).await;
	let (outside, outside_chapters) = work_with_chapters(&store, "outside", 4).await;
	store.add_to_library(user.id, started, None).await.unwrap();
	store.add_to_library(user.id, untouched, None).await.unwrap();

	store
		.mark_many_read(vec![
			progress(user.id, started, started_chapters[0]),
			progress(user.id, started, started_chapters[1]),
			progress(user.id, outside, outside_chapters[0]),
		])
		.await
		.unwrap();
	store.mark_many_unread(user.id, vec![started_chapters[1]]).await.unwrap();

	let mut counts = store.library_chapter_counts(user.id).await.unwrap();
	counts.sort_by_key(|(_, _, total)| *total);

	assert_eq!(counts, vec![(started, 1, 3), (untouched, 0, 5)]);
}
