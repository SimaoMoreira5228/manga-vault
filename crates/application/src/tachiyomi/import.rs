use std::collections::HashMap;

use domain::{ReadingProgress, UserId};
use persistence::ProgressRepository;
use serde::Serialize;
use uuid::Uuid;

use super::backup::{TachiyomiBackup, TachiyomiManga};
use crate::migration::{chapter_number, normalized_title};
use crate::{Vault, VaultError, VaultResult};

#[derive(Debug, Clone, Serialize)]
pub struct SkippedManga {
	pub title: String,
	pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportReport {
	pub total: usize,
	pub imported: usize,
	pub chapters_marked_read: usize,
	pub skipped: Vec<SkippedManga>,
}

impl Vault {
	pub async fn import_tachiyomi_backup(
		&self,
		user_id: UserId,
		bytes: &[u8],
		to_source_id: &str,
	) -> VaultResult<ImportReport> {
		let backup = TachiyomiBackup::parse(bytes).map_err(|error| VaultError::Conflict(error.to_string()))?;
		if self.resolve(to_source_id)?.info().kind != source_sdk::WorkKindTag::Manga {
			return Err(VaultError::Conflict(
				"backups from Mihon only hold manga; choose a manga source".into(),
			));
		}

		let mut categories = self.category_ids_by_name(user_id).await?;
		let mut report = ImportReport {
			total: backup.library.len(),
			..ImportReport::default()
		};

		for manga in &backup.library {
			match self
				.import_tachiyomi_manga(user_id, manga, to_source_id, &mut categories)
				.await
			{
				Ok(marked) => {
					report.imported += 1;
					report.chapters_marked_read += marked;
				}
				Err(reason) => report.skipped.push(SkippedManga {
					title: manga.title.clone(),
					reason,
				}),
			}
		}

		Ok(report)
	}

	async fn category_ids_by_name(&self, user_id: UserId) -> VaultResult<HashMap<String, Uuid>> {
		Ok(self
			.categories(user_id)
			.await?
			.into_iter()
			.map(|category| (category.name.to_lowercase(), category.id))
			.collect())
	}

	async fn import_tachiyomi_manga(
		&self,
		user_id: UserId,
		manga: &TachiyomiManga,
		to_source_id: &str,
		categories: &mut HashMap<String, Uuid>,
	) -> Result<usize, String> {
		let wanted = normalized_title(&manga.title);
		if wanted.is_empty() {
			return Err("the backup entry has no title".into());
		}

		let hits = self
			.search_source(to_source_id, &manga.title, 1)
			.await
			.map_err(|error| format!("search failed: {error}"))?;
		let hit = hits
			.iter()
			.find(|hit| normalized_title(&hit.title) == wanted)
			.ok_or_else(|| "no result with the same title on the chosen source".to_owned())?;

		let work = self
			.import_work(to_source_id, &hit.remote_url)
			.await
			.map_err(|error| format!("import failed: {error}"))?;

		let category_id = self.first_category(user_id, manga, categories).await?;
		self.add_to_library(user_id, work.id, category_id)
			.await
			.map_err(|error| format!("could not add to the library: {error}"))?;

		let (_, chapters) = self
			.get_work(work.id)
			.await
			.map_err(|error| format!("could not load chapters: {error}"))?;

		let now = chrono::Utc::now();
		let progress: Vec<ReadingProgress> = manga
			.chapters
			.iter()
			.filter(|chapter| chapter.read)
			.filter_map(|read| {
				let number = read.number.or_else(|| chapter_number(&read.name))?;
				chapters
					.iter()
					.find(|candidate| chapter_number(&candidate.title) == Some(number))
			})
			.map(|chapter| ReadingProgress {
				id: Uuid::now_v7(),
				user_id,
				work_id: work.id,
				chapter_id: chapter.id,
				read_at: now,
				updated_at: now,
				removed_at: None,
			})
			.collect();

		let marked = progress.len();
		self.db
			.mark_many_read(progress)
			.await
			.map_err(|error| format!("could not record progress: {error}"))?;

		Ok(marked)
	}

	async fn first_category(
		&self,
		user_id: UserId,
		manga: &TachiyomiManga,
		categories: &mut HashMap<String, Uuid>,
	) -> Result<Option<Uuid>, String> {
		let Some(name) = manga.categories.first() else {
			return Ok(None);
		};

		let key = name.to_lowercase();
		if let Some(existing) = categories.get(&key) {
			return Ok(Some(*existing));
		}

		let created = self
			.create_category(user_id, name)
			.await
			.map_err(|error| format!("could not create category `{name}`: {error}"))?;
		categories.insert(key, created.id);

		Ok(Some(created.id))
	}
}
