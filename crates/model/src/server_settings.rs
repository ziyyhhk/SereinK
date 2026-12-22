//! One bounded, service-authoritative server settings snapshot.
use crate::{Id, Patch};

pub const MAX_SETTINGS_BYTES: usize = 32 * 1024;
pub const MAX_ICON_DATA_URI: usize = 22 + 4 * (256_usize * 1024).div_ceil(3);
pub const SYSTEM_MESSAGE_MASK: u64 = 0b1111;
pub const ACTIVITY_ENABLED: &str = "ACTIVITY_FEED_ENABLED_BY_USER";
pub const ACTIVITY_DISABLED: &str = "ACTIVITY_FEED_DISABLED_BY_USER";
/// Guild feature set while invites are paused indefinitely (Safety Setup toggle).
pub const INVITES_DISABLED: &str = "INVITES_DISABLED";
/// Guild feature set while join-raid alerts are off.
pub const RAID_ALERTS_DISABLED: &str = "RAID_ALERTS_DISABLED";
/// Guild feature set while the server is listed in Discord's public directory.
pub const DISCOVERABLE: &str = "DISCOVERABLE";
/// Guild feature unlocking server tags (assigned through the profile endpoint).
pub const GUILD_TAGS: &str = "GUILD_TAGS";
/// Highest badge index the profile endpoint accepts for a server tag.
pub const MAX_TAG_BADGE: u8 = 30;
/// Longest safety/incident ISO-8601 timestamp this client stores.
pub const MAX_INCIDENT_STAMP: usize = 64;
/// Community servers must keep a verification level of at least low and scan every member.
pub const COMMUNITY: &str = "COMMUNITY";
/// Members page in the channel list, for servers that are not Community servers.
pub const MEMBER_LIST: &str = crate::server_admin::MEMBER_CHANNEL_FEATURE;
pub const PRUNE_REQUIRES_ADMIN: &str = "PRUNE_REQUIRES_ADMIN";
/// Activity alerts are opt-in on ordinary servers and opt-out on Community servers.
pub const RAID_ALERTS: &str = "NON_COMMUNITY_RAID_ALERTS";
pub const RAID_ALERTS_OFF: &str = "RAID_ALERTS_DISABLED";
/// Features the settings pages may turn on and off; every other one is left alone.
pub const TOGGLES: [&str; 5] = [
	COMMUNITY,
	MEMBER_LIST,
	PRUNE_REQUIRES_ADMIN,
	RAID_ALERTS,
	RAID_ALERTS_OFF,
];
/// Sent instead of a channel to have the service create the rules or updates channel.
pub const CREATE_CHANNEL: Id = Id(1);
/// `owner_configured_content_level` of an age-restricted server.
pub const AGE_RESTRICTED: u8 = 3;
/// Guild profile visibility: anyone, or members and invited people only.
pub const PROFILE_PUBLIC: u8 = 1;
pub const PROFILE_PRIVATE: u8 = 2;
/// Largest encoded banner or invite background, before base64.
pub const MAX_ART_BYTES: usize = 1024 * 1024;
pub const MAX_ART_DATA_URI: usize = 24 + 4 * MAX_ART_BYTES.div_ceil(3);
/// Highest documented guild verification level ("very high": verified phone).
pub const MAX_VERIFICATION_LEVEL: u8 = 4;
/// Highest documented explicit content filter level ("all members").
pub const MAX_CONTENT_FILTER: u8 = 2;

pub const MAX_ONBOARDING_PROMPTS: usize = 10;
pub const MAX_ONBOARDING_OPTIONS: usize = 20;
pub const MAX_ONBOARDING_DEFAULT_CHANNELS: usize = 7;
/// Channels one onboarding option may grant; larger than the default set because several
/// channels can be grouped behind one answer.
pub const MAX_ONBOARDING_OPTION_CHANNELS: usize = 50;
pub const MAX_ONBOARDING_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trait {
	pub label: String,
	pub emoji: Option<String>,
}

/// One server-onboarding answer option. Discord hands these back with the prompt; the
/// editor keeps the IDs so an update never renumbers existing options.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnboardingOption {
	pub id: Id,
	pub title: String,
	pub description: String,
	pub emoji: Option<String>,
	pub channel_ids: Vec<Id>,
	pub role_ids: Vec<Id>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnboardingPrompt {
	pub id: Id,
	pub title: String,
	pub single_select: bool,
	pub required: bool,
	pub in_onboarding: bool,
	/// Wire prompt type: 0 multiple choice, 1 dropdown.
	pub kind: u8,
	pub options: Vec<OnboardingOption>,
}
/// The server's onboarding configuration as an administrator sees it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Onboarding {
	pub enabled: bool,
	/// 0 default, 1 advanced.
	pub mode: u8,
	pub default_channel_ids: Vec<Id>,
	pub prompts: Vec<OnboardingPrompt>,
}
impl Onboarding {
	pub fn bytes(&self) -> usize {
		size_of::<Self>()
			+ self.default_channel_ids.capacity() * size_of::<Id>()
			+ self.prompts.capacity() * size_of::<OnboardingPrompt>()
			+ self
				.prompts
				.iter()
				.map(|prompt| {
					size_of::<OnboardingPrompt>()
						+ prompt.title.capacity()
						+ prompt.options.capacity() * size_of::<OnboardingOption>()
						+ prompt
							.options
							.iter()
							.map(|option| {
								size_of::<OnboardingOption>()
									+ option.title.capacity()
									+ option.description.capacity()
									+ option.emoji.as_ref().map_or(0, String::capacity)
									+ option.channel_ids.capacity() * size_of::<Id>()
									+ option.role_ids.capacity() * size_of::<Id>()
							})
							.sum::<usize>()
				})
				.sum::<usize>()
	}
	pub fn valid(&self) -> bool {
		self.mode <= 1
			&& self.default_channel_ids.len() <= MAX_ONBOARDING_DEFAULT_CHANNELS
			&& self.default_channel_ids.iter().all(|id| id.0 != 0)
			&& self.prompts.len() <= MAX_ONBOARDING_PROMPTS
			&& self.prompts.iter().all(|prompt| {
				prompt.id.0 != 0
					&& prompt.kind <= 1
					&& !prompt.title.trim().is_empty()
					&& text(&prompt.title, 120, false)
					&& !prompt.options.is_empty()
					&& prompt.options.len() <= MAX_ONBOARDING_OPTIONS
					&& prompt.options.iter().all(|option| {
						option.id.0 != 0
							&& !option.title.trim().is_empty()
							&& text(&option.title, 150, false)
							&& text(&option.description, 150, true)
							&& option
								.emoji
								.as_ref()
								.is_none_or(|emoji| !emoji.is_empty() && text(emoji, 64, false))
							&& option.channel_ids.len() <= MAX_ONBOARDING_OPTION_CHANNELS
							&& option.channel_ids.iter().all(|id| id.0 != 0)
							&& option.role_ids.len() <= 50
							&& option.role_ids.iter().all(|id| id.0 != 0)
					})
			})
			&& self.bytes() <= MAX_ONBOARDING_BYTES
	}
}
impl Trait {
	pub fn valid(&self) -> bool {
		!self.label.trim().is_empty()
			&& text(&self.label, 100, false)
			&& self
				.emoji
				.as_ref()
				.is_none_or(|emoji| !emoji.is_empty() && text(emoji, 32, false))
	}
}

/// One premium subscription slot that can be applied to a server as a boost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoostSlot {
	pub id: Id,
	pub subscription_id: Option<Id>,
	pub canceled: bool,
	pub cooldown_ends_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
	pub guild: Id,
	pub name: String,
	pub icon: Option<String>,
	pub banner_color: Option<u32>,
	pub traits: Vec<Trait>,
	pub description: String,
	pub online_count: Option<u64>,
	pub member_count: Option<u64>,
	pub system_channel_id: Option<Id>,
	pub system_channel_flags: u64,
	pub activity_feed: Option<bool>,
	pub default_message_notifications: u8,
	pub afk_channel_id: Option<Id>,
	pub afk_timeout: u32,
	pub verification_level: u8,
	pub explicit_content_filter: u8,
	pub features: Vec<String>,
	pub premium_tier: u8,
	pub premium_subscription_count: u64,
	pub premium_progress_bar_enabled: bool,
	pub vanity_url_code: Option<String>,
	pub rules_channel_id: Option<Id>,
	pub public_updates_channel_id: Option<Id>,
	pub preferred_locale: String,
	pub nsfw_level: u8,
	pub tag_badge_color_primary: Option<String>,
	pub tag_badge_color_secondary: Option<String>,
	pub onboarding: Option<Onboarding>,
	/// Channel receiving safety alerts (Community servers); editable by managers.
	pub safety_alerts_channel_id: Option<Id>,
	/// The account's premium subscription slots (apply/unboost), as last reported.
	pub boost_slots: Vec<BoostSlot>,
	/// Boost subscriptions currently applied to this guild: (subscription, user).
	pub boost_subscriptions: Vec<(Id, Id)>,
	/// Timed incident pauses from `incidents_data` on the guild object (ISO-8601).
	pub invites_disabled_until: Option<String>,
	pub dms_disabled_until: Option<String>,
	pub raid_detected_at: Option<String>,
	pub dm_spam_detected_at: Option<String>,
	pub moderator_mfa: bool,
	pub boost_tier: u8,
	pub boosts: u32,
	pub progress_bar: bool,
	pub banner: Option<String>,
	pub splash: Option<String>,
	pub content_level: u8,
	pub updates_channel_id: Option<Id>,
	pub safety_channel_id: Option<Id>,
	pub locale: String,
	pub visibility: Option<u8>,
	pub tag: String,
	pub tag_badge: u8,
	pub tag_primary: Option<u32>,
	pub tag_secondary: Option<u32>,
}
impl Default for Settings {
	fn default() -> Self {
		Self {
			guild: Id(0),
			name: String::new(),
			icon: None,
			banner_color: None,
			traits: vec![],
			description: String::new(),
			online_count: None,
			member_count: None,
			system_channel_id: None,
			system_channel_flags: 0,
			activity_feed: None,
			default_message_notifications: 0,
			afk_channel_id: None,
			afk_timeout: 300,
			verification_level: 0,
			explicit_content_filter: 0,
			features: vec![],
			premium_tier: 0,
			premium_subscription_count: 0,
			premium_progress_bar_enabled: false,
			vanity_url_code: None,
			rules_channel_id: None,
			public_updates_channel_id: None,
			preferred_locale: "en-US".into(),
			nsfw_level: 0,
			tag_badge_color_primary: None,
			tag_badge_color_secondary: None,
			onboarding: None,
			safety_alerts_channel_id: None,
			boost_slots: vec![],
			boost_subscriptions: vec![],
			invites_disabled_until: None,
			dms_disabled_until: None,
			raid_detected_at: None,
			dm_spam_detected_at: None,
			moderator_mfa: false,
			boost_tier: 0,
			boosts: 0,
			progress_bar: false,
			banner: None,
			splash: None,
			content_level: 0,
			updates_channel_id: None,
			safety_channel_id: None,
			locale: "en-US".into(),
			visibility: None,
			tag: String::new(),
			tag_badge: 0,
			tag_primary: None,
			tag_secondary: None,
		}
	}
}
impl Settings {
	pub fn heap_bytes(&self) -> usize {
		self.name.capacity()
			+ self.icon.as_ref().map_or(0, String::capacity)
			+ self.description.capacity()
			+ trait_bytes(&self.traits)
			+ self.features.capacity() * size_of::<String>()
			+ self.features.iter().map(String::capacity).sum::<usize>()
			+ self.vanity_url_code.as_ref().map_or(0, String::capacity)
			+ self.preferred_locale.capacity()
			+ self.tag.capacity()
			+ self
				.tag_badge_color_primary
				.as_ref()
				.map_or(0, String::capacity)
			+ self
				.tag_badge_color_secondary
				.as_ref()
				.map_or(0, String::capacity)
			+ self.onboarding.as_ref().map_or(0, Onboarding::bytes)
			+ self
				.invites_disabled_until
				.as_ref()
				.map_or(0, String::capacity)
			+ self.dms_disabled_until.as_ref().map_or(0, String::capacity)
			+ self.raid_detected_at.as_ref().map_or(0, String::capacity)
			+ self
				.dm_spam_detected_at
				.as_ref()
				.map_or(0, String::capacity)
			+ self.boost_slots.capacity() * size_of::<BoostSlot>()
			+ self
				.boost_slots
				.iter()
				.map(|slot| slot.cooldown_ends_at.as_ref().map_or(0, String::capacity))
				.sum::<usize>()
			+ self.boost_subscriptions.capacity() * size_of::<(Id, Id)>()
			+ [&self.banner, &self.splash]
				.into_iter()
				.flatten()
				.map(String::capacity)
				.sum::<usize>()
			+ self.locale.capacity()
	}
	pub fn has(&self, feature: &str) -> bool {
		self.features.iter().any(|value| value == feature)
	}
	pub fn set(&mut self, feature: &str, enabled: bool) {
		if self.has(feature) != enabled {
			if enabled {
				self.features.push(feature.into());
			} else {
				self.features.retain(|value| value != feature);
			}
		}
	}
	/// Alerts for unusual join and DM activity; which feature says so depends on Community.
	pub fn activity_alerts(&self) -> bool {
		if self.community() {
			!self.has(RAID_ALERTS_OFF)
		} else {
			self.has(RAID_ALERTS)
		}
	}
	pub fn set_activity_alerts(&mut self, enabled: bool) {
		if self.community() {
			self.set(RAID_ALERTS_OFF, !enabled);
		} else {
			self.set(RAID_ALERTS, enabled);
		}
	}
	/// Turns the draft into a Community server with the service's minimum moderation settings.
	pub fn enable_community(&mut self) {
		self.set(COMMUNITY, true);
		self.verification_level = self.verification_level.max(1);
		self.explicit_content_filter = MAX_CONTENT_FILTER;
		self.default_message_notifications = 1;
		self.rules_channel_id.get_or_insert(CREATE_CHANNEL);
		self.updates_channel_id.get_or_insert(CREATE_CHANNEL);
	}
	pub fn community(&self) -> bool {
		self.has(COMMUNITY)
	}
	pub fn valid(&self) -> bool {
		self.guild.0 != 0
			&& self.heap_bytes() <= MAX_SETTINGS_BYTES
			&& valid_name(&self.name)
			&& text(&self.description, 300, true)
			&& self
				.icon
				.as_ref()
				.is_none_or(|hash| crate::valid_avatar_hash(hash))
			&& self.banner_color.is_none_or(|color| color <= 0xff_ffff)
			&& self.traits.len() <= 5
			&& self.traits.iter().all(Trait::valid)
			&& self.default_message_notifications <= 1
			&& valid_timeout(self.afk_timeout)
			&& self.verification_level <= MAX_VERIFICATION_LEVEL
			&& self.explicit_content_filter <= MAX_CONTENT_FILTER
			&& self.premium_tier <= 3
			&& self.premium_subscription_count <= 1_000_000
			&& self.vanity_url_code.as_ref().is_none_or(|code| {
				!code.is_empty()
					&& code.len() <= 32
					&& code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
			})
			&& self.rules_channel_id.is_none_or(|id| id.0 != 0)
			&& self.public_updates_channel_id.is_none_or(|id| id.0 != 0)
			&& valid_locale(&self.preferred_locale)
			&& self.nsfw_level <= 3
			&& self.tag_badge <= MAX_TAG_BADGE
			&& self
				.tag_badge_color_primary
				.as_ref()
				.is_none_or(|color| valid_hex_color(color))
			&& self
				.tag_badge_color_secondary
				.as_ref()
				.is_none_or(|color| valid_hex_color(color))
			&& self.safety_alerts_channel_id.is_none_or(|id| id.0 != 0)
			&& self.boost_slots.len() <= 64
			&& self.boost_slots.iter().all(|slot| {
				slot.id.0 != 0
					&& slot.subscription_id.is_none_or(|id| id.0 != 0)
					&& slot
						.cooldown_ends_at
						.as_ref()
						.is_none_or(|stamp| valid_stamp(stamp))
			})
			&& self.boost_subscriptions.len() <= 1024
			&& self
				.boost_subscriptions
				.iter()
				.all(|(subscription, user)| subscription.0 != 0 && user.0 != 0)
			&& self
				.invites_disabled_until
				.as_ref()
				.is_none_or(|stamp| valid_stamp(stamp))
			&& self
				.dms_disabled_until
				.as_ref()
				.is_none_or(|stamp| valid_stamp(stamp))
			&& self
				.raid_detected_at
				.as_ref()
				.is_none_or(|stamp| valid_stamp(stamp))
			&& self
				.dm_spam_detected_at
				.as_ref()
				.is_none_or(|stamp| valid_stamp(stamp))
			&& self.onboarding.as_ref().is_none_or(Onboarding::valid)
			&& self.system_channel_id.is_none_or(|id| id.0 != 0)
			&& self.afk_channel_id.is_none_or(|id| id.0 != 0)
			&& [&self.banner, &self.splash]
				.into_iter()
				.flatten()
				.all(|hash| crate::valid_avatar_hash(hash))
			&& self.boost_tier <= 3
			&& self.content_level <= AGE_RESTRICTED
			&& valid_locale(&self.locale)
			&& text(&self.tag, 4, false)
			&& [self.tag_primary, self.tag_secondary]
				.into_iter()
				.flatten()
				.all(|color| color <= 0xff_ffff)
			&& self.features.len() <= 256
			&& self.features.iter().all(|feature| {
				!feature.is_empty()
					&& feature.len() <= 128
					&& feature
						.bytes()
						.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
			})
	}
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
	pub name: Option<String>,
	pub icon: Patch<String>,
	pub banner_color: Option<u32>,
	pub traits: Option<Vec<Trait>>,
	pub description: Option<String>,
	pub system_channel_id: Patch<Id>,
	pub system_channel_flags: Option<u64>,
	pub activity_feed: Option<bool>,
	pub default_message_notifications: Option<u8>,
	pub afk_channel_id: Patch<Id>,
	pub afk_timeout: Option<u32>,
	pub verification_level: Option<u8>,
	pub explicit_content_filter: Option<u8>,
	pub rules_channel_id: Patch<Id>,
	pub public_updates_channel_id: Patch<Id>,
	pub preferred_locale: Option<String>,
	pub premium_progress_bar_enabled: Option<bool>,
	pub onboarding: Option<Onboarding>,
	pub safety_alerts_channel_id: Patch<Id>,
	/// Desired `INVITES_DISABLED` feature state (indefinite invite pause).
	pub invites_paused: Option<bool>,
	/// Desired `RAID_ALERTS_DISABLED` feature state.
	pub raid_alerts_disabled: Option<bool>,
	/// Desired `DISCOVERABLE` feature state (public directory listing).
	pub discoverable: Option<bool>,
	/// Timed incident pauses: outer `None` untouched, inner `None` cancels.
	pub invites_disabled_until: Option<Option<String>>,
	pub dms_disabled_until: Option<Option<String>>,
	/// Claimed vanity code (non-empty); sent to the dedicated vanity route.
	pub vanity_url_code: Option<String>,
	pub tag_badge_color_primary: Option<Option<String>>,
	pub tag_badge_color_secondary: Option<Option<String>>,
	/// Subscription slots to apply to this server as boosts.
	pub apply_boost_slots: Vec<Id>,
	/// Boost subscriptions to remove from this server.
	pub remove_boosts: Vec<Id>,
	/// Changed [`TOGGLES`], applied to a fresh feature list when saving.
	pub features: Vec<(&'static str, bool)>,
	pub progress_bar: Option<bool>,
	pub banner: Patch<String>,
	pub splash: Patch<String>,
	pub content_level: Option<u8>,
	pub updates_channel_id: Patch<Id>,
	pub safety_channel_id: Patch<Id>,
	pub locale: Option<String>,
	pub visibility: Option<u8>,
	pub tag: Option<String>,
	pub tag_badge: Option<u8>,
	pub tag_primary: Option<u32>,
	pub tag_secondary: Option<u32>,
}
impl Edit {
	pub fn between(before: &Settings, after: &Settings) -> Self {
		Self {
			name: (before.name != after.name).then(|| after.name.clone()),
			icon: removed(&before.icon, &after.icon),
			banner_color: (before.banner_color != after.banner_color)
				.then_some(after.banner_color)
				.flatten(),
			traits: (before.traits != after.traits).then(|| after.traits.clone()),
			description: (before.description != after.description)
				.then(|| after.description.clone()),
			system_channel_id: changed_id(before.system_channel_id, after.system_channel_id),
			system_channel_flags: (before.system_channel_flags != after.system_channel_flags)
				.then_some(after.system_channel_flags),
			activity_feed: (before.activity_feed != after.activity_feed)
				.then_some(after.activity_feed)
				.flatten(),
			default_message_notifications: (before.default_message_notifications
				!= after.default_message_notifications)
				.then_some(after.default_message_notifications),
			afk_channel_id: changed_id(before.afk_channel_id, after.afk_channel_id),
			afk_timeout: (before.afk_timeout != after.afk_timeout).then_some(after.afk_timeout),
			verification_level: (before.verification_level != after.verification_level)
				.then_some(after.verification_level),
			explicit_content_filter: (before.explicit_content_filter
				!= after.explicit_content_filter)
				.then_some(after.explicit_content_filter),
			rules_channel_id: changed_id(before.rules_channel_id, after.rules_channel_id),
			public_updates_channel_id: changed_id(
				before.public_updates_channel_id,
				after.public_updates_channel_id,
			),
			preferred_locale: (before.preferred_locale != after.preferred_locale)
				.then(|| after.preferred_locale.clone()),
			premium_progress_bar_enabled: (before.premium_progress_bar_enabled
				!= after.premium_progress_bar_enabled)
				.then_some(after.premium_progress_bar_enabled),
			onboarding: if before.onboarding != after.onboarding {
				after.onboarding.clone()
			} else {
				None
			},
			safety_alerts_channel_id: changed_id(
				before.safety_alerts_channel_id,
				after.safety_alerts_channel_id,
			),
			invites_paused: feature_toggle(before, after, INVITES_DISABLED),
			raid_alerts_disabled: feature_toggle(before, after, RAID_ALERTS_DISABLED),
			discoverable: feature_toggle(before, after, DISCOVERABLE),
			invites_disabled_until: changed_stamp(
				&before.invites_disabled_until,
				&after.invites_disabled_until,
			),
			dms_disabled_until: changed_stamp(
				&before.dms_disabled_until,
				&after.dms_disabled_until,
			),
			vanity_url_code: (before.vanity_url_code != after.vanity_url_code)
				.then(|| after.vanity_url_code.clone())
				.flatten(),
			tag_badge_color_primary: (before.tag_badge_color_primary
				!= after.tag_badge_color_primary)
				.then(|| after.tag_badge_color_primary.clone()),
			tag_badge_color_secondary: (before.tag_badge_color_secondary
				!= after.tag_badge_color_secondary)
				.then(|| after.tag_badge_color_secondary.clone()),
			apply_boost_slots: vec![],
			remove_boosts: vec![],
			features: TOGGLES
				.into_iter()
				.filter(|feature| before.has(feature) != after.has(feature))
				.map(|feature| (feature, after.has(feature)))
				.collect(),
			progress_bar: (before.progress_bar != after.progress_bar).then_some(after.progress_bar),
			banner: removed(&before.banner, &after.banner),
			splash: removed(&before.splash, &after.splash),
			content_level: (before.content_level != after.content_level)
				.then_some(after.content_level),
			updates_channel_id: changed_id(before.updates_channel_id, after.updates_channel_id),
			safety_channel_id: changed_id(before.safety_channel_id, after.safety_channel_id),
			locale: (before.locale != after.locale).then(|| after.locale.clone()),
			visibility: (before.visibility != after.visibility)
				.then_some(after.visibility)
				.flatten(),
			tag: (before.tag != after.tag).then(|| after.tag.clone()),
			tag_badge: (before.tag_badge != after.tag_badge).then_some(after.tag_badge),
			tag_primary: (before.tag_primary != after.tag_primary)
				.then_some(after.tag_primary)
				.flatten(),
			tag_secondary: (before.tag_secondary != after.tag_secondary)
				.then_some(after.tag_secondary)
				.flatten(),
		}
	}
	pub fn is_empty(&self) -> bool {
		self == &Self::default()
	}
	pub fn valid(&self) -> bool {
		self.name
			.as_ref()
			.is_none_or(|name| name.capacity() <= 400 && valid_name(name))
			&& self
				.description
				.as_ref()
				.is_none_or(|value| value.capacity() <= 1200 && text(value, 300, true))
			&& self.banner_color.is_none_or(|value| value <= 0xff_ffff)
			&& self.traits.as_ref().is_none_or(|values| {
				values.len() <= 5 && trait_bytes(values) <= 4096 && values.iter().all(Trait::valid)
			})
			&& self
				.default_message_notifications
				.is_none_or(|value| value <= 1)
			&& self.afk_timeout.is_none_or(valid_timeout)
			&& self
				.verification_level
				.is_none_or(|value| value <= MAX_VERIFICATION_LEVEL)
			&& self
				.explicit_content_filter
				.is_none_or(|value| value <= MAX_CONTENT_FILTER)
			&& !matches!(self.public_updates_channel_id, Patch::Value(Id(0)))
			&& self
				.preferred_locale
				.as_ref()
				.is_none_or(|value| valid_locale(value))
			&& self.onboarding.as_ref().is_none_or(Onboarding::valid)
			&& !matches!(self.safety_alerts_channel_id, Patch::Value(Id(0)))
			&& self
				.invites_disabled_until
				.as_ref()
				.is_none_or(|stamp| stamp.as_ref().is_none_or(|value| valid_stamp(value)))
			&& self
				.dms_disabled_until
				.as_ref()
				.is_none_or(|stamp| stamp.as_ref().is_none_or(|value| valid_stamp(value)))
			&& self.vanity_url_code.as_ref().is_none_or(|code| {
				!code.is_empty()
					&& code.len() <= 32
					&& code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
			})
			&& self
				.tag_badge_color_primary
				.as_ref()
				.is_none_or(|color| color.as_ref().is_none_or(|value| valid_hex_color(value)))
			&& self
				.tag_badge_color_secondary
				.as_ref()
				.is_none_or(|color| color.as_ref().is_none_or(|value| valid_hex_color(value)))
			&& self.apply_boost_slots.len() <= 64
			&& self.apply_boost_slots.iter().all(|id| id.0 != 0)
			&& self.remove_boosts.len() <= 64
			&& self.remove_boosts.iter().all(|id| id.0 != 0)
			&& self.features.len() <= TOGGLES.len()
			&& self
				.features
				.iter()
				.all(|(feature, _)| TOGGLES.contains(feature))
			&& self
				.content_level
				.is_none_or(|value| value <= AGE_RESTRICTED)
			&& self.locale.as_ref().is_none_or(|value| valid_locale(value))
			&& self
				.visibility
				.is_none_or(|value| matches!(value, PROFILE_PUBLIC | PROFILE_PRIVATE))
			&& self.tag.as_ref().is_none_or(|value| valid_tag(value))
			&& self.tag_badge.is_none_or(|value| value <= MAX_TAG_BADGE)
			&& [self.tag_primary, self.tag_secondary]
				.into_iter()
				.flatten()
				.all(|value| value <= 0xff_ffff)
			&& [&self.banner, &self.splash]
				.into_iter()
				.all(|art| match art {
					Patch::Value(uri) => valid_art(uri),
					_ => true,
				})
			&& [
				&self.rules_channel_id,
				&self.updates_channel_id,
				&self.safety_channel_id,
			]
			.into_iter()
			.all(|id| !matches!(id, Patch::Value(Id(0))))
			&& !matches!(self.system_channel_id, Patch::Value(Id(0)))
			&& !matches!(self.afk_channel_id, Patch::Value(Id(0)))
			&& match &self.icon {
				Patch::Value(uri) => {
					uri.capacity() <= MAX_ICON_DATA_URI
						&& uri
							.strip_prefix("data:image/png;base64,")
							.is_some_and(|data| {
								!data.is_empty()
									&& data
										.bytes()
										.all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
							})
				}
				_ => true,
			}
	}
	/// Apply metadata for synthetic previews only; icon upload data never becomes an icon hash.
	pub fn apply(&self, settings: &mut Settings) {
		if let Some(value) = &self.name {
			settings.name.clone_from(value);
		}
		if matches!(self.icon, Patch::Null) {
			settings.icon = None;
		}
		if let Some(value) = self.banner_color {
			settings.banner_color = Some(value);
		}
		if let Some(value) = &self.traits {
			settings.traits.clone_from(value);
		}
		if let Some(value) = &self.description {
			settings.description.clone_from(value);
		}
		apply_id(&self.system_channel_id, &mut settings.system_channel_id);
		if let Some(value) = self.system_channel_flags {
			settings.system_channel_flags = (settings.system_channel_flags & !SYSTEM_MESSAGE_MASK)
				| (value & SYSTEM_MESSAGE_MASK);
		}
		if let Some(value) = self.activity_feed {
			settings.activity_feed = Some(value);
			settings
				.features
				.retain(|feature| feature != ACTIVITY_ENABLED && feature != ACTIVITY_DISABLED);
			settings.features.push(
				if value {
					ACTIVITY_ENABLED
				} else {
					ACTIVITY_DISABLED
				}
				.into(),
			);
		}
		if let Some(value) = self.default_message_notifications {
			settings.default_message_notifications = value;
		}
		apply_id(&self.afk_channel_id, &mut settings.afk_channel_id);
		if let Some(value) = self.afk_timeout {
			settings.afk_timeout = value;
		}
		if let Some(value) = self.verification_level {
			settings.verification_level = value;
		}
		if let Some(value) = self.explicit_content_filter {
			settings.explicit_content_filter = value;
		}
		apply_id(&self.rules_channel_id, &mut settings.rules_channel_id);
		apply_id(
			&self.public_updates_channel_id,
			&mut settings.public_updates_channel_id,
		);
		if let Some(value) = &self.preferred_locale {
			settings.preferred_locale.clone_from(value);
		}
		if let Some(value) = self.premium_progress_bar_enabled {
			settings.premium_progress_bar_enabled = value;
		}
		if let Some(value) = &self.onboarding {
			settings.onboarding = Some(value.clone());
		}
		apply_id(
			&self.safety_alerts_channel_id,
			&mut settings.safety_alerts_channel_id,
		);
		if let Some(value) = self.invites_paused {
			set_feature(&mut settings.features, INVITES_DISABLED, value);
		}
		if let Some(value) = self.raid_alerts_disabled {
			set_feature(&mut settings.features, RAID_ALERTS_DISABLED, value);
		}
		if let Some(value) = self.discoverable {
			set_feature(&mut settings.features, DISCOVERABLE, value);
		}
		if let Some(value) = &self.invites_disabled_until {
			settings.invites_disabled_until.clone_from(value);
		}
		if let Some(value) = &self.dms_disabled_until {
			settings.dms_disabled_until.clone_from(value);
		}
		if let Some(value) = &self.vanity_url_code {
			settings.vanity_url_code = Some(value.clone());
		}
		for &(feature, enabled) in &self.features {
			settings.set(feature, enabled);
		}
		if let Some(value) = self.progress_bar {
			settings.progress_bar = value;
		}
		if matches!(self.banner, Patch::Null) {
			settings.banner = None;
		}
		if matches!(self.splash, Patch::Null) {
			settings.splash = None;
		}
		if let Some(value) = self.content_level {
			settings.content_level = value;
		}
		apply_id(&self.updates_channel_id, &mut settings.updates_channel_id);
		apply_id(&self.safety_channel_id, &mut settings.safety_channel_id);
		if let Some(value) = &self.locale {
			settings.locale.clone_from(value);
		}
		if let Some(value) = self.visibility {
			settings.visibility = Some(value);
		}
		if let Some(value) = &self.tag {
			settings.tag.clone_from(value);
		}
		if let Some(value) = self.tag_badge {
			settings.tag_badge = value;
		}
		if let Some(value) = self.tag_primary {
			settings.tag_primary = Some(value);
		}
		if let Some(value) = self.tag_secondary {
			settings.tag_secondary = Some(value);
		}
		if let Some(value) = &self.tag_badge_color_primary {
			settings.tag_badge_color_primary.clone_from(value);
		}
		if let Some(value) = &self.tag_badge_color_secondary {
			settings.tag_badge_color_secondary.clone_from(value);
		}
	}
	/// Community servers reject a verification level of none and partial content scanning.
	pub fn keeps_community_requirements(&self, latest: &Settings) -> bool {
		let mut result = latest.clone();
		self.apply(&mut result);
		// An edit that leaves both levels alone stays allowed whatever the service holds.
		let touched = self.verification_level.is_some()
			|| self.explicit_content_filter.is_some()
			|| self.features.contains(&(COMMUNITY, true));
		!result.community()
			|| !touched
			|| result.verification_level >= 1
				&& result.explicit_content_filter == MAX_CONTENT_FILTER
	}
}
/// Desired feature state when `after` differs from `before` on this one feature.
fn feature_toggle(before: &Settings, after: &Settings, feature: &str) -> Option<bool> {
	let had = before.features.iter().any(|known| known == feature);
	let has = after.features.iter().any(|known| known == feature);
	(had != has).then_some(has)
}
fn changed_stamp(before: &Option<String>, after: &Option<String>) -> Option<Option<String>> {
	if before == after {
		None
	} else {
		Some(after.clone())
	}
}
fn set_feature(features: &mut Vec<String>, feature: &str, enabled: bool) {
	features.retain(|known| known != feature);
	if enabled {
		features.push(feature.to_owned());
	}
}
fn valid_stamp(value: &str) -> bool {
	!value.is_empty() && value.len() <= MAX_INCIDENT_STAMP && text(value, MAX_INCIDENT_STAMP, false)
}
fn valid_hex_color(value: &str) -> bool {
	let digits = value.strip_prefix('#').unwrap_or(value);
	(digits.len() == 6 || digits.len() == 3)
		&& digits.bytes().all(|b| b.is_ascii_hexdigit())
		&& text(value, 7, false)
}
fn removed(before: &Option<String>, after: &Option<String>) -> Patch<String> {
	if before.is_some() && after.is_none() {
		Patch::Null
	} else {
		Patch::Absent
	}
}
/// A server tag is two to four letters or digits.
pub fn valid_tag(value: &str) -> bool {
	(2..=4).contains(&value.chars().count())
		&& text(value, 4, false)
		&& value.chars().all(char::is_alphanumeric)
}
fn valid_art(uri: &str) -> bool {
	uri.len() <= MAX_ART_DATA_URI
		&& ["data:image/png;base64,", "data:image/jpeg;base64,"]
			.into_iter()
			.find_map(|prefix| uri.strip_prefix(prefix))
			.is_some_and(|data| {
				!data.is_empty()
					&& data
						.bytes()
						.all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
			})
}
fn changed_id(before: Option<Id>, after: Option<Id>) -> Patch<Id> {
	if before == after {
		Patch::Absent
	} else {
		after.map_or(Patch::Null, Patch::Value)
	}
}
fn apply_id(patch: &Patch<Id>, value: &mut Option<Id>) {
	match patch {
		Patch::Value(id) => *value = Some(*id),
		Patch::Null => *value = None,
		Patch::Absent => {}
	}
}
fn trait_bytes(traits: &Vec<Trait>) -> usize {
	traits.capacity() * size_of::<Trait>()
		+ traits
			.iter()
			.map(|value| value.label.capacity() + value.emoji.as_ref().map_or(0, String::capacity))
			.sum::<usize>()
}
fn text(value: &str, max: usize, multiline: bool) -> bool {
	value.len() <= max * 4
		&& value.chars().count() <= max
		&& value
			.chars()
			.all(|c| !c.is_control() || (multiline && matches!(c, '\n' | '\r' | '\t')))
}
fn valid_name(value: &str) -> bool {
	value.trim().chars().count() >= 2 && text(value, 100, false)
}
fn valid_timeout(value: u32) -> bool {
	matches!(value, 60 | 300 | 900 | 1800 | 3600)
}
/// Discord locale identifiers look like `en-US`, `pt-BR` or `zh-CN`.
fn valid_locale(value: &str) -> bool {
	(2..=16).contains(&value.len())
		&& value
			.bytes()
			.all(|b| b.is_ascii_alphanumeric() || b == b'-')
		&& value.bytes().filter(|b| *b == b'-').count() <= 1
}
