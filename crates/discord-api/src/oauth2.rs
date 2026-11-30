//! One bounded read of the account's own authorizations. The route is **unofficial** and
//! **live-unverified**; it uses the saved session token through the shared request helper and
//! never asks for credentials, logs a payload or retries beyond that helper's rate admission.

use crate::DiscordApi;
use client_core::auth::Failure;
use discord_protocol::oauth2;
use model::oauth2::{AuthorizedApp, MAX_ITEMS};
use wreq::Method;

impl DiscordApi {
	pub(super) async fn authorized_apps(&self) -> Result<Vec<AuthorizedApp>, Failure> {
		let bytes = self
			.request_limited(Method::GET, "/oauth2/tokens", None, oauth2::MAX_RESPONSE)
			.await?;
		let mut apps = oauth2::authorized_apps(&bytes).map_err(|_| Failure::Protocol)?;
		if apps.len() > MAX_ITEMS {
			apps.truncate(MAX_ITEMS);
			apps.shrink_to_fit();
		}
		Ok(apps)
	}
}
