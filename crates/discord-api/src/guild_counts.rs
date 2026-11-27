//! Bounded read of the guild profile route already used by server settings. The route and
//! its count fields are unofficial normal-account behavior; live interoperability is
//! unverified. No new endpoint is introduced here.

use crate::DiscordApi;
use discord_protocol::decode;
use model::Id;
use wreq::Method;

/// A profile document stays small; a larger answer is not this resource.
const MAX_PROFILE_BYTES: usize = 64 * 1024;

#[derive(serde::Deserialize)]
struct Counts {
	id: Id,
	#[serde(default)]
	online_count: Option<u64>,
	#[serde(default)]
	member_count: Option<u64>,
}

impl DiscordApi {
	/// Reads only the two count fields, guarded by client-core's per-guild TTL. A missing,
	/// unreadable or mismatched answer yields no data; nothing is guessed.
	pub(super) async fn guild_counts(&self, guild: Id) -> Option<(u32, u32)> {
		if guild.0 == 0 {
			return None;
		}
		let bytes = self
			.request_limited(
				Method::GET,
				&format!("/guilds/{guild}/profile"),
				None,
				MAX_PROFILE_BYTES,
			)
			.await
			.ok()?;
		let counts = decode::<Counts>(&bytes).ok()?;
		if counts.id != guild {
			return None;
		}
		let members = counts.member_count?.try_into().ok()?;
		let online = counts.online_count?.try_into().ok()?;
		Some((members, online))
	}
}
