//! Bounded, UI-neutral view of one account's OAuth2 authorizations.
//!
//! The source route (`GET /oauth2/tokens`) is **unofficial** and **live-unverified**; this module
//! only holds the fields the interface displays. No access or refresh token is ever stored here.
use crate::Id;

/// At most one authorization per application is returned by the source; keep the list small.
pub const MAX_ITEMS: usize = 100;
pub const MAX_NAME: usize = 128;
pub const MAX_DESCRIPTION: usize = 256;
pub const MAX_ICON_HASH: usize = 64;
pub const MAX_SCOPES: usize = 32;
pub const MAX_SCOPE: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorizedApp {
	pub id: Id,
	pub name: String,
	pub description: String,
	pub scopes: Vec<String>,
	/// Bounded icon hash, kept for future artwork use; never a URL or a token.
	pub icon: Option<String>,
}

impl AuthorizedApp {
	pub fn valid(&self) -> bool {
		bounded_text(&self.name, MAX_NAME)
			&& self.description.len() <= MAX_DESCRIPTION
			&& !self.description.chars().any(char::is_control)
			&& self.scopes.len() <= MAX_SCOPES
			&& self
				.scopes
				.iter()
				.all(|scope| bounded_text(scope, MAX_SCOPE))
			&& self
				.icon
				.as_ref()
				.is_none_or(|hash| hash.len() <= MAX_ICON_HASH && !hash.is_empty())
	}
	/// Heap charge for the bounded event/cache budget; `size_of::<Self>()` is counted separately.
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.description.capacity()
			+ self.icon.as_ref().map_or(0, String::capacity)
			+ self.scopes.capacity() * std::mem::size_of::<String>()
			+ self.scopes.iter().map(String::capacity).sum::<usize>()
	}
}

fn bounded_text(value: &str, maximum: usize) -> bool {
	!value.is_empty()
		&& value.len() <= maximum
		&& value.trim().len() == value.len()
		&& !value.chars().any(char::is_control)
}

/// Drops malformed or duplicate entries before the list reaches state; the caller also caps
/// the item count so an oversized answer can never grow the cache.
pub fn sanitize(apps: &mut Vec<AuthorizedApp>) {
	let mut seen = std::collections::HashSet::new();
	apps.retain(|app| app.valid() && seen.insert(app.id));
	apps.truncate(MAX_ITEMS);
	apps.shrink_to_fit();
}
