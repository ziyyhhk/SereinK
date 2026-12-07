use crate::{DiscordApi, Failure};
use discord_protocol::soundboard as wire;
use model::{
	Id,
	soundboard::{Edit, NewSound, Sound},
};
use wreq::Method;

/// One sound object stays far below this; the list read uses the protocol's own cap.
const MAX_SOUND_WIRE: usize = 64 * 1024;

impl DiscordApi {
	pub async fn list_sounds(&self, guild: Id) -> Result<Vec<Sound>, Failure> {
		if guild.0 == 0 {
			return Err(Failure::Protocol);
		}
		let bytes = self
			.request_limited(
				Method::GET,
				&format!("/guilds/{guild}/soundboard-sounds"),
				None,
				wire::MAX_WIRE,
			)
			.await?;
		wire::decode_list(&bytes, guild)
			.map_err(|_| Failure::ProtocolAt("Soundboard response was unsupported"))
	}
	/// Creates one sound. Non-idempotent: an ambiguous failure is never retried here.
	pub async fn create_sound(&self, guild: Id, sound: &NewSound) -> Result<Sound, Failure> {
		if guild.0 == 0 || !sound.valid() {
			return Err(Failure::Protocol);
		}
		let body = wire::encode_create(sound).map_err(|_| Failure::Protocol)?;
		let bytes = self
			.request_limited(
				Method::POST,
				&format!("/guilds/{guild}/soundboard-sounds"),
				Some(body),
				MAX_SOUND_WIRE,
			)
			.await
			.map_err(write_failure)?;
		wire::decode_sound(&bytes, guild).map_err(|_| Failure::Ambiguous)
	}
	pub async fn modify_sound(&self, guild: Id, id: Id, edit: &Edit) -> Result<Sound, Failure> {
		if guild.0 == 0 || id.0 == 0 || !edit.valid() || edit.is_empty() {
			return Err(Failure::Protocol);
		}
		let body = wire::encode_patch(edit).map_err(|_| Failure::Protocol)?;
		let bytes = self
			.request_limited(
				Method::PATCH,
				&format!("/guilds/{guild}/soundboard-sounds/{id}"),
				Some(body),
				MAX_SOUND_WIRE,
			)
			.await
			.map_err(write_failure)?;
		let saved = wire::decode_sound(&bytes, guild).map_err(|_| Failure::Ambiguous)?;
		if saved.id != id {
			return Err(Failure::Ambiguous);
		}
		Ok(saved)
	}
	pub async fn delete_sound(&self, guild: Id, id: Id) -> Result<(), Failure> {
		if guild.0 == 0 || id.0 == 0 {
			return Err(Failure::Protocol);
		}
		self.request_limited(
			Method::DELETE,
			&format!("/guilds/{guild}/soundboard-sounds/{id}"),
			None,
			MAX_SOUND_WIRE,
		)
		.await
		.map_err(write_failure)?;
		Ok(())
	}
	/// Sends one available sound to a voice channel the caller is connected to.
	/// Documented requirements are `SPEAK` and `USE_SOUNDBOARD` in that channel,
	/// plus `USE_EXTERNAL_SOUNDS` for a sound from another guild. Non-idempotent:
	/// an ambiguous failure is never retried here.
	pub async fn send_sound(
		&self,
		channel: Id,
		sound: &Sound,
		channel_guild: Option<Id>,
	) -> Result<(), Failure> {
		if channel.0 == 0 {
			return Err(Failure::Protocol);
		}
		let body = wire::encode_send(sound, channel_guild).map_err(|_| Failure::Protocol)?;
		self.request_limited(
			Method::POST,
			&format!("/channels/{channel}/send-soundboard-sound"),
			Some(body),
			MAX_SOUND_WIRE,
		)
		.await
		.map_err(write_failure)?;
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
