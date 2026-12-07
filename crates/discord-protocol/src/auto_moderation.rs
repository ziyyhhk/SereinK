//! Documented auto-moderation routes (`/guilds/{id}/auto-moderation/rules`).
use crate::{DecodeError, permissions::List};
use model::{
	Id,
	auto_moderation::{Edit, MAX_RULES, MENTION_SPAM, NewRule, Rule, RuleAction, TriggerMetadata},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub const MAX_WIRE: usize = 1024 * 1024;

#[derive(Deserialize, Default)]
struct TriggerMetadataWire {
	#[serde(default)]
	keyword_filter: Option<Vec<String>>,
	#[serde(default)]
	regex_patterns: Option<Vec<String>>,
	#[serde(default)]
	presets: Option<Vec<u8>>,
	#[serde(default)]
	allow_list: Option<Vec<String>>,
	#[serde(default)]
	mention_total_limit: Option<u16>,
	#[serde(default)]
	mention_raid_protection_enabled: Option<bool>,
}
impl TriggerMetadataWire {
	fn into_model(self) -> TriggerMetadata {
		TriggerMetadata {
			keyword_filter: self.keyword_filter.unwrap_or_default(),
			regex_patterns: self.regex_patterns.unwrap_or_default(),
			presets: self.presets.unwrap_or_default(),
			allow_list: self.allow_list.unwrap_or_default(),
			mention_total_limit: self.mention_total_limit,
			mention_raid_protection_enabled: self.mention_raid_protection_enabled.unwrap_or(false),
		}
	}
}
#[derive(Deserialize, Default)]
struct ActionMetadataWire {
	#[serde(default)]
	channel_id: Option<Id>,
	#[serde(default)]
	duration_seconds: Option<u32>,
	#[serde(default)]
	custom_message: Option<String>,
}
#[derive(Deserialize)]
struct RuleActionWire {
	#[serde(rename = "type")]
	kind: u8,
	#[serde(default)]
	metadata: Option<ActionMetadataWire>,
}
impl RuleActionWire {
	fn into_model(self) -> RuleAction {
		let metadata = self.metadata.unwrap_or_default();
		RuleAction {
			kind: self.kind,
			channel_id: metadata.channel_id,
			duration_seconds: metadata.duration_seconds,
			custom_message: metadata.custom_message,
		}
	}
}
#[derive(Deserialize)]
struct RuleWire {
	id: Id,
	guild_id: Id,
	name: String,
	creator_id: Id,
	event_type: u8,
	trigger_type: u8,
	#[serde(default)]
	trigger_metadata: TriggerMetadataWire,
	#[serde(default)]
	actions: Vec<RuleActionWire>,
	#[serde(default)]
	enabled: bool,
	#[serde(default)]
	exempt_roles: Option<Vec<Id>>,
	#[serde(default)]
	exempt_channels: Option<Vec<Id>>,
}
impl RuleWire {
	fn checked(self, guild: Id) -> Result<Rule, DecodeError> {
		let rule = Rule {
			id: self.id,
			guild: self.guild_id,
			name: self.name,
			creator_id: self.creator_id,
			event_type: self.event_type,
			trigger_type: self.trigger_type,
			trigger_metadata: self.trigger_metadata.into_model(),
			actions: self
				.actions
				.into_iter()
				.map(RuleActionWire::into_model)
				.collect(),
			enabled: self.enabled,
			exempt_roles: self.exempt_roles.unwrap_or_default(),
			exempt_channels: self.exempt_channels.unwrap_or_default(),
		};
		if rule.guild != guild || !rule.valid() {
			return Err(DecodeError);
		}
		Ok(rule)
	}
}
pub fn decode_list(bytes: &[u8], guild: Id) -> Result<Vec<Rule>, DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	let wire: List<RuleWire, { MAX_RULES }> = crate::decode(bytes)?;
	let mut seen = std::collections::BTreeSet::new();
	let mut rules = Vec::with_capacity(wire.0.len());
	for value in wire.0 {
		let rule = value.checked(guild)?;
		if !seen.insert(rule.id) {
			return Err(DecodeError);
		}
		rules.push(rule);
	}
	Ok(rules)
}
pub fn decode_rule(bytes: &[u8], guild: Id) -> Result<Rule, DecodeError> {
	if bytes.len() > MAX_WIRE {
		return Err(DecodeError);
	}
	let wire: RuleWire = crate::decode(bytes)?;
	wire.checked(guild)
}
/// The POST body Discord expects. Action fields live under `metadata`, not
/// beside `type`, as the documented action object specifies.
pub fn encode_create(rule: &NewRule) -> Result<Value, DecodeError> {
	if !rule.valid() {
		return Err(DecodeError);
	}
	let mut body = Map::new();
	body.insert("name".into(), json!(rule.name));
	body.insert("event_type".into(), json!(rule.event_type));
	body.insert("trigger_type".into(), json!(rule.trigger_type));
	body.insert(
		"trigger_metadata".into(),
		encode_metadata(&rule.trigger_metadata, rule.trigger_type),
	);
	body.insert("actions".into(), encode_actions(&rule.actions));
	body.insert("enabled".into(), json!(rule.enabled));
	body.insert("exempt_roles".into(), json!(rule.exempt_roles));
	body.insert("exempt_channels".into(), json!(rule.exempt_channels));
	Ok(Value::Object(body))
}
/// The PATCH body for one rule. `trigger_type` is not a documented modify
/// parameter, so it is never sent; the merged rule must still satisfy the
/// trigger rules for its existing trigger type.
pub fn encode_patch(patch: &Edit, existing: &Rule) -> Result<Value, DecodeError> {
	if patch.is_empty() || !patch.valid() || !existing.valid() {
		return Err(DecodeError);
	}
	let mut merged = existing.clone();
	patch.apply(&mut merged);
	if !merged.valid() {
		return Err(DecodeError);
	}
	let mut body = Map::new();
	if let Some(name) = &patch.name {
		body.insert("name".into(), json!(name));
	}
	if let Some(event_type) = patch.event_type {
		body.insert("event_type".into(), json!(event_type));
	}
	if let Some(metadata) = &patch.trigger_metadata {
		body.insert(
			"trigger_metadata".into(),
			encode_metadata(metadata, merged.trigger_type),
		);
	}
	if let Some(actions) = &patch.actions {
		body.insert("actions".into(), encode_actions(actions));
	}
	if let Some(enabled) = patch.enabled {
		body.insert("enabled".into(), json!(enabled));
	}
	if let Some(exempt_roles) = &patch.exempt_roles {
		body.insert("exempt_roles".into(), json!(exempt_roles));
	}
	if let Some(exempt_channels) = &patch.exempt_channels {
		body.insert("exempt_channels".into(), json!(exempt_channels));
	}
	Ok(Value::Object(body))
}
fn encode_metadata(metadata: &TriggerMetadata, trigger_type: u8) -> Value {
	let mut body = Map::new();
	if !metadata.keyword_filter.is_empty() {
		body.insert("keyword_filter".into(), json!(metadata.keyword_filter));
	}
	if !metadata.regex_patterns.is_empty() {
		body.insert("regex_patterns".into(), json!(metadata.regex_patterns));
	}
	if !metadata.presets.is_empty() {
		body.insert("presets".into(), json!(metadata.presets));
	}
	if !metadata.allow_list.is_empty() {
		body.insert("allow_list".into(), json!(metadata.allow_list));
	}
	if let Some(limit) = metadata.mention_total_limit {
		body.insert("mention_total_limit".into(), json!(limit));
	}
	// Sent explicitly for MENTION_SPAM so an explicit false is not read back
	// as whatever default the service applies to an omitted field.
	if metadata.mention_raid_protection_enabled || trigger_type == MENTION_SPAM {
		body.insert(
			"mention_raid_protection_enabled".into(),
			json!(metadata.mention_raid_protection_enabled),
		);
	}
	Value::Object(body)
}
fn encode_actions(actions: &[RuleAction]) -> Value {
	Value::Array(
		actions
			.iter()
			.map(|action| {
				let mut body = Map::new();
				body.insert("type".into(), json!(action.kind));
				let mut metadata = Map::new();
				if let Some(channel_id) = action.channel_id {
					metadata.insert("channel_id".into(), json!(channel_id));
				}
				if let Some(duration_seconds) = action.duration_seconds {
					metadata.insert("duration_seconds".into(), json!(duration_seconds));
				}
				if let Some(custom_message) = &action.custom_message {
					metadata.insert("custom_message".into(), json!(custom_message));
				}
				if !metadata.is_empty() {
					body.insert("metadata".into(), Value::Object(metadata));
				}
				Value::Object(body)
			})
			.collect(),
	)
}

#[cfg(test)]
mod tests {
	use super::*;
	use model::auto_moderation::{BLOCK_MESSAGE, KEYWORD, SEND_ALERT_MESSAGE, TIMEOUT_MEMBER};

	const KEYWORD_RULE: &[u8] = br#"{"id":"30","guild_id":"10","name":"Keyword Filter 1","creator_id":"40","event_type":1,"trigger_type":1,"trigger_metadata":{"keyword_filter":["cat*","*dog"],"regex_patterns":["(b|c)at"],"allow_list":["categorical"]},"actions":[{"type":1,"metadata":{"custom_message":"Please keep financial discussions limited to the #finance channel"}},{"type":2,"metadata":{"channel_id":"50"}},{"type":3,"metadata":{"duration_seconds":60}}],"enabled":true,"exempt_roles":["60"],"exempt_channels":["70"]}"#;
	const MENTION_RULE: &[u8] = br#"{"id":"31","guild_id":"10","name":"Mention spam","creator_id":"40","event_type":1,"trigger_type":5,"trigger_metadata":{"mention_total_limit":10,"mention_raid_protection_enabled":true},"actions":[{"type":3,"metadata":{"duration_seconds":300}}],"enabled":false,"exempt_roles":[],"exempt_channels":[]}"#;

	fn keyword_new() -> NewRule {
		NewRule {
			name: "Keyword Filter 1".into(),
			event_type: 1,
			trigger_type: KEYWORD,
			trigger_metadata: TriggerMetadata {
				keyword_filter: vec!["cat*".into(), "*dog".into()],
				regex_patterns: vec!["(b|c)at".into()],
				allow_list: vec!["categorical".into()],
				..TriggerMetadata::default()
			},
			actions: vec![
				RuleAction {
					kind: BLOCK_MESSAGE,
					custom_message: Some(
						"Please keep financial discussions limited to the #finance channel".into(),
					),
					..RuleAction::default()
				},
				RuleAction {
					kind: SEND_ALERT_MESSAGE,
					channel_id: Some(Id(50)),
					..RuleAction::default()
				},
				RuleAction {
					kind: TIMEOUT_MEMBER,
					duration_seconds: Some(60),
					..RuleAction::default()
				},
			],
			enabled: true,
			exempt_roles: vec![Id(60)],
			exempt_channels: vec![Id(70)],
		}
	}

	#[test]
	fn rules_round_trip_through_decode_create_and_patch() {
		let rule = decode_rule(KEYWORD_RULE, Id(10)).unwrap();
		assert_eq!(rule.id, Id(30));
		assert_eq!(rule.guild, Id(10));
		assert_eq!(rule.creator_id, Id(40));
		assert_eq!(rule.trigger_type, KEYWORD);
		assert_eq!(
			rule.trigger_metadata.keyword_filter,
			vec!["cat*".to_string(), "*dog".to_string()]
		);
		assert_eq!(rule.actions[0].kind, BLOCK_MESSAGE);
		assert_eq!(
			rule.actions[0].custom_message.as_deref(),
			Some("Please keep financial discussions limited to the #finance channel")
		);
		assert_eq!(rule.actions[1].channel_id, Some(Id(50)));
		assert_eq!(rule.actions[2].duration_seconds, Some(60));
		assert!(rule.enabled);

		let list = Value::Array(vec![
			serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap(),
			serde_json::from_slice::<Value>(MENTION_RULE).unwrap(),
		]);
		let rules = decode_list(&serde_json::to_vec(&list).unwrap(), Id(10)).unwrap();
		assert_eq!(rules.len(), 2);
		assert_eq!(rules[1].trigger_type, MENTION_SPAM);
		assert_eq!(rules[1].trigger_metadata.mention_total_limit, Some(10));
		assert!(rules[1].trigger_metadata.mention_raid_protection_enabled);

		let body = encode_create(&keyword_new()).unwrap();
		assert_eq!(body["name"], json!("Keyword Filter 1"));
		assert_eq!(body["event_type"], json!(1));
		assert_eq!(body["trigger_type"], json!(KEYWORD));
		assert_eq!(body["trigger_metadata"]["keyword_filter"][0], json!("cat*"));
		assert_eq!(body["actions"][0]["type"], json!(BLOCK_MESSAGE));
		assert_eq!(
			body["actions"][0]["metadata"]["custom_message"],
			json!("Please keep financial discussions limited to the #finance channel")
		);
		assert_eq!(body["actions"][1]["metadata"]["channel_id"], json!("50"));
		assert_eq!(
			body["actions"][2]["metadata"]["duration_seconds"],
			json!(60)
		);
		assert_eq!(body["exempt_roles"], json!(["60"]));
		assert_eq!(body["exempt_channels"], json!(["70"]));

		let patch = Edit {
			name: Some("Renamed filter".into()),
			enabled: Some(false),
			exempt_channels: Some(Vec::new()),
			..Edit::default()
		};
		let body = encode_patch(&patch, &rule).unwrap();
		assert_eq!(
			body,
			json!({"name": "Renamed filter", "enabled": false, "exempt_channels": []})
		);
		let mut merged = rule.clone();
		patch.apply(&mut merged);
		assert!(merged.valid());
		assert!(!merged.enabled && merged.exempt_channels.is_empty());
	}

	#[test]
	fn mention_spam_metadata_encodes_without_keyword_fields() {
		assert!(decode_rule(MENTION_RULE, Id(10)).unwrap().valid());
		let new = NewRule {
			name: "Mention spam".into(),
			event_type: 1,
			trigger_type: MENTION_SPAM,
			trigger_metadata: TriggerMetadata {
				mention_total_limit: Some(10),
				mention_raid_protection_enabled: true,
				..TriggerMetadata::default()
			},
			actions: vec![RuleAction {
				kind: TIMEOUT_MEMBER,
				duration_seconds: Some(300),
				..RuleAction::default()
			}],
			enabled: false,
			exempt_roles: Vec::new(),
			exempt_channels: Vec::new(),
		};
		let body = encode_create(&new).unwrap();
		assert_eq!(body["trigger_metadata"]["mention_total_limit"], json!(10));
		assert_eq!(
			body["trigger_metadata"]["mention_raid_protection_enabled"],
			json!(true)
		);
		assert!(body["trigger_metadata"].get("keyword_filter").is_none());
		assert_eq!(
			body["actions"][0]["metadata"]["duration_seconds"],
			json!(300)
		);
	}

	#[test]
	fn malformed_guild_mismatch_and_unknown_kinds_are_rejected() {
		assert!(decode_rule(b"{not json", Id(10)).is_err());
		assert!(decode_list(b"{not json", Id(10)).is_err());
		assert!(decode_rule(&vec![b' '; MAX_WIRE + 1], Id(10)).is_err());
		assert!(decode_list(&vec![b' '; MAX_WIRE + 1], Id(10)).is_err());
		// Guild mismatch on both single and list decode.
		assert!(decode_rule(KEYWORD_RULE, Id(11)).is_err());
		let mut other_guild = serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap();
		other_guild["guild_id"] = json!("11");
		assert!(decode_rule(&serde_json::to_vec(&other_guild).unwrap(), Id(10)).is_err());

		let mut unknown_trigger = serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap();
		unknown_trigger["trigger_type"] = json!(2);
		assert!(decode_rule(&serde_json::to_vec(&unknown_trigger).unwrap(), Id(10)).is_err());

		let mut unknown_event = serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap();
		unknown_event["event_type"] = json!(3);
		assert!(decode_rule(&serde_json::to_vec(&unknown_event).unwrap(), Id(10)).is_err());

		let mut unknown_action = serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap();
		unknown_action["actions"][0]["type"] = json!(9);
		assert!(decode_rule(&serde_json::to_vec(&unknown_action).unwrap(), Id(10)).is_err());

		// Duplicate rule ids and more than MAX_RULES rules are rejected.
		let duplicate = Value::Array(vec![
			serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap(),
			serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap(),
		]);
		assert!(decode_list(&serde_json::to_vec(&duplicate).unwrap(), Id(10)).is_err());
		let mut many = Vec::new();
		for _ in 0..MAX_RULES + 1 {
			many.push(serde_json::from_slice::<Value>(KEYWORD_RULE).unwrap());
		}
		assert!(decode_list(&serde_json::to_vec(&Value::Array(many)).unwrap(), Id(10)).is_err());
	}
}
