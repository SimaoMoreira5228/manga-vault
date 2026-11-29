use chrono::{Duration, Utc};
use domain::{Work, WorkId};
use persistence::{
	JobKind, JobRepository, LibraryRepository, SeaStore, SourceRecord, SourceRepository, UserRepository, WorkRepository,
};
use uuid::Uuid;

async fn store() -> SeaStore {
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

async fn stale_work(store: &SeaStore, label: &str, age: Duration) -> WorkId {
	let stamp = Utc::now() - age;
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
		created_at: stamp,
		updated_at: stamp,
	};
	store.save_work_snapshot(&work, &[]).await.unwrap();
	work.id
}

#[tokio::test]
async fn only_followed_stale_works_are_scheduled() {
	let store = store().await;
	let user = store.create_user("reader", "hash").await.unwrap();
	let followed = stale_work(&store, "followed", Duration::days(2)).await;
	let _ignored = stale_work(&store, "ignored", Duration::days(3)).await;
	let fresh = stale_work(&store, "fresh", Duration::minutes(1)).await;
	store.add_to_library(user.id, followed, None).await.unwrap();
	store.add_to_library(user.id, fresh, None).await.unwrap();

	let cutoff = Utc::now() - Duration::hours(1);
	let due = store.stale_work_ids(cutoff, cutoff, 10).await.unwrap();

	assert_eq!(due, vec![followed]);
}

#[tokio::test]
async fn a_work_that_just_failed_waits_instead_of_blocking_the_queue() {
	let store = store().await;
	let user = store.create_user("reader", "hash").await.unwrap();
	let broken = stale_work(&store, "broken", Duration::days(9)).await;
	let healthy = stale_work(&store, "healthy", Duration::days(1)).await;
	store.add_to_library(user.id, broken, None).await.unwrap();
	store.add_to_library(user.id, healthy, None).await.unwrap();

	store
		.enqueue(JobKind::RefreshWork, &broken.to_string(), Utc::now())
		.await
		.unwrap();
	let claimed = store.claim_due(Utc::now(), 10).await.unwrap();
	store.fail(claimed[0].clone(), "source not found", None).await.unwrap();

	let cutoff = Utc::now() - Duration::hours(1);
	let due = store.stale_work_ids(cutoff, cutoff, 1).await.unwrap();

	assert_eq!(due, vec![healthy]);
}

#[tokio::test]
async fn a_job_left_running_by_a_dead_worker_is_reclaimed() {
	let store = store().await;
	let subject = Uuid::now_v7().to_string();
	store.enqueue(JobKind::RefreshWork, &subject, Utc::now()).await.unwrap();
	assert_eq!(store.claim_due(Utc::now(), 10).await.unwrap().len(), 1);
	assert!(store.claim_due(Utc::now(), 10).await.unwrap().is_empty());

	let reclaimed = store.reclaim_orphaned(Utc::now() + Duration::minutes(1)).await.unwrap();

	assert_eq!(reclaimed, 1);
	assert_eq!(store.claim_due(Utc::now(), 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_job_that_is_still_running_blocks_a_duplicate_enqueue() {
	let store = store().await;
	let subject = Uuid::now_v7().to_string();
	store.enqueue(JobKind::RefreshWork, &subject, Utc::now()).await.unwrap();
	store.claim_due(Utc::now(), 10).await.unwrap();

	assert!(!store.enqueue(JobKind::RefreshWork, &subject, Utc::now()).await.unwrap());
}

#[tokio::test]
async fn settled_jobs_are_pruned_and_open_ones_kept() {
	let store = store().await;
	let finished = Uuid::now_v7().to_string();
	let waiting = Uuid::now_v7().to_string();
	store.enqueue(JobKind::RefreshWork, &finished, Utc::now()).await.unwrap();
	let claimed = store.claim_due(Utc::now(), 10).await.unwrap();
	store.complete(claimed[0].id).await.unwrap();
	store
		.enqueue(JobKind::RefreshWork, &waiting, Utc::now() + Duration::hours(1))
		.await
		.unwrap();

	let removed = store.prune_settled(Utc::now() + Duration::minutes(1)).await.unwrap();

	assert_eq!(removed, 1);
	assert!(!store.enqueue(JobKind::RefreshWork, &waiting, Utc::now()).await.unwrap());
}
