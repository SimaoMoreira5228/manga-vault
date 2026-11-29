use chrono::Utc;
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, Order, QueryFilter, QueryOrder, Set};

use super::library_sort::{cursor_value, sort_expression};
use super::{utc_to_db, *};
use crate::entities::{categories, chapters, library_entries, reading_positions, reading_progress, works};
use crate::repo::{LibraryCursor, LibraryFilter, LibraryRepository, LibrarySort, ProgressRepository};
use crate::{StoreError, StoreResult};

#[async_trait::async_trait]
impl LibraryRepository for SeaStore {
	async fn add_to_library(
		&self,
		user_id: uuid::Uuid,
		work_id: uuid::Uuid,
		category_id: Option<uuid::Uuid>,
	) -> StoreResult<LibraryEntry> {
		let now = utc_to_db(Utc::now());
		if let Some(existing) = library_entries::Entity::find()
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::WorkId.eq(work_id))
			.one(&self.db)
			.await?
		{
			if existing.removed_at.is_none() {
				return Ok(LibraryEntry::from(&existing));
			}
			let mut model = library_entries::ActiveModel::from(existing);
			model.removed_at = Set(None);
			model.updated_at = Set(now);
			if category_id.is_some() {
				model.category_id = Set(category_id);
			}
			let model = model.update(&self.db).await?;
			return Ok(LibraryEntry::from(&model));
		}
		let model = library_entries::ActiveModel {
			id: Set(uuid::Uuid::now_v7()),
			user_id: Set(user_id),
			work_id: Set(work_id),
			category_id: Set(category_id),
			created_at: Set(now),
			updated_at: Set(now),
			removed_at: Set(None),
		}
		.insert(&self.db)
		.await?;
		Ok(LibraryEntry::from(&model))
	}

	async fn remove_from_library(&self, user_id: uuid::Uuid, work_id: uuid::Uuid) -> StoreResult<()> {
		let now = utc_to_db(Utc::now());
		library_entries::Entity::update_many()
			.col_expr(library_entries::Column::RemovedAt, sea_orm::sea_query::Expr::value(now))
			.col_expr(library_entries::Column::UpdatedAt, sea_orm::sea_query::Expr::value(now))
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::WorkId.eq(work_id))
			.filter(library_entries::Column::RemovedAt.is_null())
			.exec(&self.db)
			.await?;
		Ok(())
	}

	async fn tombstone_library_entry(
		&self,
		user_id: uuid::Uuid,
		work_id: uuid::Uuid,
		removed_at: chrono::DateTime<Utc>,
	) -> StoreResult<()> {
		let stamp = utc_to_db(removed_at);
		if let Some(existing) = library_entries::Entity::find()
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::WorkId.eq(work_id))
			.one(&self.db)
			.await?
		{
			let mut model = library_entries::ActiveModel::from(existing);
			model.removed_at = Set(Some(stamp));
			model.updated_at = Set(stamp);
			model.update(&self.db).await?;
			return Ok(());
		}
		library_entries::ActiveModel {
			id: Set(uuid::Uuid::now_v7()),
			user_id: Set(user_id),
			work_id: Set(work_id),
			category_id: Set(None),
			created_at: Set(stamp),
			updated_at: Set(stamp),
			removed_at: Set(Some(stamp)),
		}
		.insert(&self.db)
		.await?;
		Ok(())
	}

	async fn clear_user_library(&self, user_id: uuid::Uuid) -> StoreResult<()> {
		library_entries::Entity::delete_many()
			.filter(library_entries::Column::UserId.eq(user_id))
			.exec(&self.db)
			.await?;
		categories::Entity::delete_many()
			.filter(categories::Column::UserId.eq(user_id))
			.exec(&self.db)
			.await?;
		reading_progress::Entity::delete_many()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.exec(&self.db)
			.await?;
		Ok(())
	}

	async fn library_entries(&self, user_id: uuid::Uuid) -> StoreResult<Vec<LibraryEntry>> {
		let models = library_entries::Entity::find()
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::RemovedAt.is_null())
			.order_by_desc(library_entries::Column::CreatedAt)
			.all(&self.db)
			.await?;
		Ok(models.iter().map(LibraryEntry::from).collect())
	}

	async fn library_entry(&self, user_id: uuid::Uuid, work_id: domain::WorkId) -> StoreResult<Option<LibraryEntry>> {
		let model = library_entries::Entity::find()
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::WorkId.eq(work_id))
			.filter(library_entries::Column::RemovedAt.is_null())
			.one(&self.db)
			.await?;
		Ok(model.as_ref().map(LibraryEntry::from))
	}

	async fn library_work_ids_among(
		&self,
		user_id: uuid::Uuid,
		work_ids: &[domain::WorkId],
	) -> StoreResult<Vec<domain::WorkId>> {
		if work_ids.is_empty() {
			return Ok(Vec::new());
		}

		let models = library_entries::Entity::find()
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::WorkId.is_in(work_ids.to_vec()))
			.filter(library_entries::Column::RemovedAt.is_null())
			.all(&self.db)
			.await?;

		Ok(models.iter().map(|model| model.work_id).collect())
	}

	async fn library_entries_page(
		&self,
		user_id: uuid::Uuid,
		filter: &LibraryFilter,
		cursor: Option<LibraryCursor>,
		limit: u64,
	) -> StoreResult<(Vec<LibraryEntry>, i64, Option<LibraryCursor>)> {
		use sea_orm::sea_query::expr::ExprTrait;
		use sea_orm::sea_query::{Condition, Expr as QueryExpr, Func};
		use sea_orm::{JoinType, PaginatorTrait, QueryFilter, QuerySelect, RelationTrait};

		let apply = |query: sea_orm::Select<library_entries::Entity>| {
			let query = query
				.join(JoinType::InnerJoin, library_entries::Relation::Works.def())
				.filter(library_entries::Column::UserId.eq(user_id))
				.filter(library_entries::Column::RemovedAt.is_null());
			let query = match filter.kind {
				Some(kind) => query.filter(works::Column::Kind.eq(match kind {
					domain::WorkKind::Manga => "manga",
					domain::WorkKind::Novel => "novel",
				})),
				None => query,
			};
			let query = match filter.category_id {
				Some(category_id) => query.filter(library_entries::Column::CategoryId.eq(category_id)),
				None => query,
			};
			match filter
				.title_contains
				.as_deref()
				.map(str::trim)
				.filter(|text| !text.is_empty())
			{
				Some(needle) => query.filter(
					QueryExpr::expr(Func::lower(works::Column::Title.into_expr()))
						.like(format!("%{}%", needle.to_lowercase())),
				),
				None => query,
			}
		};

		let total = apply(library_entries::Entity::find()).count(&self.db).await?;

		let descending = !matches!(filter.sort, LibrarySort::Title | LibrarySort::UnreadLeast);
		let sort_key = sort_expression(filter.sort, user_id);
		let id_column = library_entries::Column::Id;

		let mut query = apply(library_entries::Entity::find());
		query = if descending {
			query.order_by(sort_key.clone(), Order::Desc).order_by_desc(id_column)
		} else {
			query.order_by(sort_key.clone(), Order::Asc).order_by_asc(id_column)
		};

		if let Some(cursor) = cursor {
			if cursor.sort != filter.sort {
				return Err(StoreError::NotFound("cursor for this sort", cursor.key));
			}
			let boundary = cursor_value(filter.sort, &cursor.key)
				.ok_or_else(|| StoreError::NotFound("cursor key", cursor.key.clone()))?;
			let (before_key, before_id) = if descending {
				(sort_key.clone().lt(boundary.clone()), id_column.lt(cursor.id))
			} else {
				(sort_key.clone().gt(boundary.clone()), id_column.gt(cursor.id))
			};
			query = query.filter(
				Condition::any()
					.add(before_key)
					.add(Condition::all().add(sort_key.clone().eq(boundary)).add(before_id)),
			);
		}

		let mut models = query.limit(limit.saturating_add(1)).all(&self.db).await?;
		let has_more = models.len() as u64 > limit;
		if has_more {
			models.pop();
		}

		let next = match (has_more, models.last()) {
			(true, Some(last)) => Some(LibraryCursor {
				sort: filter.sort,
				key: self.cursor_key(filter.sort, user_id, last).await?,
				id: last.id,
			}),
			_ => None,
		};

		Ok((models.iter().map(LibraryEntry::from).collect(), total as i64, next))
	}

	async fn library_entries_including_removed(&self, user_id: uuid::Uuid) -> StoreResult<Vec<LibraryEntry>> {
		let models = library_entries::Entity::find()
			.filter(library_entries::Column::UserId.eq(user_id))
			.all(&self.db)
			.await?;
		Ok(models.iter().map(LibraryEntry::from).collect())
	}

	async fn set_entry_category(
		&self,
		entry_id: uuid::Uuid,
		user_id: uuid::Uuid,
		category_id: Option<uuid::Uuid>,
	) -> StoreResult<()> {
		library_entries::Entity::update_many()
			.col_expr(
				library_entries::Column::CategoryId,
				sea_orm::sea_query::Expr::value(category_id),
			)
			.col_expr(
				library_entries::Column::UpdatedAt,
				sea_orm::sea_query::Expr::value(utc_to_db(Utc::now())),
			)
			.filter(library_entries::Column::Id.eq(entry_id))
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::RemovedAt.is_null())
			.exec(&self.db)
			.await?;
		Ok(())
	}

	async fn create_category(&self, user_id: uuid::Uuid, name: &str) -> StoreResult<Category> {
		let model = categories::ActiveModel {
			id: Set(uuid::Uuid::now_v7()),
			user_id: Set(user_id),
			name: Set(name.to_owned()),
			created_at: Set(utc_to_db(Utc::now())),
		}
		.insert(&self.db)
		.await?;
		Ok(Category::from(&model))
	}

	async fn delete_category(&self, user_id: uuid::Uuid, id: uuid::Uuid) -> StoreResult<()> {
		categories::Entity::delete_many()
			.filter(categories::Column::Id.eq(id))
			.filter(categories::Column::UserId.eq(user_id))
			.exec(&self.db)
			.await?;
		library_entries::Entity::update_many()
			.col_expr(
				library_entries::Column::CategoryId,
				sea_orm::sea_query::Expr::value::<Option<uuid::Uuid>>(None),
			)
			.col_expr(
				library_entries::Column::UpdatedAt,
				sea_orm::sea_query::Expr::value(utc_to_db(Utc::now())),
			)
			.filter(library_entries::Column::UserId.eq(user_id))
			.filter(library_entries::Column::RemovedAt.is_null())
			.filter(library_entries::Column::CategoryId.eq(id))
			.exec(&self.db)
			.await?;
		Ok(())
	}

	async fn categories(&self, user_id: uuid::Uuid) -> StoreResult<Vec<Category>> {
		let models = categories::Entity::find()
			.filter(categories::Column::UserId.eq(user_id))
			.order_by_asc(categories::Column::Name)
			.all(&self.db)
			.await?;
		Ok(models.iter().map(Category::from).collect())
	}
}

impl SeaStore {
	async fn tombstone_progress_at(&self, progress: ReadingProgress) -> StoreResult<()> {
		let stamp = utc_to_db(progress.updated_at);
		if let Some(existing) = self.find_progress(progress.user_id, progress.chapter_id).await? {
			let mut model = reading_progress::ActiveModel::from(existing);
			model.removed_at = Set(Some(stamp));
			model.updated_at = Set(stamp);
			model.update(&self.db).await?;
			return Ok(());
		}
		reading_progress::ActiveModel {
			id: Set(progress.id),
			user_id: Set(progress.user_id),
			work_id: Set(progress.work_id),
			chapter_id: Set(progress.chapter_id),
			read_at: Set(utc_to_db(progress.read_at)),
			updated_at: Set(stamp),
			removed_at: Set(Some(stamp)),
		}
		.insert(&self.db)
		.await?;
		Ok(())
	}

	async fn find_progress(
		&self,
		user_id: uuid::Uuid,
		chapter_id: uuid::Uuid,
	) -> StoreResult<Option<reading_progress::Model>> {
		Ok(reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.filter(reading_progress::Column::ChapterId.eq(chapter_id))
			.one(&self.db)
			.await?)
	}

	async fn tombstone_progress(&self, user_id: uuid::Uuid, chapter_ids: Vec<uuid::Uuid>) -> StoreResult<()> {
		if chapter_ids.is_empty() {
			return Ok(());
		}
		let now = utc_to_db(Utc::now());
		reading_progress::Entity::update_many()
			.col_expr(reading_progress::Column::RemovedAt, sea_orm::sea_query::Expr::value(now))
			.col_expr(reading_progress::Column::UpdatedAt, sea_orm::sea_query::Expr::value(now))
			.filter(reading_progress::Column::UserId.eq(user_id))
			.filter(reading_progress::Column::RemovedAt.is_null())
			.filter(reading_progress::Column::ChapterId.is_in(chapter_ids))
			.filter(reading_progress::Column::RemovedAt.is_null())
			.exec(&self.db)
			.await?;
		Ok(())
	}

	async fn find_position(
		&self,
		user_id: uuid::Uuid,
		chapter_id: uuid::Uuid,
	) -> StoreResult<Option<reading_positions::Model>> {
		Ok(reading_positions::Entity::find()
			.filter(reading_positions::Column::UserId.eq(user_id))
			.filter(reading_positions::Column::ChapterId.eq(chapter_id))
			.one(&self.db)
			.await?)
	}
}

#[async_trait::async_trait]
impl ProgressRepository for SeaStore {
	async fn save_position(&self, position: ReadingPosition) -> StoreResult<ReadingPosition> {
		let stamp = utc_to_db(position.updated_at);
		if let Some(existing) = self.find_position(position.user_id, position.chapter_id).await? {
			let mut model = reading_positions::ActiveModel::from(existing);
			model.page = Set(position.page as i32);
			model.updated_at = Set(stamp);
			model.removed_at = Set(None);
			return Ok(ReadingPosition::from(&model.update(&self.db).await?));
		}
		let model = reading_positions::ActiveModel {
			id: Set(position.id),
			user_id: Set(position.user_id),
			chapter_id: Set(position.chapter_id),
			page: Set(position.page as i32),
			updated_at: Set(stamp),
			removed_at: Set(None),
		}
		.insert(&self.db)
		.await?;
		Ok(ReadingPosition::from(&model))
	}

	async fn clear_position(
		&self,
		user_id: uuid::Uuid,
		chapter_id: domain::ChapterId,
		cleared_at: chrono::DateTime<Utc>,
	) -> StoreResult<bool> {
		let stamp = utc_to_db(cleared_at);
		if let Some(existing) = self.find_position(user_id, chapter_id).await? {
			if existing.removed_at.is_some() {
				return Ok(false);
			}
			let mut model = reading_positions::ActiveModel::from(existing);
			model.page = Set(0);
			model.updated_at = Set(stamp);
			model.removed_at = Set(Some(stamp));
			model.update(&self.db).await?;
			return Ok(true);
		}
		reading_positions::ActiveModel {
			id: Set(uuid::Uuid::now_v7()),
			user_id: Set(user_id),
			chapter_id: Set(chapter_id),
			page: Set(0),
			updated_at: Set(stamp),
			removed_at: Set(Some(stamp)),
		}
		.insert(&self.db)
		.await?;
		Ok(true)
	}

	async fn merge_position_furthest(&self, position: ReadingPosition) -> StoreResult<ReadingPosition> {
		let incoming = ReadingPosition {
			removed_at: None,
			..position.clone()
		};
		if let Some(existing) = self.find_position(position.user_id, position.chapter_id).await? {
			let kept = ReadingPosition::from(&existing);
			if kept.is_removed() && kept.updated_at > incoming.updated_at {
				return Ok(kept);
			}
			if !kept.is_removed() && kept.page >= incoming.page {
				return Ok(kept);
			}
			if position.is_removed() && position.updated_at <= kept.updated_at {
				return Ok(kept);
			}
		}
		if position.is_removed() {
			self.clear_position(position.user_id, position.chapter_id, position.updated_at)
				.await?;
			if let Some(kept) = self.find_position(position.user_id, position.chapter_id).await? {
				return Ok(ReadingPosition::from(&kept));
			}
		}
		self.save_position(incoming).await
	}

	async fn furthest_position(&self, user_id: uuid::Uuid, work_id: domain::WorkId) -> StoreResult<Option<ReadingPosition>> {
		let chapters = chapters::Entity::find()
			.filter(chapters::Column::WorkId.eq(work_id))
			.all(&self.db)
			.await?;
		let chapter_ids: Vec<uuid::Uuid> = chapters.iter().map(|chapter| chapter.id).collect();
		let positions = self.positions_for_chapters(user_id, &chapter_ids).await?;
		let mut best: Option<ReadingPosition> = None;
		let mut best_index = i64::MIN;
		let mut best_page = i32::MIN;
		for position in &positions {
			let Some(chapter) = chapters.iter().find(|chapter| chapter.id == position.chapter_id) else {
				continue;
			};
			if (chapter.sort_index, position.page as i32) > (best_index, best_page) {
				best = Some(position.clone());
				best_index = chapter.sort_index;
				best_page = position.page as i32;
			}
		}
		Ok(best)
	}

	async fn positions_for_user(&self, user_id: uuid::Uuid) -> StoreResult<Vec<ReadingPosition>> {
		let models = reading_positions::Entity::find()
			.filter(reading_positions::Column::UserId.eq(user_id))
			.filter(reading_positions::Column::RemovedAt.is_null())
			.all(&self.db)
			.await?;
		Ok(models.iter().map(ReadingPosition::from).collect())
	}

	async fn positions_for_chapters(
		&self,
		user_id: uuid::Uuid,
		chapter_ids: &[domain::ChapterId],
	) -> StoreResult<Vec<ReadingPosition>> {
		if chapter_ids.is_empty() {
			return Ok(Vec::new());
		}
		let models = reading_positions::Entity::find()
			.filter(reading_positions::Column::UserId.eq(user_id))
			.filter(reading_positions::Column::ChapterId.is_in(chapter_ids.iter().copied()))
			.filter(reading_positions::Column::RemovedAt.is_null())
			.all(&self.db)
			.await?;
		Ok(models.iter().map(ReadingPosition::from).collect())
	}

	async fn mark_read(&self, progress: ReadingProgress) -> StoreResult<bool> {
		let stamp = utc_to_db(progress.updated_at);
		if let Some(existing) = self.find_progress(progress.user_id, progress.chapter_id).await? {
			if existing.removed_at.is_none() {
				return Ok(false);
			}
			let mut model = reading_progress::ActiveModel::from(existing);
			model.removed_at = Set(None);
			model.read_at = Set(utc_to_db(progress.read_at));
			model.updated_at = Set(stamp);
			model.update(&self.db).await?;
			return Ok(true);
		}
		reading_progress::ActiveModel {
			id: Set(progress.id),
			user_id: Set(progress.user_id),
			work_id: Set(progress.work_id),
			chapter_id: Set(progress.chapter_id),
			read_at: Set(utc_to_db(progress.read_at)),
			updated_at: Set(stamp),
			removed_at: Set(None),
		}
		.insert(&self.db)
		.await?;
		Ok(true)
	}

	async fn mark_many_read(&self, progresses: Vec<ReadingProgress>) -> StoreResult<()> {
		if progresses.is_empty() {
			return Ok(());
		}
		let mut users: Vec<uuid::Uuid> = Vec::new();
		for progress in &progresses {
			if !users.contains(&progress.user_id) {
				users.push(progress.user_id);
			}
		}
		for user_id in users {
			let chapters: Vec<uuid::Uuid> = progresses
				.iter()
				.filter(|progress| progress.user_id == user_id)
				.map(|progress| progress.chapter_id)
				.collect();
			reading_progress::Entity::update_many()
				.col_expr(
					reading_progress::Column::RemovedAt,
					sea_orm::sea_query::Expr::value(Option::<chrono::DateTime<Utc>>::None),
				)
				.filter(reading_progress::Column::UserId.eq(user_id))
				.filter(reading_progress::Column::ChapterId.is_in(chapters))
				.filter(reading_progress::Column::RemovedAt.is_not_null())
				.exec(&self.db)
				.await?;
		}
		let models = progresses
			.into_iter()
			.map(|progress| reading_progress::ActiveModel {
				id: Set(progress.id),
				user_id: Set(progress.user_id),
				work_id: Set(progress.work_id),
				chapter_id: Set(progress.chapter_id),
				read_at: Set(utc_to_db(progress.read_at)),
				updated_at: Set(utc_to_db(progress.updated_at)),
				removed_at: Set(None),
			})
			.collect::<Vec<_>>();
		let inserted = reading_progress::Entity::insert_many(models)
			.on_conflict_do_nothing_on([reading_progress::Column::UserId, reading_progress::Column::ChapterId])
			.exec_without_returning(&self.db)
			.await?;
		let _ = inserted;
		Ok(())
	}

	async fn mark_many_unread(&self, user_id: uuid::Uuid, chapter_ids: Vec<uuid::Uuid>) -> StoreResult<()> {
		self.tombstone_progress(user_id, chapter_ids).await
	}

	async fn mark_unread(&self, user_id: uuid::Uuid, chapter_id: uuid::Uuid) -> StoreResult<()> {
		self.tombstone_progress(user_id, vec![chapter_id]).await
	}

	async fn recent_progress_page(
		&self,
		user_id: uuid::Uuid,
		offset: u64,
		limit: u64,
	) -> StoreResult<(Vec<(domain::ReadingProgress, domain::Chapter)>, i64)> {
		use sea_orm::{PaginatorTrait, QuerySelect};
		let total = reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.filter(reading_progress::Column::RemovedAt.is_null())
			.count(&self.db)
			.await?;
		let rows = reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.filter(reading_progress::Column::RemovedAt.is_null())
			.order_by_desc(reading_progress::Column::ReadAt)
			.offset(offset)
			.limit(limit)
			.all(&self.db)
			.await?;
		let mut items = Vec::with_capacity(rows.len());
		for row in &rows {
			if let Some(chapter) = chapters::Entity::find_by_id(row.chapter_id).one(&self.db).await? {
				items.push((ReadingProgress::from(row), Chapter::from(&chapter)));
			}
		}
		Ok((items, total as i64))
	}

	async fn reading_progress_for_works(
		&self,
		user_id: uuid::Uuid,
		work_ids: &[uuid::Uuid],
	) -> StoreResult<Vec<ReadingProgress>> {
		if work_ids.is_empty() {
			return Ok(Vec::new());
		}
		let rows = reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.filter(reading_progress::Column::RemovedAt.is_null())
			.filter(reading_progress::Column::WorkId.is_in(work_ids.to_vec()))
			.all(&self.db)
			.await?;
		Ok(rows.into_iter().map(|row| ReadingProgress::from(&row)).collect())
	}

	async fn reading_stats(&self, user_id: uuid::Uuid) -> StoreResult<crate::repo::ReadingStats> {
		use sea_orm::EntityTrait;
		let rows = reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.all(&self.db)
			.await?;
		let total = rows.len() as i64;
		let works: std::collections::HashSet<uuid::Uuid> = rows.iter().map(|r| r.work_id).collect();
		let works_started = works.len() as i64;

		let mut daily: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
		for row in &rows {
			let date = row.read_at.format("%Y-%m-%d").to_string();
			*daily.entry(date).or_insert(0) += 1;
		}

		let today = Utc::now().format("%Y-%m-%d").to_string();
		let daily_counts: Vec<(String, i64)> = daily.into_iter().rev().take(30).collect();

		let mut streak: i64 = 0;
		let mut check_date = Utc::now().naive_utc().date();
		for _ in 0..365 {
			let date_str = check_date.format("%Y-%m-%d").to_string();
			if daily_counts.iter().any(|(d, _)| *d == date_str) || date_str == today {
				streak += 1;
				check_date -= chrono::Duration::days(1);
			} else {
				break;
			}
		}

		Ok(crate::repo::ReadingStats {
			total_read: total,
			daily_counts,
			streak,
			works_started,
		})
	}

	async fn read_chapter_ids(&self, user_id: uuid::Uuid, work_id: uuid::Uuid) -> StoreResult<Vec<uuid::Uuid>> {
		let models = reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.filter(reading_progress::Column::RemovedAt.is_null())
			.filter(reading_progress::Column::WorkId.eq(work_id))
			.all(&self.db)
			.await?;
		Ok(models.iter().map(|p| p.chapter_id).collect())
	}

	async fn library_chapter_counts(&self, user_id: uuid::Uuid) -> StoreResult<Vec<(uuid::Uuid, i64, i64)>> {
		use sea_orm::{FromQueryResult, Statement};

		#[derive(FromQueryResult)]
		struct CountRow {
			work_id: uuid::Uuid,
			chapters_read: i64,
			chapters_total: i64,
		}

		let backend = self.db.get_database_backend();
		let (first, second) = match backend {
			sea_orm::DbBackend::Postgres => ("$1", "$2"),
			_ => ("?", "?"),
		};
		let sql = format!(
			"SELECT l.work_id AS work_id, \
			 COALESCE(p.read_count, 0) AS chapters_read, \
			 (SELECT COUNT(*) FROM chapters c WHERE c.work_id = l.work_id) AS chapters_total \
			 FROM library_entries l \
			 LEFT JOIN (SELECT work_id, COUNT(*) AS read_count FROM reading_progress \
			            WHERE user_id = {first} AND removed_at IS NULL GROUP BY work_id) p \
			   ON p.work_id = l.work_id \
			 WHERE l.user_id = {second} AND l.removed_at IS NULL"
		);
		let rows =
			CountRow::find_by_statement(Statement::from_sql_and_values(backend, sql, [user_id.into(), user_id.into()]))
				.all(&self.db)
				.await?;

		Ok(rows
			.into_iter()
			.map(|row| (row.work_id, row.chapters_read, row.chapters_total))
			.collect())
	}

	async fn read_progress_including_removed(&self, user_id: uuid::Uuid) -> StoreResult<Vec<domain::ReadingProgress>> {
		let rows = reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.all(&self.db)
			.await?;
		Ok(rows.iter().map(ReadingProgress::from).collect())
	}

	async fn merge_progress(&self, progress: ReadingProgress) -> StoreResult<bool> {
		if let Some(existing) = self.find_progress(progress.user_id, progress.chapter_id).await?
			&& existing.updated_at.with_timezone(&Utc) >= progress.updated_at
		{
			return Ok(false);
		}
		if progress.is_removed() {
			self.tombstone_progress_at(progress).await?;
			return Ok(true);
		}
		self.mark_read(progress).await?;
		Ok(true)
	}

	async fn read_progress(&self, user_id: uuid::Uuid) -> StoreResult<Vec<domain::ReadingProgress>> {
		Ok(reading_progress::Entity::find()
			.filter(reading_progress::Column::UserId.eq(user_id))
			.all(&self.db)
			.await?
			.into_iter()
			.map(|row| domain::ReadingProgress::from(&row))
			.collect())
	}

	async fn recent_progress(
		&self,
		user_id: uuid::Uuid,
		limit: u64,
	) -> StoreResult<Vec<(domain::ReadingProgress, domain::Chapter)>> {
		use sea_orm::QuerySelect;

		let batch = (limit * 8).max(64);
		let mut seen_works = std::collections::HashSet::new();
		let mut latest_per_work = Vec::new();
		let mut offset = 0;
		while (latest_per_work.len() as u64) < limit {
			let rows = reading_progress::Entity::find()
				.filter(reading_progress::Column::UserId.eq(user_id))
				.filter(reading_progress::Column::RemovedAt.is_null())
				.order_by_desc(reading_progress::Column::ReadAt)
				.offset(offset)
				.limit(batch)
				.all(&self.db)
				.await?;
			if rows.is_empty() {
				break;
			}
			offset += rows.len() as u64;

			for row in rows {
				if seen_works.insert(row.work_id) && (latest_per_work.len() as u64) < limit {
					latest_per_work.push(row);
				}
			}
		}

		let chapter_ids: Vec<uuid::Uuid> = latest_per_work.iter().map(|row| row.chapter_id).collect();
		let chapters_by_id: std::collections::HashMap<uuid::Uuid, domain::Chapter> = if chapter_ids.is_empty() {
			std::collections::HashMap::new()
		} else {
			chapters::Entity::find()
				.filter(chapters::Column::Id.is_in(chapter_ids))
				.all(&self.db)
				.await?
				.into_iter()
				.map(|model| (model.id, domain::Chapter::from(&model)))
				.collect()
		};

		Ok(latest_per_work
			.iter()
			.filter_map(|progress| {
				chapters_by_id
					.get(&progress.chapter_id)
					.map(|chapter| (domain::ReadingProgress::from(progress), chapter.clone()))
			})
			.collect())
	}
}
