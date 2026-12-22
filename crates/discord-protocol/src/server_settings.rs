//! Guild metadata uses the documented guild route; profile metadata is unofficial.
//! Observed profile schema: https://docs.discord.food/resources/discovery#guild-profile-object
use crate::DecodeError;
use model::{
	Id, Patch,
	server_settings::{
		ACTIVITY_DISABLED, ACTIVITY_ENABLED, AGE_RESTRICTED, BoostSlot, DISCOVERABLE, Edit,
		INVITES_DISABLED, Onboarding, OnboardingOption, OnboardingPrompt, RAID_ALERTS_DISABLED,
		Settings, TOGGLES, Trait,
	},
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub const MAX_SETTINGS_WIRE: usize = 1024 * 1024;

#[derive(Deserialize)]
struct Guild {
	id: Id,
	system_channel_id: Option<Id>,
	system_channel_flags: u64,
	features: Vec<String>,
	default_message_notifications: u8,
	afk_channel_id: Option<Id>,
	afk_timeout: u32,
	#[serde(default)]
	verification_level: u8,
	#[serde(default)]
	explicit_content_filter: u8,
	#[serde(default)]
	mfa_level: u8,
	#[serde(default)]
	premium_tier: u8,
	premium_subscription_count: Option<u32>,
	#[serde(default)]
	premium_progress_bar_enabled: bool,
	banner: Option<String>,
	splash: Option<String>,
	#[serde(default)]
	vanity_url_code: Option<String>,
	#[serde(default)]
	nsfw_level: u8,
	owner_configured_content_level: Option<u8>,
	rules_channel_id: Option<Id>,
	public_updates_channel_id: Option<Id>,
	safety_alerts_channel_id: Option<Id>,
	preferred_locale: Option<String>,
	#[serde(default)]
	incidents_data: Option<IncidentsWire>,
}
#[derive(Deserialize)]
struct IncidentsWire {
	#[serde(default)]
	invites_disabled_until: Option<String>,
	#[serde(default)]
	dms_disabled_until: Option<String>,
	#[serde(default)]
	dm_spam_detected_at: Option<String>,
	#[serde(default)]
	raid_detected_at: Option<String>,
}
fn default_locale() -> String {
	"en-US".into()
}
#[derive(Deserialize)]
struct Profile {
	id: Id,
	name: String,
	icon_hash: Option<String>,
	description: Option<String>,
	brand_color_primary: Option<String>,
	#[serde(default)]
	traits: Vec<ProfileTrait>,
	online_count: Option<u64>,
	member_count: Option<u64>,
	visibility: Option<u8>,
	#[serde(default)]
	tag: Option<String>,
	#[serde(default)]
	badge: Option<u8>,
	#[serde(default)]
	badge_color_primary: Option<String>,
	#[serde(default)]
	badge_color_secondary: Option<String>,
}
#[derive(Deserialize)]
struct ProfileTrait {
	label: String,
	emoji_name: Option<String>,
	emoji_id: Option<Id>,
	emoji_animated: bool,
	position: u8,
}
pub fn decode_settings(
	guild: Id,
	guild_bytes: &[u8],
	profile_bytes: &[u8],
) -> Result<Settings, DecodeError> {
	if guild_bytes.len() > MAX_SETTINGS_WIRE || profile_bytes.len() > MAX_SETTINGS_WIRE {
		return Err(DecodeError);
	}
	let metadata: Guild = crate::decode(guild_bytes)?;
	let mut profile: Profile = crate::decode(profile_bytes)?;
	if metadata.id != guild
		|| profile.id != guild
		|| profile.traits.len() > 5
		|| metadata.features.len() > 256
	{
		return Err(DecodeError);
	}
	profile.traits.sort_by_key(|value| value.position);
	if profile.traits.iter().enumerate().any(|(position, value)| {
		usize::from(value.position) != position || value.emoji_id.is_some() || value.emoji_animated
	}) {
		return Err(DecodeError);
	}
	let banner_color = color(profile.brand_color_primary)?;
	let tag_primary = color(profile.badge_color_primary.clone())?;
	let tag_secondary = color(profile.badge_color_secondary.clone())?;
	let enabled = metadata
		.features
		.iter()
		.any(|value| value == ACTIVITY_ENABLED);
	let disabled = metadata
		.features
		.iter()
		.any(|value| value == ACTIVITY_DISABLED);
	if enabled && disabled {
		return Err(DecodeError);
	}
	let settings = Settings {
		guild,
		name: profile.name,
		icon: profile.icon_hash,
		banner_color,
		traits: profile
			.traits
			.into_iter()
			.map(|value| Trait {
				label: value.label,
				emoji: value.emoji_name,
			})
			.collect(),
		description: profile.description.unwrap_or_default(),
		online_count: profile.online_count,
		member_count: profile.member_count,
		system_channel_id: metadata.system_channel_id,
		system_channel_flags: metadata.system_channel_flags,
		activity_feed: if enabled {
			Some(true)
		} else if disabled {
			Some(false)
		} else {
			None
		},
		default_message_notifications: metadata.default_message_notifications,
		afk_channel_id: metadata.afk_channel_id,
		afk_timeout: metadata.afk_timeout,
		verification_level: metadata.verification_level,
		explicit_content_filter: metadata.explicit_content_filter,
		features: metadata.features,
		premium_tier: metadata.premium_tier,
		premium_subscription_count: metadata.premium_subscription_count.unwrap_or(0).into(),
		premium_progress_bar_enabled: metadata.premium_progress_bar_enabled,
		vanity_url_code: metadata.vanity_url_code.filter(|code| !code.is_empty()),
		rules_channel_id: metadata.rules_channel_id,
		public_updates_channel_id: metadata.public_updates_channel_id,
		preferred_locale: metadata
			.preferred_locale
			.clone()
			.unwrap_or_else(default_locale),
		nsfw_level: metadata.nsfw_level,
		tag: profile.tag.unwrap_or_default(),
		tag_badge: profile.badge.unwrap_or(0),
		tag_badge_color_primary: profile
			.badge_color_primary
			.filter(|color| !color.is_empty()),
		tag_badge_color_secondary: profile
			.badge_color_secondary
			.filter(|color| !color.is_empty()),
		onboarding: None,
		safety_alerts_channel_id: metadata.safety_alerts_channel_id,
		boost_slots: vec![],
		boost_subscriptions: vec![],
		invites_disabled_until: metadata
			.incidents_data
			.as_ref()
			.and_then(|data| data.invites_disabled_until.clone())
			.filter(|stamp| !stamp.is_empty()),
		dms_disabled_until: metadata
			.incidents_data
			.as_ref()
			.and_then(|data| data.dms_disabled_until.clone())
			.filter(|stamp| !stamp.is_empty()),
		raid_detected_at: metadata
			.incidents_data
			.as_ref()
			.and_then(|data| data.raid_detected_at.clone())
			.filter(|stamp| !stamp.is_empty()),
		dm_spam_detected_at: metadata
			.incidents_data
			.as_ref()
			.and_then(|data| data.dm_spam_detected_at.clone())
			.filter(|stamp| !stamp.is_empty()),
		moderator_mfa: metadata.mfa_level > 0,
		boost_tier: metadata.premium_tier,
		boosts: metadata.premium_subscription_count.unwrap_or(0),
		progress_bar: metadata.premium_progress_bar_enabled,
		banner: metadata.banner,
		splash: metadata.splash,
		content_level: metadata
			.owner_configured_content_level
			.unwrap_or(metadata.nsfw_level)
			.min(AGE_RESTRICTED),
		updates_channel_id: metadata.public_updates_channel_id,
		safety_channel_id: metadata.safety_alerts_channel_id,
		locale: metadata.preferred_locale.unwrap_or_else(|| "en-US".into()),
		visibility: profile.visibility,
		tag_primary,
		tag_secondary,
	};
	if !settings.valid() {
		return Err(DecodeError);
	}
	Ok(settings)
}

fn color(value: Option<String>) -> Result<Option<u32>, DecodeError> {
	value
		.map(|color| {
			let hex = color.strip_prefix('#').ok_or(DecodeError)?;
			if hex.len() != 6 {
				return Err(DecodeError);
			}
			u32::from_str_radix(hex, 16).map_err(|_| DecodeError)
		})
		.transpose()
}

/// Both bodies are partial. Unknown guild flags and features come from a fresh GET.
pub fn encode_edit(edit: &Edit, latest: &Settings) -> Result<(Value, Value), DecodeError> {
	if !edit.valid() || !latest.valid() || !edit.keeps_community_requirements(latest) {
		return Err(DecodeError);
	}
	let mut profile = Map::new();
	let mut guild = Map::new();
	if let Some(name) = &edit.name {
		profile.insert("name".into(), json!(name));
	}
	match &edit.icon {
		Patch::Null => {
			profile.insert("icon".into(), Value::Null);
		}
		Patch::Value(uri) => {
			if !crate::group_actions::valid_icon_data_uri(uri) {
				return Err(DecodeError);
			}
			profile.insert("icon".into(), json!(uri));
		}
		Patch::Absent => {}
	}
	if let Some(color) = edit.banner_color {
		profile.insert("brand_color_primary".into(), json!(format!("#{color:06x}")));
	}
	if let Some(description) = &edit.description {
		profile.insert("description".into(), json!(description));
	}
	if let Some(traits) = &edit.traits {
		profile.insert("traits".into(), Value::Array(traits.iter().enumerate().map(|(position, value)| json!({"label":value.label,"emoji_name":value.emoji,"emoji_id":null,"emoji_animated":false,"position":position})).collect()));
	}
	if let Some(badge) = edit.tag_badge {
		profile.insert("badge".into(), json!(badge));
	}
	if let Some(color) = &edit.tag_badge_color_primary {
		match color {
			Some(color) => {
				profile.insert("badge_color_primary".into(), json!(color));
			}
			None => {
				profile.insert("badge_color_primary".into(), Value::Null);
			}
		}
	}
	if let Some(color) = &edit.tag_badge_color_secondary {
		match color {
			Some(color) => {
				profile.insert("badge_color_secondary".into(), json!(color));
			}
			None => {
				profile.insert("badge_color_secondary".into(), Value::Null);
			}
		}
	}
	insert_id(&mut guild, "system_channel_id", &edit.system_channel_id);
	insert_id(&mut guild, "afk_channel_id", &edit.afk_channel_id);
	if let Some(value) = edit.system_channel_flags {
		let mask = model::server_settings::SYSTEM_MESSAGE_MASK;
		guild.insert(
			"system_channel_flags".into(),
			json!((latest.system_channel_flags & !mask) | (value & mask)),
		);
	}
	if let Some(value) = edit.default_message_notifications {
		guild.insert("default_message_notifications".into(), json!(value));
	}
	if let Some(value) = edit.afk_timeout {
		guild.insert("afk_timeout".into(), json!(value));
	}
	if let Some(value) = edit.verification_level {
		guild.insert("verification_level".into(), json!(value));
	}
	if let Some(value) = edit.explicit_content_filter {
		guild.insert("explicit_content_filter".into(), json!(value));
	}
	for (key, value) in [
		("badge_color_primary", edit.tag_primary),
		("badge_color_secondary", edit.tag_secondary),
	] {
		if let Some(color) = value {
			profile.insert(key.into(), json!(format!("#{color:06x}")));
		}
	}
	if let Some(value) = edit.visibility {
		profile.insert("visibility".into(), json!(value));
	}
	if let Some(value) = &edit.tag {
		profile.insert("tag".into(), json!(value));
	}
	if let Some(value) = edit.tag_badge {
		profile.insert("badge".into(), json!(value));
	}
	insert_id(&mut guild, "rules_channel_id", &edit.rules_channel_id);
	insert_id(
		&mut guild,
		"public_updates_channel_id",
		match &edit.public_updates_channel_id {
			Patch::Absent => &edit.updates_channel_id,
			other => other,
		},
	);
	insert_id(
		&mut guild,
		"safety_alerts_channel_id",
		match &edit.safety_alerts_channel_id {
			Patch::Absent => &edit.safety_channel_id,
			other => other,
		},
	);
	if let Some(value) = edit.preferred_locale.as_ref().or(edit.locale.as_ref()) {
		guild.insert("preferred_locale".into(), json!(value));
	}
	if let Some(value) = edit.premium_progress_bar_enabled.or(edit.progress_bar) {
		guild.insert("premium_progress_bar_enabled".into(), json!(value));
	}
	for (key, art) in [("banner", &edit.banner), ("splash", &edit.splash)] {
		match art {
			Patch::Value(uri) => {
				guild.insert(key.into(), json!(uri));
			}
			Patch::Null => {
				guild.insert(key.into(), Value::Null);
			}
			Patch::Absent => {}
		}
	}
	if let Some(value) = edit.content_level {
		guild.insert("owner_configured_content_level".into(), json!(value));
	}
	// `features` replaces the whole set server-side, so every toggle is applied to the
	// latest list and the result sent back in one body.
	let toggles: [(Option<bool>, &str); 3] = [
		(edit.invites_paused, INVITES_DISABLED),
		(edit.raid_alerts_disabled, RAID_ALERTS_DISABLED),
		(edit.discoverable, DISCOVERABLE),
	];
	if edit.activity_feed.is_some()
		|| !edit.features.is_empty()
		|| toggles.iter().any(|(value, _)| value.is_some())
	{
		let mut features: Vec<&str> = latest
			.features
			.iter()
			.map(String::as_str)
			.filter(|value| {
				!(edit.activity_feed.is_some()
					&& (*value == ACTIVITY_ENABLED || *value == ACTIVITY_DISABLED))
					&& !edit.features.iter().any(|(changed, _)| changed == value)
			})
			.collect();
		if let Some(value) = edit.activity_feed {
			features.push(if value {
				ACTIVITY_ENABLED
			} else {
				ACTIVITY_DISABLED
			});
		}
		features.extend(
			TOGGLES
				.into_iter()
				.filter(|feature| edit.features.contains(&(*feature, true))),
		);
		for (value, feature) in toggles {
			let Some(enabled) = value else {
				continue;
			};
			features.retain(|known| *known != feature);
			if enabled {
				features.push(feature);
			}
		}
		guild.insert("features".into(), json!(features));
	}
	Ok((Value::Object(profile), Value::Object(guild)))
}

/// PUT body for the timed incident pauses; `None` when neither pause is being changed.
pub fn incident_actions_body(edit: &Edit) -> Option<Value> {
	if edit.invites_disabled_until.is_none() && edit.dms_disabled_until.is_none() {
		return None;
	}
	let mut body = Map::new();
	if let Some(until) = &edit.invites_disabled_until {
		body.insert(
			"invites_disabled_until".into(),
			until.as_ref().map_or(Value::Null, |stamp| json!(stamp)),
		);
	}
	if let Some(until) = &edit.dms_disabled_until {
		body.insert(
			"dms_disabled_until".into(),
			until.as_ref().map_or(Value::Null, |stamp| json!(stamp)),
		);
	}
	Some(Value::Object(body))
}
fn insert_id(body: &mut Map<String, Value>, key: &str, patch: &Patch<Id>) {
	match patch {
		Patch::Value(id) => {
			body.insert(key.into(), json!(id));
		}
		Patch::Null => {
			body.insert(key.into(), Value::Null);
		}
		Patch::Absent => {}
	}
}
/// The account's premium subscription slots (unofficial client route, as the
/// official client uses): which slots exist and whether each can be applied.
pub fn decode_boost_slots(bytes: &[u8]) -> Result<Vec<BoostSlot>, DecodeError> {
	if bytes.len() > MAX_SETTINGS_WIRE {
		return Err(DecodeError);
	}
	#[derive(Deserialize)]
	struct SlotWire {
		id: Id,
		#[serde(default)]
		subscription_id: Option<Id>,
		#[serde(default)]
		canceled: bool,
		#[serde(default)]
		cooldown_ends_at: Option<String>,
	}
	let wire: Vec<SlotWire> = crate::decode(bytes)?;
	if wire.len() > 64 {
		return Err(DecodeError);
	}
	let slots: Vec<BoostSlot> = wire
		.into_iter()
		.map(|slot| BoostSlot {
			id: slot.id,
			subscription_id: slot.subscription_id,
			canceled: slot.canceled,
			cooldown_ends_at: slot.cooldown_ends_at.filter(|stamp| !stamp.is_empty()),
		})
		.collect();
	if slots.iter().any(|slot| slot.id.0 == 0)
		|| slots.windows(2).any(|pair| pair[0].id == pair[1].id)
	{
		return Err(DecodeError);
	}
	Ok(slots)
}

/// Boost subscriptions applied to one guild: active (subscription, user) pairs.
pub fn decode_boost_subscriptions(bytes: &[u8], guild: Id) -> Result<Vec<(Id, Id)>, DecodeError> {
	if bytes.len() > MAX_SETTINGS_WIRE {
		return Err(DecodeError);
	}
	#[derive(Deserialize)]
	struct SubscriptionWire {
		id: Id,
		guild_id: Id,
		user_id: Id,
		#[serde(default)]
		ended: bool,
	}
	let wire: Vec<SubscriptionWire> = crate::decode(bytes)?;
	if wire.len() > 1024
		|| wire
			.iter()
			.any(|sub| sub.guild_id != guild || sub.id.0 == 0)
	{
		return Err(DecodeError);
	}
	Ok(wire
		.into_iter()
		.filter(|sub| !sub.ended)
		.map(|sub| (sub.id, sub.user_id))
		.collect())
}

pub fn confirm_guild(bytes: &[u8], guild: Id) -> Result<(), DecodeError> {
	#[derive(Deserialize)]
	struct Identity {
		id: Id,
	}
	let response: Identity = crate::decode(bytes)?;
	if response.id != guild {
		return Err(DecodeError);
	}
	Ok(())
}

#[derive(Deserialize)]
struct OnboardingEmoji {
	#[serde(default)]
	name: Option<String>,
}
#[derive(Deserialize)]
struct OnboardingOptionWire {
	id: Id,
	title: String,
	#[serde(default)]
	description: String,
	#[serde(default)]
	emoji: Option<OnboardingEmoji>,
	#[serde(default)]
	channel_ids: Vec<Id>,
	#[serde(default)]
	role_ids: Vec<Id>,
}
#[derive(Deserialize)]
struct OnboardingPromptWire {
	id: Id,
	title: String,
	#[serde(default)]
	single_select: bool,
	#[serde(default)]
	required: bool,
	#[serde(default)]
	in_onboarding: bool,
	#[serde(default, rename = "type")]
	kind: u8,
	#[serde(default)]
	options: Vec<OnboardingOptionWire>,
}
#[derive(Deserialize)]
struct OnboardingWire {
	#[serde(default)]
	enabled: bool,
	#[serde(default)]
	mode: u8,
	#[serde(default)]
	default_channel_ids: Vec<Id>,
	#[serde(default)]
	prompts: Vec<OnboardingPromptWire>,
}
/// Decodes the administrator onboarding object; malformed or oversized answers are rejected
/// rather than partially applied.
pub fn onboarding(bytes: &[u8]) -> Result<Onboarding, DecodeError> {
	if bytes.len() > MAX_SETTINGS_WIRE {
		return Err(DecodeError);
	}
	let wire: OnboardingWire = crate::decode(bytes)?;
	let config = Onboarding {
		enabled: wire.enabled,
		mode: wire.mode,
		default_channel_ids: wire.default_channel_ids,
		prompts: wire
			.prompts
			.into_iter()
			.map(|prompt| OnboardingPrompt {
				id: prompt.id,
				title: prompt.title,
				single_select: prompt.single_select,
				required: prompt.required,
				in_onboarding: prompt.in_onboarding,
				kind: prompt.kind,
				options: prompt
					.options
					.into_iter()
					.map(|option| OnboardingOption {
						id: option.id,
						title: option.title,
						description: option.description,
						emoji: option.emoji.and_then(|emoji| emoji.name),
						channel_ids: option.channel_ids,
						role_ids: option.role_ids,
					})
					.collect(),
			})
			.collect(),
	};
	if !config.valid() {
		return Err(DecodeError);
	}
	Ok(config)
}
/// The PUT body Discord expects; every prompt and option keeps its existing ID.
pub fn onboarding_body(config: &Onboarding) -> Result<Value, DecodeError> {
	if !config.valid() {
		return Err(DecodeError);
	}
	Ok(json!({
		"enabled": config.enabled,
		"mode": config.mode,
		"default_channel_ids": config.default_channel_ids,
		"prompts": config.prompts.iter().map(|prompt| json!({
			"id": prompt.id,
			"title": prompt.title,
			"single_select": prompt.single_select,
			"required": prompt.required,
			"in_onboarding": prompt.in_onboarding,
			"type": prompt.kind,
			"options": prompt.options.iter().map(|option| json!({
				"id": option.id,
				"title": option.title,
				"description": option.description,
				"emoji": option.emoji.as_ref().map(|name| json!({"id": null, "name": name, "animated": false})),
				"channel_ids": option.channel_ids,
				"role_ids": option.role_ids,
			})).collect::<Vec<_>>(),
		})).collect::<Vec<_>>(),
	}))
}

#[cfg(test)]
mod tests {
	use super::*;

	const GUILD: &[u8] = br#"{"id":"10","system_channel_id":null,"system_channel_flags":0,"features":["COMMUNITY"],"default_message_notifications":1,"afk_channel_id":null,"afk_timeout":300,"verification_level":2,"explicit_content_filter":2}"#;
	const PROFILE: &[u8] = br#"{"id":"10","name":"Synthetic","icon_hash":null,"description":null,"brand_color_primary":null,"traits":[],"online_count":1,"member_count":2}"#;

	#[test]
	fn safety_levels_round_trip_and_keep_community_requirements() {
		let settings = decode_settings(Id(10), GUILD, PROFILE).unwrap();
		assert_eq!(settings.verification_level, 2);
		assert_eq!(settings.explicit_content_filter, 2);
		assert!(settings.community());

		let mut draft = settings.clone();
		draft.verification_level = 4;
		let (profile, guild) = encode_edit(&Edit::between(&settings, &draft), &settings).unwrap();
		assert_eq!(profile, json!({}));
		assert_eq!(guild, json!({"verification_level": 4}));

		draft.verification_level = 0;
		assert!(encode_edit(&Edit::between(&settings, &draft), &settings).is_err());
		draft.verification_level = 1;
		draft.explicit_content_filter = 1;
		assert!(encode_edit(&Edit::between(&settings, &draft), &settings).is_err());

		let mut plain = settings.clone();
		plain.features.clear();
		draft.features.clear();
		let (_, guild) = encode_edit(&Edit::between(&plain, &draft), &plain).unwrap();
		assert_eq!(
			guild,
			json!({"verification_level": 1, "explicit_content_filter": 1})
		);
		// Turning Community on brings its required levels along and touches no other feature.
		let mut plain = plain.clone();
		plain.features = vec!["SOUNDBOARD".into()];
		let mut draft = plain.clone();
		draft.set(model::server_settings::COMMUNITY, true);
		draft.verification_level = 0;
		assert!(encode_edit(&Edit::between(&plain, &draft), &plain).is_err());
		draft.enable_community();
		let (_, guild) = encode_edit(&Edit::between(&plain, &draft), &plain).unwrap();
		assert_eq!(guild["features"], json!(["SOUNDBOARD", "COMMUNITY"]));
		assert_eq!(guild["rules_channel_id"], json!("1"));

		draft.verification_level = 5;
		assert!(!Edit::between(&plain, &draft).valid());
	}

	#[test]
	fn onboarding_round_trips_ids_and_rejects_invalid_configuration() {
		let source = br#"{"enabled":true,"mode":0,"default_channel_ids":["20"],"prompts":[{"id":"30","title":"Pick one","single_select":true,"required":true,"in_onboarding":true,"type":0,"options":[{"id":"31","title":"Games","description":"","emoji":{"name":"games"},"channel_ids":["20"],"role_ids":["40"]}]}]}"#;
		let config = onboarding(source).unwrap();
		assert_eq!(config.default_channel_ids, vec![Id(20)]);
		assert_eq!(config.prompts[0].options[0].id, Id(31));
		assert_eq!(config.prompts[0].options[0].emoji.as_deref(), Some("games"));
		let body = onboarding_body(&config).unwrap();
		assert_eq!(body["prompts"][0]["id"], json!("30"));
		assert_eq!(body["prompts"][0]["options"][0]["id"], json!("31"));
		assert_eq!(
			body["prompts"][0]["options"][0]["channel_ids"],
			json!(["20"])
		);

		// A prompt with no options and more than seven default channels are both invalid.
		assert!(
			onboarding(
				br#"{"enabled":false,"mode":0,"default_channel_ids":[],"prompts":[{"id":"30","title":"Pick one","type":0,"options":[]}]}"#
			)
			.is_err()
		);
		assert!(
			onboarding(
				br#"{"enabled":false,"mode":0,"default_channel_ids":["1","2","3","4","5","6","7","8"],"prompts":[]}"#
			)
			.is_err()
		);
		let oversized = " ".repeat(MAX_SETTINGS_WIRE + 1);
		assert!(onboarding(oversized.as_bytes()).is_err());
	}
}
