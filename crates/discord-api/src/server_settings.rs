use crate::{DiscordApi, Failure};
use client_core::server_settings::Event;
use discord_protocol::server_settings::{self as wire, MAX_SETTINGS_WIRE};
use model::{
	Id, Patch,
	server_settings::{Edit, Settings},
};
use wreq::Method;

impl DiscordApi {
	async fn load_server_settings(&self, guild: Id) -> Result<Box<Settings>, Failure> {
		if guild.0 == 0 {
			return Err(Failure::Protocol);
		}
		let metadata = self
			.request_limited(
				Method::GET,
				&format!("/guilds/{guild}?with_counts=true"),
				None,
				MAX_SETTINGS_WIRE,
			)
			.await?;
		let profile = self
			.request_limited(
				Method::GET,
				&format!("/guilds/{guild}/profile"),
				None,
				MAX_SETTINGS_WIRE,
			)
			.await?;
		let mut settings = wire::decode_settings(guild, &metadata, &profile)
			.map_err(|_| Failure::ProtocolAt("Server settings response was unsupported"))?;
		if settings.community() {
			settings.onboarding = match self
				.request_limited(
					Method::GET,
					&format!("/guilds/{guild}/onboarding"),
					None,
					MAX_SETTINGS_WIRE,
				)
				.await
			{
				Ok(bytes) => match wire::onboarding(&bytes) {
					Ok(config) => Some(config),
					Err(_) => {
						return Err(Failure::ProtocolAt(
							"Server onboarding response was unsupported",
						));
					}
				},
				Err(Failure::Forbidden | Failure::Protocol) => None,
				Err(failure) => return Err(failure),
			};
		}
		settings.boost_slots = match self
			.request_limited(
				Method::GET,
				"/users/@me/guilds/premium/subscription-slots",
				None,
				MAX_SETTINGS_WIRE,
			)
			.await
		{
			Ok(bytes) => wire::decode_boost_slots(&bytes)
				.map_err(|_| Failure::ProtocolAt("Boost slot response was unsupported"))?,
			Err(Failure::Forbidden | Failure::Protocol) => vec![],
			Err(failure) => return Err(failure),
		};
		settings.boost_subscriptions = match self
			.request_limited(
				Method::GET,
				&format!("/guilds/{guild}/premium/subscriptions"),
				None,
				MAX_SETTINGS_WIRE,
			)
			.await
		{
			Ok(bytes) => wire::decode_boost_subscriptions(&bytes, guild)
				.map_err(|_| Failure::ProtocolAt("Boost subscription response was unsupported"))?,
			Err(Failure::Forbidden | Failure::Protocol) => vec![],
			Err(failure) => return Err(failure),
		};
		Ok(Box::new(settings))
	}
	pub(super) async fn server_settings(
		&self,
		guild: Id,
		request: u64,
		edit: Option<Box<Edit>>,
	) -> Event {
		let writing = edit.is_some();
		let mut result = self.update_server_settings(guild, edit.as_deref()).await;
		let refreshed = if writing
			&& result
				.as_ref()
				.is_err_and(|failure| !failure.ends_session())
		{
			match self.load_server_settings(guild).await {
				Ok(snapshot) => Some(snapshot),
				Err(failure) if failure.ends_session() => {
					result = Err(failure);
					None
				}
				Err(_) => None,
			}
		} else {
			None
		};
		Event {
			guild,
			request,
			result,
			refreshed,
		}
	}
	async fn update_server_settings(
		&self,
		guild: Id,
		edit: Option<&Edit>,
	) -> Result<Box<Settings>, Failure> {
		if edit.is_some_and(|edit| !edit.valid() || edit.is_empty()) {
			return Err(Failure::Protocol);
		}
		let latest = self.load_server_settings(guild).await?;
		let Some(edit) = edit else {
			return Ok(latest);
		};
		let (profile, metadata) =
			wire::encode_edit(edit, &latest).map_err(|_| Failure::Protocol)?;
		let mut written = false;
		for (suffix, body) in [("/profile", profile), ("", metadata)] {
			if body.as_object().is_some_and(|object| object.is_empty()) {
				continue;
			}
			// The two routes are not transactional. A later failure must preserve the draft
			// and refetch both resources, never resend the already completed write.
			let bytes = self
				.request_limited(
					Method::PATCH,
					&format!("/guilds/{guild}{suffix}"),
					Some(body),
					MAX_SETTINGS_WIRE,
				)
				.await
				.map_err(|failure| {
					if failure.ends_session() {
						failure
					} else if written {
						Failure::ProtocolAt(
							"Some settings may have saved; review the refreshed server before retrying",
						)
					} else if failure == Failure::Capacity {
						Failure::Ambiguous
					} else {
						failure
					}
				})?;
			written = true;
			wire::confirm_guild(&bytes, guild).map_err(|_| Failure::Ambiguous)?;
		}
		if let Some(config) = &edit.onboarding {
			let body = wire::onboarding_body(config).map_err(|_| Failure::Protocol)?;
			self.request_limited(
				Method::PUT,
				&format!("/guilds/{guild}/onboarding"),
				Some(body),
				MAX_SETTINGS_WIRE,
			)
			.await
			.map_err(|failure| {
				if failure.ends_session() {
					failure
				} else if written {
					Failure::ProtocolAt(
						"Some settings may have saved; review the refreshed server before retrying",
					)
				} else {
					failure
				}
			})?;
			written = true;
		}
		if let Some(body) = wire::incident_actions_body(edit) {
			self.request_limited(
				Method::PUT,
				&format!("/guilds/{guild}/incident-actions"),
				Some(body),
				MAX_SETTINGS_WIRE,
			)
			.await
			.map_err(|failure| {
				if failure.ends_session() {
					failure
				} else if written {
					Failure::ProtocolAt(
						"Some settings may have saved; review the refreshed server before retrying",
					)
				} else {
					failure
				}
			})?;
			written = true;
		}
		if let Some(code) = &edit.vanity_url_code {
			self.request_limited(
				Method::PATCH,
				&format!("/guilds/{guild}/vanity-url"),
				Some(serde_json::json!({ "code": code })),
				MAX_SETTINGS_WIRE,
			)
			.await
			.map_err(|failure| {
				if failure.ends_session() {
					failure
				} else if written {
					Failure::ProtocolAt(
						"Some settings may have saved; review the refreshed server before retrying",
					)
				} else {
					failure
				}
			})?;
			written = true;
		}
		if !edit.apply_boost_slots.is_empty() {
			self.request_limited(
				Method::PUT,
				&format!("/guilds/{guild}/premium/subscriptions"),
				Some(serde_json::json!({
					"user_premium_guild_subscription_slot_ids": edit.apply_boost_slots,
				})),
				MAX_SETTINGS_WIRE,
			)
			.await
			.map_err(|failure| {
				if failure.ends_session() {
					failure
				} else if written {
					Failure::ProtocolAt(
						"Some settings may have saved; review the refreshed server before retrying",
					)
				} else {
					failure
				}
			})?;
			written = true;
		}
		for subscription in &edit.remove_boosts {
			self.request_limited(
				Method::DELETE,
				&format!("/guilds/{guild}/premium/subscriptions/{subscription}"),
				None,
				MAX_SETTINGS_WIRE,
			)
			.await
			.map_err(|failure| {
				if failure.ends_session() {
					failure
				} else if written {
					Failure::ProtocolAt(
						"Some settings may have saved; review the refreshed server before retrying",
					)
				} else {
					failure
				}
			})?;
			written = true;
		}
		let saved = self.load_server_settings(guild).await.map_err(|failure| {
			if failure.ends_session() {
				failure
			} else {
				Failure::Ambiguous
			}
		})?;
		if !matches_edit(edit, &saved) {
			return Err(Failure::ProtocolAt(
				"Server settings changed while saving; review the refreshed values",
			));
		}
		Ok(saved)
	}
}
fn matches_edit(edit: &Edit, saved: &Settings) -> bool {
	let mut expected = saved.clone();
	edit.apply(&mut expected);
	let icon_matches = match &edit.icon {
		Patch::Absent => true,
		Patch::Null => saved.icon.is_none(),
		Patch::Value(_) => saved.icon.is_some(),
	};
	// Feature order is not meaningful; Edit::apply normalizes just the activity pair.
	expected.features.clone_from(&saved.features);
	// Slot application is confirmed by the reload itself, not by local prediction.
	expected.boost_slots.clone_from(&saved.boost_slots);
	expected
		.boost_subscriptions
		.clone_from(&saved.boost_subscriptions);
	let features_match = edit
		.features
		.iter()
		.all(|&(feature, enabled)| saved.has(feature) == enabled);
	// Asking the service to create a channel answers with the new channel's ID.
	for (want, have) in [
		(&mut expected.rules_channel_id, saved.rules_channel_id),
		(&mut expected.updates_channel_id, saved.updates_channel_id),
	] {
		if *want == Some(model::server_settings::CREATE_CHANNEL) && have.is_some() {
			*want = have;
		}
	}
	let art_matches = [(&edit.banner, &saved.banner), (&edit.splash, &saved.splash)]
		.into_iter()
		.all(|(edit, saved)| !matches!(edit, Patch::Value(_)) || saved.is_some());
	icon_matches && features_match && art_matches && expected == *saved
}
