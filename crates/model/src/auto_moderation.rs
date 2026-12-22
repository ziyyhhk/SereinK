//! Bounded guild auto-moderation rules. Absent service metadata stays unknown.
use crate::Id;

/// Documented event types for an auto-moderation rule.
pub const MESSAGE_SEND: u8 = 1;
pub const MEMBER_UPDATE: u8 = 2;
/// Documented trigger types. Value 2 is not a documented trigger.
pub const KEYWORD: u8 = 1;
pub const SPAM: u8 = 3;
pub const KEYWORD_PRESET: u8 = 4;
pub const MENTION_SPAM: u8 = 5;
pub const MEMBER_PROFILE: u8 = 6;
/// Documented keyword preset types.
pub const PROFANITY: u8 = 1;
pub const SEXUAL_CONTENT: u8 = 2;
pub const SLURS: u8 = 3;
/// Documented action types.
pub const BLOCK_MESSAGE: u8 = 1;
pub const SEND_ALERT_MESSAGE: u8 = 2;
pub const TIMEOUT_MEMBER: u8 = 3;
pub const BLOCK_MEMBER_INTERACTION: u8 = 4;

pub const MAX_RULES: usize = 50;
pub const MAX_RULE_BYTES: usize = 512 * 1024;
pub const MAX_ACTIONS: usize = 4;
pub const MAX_EXEMPT_ROLES: usize = 20;
pub const MAX_EXEMPT_CHANNELS: usize = 50;
pub const MAX_KEYWORD_FILTER: usize = 1000;
pub const MAX_KEYWORD_CHARS: usize = 60;
pub const MAX_REGEX_PATTERNS: usize = 10;
pub const MAX_REGEX_CHARS: usize = 260;
pub const MAX_PRESETS: usize = 3;
/// The documented ceiling is for KEYWORD_PRESET rules; KEYWORD and
/// MEMBER_PROFILE rules accept at most 100 (see `metadata_matches_trigger`).
pub const MAX_ALLOW_LIST: usize = 1000;
pub const MAX_CUSTOM_MESSAGE_CHARS: usize = 150;
pub const MAX_MENTION_TOTAL_LIMIT: u16 = 50;
pub const MAX_TIMEOUT_SECONDS: u32 = 2_419_200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TriggerMetadata {
	pub keyword_filter: Vec<String>,
	pub regex_patterns: Vec<String>,
	pub presets: Vec<u8>,
	pub allow_list: Vec<String>,
	/// Only meaningful for `MENTION_SPAM`; `None` when the service omits it.
	pub mention_total_limit: Option<u16>,
	pub mention_raid_protection_enabled: bool,
}
impl TriggerMetadata {
	pub fn heap_bytes(&self) -> usize {
		strings_bytes(&self.keyword_filter)
			+ strings_bytes(&self.regex_patterns)
			+ self.presets.capacity() * size_of::<u8>()
			+ strings_bytes(&self.allow_list)
	}
	pub fn valid(&self) -> bool {
		self.heap_bytes() <= MAX_RULE_BYTES
			&& self.keyword_filter.len() <= MAX_KEYWORD_FILTER
			&& self.keyword_filter.iter().all(|value| valid_keyword(value))
			&& self.regex_patterns.len() <= MAX_REGEX_PATTERNS
			&& self.regex_patterns.iter().all(|value| valid_regex(value))
			&& self.presets.len() <= MAX_PRESETS
			&& self.presets.iter().enumerate().all(|(index, preset)| {
				matches!(*preset, PROFANITY | SEXUAL_CONTENT | SLURS)
					&& !self.presets[..index].contains(preset)
			})
			&& self.allow_list.len() <= MAX_ALLOW_LIST
			&& self.allow_list.iter().all(|value| valid_keyword(value))
			&& self
				.mention_total_limit
				.is_none_or(|value| (1..=MAX_MENTION_TOTAL_LIMIT).contains(&value))
	}
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RuleAction {
	pub kind: u8,
	pub channel_id: Option<Id>,
	pub duration_seconds: Option<u32>,
	pub custom_message: Option<String>,
}
impl RuleAction {
	pub fn heap_bytes(&self) -> usize {
		self.custom_message.as_ref().map_or(0, String::capacity)
	}
	pub fn valid(&self) -> bool {
		self.custom_message
			.as_ref()
			.is_none_or(|value| !value.is_empty() && text(value, MAX_CUSTOM_MESSAGE_CHARS, false))
			&& match self.kind {
				BLOCK_MESSAGE => self.channel_id.is_none() && self.duration_seconds.is_none(),
				SEND_ALERT_MESSAGE => {
					self.channel_id.is_some_and(|id| id.0 != 0)
						&& self.duration_seconds.is_none()
						&& self.custom_message.is_none()
				}
				TIMEOUT_MEMBER => {
					self.channel_id.is_none()
						&& self.custom_message.is_none()
						&& self
							.duration_seconds
							.is_some_and(|value| (1..=MAX_TIMEOUT_SECONDS).contains(&value))
				}
				BLOCK_MEMBER_INTERACTION => {
					self.channel_id.is_none()
						&& self.duration_seconds.is_none()
						&& self.custom_message.is_none()
				}
				_ => false,
			}
	}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
	pub id: Id,
	pub guild: Id,
	pub name: String,
	pub creator_id: Id,
	pub event_type: u8,
	pub trigger_type: u8,
	pub trigger_metadata: TriggerMetadata,
	pub actions: Vec<RuleAction>,
	pub enabled: bool,
	pub exempt_roles: Vec<Id>,
	pub exempt_channels: Vec<Id>,
}
impl Rule {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.trigger_metadata.heap_bytes()
			+ actions_bytes(&self.actions)
			+ ids_bytes(&self.exempt_roles)
			+ ids_bytes(&self.exempt_channels)
	}
	pub fn valid(&self) -> bool {
		self.id.0 != 0
			&& self.guild.0 != 0
			&& self.creator_id.0 != 0
			&& self.heap_bytes() <= MAX_RULE_BYTES
			&& valid_name(&self.name)
			&& valid_common(
				self.event_type,
				self.trigger_type,
				&self.trigger_metadata,
				&self.actions,
				&self.exempt_roles,
				&self.exempt_channels,
			)
	}
}

/// Parameters for creating one auto-moderation rule. The server assigns
/// `id`, `guild` and `creator_id`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewRule {
	pub name: String,
	pub event_type: u8,
	pub trigger_type: u8,
	pub trigger_metadata: TriggerMetadata,
	pub actions: Vec<RuleAction>,
	pub enabled: bool,
	pub exempt_roles: Vec<Id>,
	pub exempt_channels: Vec<Id>,
}
impl NewRule {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.trigger_metadata.heap_bytes()
			+ actions_bytes(&self.actions)
			+ ids_bytes(&self.exempt_roles)
			+ ids_bytes(&self.exempt_channels)
	}
	pub fn valid(&self) -> bool {
		self.heap_bytes() <= MAX_RULE_BYTES
			&& valid_name(&self.name)
			&& valid_common(
				self.event_type,
				self.trigger_type,
				&self.trigger_metadata,
				&self.actions,
				&self.exempt_roles,
				&self.exempt_channels,
			)
	}
}

/// Fields a modification may set. `trigger_type` is not editable, matching
/// the documented modify params; `None` leaves a field unchanged, and an
/// empty list clears `exempt_roles`/`exempt_channels`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
	pub name: Option<String>,
	pub event_type: Option<u8>,
	pub trigger_metadata: Option<TriggerMetadata>,
	pub actions: Option<Vec<RuleAction>>,
	pub enabled: Option<bool>,
	pub exempt_roles: Option<Vec<Id>>,
	pub exempt_channels: Option<Vec<Id>>,
}
impl Edit {
	pub fn heap_bytes(&self) -> usize {
		self.name.as_ref().map_or(0, String::capacity)
			+ self
				.trigger_metadata
				.as_ref()
				.map_or(0, TriggerMetadata::heap_bytes)
			+ self.actions.as_ref().map_or(0, actions_bytes)
			+ self.exempt_roles.as_ref().map_or(0, ids_bytes)
			+ self.exempt_channels.as_ref().map_or(0, ids_bytes)
	}
	pub fn is_empty(&self) -> bool {
		self == &Self::default()
	}
	pub fn valid(&self) -> bool {
		self.heap_bytes() <= MAX_RULE_BYTES
			&& self
				.name
				.as_ref()
				.is_none_or(|value| value.capacity() <= 400 && valid_name(value))
			&& self
				.event_type
				.is_none_or(|value| matches!(value, MESSAGE_SEND | MEMBER_UPDATE))
			&& self
				.trigger_metadata
				.as_ref()
				.is_none_or(TriggerMetadata::valid)
			&& self.actions.as_ref().is_none_or(|actions| {
				(1..=MAX_ACTIONS).contains(&actions.len()) && actions.iter().all(RuleAction::valid)
			})
			&& self
				.exempt_roles
				.as_ref()
				.is_none_or(|values| valid_ids(values, MAX_EXEMPT_ROLES))
			&& self
				.exempt_channels
				.as_ref()
				.is_none_or(|values| valid_ids(values, MAX_EXEMPT_CHANNELS))
	}
	/// Apply this edit to a known rule. Cross-field trigger rules are
	/// rechecked by [`Rule::valid`] on the merged result, not here.
	pub fn apply(&self, rule: &mut Rule) {
		if let Some(value) = &self.name {
			rule.name.clone_from(value);
		}
		if let Some(value) = self.event_type {
			rule.event_type = value;
		}
		if let Some(value) = &self.trigger_metadata {
			rule.trigger_metadata.clone_from(value);
		}
		if let Some(value) = &self.actions {
			rule.actions.clone_from(value);
		}
		if let Some(value) = self.enabled {
			rule.enabled = value;
		}
		if let Some(value) = &self.exempt_roles {
			rule.exempt_roles.clone_from(value);
		}
		if let Some(value) = &self.exempt_channels {
			rule.exempt_channels.clone_from(value);
		}
	}
}

fn valid_common(
	event_type: u8,
	trigger_type: u8,
	metadata: &TriggerMetadata,
	actions: &[RuleAction],
	exempt_roles: &[Id],
	exempt_channels: &[Id],
) -> bool {
	metadata.valid()
		&& event_matches_trigger(event_type, trigger_type)
		&& metadata_matches_trigger(trigger_type, metadata)
		&& (1..=MAX_ACTIONS).contains(&actions.len())
		&& actions.iter().all(RuleAction::valid)
		&& actions.iter().all(|action| {
			action.kind != TIMEOUT_MEMBER || matches!(trigger_type, KEYWORD | MENTION_SPAM)
		})
		&& valid_ids(exempt_roles, MAX_EXEMPT_ROLES)
		&& valid_ids(exempt_channels, MAX_EXEMPT_CHANNELS)
}
fn event_matches_trigger(event_type: u8, trigger_type: u8) -> bool {
	matches!(
		(event_type, trigger_type),
		(MESSAGE_SEND, KEYWORD | SPAM | KEYWORD_PRESET | MENTION_SPAM)
			| (MEMBER_UPDATE, MEMBER_PROFILE)
	)
}
fn metadata_matches_trigger(trigger_type: u8, metadata: &TriggerMetadata) -> bool {
	let empty_metadata = metadata.keyword_filter.is_empty()
		&& metadata.regex_patterns.is_empty()
		&& metadata.presets.is_empty()
		&& metadata.mention_total_limit.is_none()
		&& !metadata.mention_raid_protection_enabled;
	match trigger_type {
		KEYWORD | MEMBER_PROFILE => {
			(!metadata.keyword_filter.is_empty() || !metadata.regex_patterns.is_empty())
				&& metadata.allow_list.len() <= 100
				&& metadata.presets.is_empty()
				&& metadata.mention_total_limit.is_none()
				&& !metadata.mention_raid_protection_enabled
		}
		KEYWORD_PRESET => {
			!metadata.presets.is_empty()
				&& metadata.keyword_filter.is_empty()
				&& metadata.regex_patterns.is_empty()
				&& metadata.mention_total_limit.is_none()
				&& !metadata.mention_raid_protection_enabled
		}
		SPAM => empty_metadata && metadata.allow_list.is_empty(),
		MENTION_SPAM => {
			metadata.mention_total_limit.is_some()
				&& metadata.keyword_filter.is_empty()
				&& metadata.regex_patterns.is_empty()
				&& metadata.presets.is_empty()
				&& metadata.allow_list.is_empty()
		}
		_ => false,
	}
}
fn valid_ids(values: &[Id], max: usize) -> bool {
	values.len() <= max
		&& values
			.iter()
			.enumerate()
			.all(|(index, id)| id.0 != 0 && !values[..index].contains(id))
}
fn actions_bytes(actions: &Vec<RuleAction>) -> usize {
	actions.capacity() * size_of::<RuleAction>()
		+ actions.iter().map(RuleAction::heap_bytes).sum::<usize>()
}
fn ids_bytes(values: &Vec<Id>) -> usize {
	values.capacity() * size_of::<Id>()
}
fn strings_bytes(values: &Vec<String>) -> usize {
	values.capacity() * size_of::<String>() + values.iter().map(String::capacity).sum::<usize>()
}
fn text(value: &str, max: usize, multiline: bool) -> bool {
	value.len() <= max * 4
		&& value.chars().count() <= max
		&& value
			.chars()
			.all(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\r' | '\t')))
}
fn valid_name(value: &str) -> bool {
	!value.trim().is_empty() && text(value, 100, false)
}
fn valid_keyword(value: &str) -> bool {
	!value.trim().is_empty() && text(value, MAX_KEYWORD_CHARS, false)
}
fn valid_regex(value: &str) -> bool {
	!value.trim().is_empty() && text(value, MAX_REGEX_CHARS, false)
}
