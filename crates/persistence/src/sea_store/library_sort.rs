use chrono::Utc;
use sea_orm::sea_query::{Expr as QueryExpr, Func};
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter};

use super::{SeaStore, utc_to_db};
use crate::entities::{chapters, library_entries, reading_progress, works};
use crate::repo::LibrarySort;
use crate::{StoreError, StoreResult};

pub(super) fn sort_expression(sort: LibrarySort, user_id: uuid::Uuid) -> QueryExpr {
	match sort {
		LibrarySort::Added => library_entries::Column::CreatedAt.into_expr(),
		LibrarySort::Updated => works::Column::UpdatedAt.into_expr(),
		LibrarySort::Title => QueryExpr::expr(Func::lower(works::Column::Title.into_expr())),
		LibrarySort::UnreadMost | LibrarySort::UnreadLeast => QueryExpr::cust_with_values(
			"((SELECT COUNT(*) FROM chapters WHERE chapters.work_id = works.id) - \
			 (SELECT COUNT(*) FROM reading_progress WHERE reading_progress.work_id = works.id \
			 AND reading_progress.user_id = ? AND reading_progress.removed_at IS NULL))",
			[user_id],
		),
	}
}

pub(super) fn cursor_value(sort: LibrarySort, key: &str) -> Option<QueryExpr> {
	match sort {
		LibrarySort::Added | LibrarySort::Updated => {
			let time: chrono::DateTime<Utc> = key.parse().ok()?;
			Some(QueryExpr::value(utc_to_db(time)))
		}
		LibrarySort::Title => Some(QueryExpr::value(key.to_owned())),
		LibrarySort::UnreadMost | LibrarySort::UnreadLeast => Some(QueryExpr::value(key.parse::<i64>().ok()?)),
	}
}

impl SeaStore {
	pub(super) async fn cursor_key(
		&self,
		sort: LibrarySort,
		user_id: uuid::Uuid,
		entry: &library_entries::Model,
	) -> StoreResult<String> {
		let time = |value: chrono::DateTime<Utc>| value.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true);
		if sort == LibrarySort::Added {
			return Ok(time(entry.created_at.with_timezone(&Utc)));
		}

		let work = works::Entity::find_by_id(entry.work_id)
			.one(&self.db)
			.await?
			.ok_or_else(|| StoreError::NotFound("work", entry.work_id.to_string()))?;
		match sort {
			LibrarySort::Added => unreachable!("handled above"),
			LibrarySort::Updated => Ok(time(work.updated_at.with_timezone(&Utc))),
			LibrarySort::Title => Ok(work.title.to_lowercase()),
			LibrarySort::UnreadMost | LibrarySort::UnreadLeast => {
				let chapters_total = chapters::Entity::find()
					.filter(chapters::Column::WorkId.eq(work.id))
					.count(&self.db)
					.await?;
				let read = reading_progress::Entity::find()
					.filter(reading_progress::Column::WorkId.eq(work.id))
					.filter(reading_progress::Column::UserId.eq(user_id))
					.filter(reading_progress::Column::RemovedAt.is_null())
					.count(&self.db)
					.await?;
				Ok((chapters_total as i64 - read as i64).to_string())
			}
		}
	}
}
