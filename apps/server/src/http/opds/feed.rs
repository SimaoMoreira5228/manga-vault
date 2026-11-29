use chrono::{DateTime, Utc};

pub const NAVIGATION_MIME: &str = "application/atom+xml;profile=opds-catalog;kind=navigation";
pub const ACQUISITION_MIME: &str = "application/atom+xml;profile=opds-catalog;kind=acquisition";
pub const OPENSEARCH_MIME: &str = "application/opensearchdescription+xml";

const REL_STREAM: &str = "http://vaemendis.net/opds-pse/stream";
const REL_IMAGE: &str = "http://opds-spec.org/image";
const REL_THUMBNAIL: &str = "http://opds-spec.org/image/thumbnail";
const REL_ACQUISITION: &str = "http://opds-spec.org/acquisition";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FeedKind {
	Navigation,
	Acquisition,
}

impl FeedKind {
	pub fn mime(self) -> &'static str {
		match self {
			Self::Navigation => NAVIGATION_MIME,
			Self::Acquisition => ACQUISITION_MIME,
		}
	}
}

pub struct Link {
	rel: String,
	mime: String,
	href: String,
	title: Option<String>,
	stream: Option<StreamAttributes>,
}

struct StreamAttributes {
	count: u32,
	last_read: Option<u32>,
}

impl Link {
	pub fn new(rel: &str, mime: &str, href: impl Into<String>) -> Self {
		Self {
			rel: rel.to_owned(),
			mime: mime.to_owned(),
			href: href.into(),
			title: None,
			stream: None,
		}
	}

	pub fn titled(mut self, title: impl Into<String>) -> Self {
		self.title = Some(title.into());
		self
	}

	pub fn subsection(kind: FeedKind, href: impl Into<String>) -> Self {
		Self::new("subsection", kind.mime(), href)
	}

	pub fn feed(rel: &str, kind: FeedKind, href: impl Into<String>) -> Self {
		Self::new(rel, kind.mime(), href)
	}

	pub fn image(href: impl Into<String>) -> Self {
		Self::new(REL_IMAGE, "image/jpeg", href)
	}

	pub fn thumbnail(href: impl Into<String>) -> Self {
		Self::new(REL_THUMBNAIL, "image/jpeg", href)
	}

	pub fn download(mime: &str, href: impl Into<String>) -> Self {
		Self::new(REL_ACQUISITION, mime, href)
	}

	pub fn page_stream(href_template: impl Into<String>, count: u32, last_read: Option<u32>) -> Self {
		let mut link = Self::new(REL_STREAM, "image/jpeg", href_template);
		link.stream = Some(StreamAttributes { count, last_read });
		link
	}

	fn render(&self) -> String {
		let mut xml = format!(
			"<link rel=\"{}\" type=\"{}\" href=\"{}\"",
			escape(&self.rel),
			escape(&self.mime),
			escape(&self.href)
		);
		if let Some(title) = &self.title {
			xml.push_str(&format!(" title=\"{}\"", escape(title)));
		}
		if let Some(stream) = &self.stream {
			xml.push_str(&format!(" pse:count=\"{}\"", stream.count));
			if let Some(last_read) = stream.last_read {
				xml.push_str(&format!(" pse:lastRead=\"{last_read}\""));
			}
		}
		xml.push_str("/>");
		xml
	}
}

pub struct Entry {
	pub id: String,
	pub title: String,
	pub updated: DateTime<Utc>,
	pub published: Option<DateTime<Utc>>,
	pub summary: Option<String>,
	pub authors: Vec<String>,
	pub categories: Vec<String>,
	pub links: Vec<Link>,
}

impl Entry {
	pub fn new(id: impl Into<String>, title: impl Into<String>, updated: DateTime<Utc>) -> Self {
		Self {
			id: id.into(),
			title: title.into(),
			updated,
			published: None,
			summary: None,
			authors: Vec::new(),
			categories: Vec::new(),
			links: Vec::new(),
		}
	}

	pub fn with_link(mut self, link: Link) -> Self {
		self.links.push(link);
		self
	}

	pub fn with_summary(mut self, summary: Option<String>) -> Self {
		self.summary = summary.filter(|text| !text.trim().is_empty());
		self
	}

	fn render(&self) -> String {
		let mut xml = String::from("<entry>");
		xml.push_str(&format!("<title>{}</title>", escape(&self.title)));
		xml.push_str(&format!("<id>{}</id>", escape(&self.id)));
		xml.push_str(&format!("<updated>{}</updated>", self.updated.to_rfc3339()));
		if let Some(published) = self.published {
			xml.push_str(&format!("<published>{}</published>", published.to_rfc3339()));
		}
		for author in &self.authors {
			xml.push_str(&format!("<author><name>{}</name></author>", escape(author)));
		}
		if let Some(summary) = &self.summary {
			xml.push_str(&format!("<summary type=\"text\">{}</summary>", escape(summary)));
		}
		for category in &self.categories {
			let label = escape(category);
			xml.push_str(&format!("<category term=\"{label}\" label=\"{label}\"/>"));
		}
		for link in &self.links {
			xml.push_str(&link.render());
		}
		xml.push_str("</entry>");
		xml
	}
}

pub struct Feed {
	pub id: String,
	pub title: String,
	pub kind: FeedKind,
	pub updated: DateTime<Utc>,
	pub links: Vec<Link>,
	pub entries: Vec<Entry>,
}

impl Feed {
	pub fn new(id: impl Into<String>, title: impl Into<String>, kind: FeedKind) -> Self {
		Self {
			id: id.into(),
			title: title.into(),
			kind,
			updated: Utc::now(),
			links: Vec::new(),
			entries: Vec::new(),
		}
	}

	pub fn with_link(mut self, link: Link) -> Self {
		self.links.push(link);
		self
	}

	pub fn with_entry(mut self, entry: Entry) -> Self {
		self.entries.push(entry);
		self
	}

	pub fn render(&self) -> String {
		let mut xml = String::from(
			"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\" \
			 xmlns:opds=\"http://opds-spec.org/2010/catalog\" \
			 xmlns:pse=\"http://vaemendis.net/opds-pse/ns\" \
			 xmlns:opensearch=\"http://a9.com/-/spec/opensearch/1.1/\">",
		);
		xml.push_str(&format!("<title>{}</title>", escape(&self.title)));
		xml.push_str(&format!("<id>{}</id>", escape(&self.id)));
		xml.push_str(&format!("<updated>{}</updated>", self.updated.to_rfc3339()));
		xml.push_str("<author><name>Manga Vault</name></author>");
		for link in &self.links {
			xml.push_str(&link.render());
		}
		for entry in &self.entries {
			xml.push_str(&entry.render());
		}
		xml.push_str("</feed>");
		xml
	}
}

pub fn opensearch_description(search_template: &str) -> String {
	format!(
		"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
		 <OpenSearchDescription xmlns=\"http://a9.com/-/spec/opensearch/1.1/\">\
		 <ShortName>Manga Vault</ShortName>\
		 <Description>Search your Manga Vault library</Description>\
		 <InputEncoding>UTF-8</InputEncoding>\
		 <Url type=\"{}\" template=\"{}\"/>\
		 </OpenSearchDescription>",
		escape(ACQUISITION_MIME),
		escape(search_template)
	)
}

pub fn escape(text: &str) -> String {
	let mut escaped = String::with_capacity(text.len());
	for character in text.chars() {
		match character {
			'&' => escaped.push_str("&amp;"),
			'<' => escaped.push_str("&lt;"),
			'>' => escaped.push_str("&gt;"),
			'"' => escaped.push_str("&quot;"),
			'\'' => escaped.push_str("&apos;"),
			other => escaped.push(other),
		}
	}
	escaped
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn text_and_attributes_are_escaped() {
		assert_eq!(
			escape("Tom & <Jerry> \"it's\""),
			"Tom &amp; &lt;Jerry&gt; &quot;it&apos;s&quot;"
		);
	}

	#[test]
	fn a_stream_link_carries_the_page_count_and_resume_page() {
		let link = Link::page_stream("/opds/chapters/c1/pages/{pageNumber}", 24, Some(7)).render();

		assert!(link.contains("rel=\"http://vaemendis.net/opds-pse/stream\""));
		assert!(link.contains("href=\"/opds/chapters/c1/pages/{pageNumber}\""));
		assert!(link.contains("pse:count=\"24\""));
		assert!(link.contains("pse:lastRead=\"7\""));
	}

	#[test]
	fn a_stream_link_without_progress_omits_last_read() {
		let link = Link::page_stream("/p/{pageNumber}", 3, None).render();

		assert!(!link.contains("lastRead"));
	}

	#[test]
	fn query_strings_in_hrefs_keep_valid_xml() {
		let link = Link::subsection(FeedKind::Acquisition, "/opds/library?after=a&limit=50").render();

		assert!(link.contains("href=\"/opds/library?after=a&amp;limit=50\""));
	}

	#[test]
	fn a_feed_declares_the_pse_namespace_and_lists_its_entries() {
		let now = Utc::now();
		let xml = Feed::new("urn:test", "Test", FeedKind::Navigation)
			.with_entry(Entry::new("urn:entry", "Entry", now).with_summary(Some("a & b".into())))
			.render();

		assert!(xml.contains("xmlns:pse=\"http://vaemendis.net/opds-pse/ns\""));
		assert!(xml.contains("<summary type=\"text\">a &amp; b</summary>"));
		assert!(xml.matches("<entry>").count() == 1);
	}

	#[test]
	fn an_empty_summary_is_dropped() {
		let entry = Entry::new("id", "t", Utc::now()).with_summary(Some("   ".into()));

		assert!(entry.summary.is_none());
	}
}
