use std::io::Read;

use flate2::read::GzDecoder;
use prost::Message;

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
	#[error("the file is not a readable Mihon, Tachiyomi or Suwayomi backup: {0}")]
	Unreadable(String),
}

#[derive(Clone, PartialEq, Message)]
struct RawBackup {
	#[prost(message, repeated, tag = "1")]
	manga: Vec<RawManga>,
	#[prost(message, repeated, tag = "2")]
	categories: Vec<RawCategory>,
}

#[derive(Clone, PartialEq, Message)]
struct RawManga {
	#[prost(int64, tag = "1")]
	source: i64,
	#[prost(string, tag = "2")]
	url: String,
	#[prost(string, tag = "3")]
	title: String,
	#[prost(string, optional, tag = "5")]
	author: Option<String>,
	#[prost(message, repeated, tag = "16")]
	chapters: Vec<RawChapter>,
	#[prost(int32, repeated, tag = "17")]
	categories: Vec<i32>,
	#[prost(bool, optional, tag = "100")]
	favorite: Option<bool>,
}

#[derive(Clone, PartialEq, Message)]
struct RawChapter {
	#[prost(string, tag = "1")]
	url: String,
	#[prost(string, tag = "2")]
	name: String,
	#[prost(bool, tag = "4")]
	read: bool,
	#[prost(float, tag = "9")]
	chapter_number: f32,
}

#[derive(Clone, PartialEq, Message)]
struct RawCategory {
	#[prost(string, tag = "1")]
	name: String,
	#[prost(int32, tag = "2")]
	order: i32,
}

#[derive(Debug, Clone)]
pub struct TachiyomiChapter {
	pub name: String,
	pub number: Option<f64>,
	pub read: bool,
}

#[derive(Debug, Clone)]
pub struct TachiyomiManga {
	pub title: String,
	pub url: String,
	pub author: Option<String>,
	pub chapters: Vec<TachiyomiChapter>,
	pub categories: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TachiyomiCategory {
	pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct TachiyomiBackup {
	pub library: Vec<TachiyomiManga>,
	pub categories: Vec<TachiyomiCategory>,
}

impl TachiyomiBackup {
	pub fn parse(bytes: &[u8]) -> Result<Self, BackupError> {
		let raw = decompress(bytes)?;
		let backup = RawBackup::decode(raw.as_slice()).map_err(|error| BackupError::Unreadable(error.to_string()))?;
		if backup.manga.is_empty() && backup.categories.is_empty() {
			return Err(BackupError::Unreadable("it contains no library".into()));
		}

		let category_name = |order: i32| {
			backup
				.categories
				.iter()
				.find(|category| category.order == order)
				.map(|category| category.name.clone())
		};

		let library = backup
			.manga
			.iter()
			.filter(|manga| manga.favorite.unwrap_or(true))
			.map(|manga| TachiyomiManga {
				title: manga.title.clone(),
				url: manga.url.clone(),
				author: manga.author.clone().filter(|author| !author.is_empty()),
				chapters: manga
					.chapters
					.iter()
					.map(|chapter| TachiyomiChapter {
						name: chapter.name.clone(),
						number: (chapter.chapter_number > 0.0).then_some(f64::from(chapter.chapter_number)),
						read: chapter.read,
					})
					.collect(),
				categories: manga.categories.iter().filter_map(|order| category_name(*order)).collect(),
			})
			.collect();

		Ok(Self {
			library,
			categories: backup
				.categories
				.into_iter()
				.map(|category| TachiyomiCategory { name: category.name })
				.collect(),
		})
	}
}

fn decompress(bytes: &[u8]) -> Result<Vec<u8>, BackupError> {
	if bytes.starts_with(&[0x1f, 0x8b]) {
		let mut decoded = Vec::new();
		GzDecoder::new(bytes)
			.read_to_end(&mut decoded)
			.map_err(|error| BackupError::Unreadable(error.to_string()))?;
		return Ok(decoded);
	}

	Ok(bytes.to_vec())
}

#[cfg(test)]
pub(crate) mod tests {
	use std::io::Write;

	use flate2::Compression;
	use flate2::write::GzEncoder;

	use super::*;

	fn sample() -> RawBackup {
		RawBackup {
			categories: vec![
				RawCategory {
					name: "Reading".into(),
					order: 1,
				},
				RawCategory {
					name: "Later".into(),
					order: 2,
				},
			],
			manga: vec![
				RawManga {
					source: 7,
					url: "/series/a".into(),
					title: "Alpha".into(),
					author: Some("Writer".into()),
					chapters: vec![
						RawChapter {
							url: "/c1".into(),
							name: "Chapter 1".into(),
							read: true,
							chapter_number: 1.0,
						},
						RawChapter {
							url: "/c2".into(),
							name: "Chapter 2".into(),
							read: false,
							chapter_number: 2.5,
						},
					],
					categories: vec![2],
					favorite: None,
				},
				RawManga {
					source: 7,
					url: "/series/b".into(),
					title: "Browsed only".into(),
					author: None,
					chapters: vec![],
					categories: vec![],
					favorite: Some(false),
				},
			],
		}
	}

	pub(crate) fn sample_bytes() -> Vec<u8> {
		gzip(&sample().encode_to_vec())
	}

	fn gzip(bytes: &[u8]) -> Vec<u8> {
		let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
		encoder.write_all(bytes).unwrap();
		encoder.finish().unwrap()
	}

	#[test]
	fn a_gzipped_backup_yields_its_favourites_with_progress_and_categories() {
		let backup = TachiyomiBackup::parse(&gzip(&sample().encode_to_vec())).unwrap();

		assert_eq!(backup.library.len(), 1, "unfavourited entries are history, not library");
		let alpha = &backup.library[0];
		assert_eq!(alpha.title, "Alpha");
		assert_eq!(alpha.author.as_deref(), Some("Writer"));
		assert_eq!(alpha.categories, vec!["Later".to_owned()]);
		assert_eq!(alpha.chapters.len(), 2);
		assert!(alpha.chapters[0].read);
		assert_eq!(alpha.chapters[1].number, Some(2.5));
		assert_eq!(backup.categories.len(), 2);
	}

	#[test]
	fn an_uncompressed_backup_is_accepted_too() {
		let backup = TachiyomiBackup::parse(&sample().encode_to_vec()).unwrap();

		assert_eq!(backup.library.len(), 1);
	}

	#[test]
	fn a_missing_favorite_field_means_favourite() {
		let mut raw = sample();
		raw.manga[0].favorite = None;

		let backup = TachiyomiBackup::parse(&raw.encode_to_vec()).unwrap();

		assert_eq!(backup.library[0].title, "Alpha");
	}

	#[test]
	fn garbage_is_rejected_with_a_readable_error() {
		assert!(TachiyomiBackup::parse(b"definitely not protobuf \xff\xff").is_err());
		assert!(TachiyomiBackup::parse(&[]).is_err());
	}
}
