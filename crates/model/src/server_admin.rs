//! Bounded on-demand server administration data; absent metadata stays unknown.
use crate::{CustomEmoji, Id, User, permissions};

pub const PAGE_SIZE: usize = 100;
pub const MAX_BYTES: usize = 1024 * 1024;
/// One ban page requested from the service; the retained list keeps up to [`MAX_BANS`].
pub const BANS_PAGE_SIZE: usize = 100;
pub const MAX_BANS: usize = 1000;
/// Discord limits a ban reason to 512 characters; the wire may spend 4 bytes on each.
pub const MAX_BAN_REASON_CHARS: usize = 512;
pub const MAX_BAN_REASON_BYTES: usize = 2048;
pub const MAX_IMAGE_BYTES: usize = 256 * 1024;
pub const MAX_IMAGE_URI: usize = 24 + 4 * MAX_IMAGE_BYTES.div_ceil(3);
pub const MAX_STICKER_FILE_BYTES: usize = 512 * 1024;
pub const MEMBER_CHANNEL_FEATURE: &str = "ENABLED_MODERATION_EXPERIENCE_FOR_NON_COMMUNITY";
/// Discord's longest member timeout, 28 days.
pub const MAX_TIMEOUT_SECONDS: u32 = 28 * 86_400;
/// A ban deletes at most the member's last seven days of messages.
pub const MAX_BAN_DELETE_SECONDS: u32 = 7 * 86_400;
#[derive(Clone)]
pub struct Emoji {
	pub emoji: CustomEmoji,
	pub uploader: Option<User>,
}
#[derive(Clone, Default)]
pub struct Emojis {
	pub items: Vec<Emoji>,
	pub static_limit: Option<usize>,
	pub animated_limit: Option<usize>,
}
#[derive(Clone)]
pub struct Sticker {
	pub sticker: crate::Sticker,
	pub uploader: Option<User>,
}
#[derive(Clone, Default)]
pub struct Stickers {
	pub items: Vec<Sticker>,
	pub limit: Option<usize>,
}
#[derive(Clone)]
pub struct Member {
	pub user: User,
	pub nick: Option<String>,
	pub avatar: Option<String>,
	pub banner: Option<String>,
	pub roles: Vec<Id>,
	pub joined_at: Option<i128>,
	pub join_source: Option<u8>,
	pub invite_code: Option<String>,
	pub flags: Option<u64>,
	pub unusual_dm_until: Option<i128>,
	pub timeout_until: Option<i128>,
}
#[derive(Clone)]
pub struct Role {
	pub role: permissions::Role,
	pub managed: bool,
}
#[derive(Clone, Default)]
pub struct Members {
	pub items: Vec<Member>,
	pub roles: Vec<Role>,
	pub total: u64,
	pub next: Option<Cursor>,
	pub features: Vec<String>,
	pub show_in_channel_list: Option<bool>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
	pub user: Id,
	pub joined_at: i64,
}
/// One banned account. The service returns only its user object and reason, so the rest of
/// the profile (roles, join date) stays unknown rather than being invented.
#[derive(Clone)]
pub struct BanEntry {
	pub user_id: Id,
	pub username: String,
	pub global_name: Option<String>,
	pub avatar: Option<String>,
	pub reason: String,
}
impl BanEntry {
	pub fn bytes(&self) -> usize {
		size_of::<Self>()
			+ self.username.capacity()
			+ self.global_name.as_ref().map_or(0, String::capacity)
			+ self.avatar.as_ref().map_or(0, String::capacity)
			+ self.reason.capacity()
	}
	pub fn valid(&self) -> bool {
		self.user_id.0 != 0
			&& !self.username.is_empty()
			&& self.username.len() <= 512
			&& self.username.chars().count() <= 128
			&& !self.username.chars().any(char::is_control)
			&& self.global_name.as_ref().is_none_or(|name| {
				name.len() <= 512
					&& name.chars().count() <= 128
					&& !name.chars().any(char::is_control)
			})
			&& self.avatar.as_deref().is_none_or(crate::valid_avatar_hash)
			&& self.reason.len() <= MAX_BAN_REASON_BYTES
			&& self.reason.chars().count() <= MAX_BAN_REASON_CHARS
			&& self.bytes() <= 4096
	}
}
/// The retained ban directory: pages appended up to the item and byte caps.
#[derive(Clone)]
pub struct Bans {
	pub guild: Id,
	pub items: Vec<BanEntry>,
	/// The service filled the requested page; another one may exist.
	pub has_more: bool,
}
impl Bans {
	pub fn bytes(&self) -> usize {
		size_of::<Self>()
			+ self.items.iter().map(BanEntry::bytes).sum::<usize>()
			+ self.items.capacity().saturating_sub(self.items.len()) * size_of::<BanEntry>()
	}
	pub fn valid(&self) -> bool {
		let mut seen = std::collections::BTreeSet::new();
		self.guild.0 != 0
			&& self.items.len() <= MAX_BANS
			&& self.bytes() <= MAX_BYTES
			&& self
				.items
				.iter()
				.all(|row| row.valid() && seen.insert(row.user_id))
	}
}
/// Discord bans at most this many members in one request.
pub const MAX_BULK_BAN: usize = 200;
/// Role filters in one member search.
pub const MAX_ROLE_FILTERS: usize = 10;
/// A reason Discord flags a member on the Members page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
	UnusualDms,
	Timeout,
	UnusualAccount,
	QuarantinedName,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
	pub search: String,
	pub sort: u8,
	/// Joined the server within this many seconds.
	pub joined_within: Option<u32>,
	/// Created their account within this many seconds.
	pub created_within: Option<u32>,
	/// Discord's `join_source_type`.
	pub source: Option<u8>,
	pub signal: Option<Signal>,
	/// Members must hold all of these.
	pub roles: Vec<Id>,
	pub after: Option<Cursor>,
}
impl Default for Query {
	fn default() -> Self {
		Self {
			search: String::new(),
			sort: 1,
			joined_within: None,
			created_within: None,
			source: None,
			signal: None,
			roles: Vec::new(),
			after: None,
		}
	}
}
impl Query {
	pub fn valid(&self) -> bool {
		self.search.capacity() <= 400
			&& self.search.chars().count() <= 100
			&& !self.search.chars().any(char::is_control)
			&& (1..=4).contains(&self.sort)
			&& self.roles.len() <= MAX_ROLE_FILTERS
			&& self.roles.iter().all(|role| role.0 != 0)
			&& self
				.after
				.is_none_or(|cursor| cursor.user.0 != 0 && cursor.joined_at >= 0)
	}
	/// Narrowed by anything other than the search text.
	pub fn filtered(&self) -> bool {
		self.joined_within.is_some()
			|| self.created_within.is_some()
			|| self.source.is_some()
			|| self.signal.is_some()
			|| !self.roles.is_empty()
	}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceChange {
	Move(Option<Id>),
	Mute(bool),
}
#[derive(Clone)]
pub enum Action {
	Voice {
		user: Id,
		channel: Id,
		change: VoiceChange,
	},
	AuditLog(crate::server_audit_log::Query),
	Integrations(crate::server_integrations::Action),
	Invites(crate::server_invites::Action),
	Roles(crate::server_roles::Action),
	Tools(crate::server_tools::Action),
	LoadEmojis,
	CreateEmoji {
		name: String,
		image: String,
	},
	RenameEmoji {
		id: Id,
		name: String,
	},
	DeleteEmoji {
		id: Id,
	},
	LoadStickers,
	CreateSticker {
		name: String,
		description: String,
		tags: String,
		filename: String,
		content_type: String,
		file: Vec<u8>,
	},
	EditSticker {
		id: Id,
		name: String,
		description: String,
		tags: String,
	},
	DeleteSticker {
		id: Id,
	},
	LoadScheduledEvents,
	CreateScheduledEvent {
		event: crate::scheduled_events::NewEvent,
	},
	EditScheduledEvent {
		event: Id,
		edit: crate::scheduled_events::Edit,
	},
	DeleteScheduledEvent {
		event: Id,
	},
	LoadSounds,
	CreateSound {
		sound: crate::soundboard::NewSound,
	},
	EditSound {
		sound: Id,
		edit: crate::soundboard::Edit,
	},
	DeleteSound {
		sound: Id,
	},
	LoadAutoModerationRules,
	CreateAutoModerationRule {
		rule: crate::auto_moderation::NewRule,
	},
	EditAutoModerationRule {
		rule: Id,
		edit: crate::auto_moderation::Edit,
	},
	DeleteAutoModerationRule {
		rule: Id,
	},
	LoadMembers(Query),
	/// Loads one ban page; `after` is the last loaded user ID.
	LoadBans {
		after: Option<Id>,
	},
	Unban {
		user: Id,
	},
	SetRole {
		user: Id,
		role: Id,
		assigned: bool,
	},
	SetNickname {
		user: Id,
		nick: String,
	},
	/// Edits the current user's guild member profile; outer `None` leaves a field
	/// untouched and inner `None` clears it.
	EditOwnGuildMember {
		nick: Option<Option<String>>,
		avatar: Option<Option<String>>,
		banner: Option<Option<String>>,
		bio: Option<Option<String>>,
	},
	Kick {
		user: Id,
	},
	/// Also deletes the member's messages from the last `delete_seconds`.
	Ban {
		user: Id,
		delete_seconds: u32,
	},
	/// Bans every listed member in one request; Discord reports who it could not ban.
	BanMany {
		users: Vec<Id>,
		delete_seconds: u32,
	},
	/// Times the member out for `seconds` from request admission; `None` removes it.
	Timeout {
		user: Id,
		seconds: Option<u32>,
	},
	Prune {
		days: u8,
		execute: bool,
	},
	ShowMembers {
		enabled: bool,
	},
}
impl Action {
	pub fn write(&self) -> bool {
		if let Self::Integrations(action) = self {
			return action.write();
		}
		if let Self::Invites(action) = self {
			return action.write();
		}
		if let Self::Roles(action) = self {
			return action.write();
		}
		if let Self::Tools(action) = self {
			return action.write();
		}
		!matches!(
			self,
			Self::AuditLog(_)
				| Self::LoadEmojis
				| Self::LoadStickers
				| Self::LoadScheduledEvents
				| Self::LoadSounds
				| Self::LoadAutoModerationRules
				| Self::LoadMembers(_)
				| Self::LoadBans { .. }
				| Self::Prune { execute: false, .. }
		)
	}
	pub fn sticker(&self) -> bool {
		matches!(
			self,
			Self::LoadStickers
				| Self::CreateSticker { .. }
				| Self::EditSticker { .. }
				| Self::DeleteSticker { .. }
		)
	}
	pub fn emoji(&self) -> bool {
		matches!(
			self,
			Self::LoadEmojis
				| Self::CreateEmoji { .. }
				| Self::RenameEmoji { .. }
				| Self::DeleteEmoji { .. }
		)
	}
	pub fn valid(&self) -> bool {
		match self {
			Self::Voice {
				user,
				channel,
				change,
			} => {
				user.0 != 0
					&& channel.0 != 0
					&& !matches!(change, VoiceChange::Move(Some(to)) if to.0 == 0 || to == channel)
			}
			Self::Roles(action) => action.valid(),
			Self::Tools(action) => action.valid(),
			Self::Invites(action) => action.valid(),
			Self::Integrations(action) => action.valid(),
			Self::AuditLog(query) => query.valid(),
			Self::CreateEmoji { name, image } => {
				name.capacity() <= 128
					&& valid_emoji_name(name)
					&& image.capacity() <= MAX_IMAGE_URI
					&& (image.starts_with("data:image/png;base64,")
						|| image.starts_with("data:image/gif;base64,"))
			}
			Self::RenameEmoji { id, name } => {
				id.0 != 0 && name.capacity() <= 128 && valid_emoji_name(name)
			}
			Self::DeleteEmoji { id } => id.0 != 0,
			Self::CreateSticker {
				name,
				description,
				tags,
				filename,
				content_type,
				file,
			} => {
				name.capacity() <= 120
					&& description.capacity() <= 400
					&& tags.capacity() <= 800
					&& valid_sticker_fields(name, description, tags)
					&& filename.capacity() <= 128
					&& (1..=128).contains(&filename.len())
					&& filename.bytes().all(|byte| {
						byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
					})
					&& content_type.capacity() <= 32
					&& matches!(
						(content_type.as_str(), filename.rsplit('.').next()),
						("image/png", Some("png"))
							| ("image/gif", Some("gif"))
							| ("application/json", Some("json"))
					)
					&& !file.is_empty()
					&& file.len() <= MAX_STICKER_FILE_BYTES
					&& file.capacity() <= MAX_STICKER_FILE_BYTES
			}
			Self::EditSticker {
				id,
				name,
				description,
				tags,
			} => {
				id.0 != 0
					&& name.capacity() <= 120
					&& description.capacity() <= 400
					&& tags.capacity() <= 800
					&& valid_sticker_fields(name, description, tags)
			}
			Self::DeleteSticker { id } => id.0 != 0,
			Self::LoadScheduledEvents | Self::LoadSounds | Self::LoadAutoModerationRules => true,
			Self::CreateScheduledEvent { event } => event.valid(),
			Self::EditScheduledEvent { event, edit } => event.0 != 0 && edit.valid(),
			Self::DeleteScheduledEvent { event } => event.0 != 0,
			Self::CreateSound { sound } => sound.valid(),
			Self::EditSound { sound, edit } => sound.0 != 0 && edit.valid(),
			Self::DeleteSound { sound } => sound.0 != 0,
			Self::CreateAutoModerationRule { rule } => rule.valid(),
			Self::EditAutoModerationRule { rule, edit } => rule.0 != 0 && edit.valid(),
			Self::DeleteAutoModerationRule { rule } => rule.0 != 0,
			Self::LoadMembers(query) => query.valid(),
			Self::LoadBans { after } => after.is_none_or(|id| id.0 != 0),
			Self::Unban { user } => user.0 != 0,
			Self::SetRole { user, role, .. } => user.0 != 0 && role.0 != 0,
			Self::SetNickname { user, nick } => {
				user.0 != 0
					&& nick.capacity() <= 128
					&& nick.chars().count() <= 32
					&& !nick.chars().any(char::is_control)
			}
			Self::EditOwnGuildMember {
				nick,
				avatar,
				banner,
				bio,
			} => {
				nick.as_ref().is_none_or(|nick| {
					nick.as_ref().is_none_or(|nick| {
						nick.capacity() <= 128
							&& nick.chars().count() <= 32
							&& !nick.chars().any(char::is_control)
					})
				}) && avatar
					.as_ref()
					.is_none_or(|avatar| avatar.as_deref().is_none_or(crate::valid_avatar_uri))
					&& banner
						.as_ref()
						.is_none_or(|banner| banner.as_deref().is_none_or(valid_banner_uri))
					&& bio.as_ref().is_none_or(|bio| {
						bio.as_ref()
							.is_none_or(|bio| bio.capacity() <= 760 && bio.chars().count() <= 190)
					})
			}
			Self::Kick { user } => user.0 != 0,
			Self::Ban {
				user,
				delete_seconds,
			} => user.0 != 0 && *delete_seconds <= MAX_BAN_DELETE_SECONDS,
			Self::BanMany {
				users,
				delete_seconds,
			} => {
				(1..=MAX_BULK_BAN).contains(&users.len())
					&& users.iter().all(|user| user.0 != 0)
					&& *delete_seconds <= MAX_BAN_DELETE_SECONDS
			}
			Self::Timeout { user, seconds } => {
				user.0 != 0
					&& seconds.is_none_or(|seconds| (1..=MAX_TIMEOUT_SECONDS).contains(&seconds))
			}
			Self::Prune { days, .. } => (1..=30).contains(days),
			_ => true,
		}
	}
}
pub enum Result {
	VoiceUpdated(Id),
	WebhookUrl(crate::server_integrations::WebhookUrl),
	AuditLog(crate::server_audit_log::Page),
	Integrations(crate::server_integrations::Snapshot),
	Invites(crate::server_invites::Snapshot),
	Roles(crate::server_roles::Result),
	Tools(crate::server_tools::Result),
	Emojis(Emojis),
	Stickers(Stickers),
	ScheduledEvents(Vec<crate::scheduled_events::Event>),
	Sounds(Vec<crate::soundboard::Sound>),
	AutoModerationRules(Vec<crate::auto_moderation::Rule>),
	Members(Members),
	Member(Box<Member>),
	Bans(Bans),
	/// The ban was lifted for this user.
	Unbanned(Id),
	/// The member was removed by a kick or a ban.
	Kicked(Id),
	/// Members a bulk ban removed, and how many it could not.
	Banned {
		users: Vec<Id>,
		failed: usize,
	},
	Pruned(Option<u64>),
	ChannelList(bool),
}
fn valid_banner_uri(uri: &str) -> bool {
	uri.len() <= 1_500_000
		&& uri
			.strip_prefix("data:image/png;base64,")
			.is_some_and(|data| {
				!data.is_empty()
					&& data
						.bytes()
						.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
			})
}
pub fn valid_emoji_name(name: &str) -> bool {
	(2..=32).contains(&name.len())
		&& name
			.bytes()
			.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
pub fn valid_sticker_fields(name: &str, description: &str, tags: &str) -> bool {
	(2..=30).contains(&name.chars().count())
		&& !name.chars().any(char::is_control)
		&& (description.is_empty() || (2..=100).contains(&description.chars().count()))
		&& !description.chars().any(char::is_control)
		&& (1..=200).contains(&tags.chars().count())
		&& !tags.chars().any(char::is_control)
}
impl Member {
	pub fn bytes(&self) -> usize {
		size_of::<Self>()
			+ self.user.heap_bytes()
			+ self.nick.as_ref().map_or(0, String::capacity)
			+ self.avatar.as_ref().map_or(0, String::capacity)
			+ self.banner.as_ref().map_or(0, String::capacity)
			+ self.roles.capacity() * size_of::<Id>()
			+ self.invite_code.as_ref().map_or(0, String::capacity)
	}
	pub fn valid(&self) -> bool {
		self.user.id.0 != 0
			&& self.user.heap_bytes() <= 1024
			&& self.roles.len() <= permissions::MAX_MEMBER_ROLES
			&& self.roles.iter().all(|id| id.0 != 0)
			&& self.nick.as_ref().is_none_or(|nick| nick.len() <= 128)
			&& self.avatar.as_deref().is_none_or(crate::valid_avatar_hash)
			&& self.banner.as_deref().is_none_or(crate::valid_avatar_hash)
			&& self
				.invite_code
				.as_ref()
				.is_none_or(|value| value.len() <= 128)
			&& [self.joined_at, self.unusual_dm_until, self.timeout_until]
				.into_iter()
				.all(|value| value.is_none_or(|value| (0..=i128::from(i64::MAX)).contains(&value)))
			&& self.bytes() <= 8192
	}
}
impl Result {
	pub fn bytes(&self) -> usize {
		size_of::<Self>()
			+ match self {
				Self::AuditLog(page) => page.bytes(),
				Self::WebhookUrl(url) => url.bytes(),
				Self::Integrations(snapshot) => snapshot.bytes(),
				Self::Roles(result) => result.bytes(),
				Self::Tools(result) => result.bytes(),
				Self::Invites(snapshot) => snapshot.bytes(),
				Self::Emojis(page) => {
					page.items.capacity() * size_of::<Emoji>()
						+ page
							.items
							.iter()
							.map(|row| {
								row.emoji.heap_bytes()
									+ row.uploader.as_ref().map_or(0, User::heap_bytes)
							})
							.sum::<usize>()
				}
				Self::Stickers(page) => {
					page.items.capacity() * size_of::<Sticker>()
						+ page
							.items
							.iter()
							.map(|row| {
								row.sticker.heap_bytes()
									+ row.uploader.as_ref().map_or(0, User::heap_bytes)
							})
							.sum::<usize>()
				}
				Self::ScheduledEvents(items) => {
					items.capacity() * size_of::<crate::scheduled_events::Event>()
						+ items.iter().map(|row| row.heap_bytes()).sum::<usize>()
				}
				Self::Sounds(items) => {
					items.capacity() * size_of::<crate::soundboard::Sound>()
						+ items.iter().map(|row| row.heap_bytes()).sum::<usize>()
				}
				Self::AutoModerationRules(items) => {
					items.capacity() * size_of::<crate::auto_moderation::Rule>()
						+ items.iter().map(|row| row.heap_bytes()).sum::<usize>()
				}
				Self::Members(page) => page.bytes(),
				Self::Member(member) => member.bytes(),
				Self::Bans(page) => page.bytes(),
				Self::Banned { users, .. } => users.capacity() * size_of::<Id>(),
				_ => 0,
			}
	}
	pub fn valid(&self) -> bool {
		self.bytes() <= MAX_BYTES
			&& match self {
				Self::AuditLog(page) => page.valid_response(),
				Self::Integrations(snapshot) => snapshot.valid(),
				Self::Roles(result) => result.valid(),
				Self::Tools(result) => result.valid(),
				Self::Invites(snapshot) => snapshot.valid(),
				Self::Emojis(page) => {
					page.items.len() <= crate::MAX_GUILD_EMOJIS
						&& page.items.capacity() * size_of::<CustomEmoji>()
							+ page
								.items
								.iter()
								.map(|row| row.emoji.heap_bytes())
								.sum::<usize>()
							<= crate::MAX_GUILD_EMOJI_BYTES
						&& page.items.iter().all(|row| {
							row.emoji.valid()
								&& row
									.uploader
									.as_ref()
									.is_none_or(|user| user.id.0 != 0 && user.heap_bytes() <= 1024)
						})
				}
				Self::Stickers(page) => {
					page.items.len() <= crate::MAX_GUILD_STICKERS
						&& page
							.limit
							.is_none_or(|limit| limit <= crate::MAX_GUILD_STICKERS)
						&& page
							.items
							.iter()
							.map(|row| row.sticker.heap_bytes() + size_of::<crate::Sticker>())
							.sum::<usize>()
							<= crate::MAX_STICKER_BYTES
						&& page.items.iter().enumerate().all(|(index, row)| {
							row.sticker.valid()
								&& row.sticker.guild_id.is_some()
								&& row.sticker.pack_id.is_none()
								&& matches!(row.sticker.format_type, 1..=4)
								&& !page.items[..index]
									.iter()
									.any(|other| other.sticker.id == row.sticker.id)
								&& row
									.uploader
									.as_ref()
									.is_none_or(|user| user.id.0 != 0 && user.heap_bytes() <= 1024)
						})
				}
				Self::ScheduledEvents(items) => {
					items.len() <= crate::scheduled_events::MAX_EVENTS
						&& items.iter().all(|row| row.valid())
				}
				Self::Sounds(items) => items.len() <= 512 && items.iter().all(|row| row.valid()),
				Self::AutoModerationRules(items) => {
					items.len() <= crate::auto_moderation::MAX_RULES
						&& items.iter().all(|row| row.valid())
				}
				Self::Members(page) => page.valid(),
				Self::Member(member) => member.valid(),
				Self::Bans(page) => page.valid(),
				Self::Kicked(id) | Self::VoiceUpdated(id) | Self::Unbanned(id) => id.0 != 0,
				_ => true,
			}
	}
}

impl Members {
	pub fn bytes(&self) -> usize {
		self.items.iter().map(Member::bytes).sum::<usize>()
			+ self.items.capacity().saturating_sub(self.items.len()) * size_of::<Member>()
			+ self.roles.capacity() * size_of::<Role>()
			+ self
				.roles
				.iter()
				.map(|role| role.role.name.capacity())
				.sum::<usize>()
			+ self.features.capacity() * size_of::<String>()
			+ self.features.iter().map(String::capacity).sum::<usize>()
	}
	pub fn valid(&self) -> bool {
		self.bytes() <= MAX_BYTES
			&& self.items.len() <= PAGE_SIZE
			&& self.items.iter().all(Member::valid)
			&& self.roles.len() <= permissions::MAX_ROLES
			&& self
				.roles
				.iter()
				.all(|role| role.role.id.0 != 0 && role.role.name.len() <= 400)
			&& self.features.len() <= 256
			&& self.features.iter().all(|value| value.len() <= 128)
	}
}

#[cfg(test)]
mod edit_own_member_tests {
	use super::*;

	fn edit() -> Action {
		Action::EditOwnGuildMember {
			nick: Some(Some("🦀".repeat(32))),
			avatar: Some(Some("data:image/png;base64,iVBORw0KGgo=".into())),
			banner: Some(Some("data:image/png;base64,iVBORw0KGgo=".into())),
			bio: Some(Some("🦀".repeat(190))),
		}
	}

	#[test]
	fn edit_own_guild_member_bounds_nick_bio_and_image_uris() {
		assert!(edit().valid());
		assert!(
			Action::EditOwnGuildMember {
				nick: Some(None),
				avatar: Some(None),
				banner: Some(None),
				bio: Some(None),
			}
			.valid()
		);
		assert!(
			Action::EditOwnGuildMember {
				nick: None,
				avatar: None,
				banner: None,
				bio: None,
			}
			.valid()
		);

		// The cases below mutate one field at a time from a valid baseline.
		let mut action = edit();
		if let Action::EditOwnGuildMember { nick, .. } = &mut action {
			*nick = Some(Some("bad\u{0}nick".into()));
		}
		assert!(!action.valid());

		let mut action = edit();
		if let Action::EditOwnGuildMember { bio, .. } = &mut action {
			*bio = Some(Some("x".repeat(191)));
		}
		assert!(!action.valid());

		let mut action = edit();
		if let Action::EditOwnGuildMember { avatar, .. } = &mut action {
			*avatar = Some(Some("data:image/jpeg;base64,/9j/".into()));
		}
		assert!(!action.valid());

		let mut action = edit();
		if let Action::EditOwnGuildMember { banner, .. } = &mut action {
			*banner = Some(Some("data:image/jpeg;base64,/9j/".into()));
		}
		assert!(!action.valid());
	}
}
