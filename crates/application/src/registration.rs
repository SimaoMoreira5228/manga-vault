use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use domain::Session;
use persistence::{InviteCodeRecord, RegistrationRepository, UserRepository};

use crate::{Vault, VaultError, VaultResult};

pub const REGISTRATION_MODE_KEY: &str = "registration_mode";

pub const MIN_PASSWORD_LENGTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationMode {
	Open,
	Closed,
	Invite,
}

impl RegistrationMode {
	pub fn as_str(&self) -> &'static str {
		match self {
			Self::Open => "open",
			Self::Closed => "closed",
			Self::Invite => "invite",
		}
	}

	pub fn parse(raw: &str) -> Option<Self> {
		match raw {
			"open" => Some(Self::Open),
			"closed" => Some(Self::Closed),
			"invite" => Some(Self::Invite),
			_ => None,
		}
	}
}

#[derive(Debug, serde::Serialize)]
pub struct InviteInfo {
	pub code: String,
	pub created_by: String,
	pub created_at: chrono::DateTime<chrono::Utc>,
	pub used_by: Option<String>,
}

pub(crate) fn hash_password(password: &str) -> VaultResult<String> {
	argon2::Argon2::default()
		.hash_password(password.as_bytes())
		.map(|hash| hash.to_string())
		.map_err(|_| VaultError::Conflict("password hashing failed".into()))
}

pub(crate) fn decoy_hash() -> &'static str {
	static DECOY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
	DECOY.get_or_init(|| hash_password("no such account").expect("hash decoy"))
}

pub(crate) fn check_password_policy(password: &str) -> VaultResult<()> {
	if password.chars().count() < MIN_PASSWORD_LENGTH {
		return Err(VaultError::WeakPassword {
			min_length: MIN_PASSWORD_LENGTH,
		});
	}
	Ok(())
}

pub fn verify_password(password: &str, stored: &str) -> bool {
	if stored.starts_with("$2a$") || stored.starts_with("$2b$") || stored.starts_with("$2y$") {
		return bcrypt::verify(password, stored).unwrap_or(false);
	}
	let Ok(parsed) = argon2::PasswordHash::new(stored) else {
		return false;
	};

	argon2::Argon2::default()
		.verify_password(password.as_bytes(), &parsed)
		.is_ok()
}

impl Vault {
	pub async fn register(
		&self,
		username: &str,
		password: &str,
		device_label: Option<String>,
		invite_code: Option<&str>,
	) -> VaultResult<Session> {
		if let Some(retry_at) = self.login_throttle.blocked_until(username) {
			let retry_after = (retry_at - chrono::Utc::now()).to_std().unwrap_or_default();
			return Err(VaultError::TooManyAttempts { retry_after });
		}
		let session = self.register_unthrottled(username, password, device_label, invite_code).await;
		match &session {
			Ok(_) => self.login_throttle.clear(username),
			Err(_) => {
				if let Some(retry_at) = self.login_throttle.record_failure(username) {
					tracing::warn!(%username, %retry_at, "registration locked after repeated failures");
				}
			}
		}
		session
	}

	async fn register_unthrottled(
		&self,
		username: &str,
		password: &str,
		device_label: Option<String>,
		invite_code: Option<&str>,
	) -> VaultResult<Session> {
		check_password_policy(password)?;
		let hashed = hash_password(password)?;
		match self.registration_mode().await? {
			crate::registration::RegistrationMode::Closed => Err(VaultError::RegistrationClosed),
			crate::registration::RegistrationMode::Invite => {
				let Some(code) = invite_code else {
					return Err(VaultError::InviteRequired);
				};
				let user = self
					.db
					.register_with_invite(username, &hashed, code)
					.await
					.map_err(map_registration_error)?;
				self.open_session(user.id, device_label).await
			}
			crate::registration::RegistrationMode::Open => {
				let user = self.db.create_user(username, &hashed).await.map_err(|error| match error {
					persistence::StoreError::UsernameTaken(name) => VaultError::UsernameTaken(name),
					other => VaultError::from(other),
				})?;
				self.open_session(user.id, device_label).await
			}
		}
	}

	pub async fn registration_mode(&self) -> VaultResult<RegistrationMode> {
		let raw = self
			.db
			.get_setting(REGISTRATION_MODE_KEY)
			.await?
			.unwrap_or_else(|| RegistrationMode::Open.as_str().to_owned());
		RegistrationMode::parse(&raw).ok_or_else(|| VaultError::Conflict("unknown registration mode stored".into()))
	}

	pub async fn set_registration_mode(&self, mode: RegistrationMode) -> VaultResult<()> {
		self.db.set_setting(REGISTRATION_MODE_KEY, mode.as_str()).await?;
		Ok(())
	}

	pub async fn seed_registration_mode(&self, default: RegistrationMode) -> VaultResult<()> {
		if self.db.get_setting(REGISTRATION_MODE_KEY).await?.is_none() {
			self.set_registration_mode(default).await?;
		}
		Ok(())
	}

	pub async fn create_invite(&self, created_by: &str) -> VaultResult<InviteInfo> {
		let bytes: [u8; 10] = rand::random();
		let code = format!("mv-{}", bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>());
		let record = self.db.create_invite(&code, created_by).await?;
		Ok(invite_info(record))
	}

	pub async fn list_invites(&self) -> VaultResult<Vec<InviteInfo>> {
		Ok(self.db.list_invites().await?.into_iter().map(invite_info).collect())
	}

	pub async fn delete_invite(&self, code: &str) -> VaultResult<bool> {
		Ok(self.db.delete_invite(code).await?)
	}
}

fn map_registration_error(error: persistence::StoreError) -> VaultError {
	match error {
		persistence::StoreError::UsernameTaken(name) => VaultError::UsernameTaken(name),
		persistence::StoreError::NotFound("invite code", _) => VaultError::InvalidInvite,
		other => VaultError::from(other),
	}
}

fn invite_info(record: InviteCodeRecord) -> InviteInfo {
	InviteInfo {
		code: record.code,
		created_by: record.created_by,
		created_at: record.created_at,
		used_by: record.used_by,
	}
}

#[cfg(test)]
mod password_tests {
	use super::{hash_password, verify_password};

	const HASH_FROM_ARGON2_0_5: &str =
		"$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$/HetJC6LZ4lnwgLB+wJSS2a9bFu2Kq4HxwNWzoJq2qU";

	#[test]
	fn hashes_stored_by_the_previous_argon2_release_still_verify() {
		assert!(verify_password("correct horse battery", HASH_FROM_ARGON2_0_5));
		assert!(!verify_password("wrong horse battery", HASH_FROM_ARGON2_0_5));
	}

	#[test]
	fn a_fresh_hash_verifies_and_is_salted() {
		let first = hash_password("correct horse battery").unwrap();
		let second = hash_password("correct horse battery").unwrap();

		assert!(verify_password("correct horse battery", &first));
		assert!(!verify_password("another passphrase", &first));
		assert_ne!(first, second);
	}

	#[test]
	fn a_malformed_hash_never_verifies() {
		assert!(!verify_password("anything", "not-a-hash"));
	}
}
