use crate::{DiscordApi, Failure};
use discord_protocol::auto_moderation as wire;
use model::{
	Id,
	auto_moderation::{Edit, NewRule, Rule},
};
use wreq::Method;
impl DiscordApi {
	pub async fn list_rules(&self, guild: Id) -> Result<Vec<Rule>, Failure> {
		if guild.0 == 0 {
			return Err(Failure::Protocol);
		}
		let bytes = self
			.request_limited(
				Method::GET,
				&format!("/guilds/{guild}/auto-moderation/rules"),
				None,
				wire::MAX_WIRE,
			)
			.await?;
		wire::decode_list(&bytes, guild)
			.map_err(|_| Failure::ProtocolAt("Auto-moderation rules response was unsupported"))
	}
	pub async fn create_rule(&self, guild: Id, rule: &NewRule) -> Result<Rule, Failure> {
		if guild.0 == 0 || !rule.valid() {
			return Err(Failure::Protocol);
		}
		let body = wire::encode_create(rule).map_err(|_| Failure::Protocol)?;
		let bytes = self
			.request_limited(
				Method::POST,
				&format!("/guilds/{guild}/auto-moderation/rules"),
				Some(body),
				wire::MAX_WIRE,
			)
			.await
			.map_err(write_failure)?;
		let created = wire::decode_rule(&bytes, guild).map_err(|_| Failure::Ambiguous)?;
		if created.guild != guild {
			return Err(Failure::Ambiguous);
		}
		Ok(created)
	}
	pub async fn modify_rule(&self, guild: Id, rule_id: Id, patch: &Edit) -> Result<Rule, Failure> {
		if guild.0 == 0 || rule_id.0 == 0 || patch.is_empty() || !patch.valid() {
			return Err(Failure::Protocol);
		}
		// The merged rule must keep the trigger rules, so a known rule is
		// loaded first, as scheduled events load theirs before writing.
		let latest = self.list_rules(guild).await?;
		let Some(existing) = latest.iter().find(|value| value.id == rule_id) else {
			return Err(Failure::Forbidden);
		};
		let body = wire::encode_patch(patch, existing).map_err(|_| Failure::Protocol)?;
		let bytes = self
			.request_limited(
				Method::PATCH,
				&format!("/guilds/{guild}/auto-moderation/rules/{rule_id}"),
				Some(body),
				wire::MAX_WIRE,
			)
			.await
			.map_err(write_failure)?;
		let saved = wire::decode_rule(&bytes, guild).map_err(|_| Failure::Ambiguous)?;
		if saved.id != rule_id || saved.guild != guild {
			return Err(Failure::Ambiguous);
		}
		Ok(saved)
	}
	pub async fn delete_rule(&self, guild: Id, rule_id: Id) -> Result<(), Failure> {
		if guild.0 == 0 || rule_id.0 == 0 {
			return Err(Failure::Protocol);
		}
		let bytes = self
			.request_limited(
				Method::DELETE,
				&format!("/guilds/{guild}/auto-moderation/rules/{rule_id}"),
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
