use std::collections::HashSet;

use persistence::{LibraryRepository, WorkRepository};
use source_sdk::RemoteWorkSummary;

use crate::{Vault, VaultResult};

#[derive(Debug, Clone, serde::Serialize)]
pub struct BrowseItem {
	pub title: String,
	pub remote_url: String,
	pub cover_url: Option<String>,
	pub in_library: bool,
}

impl Vault {
	pub async fn flag_library_membership(
		&self,
		user_id: domain::UserId,
		source_id: &str,
		summaries: Vec<RemoteWorkSummary>,
	) -> VaultResult<Vec<BrowseItem>> {
		let urls: Vec<String> = summaries.iter().map(|summary| summary.remote_url.clone()).collect();
		let known = self.db.works_by_remote_urls(&source_id.to_owned(), &urls).await?;
		let known_ids: Vec<domain::WorkId> = known.iter().map(|work| work.id).collect();
		let owned_ids: HashSet<domain::WorkId> = self
			.db
			.library_work_ids_among(user_id, &known_ids)
			.await?
			.into_iter()
			.collect();
		let owned_urls: HashSet<&str> = known
			.iter()
			.filter(|work| owned_ids.contains(&work.id))
			.map(|work| work.remote_url.as_str())
			.collect();

		Ok(summaries
			.iter()
			.map(|summary| BrowseItem {
				title: summary.title.clone(),
				remote_url: summary.remote_url.clone(),
				cover_url: summary.cover_url.clone(),
				in_library: owned_urls.contains(summary.remote_url.as_str()),
			})
			.collect())
	}
}
