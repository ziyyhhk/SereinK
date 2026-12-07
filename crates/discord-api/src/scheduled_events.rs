use crate::{DiscordApi, Failure};
use discord_protocol::scheduled_events as wire;
use model::{
	Id,
	scheduled_events::{Edit, Event, NewEvent},
};
use wreq::Method;
impl DiscordApi {
	pub async fn list_events(
		&self,
		guild: Id,
		with_user_count: bool,
	) -> Result<Vec<Event>, Failure> {
		if guild.0 == 0 {
			return Err(Failure::Protocol);
		}
		let path = if with_user_count {
			format!("/guilds/{guild}/scheduled-events?with_user_count=true")
		} else {
			format!("/guilds/{guild}/scheduled-events")
		};
		let bytes = self
			.request_limited(Method::GET, &path, None, wire::MAX_WIRE)
			.await?;
		wire::decode_list(&bytes)
			.map_err(|_| Failure::ProtocolAt("Scheduled events response was unsupported"))
	}
	pub async fn create_event(&self, guild: Id, event: &NewEvent) -> Result<Event, Failure> {
		if guild.0 == 0 || !event.valid() {
			return Err(Failure::Protocol);
		}
		let body = wire::encode_create(event).map_err(|_| Failure::Protocol)?;
		let bytes = self
			.request_limited(
				Method::POST,
				&format!("/guilds/{guild}/scheduled-events"),
				Some(body),
				wire::MAX_WIRE,
			)
			.await
			.map_err(write_failure)?;
		let created = wire::decode_event(&bytes).map_err(|_| Failure::Ambiguous)?;
		if created.guild != guild {
			return Err(Failure::Ambiguous);
		}
		Ok(created)
	}
	pub async fn modify_event(&self, guild: Id, event: Id, patch: &Edit) -> Result<Event, Failure> {
		if guild.0 == 0 || event.0 == 0 || patch.is_empty() || !patch.valid() {
			return Err(Failure::Protocol);
		}
		// The merged event must keep the entity rules, so a known event is
		// loaded first, as server settings load theirs before writing.
		let latest = self.list_events(guild, false).await?;
		let Some(existing) = latest.iter().find(|value| value.id == event) else {
			return Err(Failure::Forbidden);
		};
		let body = wire::encode_patch(patch, existing).map_err(|_| Failure::Protocol)?;
		let bytes = self
			.request_limited(
				Method::PATCH,
				&format!("/guilds/{guild}/scheduled-events/{event}"),
				Some(body),
				wire::MAX_WIRE,
			)
			.await
			.map_err(write_failure)?;
		let saved = wire::decode_event(&bytes).map_err(|_| Failure::Ambiguous)?;
		if saved.id != event || saved.guild != guild {
			return Err(Failure::Ambiguous);
		}
		Ok(saved)
	}
	pub async fn delete_event(&self, guild: Id, event: Id) -> Result<(), Failure> {
		if guild.0 == 0 || event.0 == 0 {
			return Err(Failure::Protocol);
		}
		let bytes = self
			.request_limited(
				Method::DELETE,
				&format!("/guilds/{guild}/scheduled-events/{event}"),
				None,
				wire::MAX_WIRE,
			)
			.await
			.map_err(write_failure)?;
		// The documented delete answers 204 with no body.
		if !bytes.is_empty() {
			return Err(Failure::Ambiguous);
		}
		Ok(())
	}
}
fn write_failure(failure: Failure) -> Failure {
	if failure == Failure::Capacity {
		Failure::Ambiguous
	} else {
		failure
	}
}
