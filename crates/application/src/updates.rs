use std::collections::{HashMap, HashSet};

use domain::{Chapter, UserId, Work, WorkId};
use persistence::{ProgressRepository, WorkRepository};

use crate::{Vault, VaultResult};

const IMPORT_BATCH_WINDOW_SECS: i64 = 60;
const SCAN_BATCH: u64 = 200;

#[derive(Debug, Clone, serde::Serialize)]
pub struct UpdateItem {
	pub chapter: Chapter,
	pub work: Work,
	pub read: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct UpdatesPage {
	pub items: Vec<UpdateItem>,
	pub has_more: bool,
}

impl Vault {
	pub async fn updates_page(&self, user_id: UserId, offset: u64, limit: u64) -> VaultResult<UpdatesPage> {
		let works: HashMap<WorkId, Work> = self
			.library(user_id)
			.await?
			.into_iter()
			.map(|(_, work)| (work.id, work))
			.collect();
		let work_ids: Vec<WorkId> = works.keys().copied().collect();
		let read_ids: HashSet<_> = self
			.db
			.reading_progress_for_works(user_id, &work_ids)
			.await?
			.into_iter()
			.map(|progress| progress.chapter_id)
			.collect();

		let mut items = Vec::new();
		let mut skipped = 0;
		let mut scanned = 0;
		loop {
			let batch = self.db.recent_chapters(&work_ids, scanned, SCAN_BATCH).await?;
			if batch.is_empty() {
				return Ok(UpdatesPage { items, has_more: false });
			}
			scanned += batch.len() as u64;

			for chapter in batch {
				let Some(work) = works.get(&chapter.work_id) else {
					continue;
				};
				let found_after_import = (chapter.created_at - work.created_at).num_seconds() > IMPORT_BATCH_WINDOW_SECS;
				if !found_after_import {
					continue;
				}
				if skipped < offset {
					skipped += 1;
					continue;
				}
				if items.len() as u64 == limit {
					return Ok(UpdatesPage { items, has_more: true });
				}

				let read = read_ids.contains(&chapter.id);
				items.push(UpdateItem {
					chapter,
					work: work.clone(),
					read,
				});
			}
		}
	}
}
