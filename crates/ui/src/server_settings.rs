//! One permission-checked, session-only server settings draft.
use crate::skeleton::form as pending;
use crate::{
	MessagingUi, ServerFile, ServerFileData,
	avatars::Avatars,
	design, dialog,
	icons::Icon,
	server_pages::{self, Art, CommunityDraft},
	server_tools::{Tool, ToolsUi},
};
use client_core::{Command, State};
use egui::Color32;
use model::{
	Id, Patch,
	server_settings::{Edit, OnboardingOption, OnboardingPrompt, Settings, Trait},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Page {
	#[default]
	Profile,
	Tag,
	Engagement,
	Boosts,
	Emoji,
	Stickers,
	Soundboard,
	Members,
	Roles,
	Invites,
	Access,
	Integrations,
	AppDirectory,
	Safety,
	AuditLog,
	Bans,
	AutoMod,
	Community,
	Onboarding,
	Insights,
	Web,
	Discovery,
	Template,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
	Server,
	Expression,
	People,
	Apps,
	Moderation,
	Community,
}
impl Group {
	fn label(self) -> &'static str {
		match self {
			Self::Server => "Server",
			Self::Expression => "Expression",
			Self::People => "People",
			Self::Apps => "Apps",
			Self::Moderation => "Moderation",
			Self::Community => "Community",
		}
	}
}
impl Page {
	fn group(self) -> Group {
		match self {
			Self::Profile | Self::Tag | Self::Engagement | Self::Boosts => Group::Server,
			Self::Emoji | Self::Stickers | Self::Soundboard => Group::Expression,
			Self::Members | Self::Roles | Self::Invites | Self::Access => Group::People,
			Self::Integrations | Self::AppDirectory => Group::Apps,
			Self::Safety | Self::AuditLog | Self::Bans | Self::AutoMod => Group::Moderation,
			Self::Community | Self::Onboarding | Self::Insights | Self::Web | Self::Discovery => {
				Group::Community
			}
			Self::Template => Group::Community,
		}
	}
	/// Title and supporting line of the pages laid out here; the other pages head themselves.
	fn heading(self) -> Option<(&'static str, &'static str)> {
		match self {
			Self::Profile => Some((
				"server-settings-profile-form-server-profile",
				"server-settings-profile-form-customize-how-your-server-appears-in-invite-links-and-if",
			)),
			Self::Tag => Some((
				"Server Tag",
				"The tag Discord shows beside this server's name.",
			)),
			Self::Engagement => Some((
				"server-settings-engagement-engagement",
				"server-settings-engagement-manage-settings-that-help-keep-your-server-active",
			)),
			Self::Boosts => Some((
				"Boost Perks",
				"This server's real boost tier, boost count and what each tier unlocks.",
			)),
			Self::Soundboard => Some((
				"Soundboard",
				"Sounds members can play in this server's voice channels.",
			)),
			Self::AutoMod => Some((
				"AutoMod rules",
				"Automatic rules that block messages, send alerts, or time out members who break them.",
			)),
			Self::Access => Some((
				"Access",
				"Control who can join this server and how new members get in.",
			)),
			Self::AppDirectory => Some((
				"App Directory",
				"Apps installed in this server, plus Discord's official app directory.",
			)),
			Self::Safety => Some((
				"server-settings-page-safety",
				"server-settings-safety-subtitle",
			)),
			Self::Community => Some((
				"Community Overview",
				"Community channels, rules, language and verification.",
			)),
			Self::Onboarding => Some((
				"Onboarding",
				"Choose what new members answer before they can talk in this server.",
			)),
			Self::Insights => Some((
				"Server Insights",
				"A local snapshot of this server's size; Discord does not expose analytics to user accounts.",
			)),
			Self::Web => Some((
				"Server Web Page",
				"How this server appears on Discord's public server directory.",
			)),
			Self::Discovery => Some((
				"Discovery",
				"Whether this server appears in Discord's public server directory.",
			)),
			_ => None,
		}
	}
	fn allowed(self, state: &State, guild: Id) -> bool {
		match self {
			Self::Profile
			| Self::Tag
			| Self::Engagement
			| Self::Boosts
			| Self::Community
			| Self::Onboarding
			| Self::Insights
			| Self::Web
			| Self::Discovery
			| Self::Safety
			| Self::Template => state.can_manage_guild(guild),
			Self::Emoji | Self::Soundboard => state.can_open_emoji_settings(guild),
			Self::Stickers => state.can_open_sticker_settings(guild),
			Self::Members => state.can_open_member_settings(guild),
			Self::Roles => state.can_open_role_settings(guild),
			Self::Invites | Self::Access => {
				state.can_open_invite_settings(guild) || state.can_manage_guild(guild)
			}
			Self::Integrations | Self::AppDirectory => state.can_open_integration_settings(guild),
			Self::Bans => state.can_open_ban_settings(guild),
			Self::AutoMod => state.can_open_auto_moderation_settings(guild),
			Self::AuditLog => state.can_open_audit_log_settings(guild),
		}
	}
	fn label(self) -> &'static str {
		match self {
			Self::Profile => "server-settings-page-profile",
			Self::Tag => "Server Tag",
			Self::Engagement => "server-settings-page-engagement",
			Self::Boosts => "Boost Perks",
			Self::Emoji => "server-settings-page-emoji",
			Self::Stickers => "server-settings-page-stickers",
			Self::Soundboard => "Soundboard",
			Self::Members => "server-settings-page-members",
			Self::Roles => "server-settings-page-roles",
			Self::Invites => "server-settings-page-invites",
			Self::Access => "Access",
			Self::Integrations => "server-settings-page-integrations",
			Self::AppDirectory => "App Directory",
			Self::Safety => "server-settings-page-safety",
			Self::AuditLog => "server-settings-page-audit-log",
			Self::Bans => "Bans",
			Self::AutoMod => "AutoMod",
			Self::Community => "Community Overview",
			Self::Onboarding => "Onboarding",
			Self::Insights => "Server Insights",
			Self::Web => "Server Web Page",
			Self::Discovery => "Discovery",
			Self::Template => "server-template-title",
		}
	}
	fn icon(self) -> Icon {
		match self {
			Self::Profile => Icon::Profile,
			Self::Tag => Icon::Star,
			Self::Engagement => Icon::Megaphone,
			Self::Boosts => Icon::Sparkle,
			Self::Emoji => Icon::Smile,
			Self::Stickers => Icon::Sticker,
			Self::Soundboard => Icon::Soundboard,
			Self::Members => Icon::People,
			Self::Roles => Icon::Crown,
			Self::Invites => Icon::AddPeople,
			Self::Access => Icon::Lock,
			Self::Integrations => Icon::Sliders,
			Self::Safety => Icon::ShieldWarning,
			Self::AuditLog => Icon::FileText,
			Self::Bans => Icon::Close,
			Self::AutoMod => Icon::Gear,
			Self::Community => Icon::Globe,
			Self::AppDirectory => Icon::Compass,
			Self::Onboarding => Icon::Check,
			Self::Insights => Icon::ChartBar,
			Self::Web => Icon::Globe,
			Self::Discovery => Icon::Search,
			Self::Template => Icon::Copy,
		}
	}
	/// On-demand data this page shows beside, or instead of, the settings draft.
	fn tool(self) -> Option<Tool> {
		Some(match self {
			Self::Engagement => Tool::Widget,
			Self::Boosts => Tool::Vanity,
			Self::Soundboard => Tool::Sounds,
			Self::Access => Tool::Access,
			Self::Bans => Tool::Bans,
			Self::AutoMod => Tool::AutoMod,
			Self::Template => Tool::Template,
			_ => return None,
		})
	}
}
/// The page list in Discord's order: a group title key (empty for none) and its pages.
const GROUPS: [(&str, &[Page]); 7] = [
	(
		"",
		&[Page::Profile, Page::Tag, Page::Engagement, Page::Boosts],
	),
	(
		"server-settings-show-expression",
		&[Page::Emoji, Page::Stickers, Page::Soundboard],
	),
	(
		"server-settings-show-people",
		&[Page::Members, Page::Roles, Page::Invites, Page::Access],
	),
	(
		"server-settings-show-apps",
		&[Page::Integrations, Page::AppDirectory],
	),
	(
		"server-settings-show-moderation",
		&[Page::Safety, Page::AuditLog, Page::Bans, Page::AutoMod],
	),
	(
		"",
		&[
			Page::Community,
			Page::Onboarding,
			Page::Insights,
			Page::Web,
			Page::Discovery,
		],
	),
	("", &[Page::Template]),
];

#[derive(Default)]
pub(super) struct Editor {
	scope: Option<(u64, Id)>,
	page: Page,
	draft: Option<Settings>,
	baseline: Option<Settings>,
	revision: u64,
	submitted: bool,
	discard: bool,
	icon: Patch<String>,
	icon_preview: Option<egui::TextureHandle>,
	icon_request: u64,
	icon_requested: bool,
	icon_pending: bool,
	icon_error: Option<&'static str>,
	form_error: Option<&'static str>,
	delete: bool,
	delete_name: String,
	emoji_picker: crate::emoji_picker::Picker,
	pub(super) admin: crate::server_admin::Admin,
	/// "Members" was picked: the page above the channels opens in place of these settings.
	pub(super) members_requested: bool,
	stickers: crate::server_stickers::StickersUi,
	roles: crate::server_roles::RolesUi,
	invites: crate::server_invites::InvitesUi,
	integrations: crate::server_integrations::IntegrationsUi,
	audit_log: crate::server_audit_log::AuditLogUi,
	bans: crate::server_admin::BansUi,
	// Soundboard create/edit state.
	sound_name: String,
	sound_data: Option<String>,
	sound_request: u64,
	sound_requested: bool,
	sound_submitted: bool,
	sound_error: Option<&'static str>,
	sound_delete_confirm: Option<Id>,
	sound_editing: Option<(Id, String, f32, String)>,
	// AutoMod create/edit draft state.
	automod_name: String,
	automod_trigger: u8,
	automod_event_type: u8,
	automod_keywords: String,
	automod_regex: String,
	automod_mention_limit: String,
	automod_raid_protection: bool,
	automod_preset_profanity: bool,
	automod_preset_sexual: bool,
	automod_preset_slurs: bool,
	automod_allow_list: String,
	automod_block: bool,
	automod_alert: bool,
	automod_alert_channel: Option<Id>,
	automod_timeout: bool,
	automod_timeout_minutes: String,
	automod_custom_message: String,
	automod_exempt_roles: Vec<Id>,
	automod_exempt_channels: Vec<Id>,
	automod_enabled: bool,
	automod_editing: Option<Id>,
	automod_delete_confirm: Option<Id>,
	automod_submitted: bool,
	tools: ToolsUi,
	community: CommunityDraft,
	banner: Art,
	splash: Art,
	/// The file being chosen, with its request number once the desktop has picked it up.
	file: Option<(ServerFile, Option<u64>)>,
	file_error: Option<&'static str>,
}

impl MessagingUi {
	/// Whether a finished file choice for this server still has somewhere to go.
	pub fn accepts_server_file(&self, guild: Id) -> bool {
		self.server_settings.guild() == Some(guild) && self.server_settings.file.is_some()
	}
	pub fn take_server_file_request(&mut self) -> Option<((u64, Id, u64), ServerFile)> {
		let (generation, guild) = self.server_settings.scope?;
		let editor = &mut self.server_settings;
		if editor.file.is_none() && editor.tools.choosing_sound {
			editor.file = Some((ServerFile::Sound, None));
		}
		let (kind, request) = editor.file.as_mut()?;
		if request.is_some() {
			return None;
		}
		self.server_file_sequence = self.server_file_sequence.wrapping_add(1);
		*request = Some(self.server_file_sequence);
		Some(((generation, guild, self.server_file_sequence), *kind))
	}
	pub fn accept_server_file(
		&mut self,
		ctx: &egui::Context,
		scope: (u64, Id, u64),
		kind: ServerFile,
		result: Result<Option<ServerFileData>, &'static str>,
	) {
		let editor = &mut self.server_settings;
		if editor.scope != Some((scope.0, scope.1)) || editor.file != Some((kind, Some(scope.2))) {
			return;
		}
		editor.file = None;
		let art = match kind {
			ServerFile::Sound => {
				editor.tools.accept_sound(result);
				return;
			}
			ServerFile::Banner => &mut editor.banner,
			ServerFile::Splash => &mut editor.splash,
		};
		match result {
			Ok(Some(file)) => {
				art.preview = file.preview.map(|image| {
					ctx.load_texture("server-art-draft", image, egui::TextureOptions::LINEAR)
				});
				art.edit = Patch::Value(file.uri);
				editor.file_error = None;
			}
			Ok(None) => {}
			Err(error) => editor.file_error = Some(error),
		}
	}
	/// Select the engagement page in the offline preview harness.
	pub fn preview_server_engagement(&mut self) {
		self.server_settings.page = Page::Engagement;
	}
	/// Select the safety page in the offline preview harness.
	pub fn preview_server_safety(&mut self) {
		self.server_settings.page = Page::Safety;
	}
	pub fn preview_server_roles(
		&mut self,
		state: &mut State,
		guild: Id,
		role: Option<Id>,
	) -> Option<Command> {
		if !state.can_open_role_settings(guild) {
			return None;
		}
		self.settings.open = false;
		self.server_settings = Editor {
			scope: Some((state.generation, guild)),
			page: Page::Roles,
			..Editor::default()
		};
		self.server_settings.roles.select(role, guild);
		self.server_settings.roles.load(state, guild)
	}
	pub fn take_server_role_icon_request(&mut self) -> Option<(u64, Id, Id, u64)> {
		let (generation, guild) = self.server_settings.scope?;
		let role = self.server_settings.roles.take_icon_request()?;
		self.server_role_icon_sequence = self.server_role_icon_sequence.wrapping_add(1);
		self.server_settings.roles.icon_request = self.server_role_icon_sequence;
		Some((generation, guild, role, self.server_role_icon_sequence))
	}
	pub fn accept_server_role_icon(
		&mut self,
		ctx: &egui::Context,
		scope: (u64, Id, Id, u64),
		result: Result<Option<(String, egui::ColorImage)>, &'static str>,
	) {
		if self.server_settings.scope == Some((scope.0, scope.1)) {
			self.server_settings
				.roles
				.accept_icon(ctx, scope.2, scope.3, result);
		}
	}
	/// Opens the Members page with some rows picked for a bulk action.
	#[cfg(feature = "demo")]
	pub fn preview_member_selection(
		&mut self,
		state: &mut State,
		guild: Id,
		users: impl IntoIterator<Item = Id>,
	) {
		self.open_server_page(state, guild, client_core::server_guide::Page::Members);
		self.community
			.members
			.preview_selection(state, guild, users);
	}
	pub fn preview_server_admin(
		&mut self,
		state: &mut State,
		guild: Id,
		page: &str,
	) -> Option<Command> {
		if matches!(page, "roles" | "role-editor" | "role-permissions") {
			let command = self.preview_server_roles(state, guild, None);
			if page != "roles" {
				self.server_settings
					.roles
					.preview_editor(page == "role-permissions");
			}
			return command;
		}
		let webhooks = page == "webhooks";
		let expand_audit = page == "audit-log-expanded";
		let settings_page = match page {
			"engagement" => Some(Page::Engagement),
			"safety" => Some(Page::Safety),
			"tag" => Some(Page::Tag),
			"boosts" => Some(Page::Boosts),
			"soundboard" => Some(Page::Soundboard),
			"access" => Some(Page::Access),
			"bans" => Some(Page::Bans),
			"automod" | "automod-rule" => Some(Page::AutoMod),
			"community" => Some(Page::Community),
			"template" => Some(Page::Template),
			_ => None,
		};
		if let Some(target) = settings_page {
			if !target.allowed(state, guild) {
				return None;
			}
			self.settings.open = false;
			self.server_settings = Editor {
				scope: Some((state.generation, guild)),
				page: target,
				..Editor::default()
			};
			if page == "automod-rule" {
				self.server_settings.tools.preview_rule();
			}
			return target
				.tool()
				.and_then(|tool| self.server_settings.tools.load(state, guild, tool));
		}
		let page = if matches!(page, "audit-log" | "audit-log-expanded") {
			Page::AuditLog
		} else if matches!(page, "integrations" | "webhooks") {
			Page::Integrations
		} else if page == "invites" {
			Page::Invites
		} else if page == "members" {
			Page::Members
		} else if page == "bans" {
			Page::Bans
		} else if page == "stickers" {
			Page::Stickers
		} else {
			Page::Emoji
		};
		if !page.allowed(state, guild) {
			return None;
		}
		self.settings.open = false;
		self.server_settings = Editor {
			scope: Some((state.generation, guild)),
			page,
			..Editor::default()
		};
		if page == Page::AuditLog {
			self.server_settings.audit_log.preview(expand_audit);
			self.server_settings.audit_log.load(state, guild)
		} else if page == Page::Integrations {
			self.server_settings.integrations.preview(webhooks);
			self.server_settings.integrations.load(state, guild)
		} else if page == Page::Invites {
			self.server_settings.invites.load(state, guild)
		} else if page == Page::Stickers {
			self.server_settings.stickers.load(state, guild)
		} else if page == Page::Bans {
			self.server_settings.bans.load(state, guild)
		} else {
			self.server_settings.admin.load(state, guild)
		}
	}
	pub fn accepts_server_emoji_drops(&self) -> bool {
		self.server_settings.is_open() && self.server_settings.page == Page::Emoji
	}
	pub fn take_server_sticker_request(&mut self) -> Option<(u64, Id, u64)> {
		let (generation, guild) = self.server_settings.scope?;
		if !self.server_settings.stickers.take_request() {
			return None;
		}
		self.server_sticker_sequence = self.server_sticker_sequence.wrapping_add(1);
		self.server_settings.stickers.request = self.server_sticker_sequence;
		Some((generation, guild, self.server_sticker_sequence))
	}
	pub fn accept_server_sticker(
		&mut self,
		ctx: &egui::Context,
		scope: (u64, Id, u64),
		result: Result<Option<crate::server_stickers::PreparedSticker>, &'static str>,
	) {
		if self.server_settings.scope == Some((scope.0, scope.1))
			&& self.server_settings.stickers.request == scope.2
		{
			self.server_settings.stickers.accept(ctx, result);
		}
	}
	pub fn take_sound_request(&mut self) -> Option<(u64, Id, u64)> {
		let (generation, guild) = self.server_settings.scope?;
		if !self.server_settings.sound_requested {
			return None;
		}
		self.server_settings.sound_requested = false;
		self.server_sound_sequence = self.server_sound_sequence.wrapping_add(1);
		self.server_settings.sound_request = self.server_sound_sequence;
		Some((generation, guild, self.server_sound_sequence))
	}
	pub fn accept_sound(
		&mut self,
		ctx: &egui::Context,
		scope: (u64, Id, u64),
		result: Result<Option<(String, String)>, &'static str>,
	) {
		let _ = ctx;
		if self.server_settings.scope != Some((scope.0, scope.1))
			|| self.server_settings.sound_request != scope.2
		{
			return;
		}
		match result {
			Ok(Some((name, uri))) => {
				if self.server_settings.sound_name.is_empty() {
					self.server_settings.sound_name = name;
				}
				self.server_settings.sound_data = Some(uri);
				self.server_settings.sound_error = None;
			}
			Ok(None) => {}
			Err(error) => self.server_settings.sound_error = Some(error),
		}
	}
	pub fn queue_server_emoji_drop(&mut self, paths: Vec<std::path::PathBuf>) {
		if self.accepts_server_emoji_drops() {
			self.server_settings.admin.queue_files(paths);
		}
	}
	pub fn take_server_emoji_request(&mut self) -> Option<(u64, Id, u64, Vec<std::path::PathBuf>)> {
		let (generation, guild) = self.server_settings.scope?;
		let paths = self.server_settings.admin.take_files()?;
		self.server_emoji_sequence = self.server_emoji_sequence.wrapping_add(1);
		self.server_settings.admin.request = self.server_emoji_sequence;
		Some((generation, guild, self.server_emoji_sequence, paths))
	}
	pub fn accept_server_emojis(
		&mut self,
		ctx: &egui::Context,
		scope: (u64, Id, u64),
		result: Result<Vec<(String, String, bool, egui::ColorImage)>, &'static str>,
	) {
		if self.server_settings.scope == Some((scope.0, scope.1))
			&& self.server_settings.admin.request == scope.2
		{
			self.server_settings.admin.accept_files(ctx, result);
		}
	}
	pub fn has_server_settings_changes(&self) -> bool {
		self.server_settings.is_open()
			&& (self.server_settings.dirty()
				|| self.server_settings.submitted
				|| self.server_settings.icon_pending
				|| self.server_settings.file.is_some())
			|| self.server_settings.tools.changed_since_load()
			|| self.server_settings.admin.has_changes()
			|| self.server_settings.stickers.has_changes()
			|| self.server_settings.roles.has_changes()
			|| self.server_settings.invites.busy()
			|| self.server_settings.integrations.has_changes()
	}
	/// Opens the same permission-checked editor used by the server menu.
	pub fn preview_server_settings(&mut self, state: &mut State, guild: Id) -> Option<Command> {
		if !state.can_manage_guild(guild) {
			if state.can_open_role_settings(guild) {
				return self.preview_server_roles(state, guild, None);
			}
			if state.can_open_emoji_settings(guild) {
				return self.preview_server_admin(state, guild, "emoji");
			}
			if state.can_open_sticker_settings(guild) {
				return self.preview_server_admin(state, guild, "stickers");
			}
			if state.can_open_ban_settings(guild) {
				return self.preview_server_admin(state, guild, "bans");
			}
			if state.can_open_integration_settings(guild) {
				return self.preview_server_admin(state, guild, "integrations");
			}
			if state.can_open_audit_log_settings(guild) {
				return self.preview_server_admin(state, guild, "audit-log");
			}
			if state.can_open_ban_settings(guild) {
				return self.preview_server_admin(state, guild, "bans");
			}
			return None;
		}
		self.settings.open = false;
		self.server_settings = Editor {
			scope: Some((state.generation, guild)),
			..Editor::default()
		};
		if state.server_settings.guild == Some(guild) && state.server_settings.snapshot.is_some() {
			None
		} else {
			state.load_server_settings(guild)
		}
	}

	/// Opens the same editor directly on a requested page, for context-menu shortcuts.
	pub fn preview_server_settings_page(
		&mut self,
		state: &mut State,
		guild: Id,
		page: &str,
	) -> Option<Command> {
		let command = self.preview_server_settings(state, guild);
		if self.server_settings.scope.map(|(_, open)| open) == Some(guild) {
			let target = match page {
				"tag" => Page::Tag,
				"boost" => Page::Boosts,
				"access" => Page::Access,
				"app-directory" => Page::AppDirectory,
				"community" => Page::Community,
				"onboarding" => Page::Onboarding,
				"insights" => Page::Insights,
				"web-page" => Page::Web,
				"discovery" => Page::Discovery,
				_ => Page::Profile,
			};
			if target.allowed(state, guild) {
				self.server_settings.page = target;
			}
		}
		command
	}

	pub fn take_server_icon_request(&mut self) -> Option<(u64, Id, u64)> {
		let editor = &mut self.server_settings;
		if !std::mem::take(&mut editor.icon_requested) {
			return None;
		}
		self.server_icon_sequence = self.server_icon_sequence.wrapping_add(1);
		editor.icon_request = self.server_icon_sequence;
		editor
			.scope
			.map(|(generation, guild)| (generation, guild, editor.icon_request))
	}

	pub fn accept_server_icon(
		&mut self,
		ctx: &egui::Context,
		scope: (u64, Id, u64),
		result: Result<Option<(String, egui::ColorImage)>, &'static str>,
	) {
		let editor = &mut self.server_settings;
		if editor.scope != Some((scope.0, scope.1))
			|| editor.icon_request != scope.2
			|| !editor.icon_pending
		{
			return;
		}
		editor.icon_pending = false;
		match result {
			Ok(Some((data, image)))
				if data.len() <= model::server_settings::MAX_ICON_DATA_URI
					&& image.resolution()[0] <= 512
					&& image.resolution()[1] <= 512 =>
			{
				editor.icon = Patch::Value(data);
				editor.icon_preview = Some(ctx.load_texture(
					"server-icon-draft",
					image,
					egui::TextureOptions::LINEAR,
				));
				editor.icon_error = None;
			}
			Ok(Some(_)) => editor.icon_error = Some("server-settings-error-icon-too-large"),
			Ok(None) => {}
			Err(error) => editor.icon_error = Some(error),
		}
	}
}

impl Editor {
	pub fn guild(&self) -> Option<Id> {
		self.scope.map(|(_, guild)| guild)
	}
	pub fn navigate_away(&mut self, state: &mut State) -> bool {
		if !self.is_open() {
			return true;
		}
		if self.integrations.has_changes()
			|| self.roles.has_changes()
			|| self.invites.busy()
			|| self.dirty()
			|| self.tools.has_changes(state)
			|| self.admin.has_changes()
			|| state.server_admin.saving
			|| state.server_settings.saving
		{
			self.admin.navigation_error();
			return false;
		}
		*self = Self::default();
		state.close_server_settings();
		state.close_server_admin();
		true
	}
	pub fn is_open(&self) -> bool {
		self.scope.is_some()
	}
	fn dirty(&self) -> bool {
		self.draft != self.baseline
			|| [&self.icon, &self.banner.edit, &self.splash.edit]
				.into_iter()
				.any(|art| !matches!(art, Patch::Absent))
	}
	fn reset(&mut self) {
		self.draft.clone_from(&self.baseline);
		self.icon = Patch::Absent;
		self.icon_preview = None;
		self.icon_error = None;
		self.banner = Art::default();
		self.splash = Art::default();
		self.file_error = None;
		self.form_error = None;
		self.icon_requested = false;
		self.icon_pending = false;
	}
	pub fn show(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		avatars: &mut Avatars,
		profile: &mut crate::profiles::ProfileSession,
		audio: &mut crate::AudioUi,
		commands: &mut Vec<Command>,
	) {
		let Some((generation, guild)) = self.scope else {
			return;
		};
		if generation != state.generation
			|| !(state.can_manage_guild(guild)
				|| state.can_open_emoji_settings(guild)
				|| state.can_open_sticker_settings(guild)
				|| state.can_open_member_settings(guild)
				|| state.can_open_role_settings(guild)
				|| state.can_open_integration_settings(guild)
				|| state.can_open_invite_settings(guild)
				|| state.can_open_ban_settings(guild)
				|| state.can_open_auto_moderation_settings(guild)
				|| state.can_open_audit_log_settings(guild))
			|| !state.guilds.iter().any(|known| known.id == guild)
		{
			*self = Self::default();
			state.close_server_settings();
			state.close_server_admin();
			return;
		}
		if !self.page.allowed(state, guild) {
			if !state.can_manage_guild(guild) {
				self.draft = None;
				self.baseline = None;
				self.icon = Patch::Absent;
				self.icon_preview = None;
				self.icon_pending = false;
				self.icon_requested = false;
				self.banner = Art::default();
				self.splash = Art::default();
			}
			self.page = if state.can_manage_guild(guild) {
				Page::Profile
			} else if state.can_open_role_settings(guild) {
				Page::Roles
			} else if state.can_open_emoji_settings(guild) {
				Page::Emoji
			} else if state.can_open_sticker_settings(guild) {
				Page::Stickers
			} else if state.can_open_member_settings(guild) {
				Page::Members
			} else if state.can_open_ban_settings(guild) {
				Page::Bans
			} else if state.can_open_auto_moderation_settings(guild) {
				Page::AutoMod
			} else if state.can_open_integration_settings(guild) {
				Page::Integrations
			} else if state.can_open_invite_settings(guild) {
				Page::Invites
			} else if state.can_open_audit_log_settings(guild) {
				Page::AuditLog
			} else {
				Page::Bans
			};
			self.admin = crate::server_admin::Admin::default();
			self.stickers = crate::server_stickers::StickersUi::default();
			self.roles = crate::server_roles::RolesUi::default();
			self.invites = crate::server_invites::InvitesUi::default();
			self.integrations = crate::server_integrations::IntegrationsUi::default();
			self.audit_log = crate::server_audit_log::AuditLogUi::default();
			self.bans = crate::server_admin::BansUi::default();
			self.tools = ToolsUi::default();
			self.file = None;
			state.close_server_admin();
		}
		self.tools.sync(state);
		if let Some(tool) = self.page.tool()
			&& (tool != Tool::Vanity
				|| self
					.draft
					.as_ref()
					.is_some_and(server_pages::vanity_unlocked))
			&& let Some(command) = self.tools.load(state, guild, tool)
		{
			commands.push(command);
		}
		self.invites.sync(state, guild);
		if self.page == Page::AuditLog
			&& let Some(command) = self.audit_log.load(state, guild)
		{
			commands.push(command);
		}
		self.integrations.sync(state, guild);
		if matches!(self.page, Page::Integrations | Page::AppDirectory)
			&& let Some(command) = self.integrations.load(state, guild)
		{
			commands.push(command);
		}
		if matches!(self.page, Page::Invites | Page::Access)
			&& let Some(command) = self.invites.load(state, guild)
		{
			commands.push(command);
		}
		if self.page == Page::Roles
			&& let Some(command) = self.roles.load(state, guild)
		{
			commands.push(command);
		}
		if self.page == Page::Emoji
			&& let Some(command) = self.admin.load(state, guild)
		{
			commands.push(command);
		}
		if self.page == Page::Stickers
			&& let Some(command) = self.stickers.load(state, guild)
		{
			commands.push(command);
		}
		if self.page == Page::Bans
			&& let Some(command) = self.bans.load(state, guild)
		{
			commands.push(command);
		}
		if self.page == Page::AutoMod
			&& state.server_admin.guild != Some(guild)
			&& !state.server_admin.pending
			&& let Some(command) = state
				.request_server_admin(guild, model::server_admin::Action::LoadAutoModerationRules)
		{
			commands.push(command);
		}
		if state.server_settings.guild == Some(guild) {
			if self.submitted && !state.server_settings.pending {
				self.submitted = false;
				if state.server_settings.error.is_none() {
					self.baseline.clone_from(&state.server_settings.snapshot);
					self.reset();
				}
			}
			if (self.draft.is_none() || self.revision != state.server_settings.revision)
				&& let Some(snapshot) = &state.server_settings.snapshot
			{
				let changes = self
					.baseline
					.as_ref()
					.zip(self.draft.as_ref())
					.map(|(before, draft)| Edit::between(before, draft));
				let mut draft = snapshot.clone();
				if let Some(changes) = changes {
					changes.apply(&mut draft);
				}
				self.draft = Some(draft);
				self.baseline = Some(snapshot.clone());
				self.revision = state.server_settings.revision;
			}
		}
		let overlay = self.invites.overlay_open()
			|| self.integrations.overlay_open()
			|| self.tools.overlay_open();
		let settings_bar = self.dirty() || state.server_settings.saving;
		let roles_bar = self.page == Page::Roles && self.roles.has_changes();
		let access_bar = self.page == Page::Access && self.tools.access_changed(state);
		let close = dialog::SettingsShell::new("server-settings")
			.save_bar(settings_bar || roles_bar || access_bar)
			.show(ctx, |ui, region| match region {
				dialog::ShellRegion::Navigation { compact } => {
					self.navigation(ui, state, guild, compact, avatars);
				}
				dialog::ShellRegion::SaveBar => {
					if settings_bar {
						dialog::save_bar_frame(ctx)
							.show(ui, |ui| self.save_bar(ui, state, commands));
					}
					if roles_bar {
						dialog::save_bar_frame(ctx)
							.show(ui, |ui| self.roles.save_bar(ui, state, guild, commands));
					}
					if access_bar {
						dialog::save_bar_frame(ctx)
							.show(ui, |ui| self.tools.save_bar(ui, state, guild, commands));
					}
				}
				// Pages that virtualize their own list own the only vertical scrollbar;
				// wrapping them again would nest two scroll areas over one list.
				dialog::ShellRegion::Body if self.scrolling_page() => {
					dialog::page_fade(
						ui,
						egui::Id::unique(("server-settings-content", self.page as u8)),
					);
					dialog::fixed_width(ui, |ui| {
						self.page_body(ui, state, guild, avatars, profile, audio, commands);
					});
				}
				dialog::ShellRegion::Body => {
					dialog::settings_page(ui, ("server-settings-content", self.page as u8), |ui| {
						self.page_body(ui, state, guild, avatars, profile, audio, commands);
					});
				}
			});
		if self.page == Page::Invites {
			self.invites.overlays(ctx, state, guild, avatars, commands);
		}
		if self.page == Page::Integrations {
			self.integrations.overlays(ctx, state, guild, commands);
		}
		self.tools.overlays(ctx, state, guild, commands);
		if !overlay && close {
			if self.dirty()
				|| state.server_settings.saving
				|| self.admin.has_changes()
				|| self.stickers.has_changes()
				|| self.roles.has_changes()
				|| self.integrations.has_changes()
				|| self.tools.has_changes(state)
				|| self.invites.busy()
				|| state.server_admin.saving
			{
				self.discard = true;
			} else {
				self.scope = None;
				self.tools = ToolsUi::default();
				self.file = None;
				self.roles = crate::server_roles::RolesUi::default();
				self.stickers = crate::server_stickers::StickersUi::default();
				self.invites = crate::server_invites::InvitesUi::default();
				self.integrations = crate::server_integrations::IntegrationsUi::default();
				self.audit_log = crate::server_audit_log::AuditLogUi::default();
				self.bans = crate::server_admin::BansUi::default();
				state.close_server_settings();
				state.close_server_admin();
			}
		}
		if self.discard {
			let busy =
				state.server_settings.saving || state.server_admin.saving || self.invites.busy();
			let mut confirmation = dialog::Confirm::new(
				"discard-server-settings",
				"channel-menu-discard-title",
				"server-settings-discard-message",
			)
			.danger()
			.confirm_label("channel-menu-discard-confirm")
			.cancel_label("channel-menu-discard-keep")
			.enabled(!busy);
			if busy {
				confirmation =
					confirmation.note(dialog::Level::Info, "server-settings-wait-for-save");
			}
			match confirmation.show(ctx) {
				Some(dialog::Choice::Confirmed) => {
					*self = Self::default();
					state.close_server_settings();
					state.close_server_admin();
				}
				Some(dialog::Choice::Cancelled) => self.discard = false,
				None => {}
			}
		}
		if self.delete {
			self.delete_dialog(ctx, state, guild, commands);
		}
	}

	/// The page list: a sidebar when `compact` is off, inline tabs above the page otherwise.
	/// Opens a page; Members lives above the channels instead of in these settings.
	fn pick(&mut self, page: Page) {
		if page == Page::Members {
			self.members_requested = true;
		} else {
			self.page = page;
		}
	}
	fn navigation(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		compact: bool,
		avatars: &mut Avatars,
	) {
		const PAGES: [Page; 23] = [
			Page::Profile,
			Page::Tag,
			Page::Engagement,
			Page::Boosts,
			Page::Emoji,
			Page::Stickers,
			Page::Soundboard,
			Page::Members,
			Page::Roles,
			Page::Invites,
			Page::Access,
			Page::Integrations,
			Page::AppDirectory,
			Page::Safety,
			Page::AuditLog,
			Page::Bans,
			Page::AutoMod,
			Page::Community,
			Page::Onboarding,
			Page::Insights,
			Page::Web,
			Page::Discovery,
			Page::Template,
		];
		let before = self.page;
		let colors = design::palette(ui);
		if compact {
			ui.horizontal_wrapped(|ui| {
				for page in PAGES {
					if page.allowed(state, guild) {
						let label = crate::i18n::translate_if_key(page.label());
						if ui.selectable_label(self.page == page, label).clicked() {
							self.pick(page);
						}
					}
				}
			});
		} else {
			self.navigation_header(ui, state, guild, avatars);
			ui.add_space(12.0);
			let mut first = true;
			for (title, pages) in GROUPS {
				if !pages.iter().any(|page| page.allowed(state, guild)) {
					continue;
				}
				if !std::mem::take(&mut first) {
					ui.add_space(10.0);
					ui.separator();
					ui.add_space(8.0);
					if !title.is_empty() {
						ui.label(design::eyebrow(
							ui,
							crate::i18n::translate_if_key(title),
							colors.muted,
						));
					}
				}
				for &page in pages {
					if !page.allowed(state, guild) {
						continue;
					}
					let label = if page == Page::Community
						&& self.draft.as_ref().is_some_and(|draft| !draft.community())
					{
						"server-community-enable"
					} else {
						page.label()
					};
					let item =
						crate::settings::nav_icon_item(ui, label, page.icon(), self.page == page);
					if page == Page::Members {
						crate::icons::paint(
							ui.painter(),
							Icon::External,
							egui::Rect::from_center_size(
								item.rect.right_center() - egui::vec2(18.0, 0.0),
								egui::Vec2::splat(14.0),
							),
							design::palette(ui).muted,
						);
					}
					if item.clicked() {
						self.pick(page);
					}
				}
				if pages.contains(&Page::Integrations) && state.can_manage_guild(guild) {
					let response = crate::settings::nav_icon_item(
						ui,
						"server-settings-app-directory",
						Icon::Compass,
						false,
					);
					let mark = egui::Rect::from_center_size(
						response.rect.right_center() - egui::vec2(16.0, 0.0),
						egui::Vec2::splat(13.0),
					);
					crate::icons::paint(ui.painter(), Icon::External, mark, colors.muted);
					if response.clicked() {
						ui.ctx().open_url(egui::OpenUrl::new_tab(
							"https://discord.com/application-directory",
						));
					}
				}
			}
		}
		if self.page != before && !state.server_admin.pending {
			// A failure on one page must not keep the next one from loading.
			state.server_admin.error = None;
			self.tools.error = None;
		}
		if state.can_delete_server(guild) {
			if !compact {
				ui.add_space(10.0);
				ui.separator();
				ui.add_space(8.0);
			}
			if dialog::danger_nav_item(ui, "server-settings-delete-server-button-delete-server")
				.clicked()
			{
				state.clear_server_action_result(guild);
				self.delete = true;
				self.delete_name.clear();
			}
		}
	}

	/// The server's icon, name and member count above the page list.
	fn navigation_header(
		&self,
		ui: &mut egui::Ui,
		state: &State,
		guild: Id,
		avatars: &mut Avatars,
	) {
		let colors = design::palette(ui);
		let Some(known) = state.guild(guild) else {
			return;
		};
		let mut shown = known.clone();
		if let Some(draft) = &self.draft {
			shown.name.clone_from(&draft.name);
		}
		ui.horizontal(|ui| {
			ui.spacing_mut().item_spacing.x = 10.0;
			if let Some(texture) = &self.icon_preview {
				let (rect, _) =
					ui.allocate_exact_size(egui::Vec2::splat(40.0), egui::Sense::hover());
				egui::Image::from_texture(texture)
					.corner_radius(12)
					.paint_at(ui, rect);
			} else {
				if matches!(self.icon, Patch::Null) {
					shown.icon = None;
				}
				let (rect, _) =
					ui.allocate_exact_size(egui::Vec2::splat(40.0), egui::Sense::hover());
				avatars.paint_guild(ui, &shown, rect, state.demo, 12);
			}
			ui.vertical(|ui| {
				ui.spacing_mut().item_spacing.y = 0.0;
				ui.add(
					egui::Label::new(
						design::semibold(ui, &shown.name, 15.0).color(colors.text_strong),
					)
					.truncate(),
				);
				let members = self.draft.as_ref().and_then(|draft| draft.member_count);
				let subtitle = members.map_or_else(
					|| crate::i18n::translate("server-settings-nav-title"),
					|count| {
						format!(
							"{count} {}",
							crate::i18n::translate("server-settings-preview-members")
						)
					},
				);
				ui.add(
					egui::Label::new(egui::RichText::new(subtitle).size(12.0).color(colors.muted))
						.truncate(),
				);
			});
		});
	}

	fn delete_dialog(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		let Some(name) = state.guild(guild).map(|guild| guild.name.clone()) else {
			self.delete = false;
			return;
		};
		if !state.can_delete_server(guild) {
			self.delete = false;
			return;
		}
		let pending = state.server_action_pending();
		let reason = state.delete_server_reason(guild);
		let mut delete = false;
		let mut close = false;
		let response = dialog::Dialog::new(
			"delete-server",
			format!(
				"{} '{name}'",
				crate::i18n::translate("server-settings-delete-dialog-delete")
			),
		)
		.subtitle(format!(
			"{} {name}? {}",
			crate::i18n::translate("server-settings-delete-dialog-are-you-sure-you-want-to-delete"),
			crate::i18n::translate("server-settings-delete-dialog-this-action-cannot-be-undone")
		))
		.danger()
		.width(520.0)
		.show(ctx, |d| {
			d.content(|ui| {
				let label = dialog::label(ui, "server-settings-delete-dialog-enter-server-name");
				dialog::input(
					ui,
					egui::TextEdit::singleline(&mut self.delete_name)
						.char_limit(100)
						.desired_width(f32::INFINITY),
				)
				.labelled_by(label.id);
				if let Some(reason) = reason {
					dialog::notice(ui, dialog::Level::Warning, reason);
				} else if let Some(status) = state.server_action_status(guild) {
					dialog::notice(ui, dialog::Level::Error, status);
				}
				if state.demo {
					dialog::hint(
						ui,
						"server-settings-delete-dialog-offline-preview-no-server-changes",
					);
				}
			});
			d.footer(|ui| {
				ui.add_enabled_ui(
					!pending && reason.is_none() && self.delete_name == name,
					|ui| {
						delete = dialog::action(
							ui,
							if pending {
								"server-settings-delete-dialog-deleting"
							} else {
								"server-settings-delete-dialog-delete-server"
							},
							dialog::Action::Danger,
						)
						.clicked();
					},
				);
				close |= dialog::action(
					ui,
					"server-settings-delete-dialog-cancel",
					dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		if delete && let Some(command) = state.delete_server(guild) {
			commands.push(command);
		}
		if (close || response.close) && !pending {
			self.delete = false;
			self.delete_name.clear();
		}
	}

	/// Pages whose own virtualized list scrolls; they must not sit inside a second scroll area.
	fn scrolling_page(&self) -> bool {
		match self.page {
			Page::AuditLog | Page::Invites | Page::Bans => true,
			Page::Roles => self.roles.editing(),
			Page::Integrations => self.integrations.scrolls_itself(),
			_ => false,
		}
	}

	/// One page of settings content, with no scroll chrome of its own.
	#[allow(clippy::too_many_arguments)]
	fn page_body(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		avatars: &mut Avatars,
		profile: &mut crate::profiles::ProfileSession,
		_audio: &mut crate::AudioUi,
		commands: &mut Vec<Command>,
	) {
		match self.page {
			Page::Template => {
				self.tools.template(ui, state, guild, commands);
				return;
			}
			Page::AuditLog => {
				self.audit_log.show(ui, state, guild, avatars, commands);
				return;
			}
			Page::Integrations => {
				self.integrations.show(ui, state, guild, avatars, commands);
				return;
			}
			Page::Invites => {
				self.invites.show(ui, state, guild, avatars, commands);
				return;
			}
			Page::Bans => {
				self.bans.show(ui, state, guild, avatars, commands);
				return;
			}
			Page::Roles => {
				self.roles.show(ui, state, guild, avatars, commands);
				if std::mem::take(&mut self.roles.boosts) && !self.roles.has_changes() {
					self.page = Page::Boosts;
				}
				return;
			}
			Page::Stickers => {
				self.stickers.show(ui, state, guild, avatars, commands);
				return;
			}
			Page::Emoji => {
				self.admin
					.show(ui, state, guild, avatars, profile, commands);
				return;
			}
			Page::AppDirectory => {
				self.app_directory(ui, state, guild);
				return;
			}
			Page::Soundboard => {
				self.soundboard(ui, state, guild, commands);
				return;
			}
			Page::AutoMod => {
				self.automod(ui, state, guild, commands);
				return;
			}
			Page::Profile
			| Page::Tag
			| Page::Engagement
			| Page::Boosts
			| Page::Access
			| Page::Safety
			| Page::Community
			| Page::Members
			| Page::Onboarding
			| Page::Insights
			| Page::Web
			| Page::Discovery => {}
		}
		if let Some(error) = state.server_settings.error {
			dialog::notice(ui, dialog::Level::Error, error);
			if !state.server_settings.pending
				&& ui
					.button(crate::i18n::translate(
						"server-settings-page-body-reload-server-settings",
					))
					.clicked()
				&& let Some(command) = state.load_server_settings(guild)
			{
				commands.push(command);
			}
		}
		if self.draft.is_none() {
			if state.server_settings.pending {
				pending_page(ui, self.page, guild);
			} else if !state.gateway_connected && !state.demo {
				ui.weak(crate::i18n::translate(
					"server-settings-page-body-reconnect-to-load-server-settings",
				));
			} else if ui
				.button(crate::i18n::translate(
					"server-settings-page-body-load-server-settings",
				))
				.clicked()
				&& let Some(command) = state.load_server_settings(guild)
			{
				commands.push(command);
			}
			return;
		}
		ui.add_enabled_ui(!state.server_settings.pending, |ui| {
			self.settings_page(ui, state, guild, avatars, commands);
		});
	}

	fn app_directory(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) {
		page_heading(ui, Page::AppDirectory);
		ui.add_space(8.0);
		design::notice(
			ui,
			design::Level::Info,
			"Apps are the official Discord applications and bots installed in this server. SereinK extensions are separate and live in their own settings.",
		);
		ui.add_space(16.0);
		design::section(ui, "Installed apps", None);
		design::card(ui, |ui| {
			let Some(snapshot) = state
				.server_admin
				.integrations
				.as_ref()
				.filter(|snapshot| snapshot.guild == guild)
			else {
				ui.add(egui::Label::new(
					egui::RichText::new(if state.server_admin.pending {
						"Loading installed apps…"
					} else {
						"Installed apps are not loaded yet."
					})
					.size(13.0)
					.color(design::palette(ui).muted),
				));
				return;
			};
			let Some(apps) = &snapshot.integrations else {
				ui.add(egui::Label::new(
					egui::RichText::new(
						"Discord did not return the installed app list for this account.",
					)
					.size(13.0)
					.color(design::palette(ui).muted),
				));
				return;
			};
			if apps.is_empty() {
				ui.add(egui::Label::new(
					egui::RichText::new("No apps are installed in this server yet.")
						.size(13.0)
						.color(design::palette(ui).muted),
				));
				return;
			}
			let colors = design::palette(ui);
			for (index, app) in apps.iter().enumerate() {
				if index > 0 {
					design::card_divider(ui);
				}
				ui.horizontal(|ui| {
					ui.vertical(|ui| {
						ui.label(design::semibold(ui, &app.name, 14.0));
						let detail = app
							.application
							.as_ref()
							.map_or("", |application| application.description.as_str());
						if !detail.is_empty() {
							ui.add(
								egui::Label::new(
									egui::RichText::new(detail).size(12.0).color(colors.muted),
								)
								.truncate(),
							);
						}
					});
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
						ui.label(
							egui::RichText::new(if app.enabled { "Enabled" } else { "Disabled" })
								.size(12.0)
								.color(if app.enabled {
									colors.positive
								} else {
									colors.muted
								}),
						);
					});
				});
			}
		});
		ui.add_space(16.0);
		ui.horizontal_wrapped(|ui| {
			if ui.button("Open App Directory").clicked() {
				ui.ctx().open_url(egui::OpenUrl::new_tab(
					"https://discord.com/application-directory",
				));
			}
			if ui.button("Manage in Integrations").clicked() {
				self.page = Page::Integrations;
			}
		});
	}

	/// Server soundboard administration over Discord's documented soundboard API:
	/// list, upload (MP3/Ogg data URI), rename/volume, and delete the server's sounds.
	fn soundboard(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		use model::server_admin::Action;
		page_heading(ui, Page::Soundboard);
		ui.set_max_width(ui.available_width().min(850.0));
		if state.server_admin.guild != Some(guild)
			&& !state.server_admin.pending
			&& let Some(command) = state.request_server_admin(guild, Action::LoadSounds)
		{
			commands.push(command);
		}
		if self.sound_submitted && !state.server_admin.pending {
			self.sound_submitted = false;
			if state.server_admin.error.is_none() {
				self.sound_data = None;
				self.sound_name.clear();
			}
		}
		let pending = state.server_admin.pending;
		let mut action: Option<Action> = None;
		if let Some(error) = state.server_admin.error {
			dialog::notice(ui, dialog::Level::Error, error);
			ui.add_space(8.0);
		}
		if let Some(error) = self.sound_error {
			dialog::notice(ui, dialog::Level::Error, error);
			ui.add_space(8.0);
		}
		design::notice(
			ui,
			design::Level::Info,
			"Discord's soundboard API. Uploads are MP3 or Ogg files up to 512 KB and about 5 seconds; members play sounds from voice channels.",
		);
		ui.add_space(16.0);
		design::section(ui, "Sounds in this server", None);
		let sounds: Vec<model::soundboard::Sound> = state
			.server_admin
			.sounds
			.clone()
			.filter(|_| state.server_admin.guild == Some(guild))
			.unwrap_or_default();
		design::card(ui, |ui| {
			if sounds.is_empty() {
				ui.weak(if pending {
					"Loading sounds…"
				} else {
					"No sounds yet. Add one below."
				});
				return;
			}
			for (index, sound) in sounds.iter().enumerate() {
				if index > 0 {
					design::card_divider(ui);
				}
				ui.horizontal(|ui| {
					ui.vertical(|ui| {
						ui.label(design::semibold(ui, &sound.name, 14.0));
						ui.weak(format!(
							"Volume {:.0}%{}",
							sound.volume * 100.0,
							if sound.available {
								""
							} else {
								" · unavailable"
							}
						));
					});
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
						ui.add_enabled_ui(!pending, |ui| {
							if self.sound_delete_confirm == Some(sound.id) {
								if design::button(ui, "Confirm delete", design::ButtonKind::Danger)
									.clicked()
								{
									action = Some(Action::DeleteSound { sound: sound.id });
									self.sound_delete_confirm = None;
								}
								if design::button(ui, "Keep", design::ButtonKind::Neutral).clicked()
								{
									self.sound_delete_confirm = None;
								}
							} else {
								if design::button(ui, "Delete", design::ButtonKind::Danger)
									.clicked()
								{
									self.sound_delete_confirm = Some(sound.id);
								}
								let editing = self
									.sound_editing
									.as_ref()
									.is_some_and(|(id, ..)| *id == sound.id);
								if design::button(
									ui,
									if editing { "Close editor" } else { "Edit" },
									design::ButtonKind::Outline,
								)
								.clicked()
								{
									self.sound_editing = if editing {
										None
									} else {
										Some((
											sound.id,
											sound.name.clone(),
											sound.volume,
											sound.emoji_name.clone().unwrap_or_default(),
										))
									};
								}
							}
						});
					});
				});
				let editing_id = self.sound_editing.as_ref().map(|(id, ..)| *id);
				if editing_id == Some(sound.id) {
					let Some((_, name, volume, emoji)) = &mut self.sound_editing else {
						unreachable!()
					};
					ui.add_space(6.0);
					ui.horizontal(|ui| {
						design::input(
							ui,
							egui::TextEdit::singleline(name)
								.char_limit(32)
								.hint_text("Sound name"),
						);
						ui.add(
							egui::DragValue::new(volume)
								.range(0.0..=1.0)
								.speed(0.01)
								.suffix(" volume"),
						);
					});
					let save_edit = ui
						.horizontal(|ui| {
							design::input(
								ui,
								egui::TextEdit::singleline(emoji)
									.char_limit(64)
									.hint_text("Emoji (optional, blank clears)"),
							);
							ui.add_enabled_ui(!pending, |ui| {
								design::button(ui, "Save sound", design::ButtonKind::Primary)
									.clicked()
							})
							.inner
						})
						.inner;
					if save_edit {
						let emoji_patch = if emoji.is_empty() {
							model::Patch::Null
						} else {
							model::Patch::Value(emoji.clone())
						};
						action = Some(Action::EditSound {
							sound: sound.id,
							edit: model::soundboard::Edit {
								name: Some(name.clone()),
								volume: Some(*volume),
								emoji_name: emoji_patch,
								..Default::default()
							},
						});
					}
				}
			}
		});
		ui.add_space(24.0);
		design::section(
			ui,
			"Add a sound",
			Some("An MP3 or Ogg file up to 512 KB. The file name becomes the sound name."),
		);
		design::card(ui, |ui| {
			ui.horizontal_wrapped(|ui| {
				ui.add_enabled_ui(!pending, |ui| {
					if design::button(ui, "Choose sound file", design::ButtonKind::Primary)
						.clicked()
					{
						self.sound_requested = true;
					}
				});
				ui.weak(if self.sound_data.is_some() {
					"A sound file is ready to upload."
				} else {
					"No file chosen."
				});
			});
			ui.add_space(6.0);
			design::input(
				ui,
				egui::TextEdit::singleline(&mut self.sound_name)
					.char_limit(32)
					.hint_text("Sound name"),
			);
			ui.add_enabled_ui(
				!pending && self.sound_data.is_some() && !self.sound_name.trim().is_empty(),
				|ui| {
					if design::button(ui, "Upload sound", design::ButtonKind::Primary).clicked()
						&& let Some(data) = &self.sound_data
					{
						action = Some(Action::CreateSound {
							sound: model::soundboard::NewSound {
								name: self.sound_name.clone(),
								sound: data.clone(),
								volume: None,
								emoji_id: None,
								emoji_name: None,
							},
						});
					}
				},
			);
		});
		if let Some(action) = action
			&& let Some(command) = state.request_server_admin(guild, action)
		{
			commands.push(command);
			self.sound_submitted = true;
			self.sound_editing = None;
		}
	}

	fn automod_reset_form(&mut self) {
		use model::auto_moderation::{KEYWORD, MESSAGE_SEND};
		self.automod_name.clear();
		self.automod_trigger = KEYWORD;
		self.automod_event_type = MESSAGE_SEND;
		self.automod_keywords.clear();
		self.automod_regex.clear();
		self.automod_mention_limit.clear();
		self.automod_raid_protection = false;
		self.automod_preset_profanity = false;
		self.automod_preset_sexual = false;
		self.automod_preset_slurs = false;
		self.automod_allow_list.clear();
		self.automod_block = false;
		self.automod_alert = false;
		self.automod_alert_channel = None;
		self.automod_timeout = false;
		self.automod_timeout_minutes.clear();
		self.automod_custom_message.clear();
		self.automod_exempt_roles.clear();
		self.automod_exempt_channels.clear();
		self.automod_enabled = false;
		self.automod_editing = None;
		self.automod_delete_confirm = None;
	}

	fn automod_load_rule(&mut self, rule: &model::auto_moderation::Rule) {
		use model::auto_moderation::{
			BLOCK_MESSAGE, PROFANITY, SEND_ALERT_MESSAGE, SEXUAL_CONTENT, SLURS, TIMEOUT_MEMBER,
		};
		self.automod_name.clone_from(&rule.name);
		self.automod_trigger = rule.trigger_type;
		self.automod_event_type = rule.event_type;
		self.automod_keywords = rule.trigger_metadata.keyword_filter.join("\n");
		self.automod_regex = rule.trigger_metadata.regex_patterns.join("\n");
		self.automod_mention_limit = rule
			.trigger_metadata
			.mention_total_limit
			.map_or_else(String::new, |limit| limit.to_string());
		self.automod_raid_protection = rule.trigger_metadata.mention_raid_protection_enabled;
		self.automod_preset_profanity = rule.trigger_metadata.presets.contains(&PROFANITY);
		self.automod_preset_sexual = rule.trigger_metadata.presets.contains(&SEXUAL_CONTENT);
		self.automod_preset_slurs = rule.trigger_metadata.presets.contains(&SLURS);
		self.automod_allow_list = rule.trigger_metadata.allow_list.join("\n");
		let block = rule
			.actions
			.iter()
			.find(|action| action.kind == BLOCK_MESSAGE);
		self.automod_block = block.is_some();
		self.automod_custom_message = block
			.and_then(|action| action.custom_message.clone())
			.unwrap_or_default();
		let alert = rule
			.actions
			.iter()
			.find(|action| action.kind == SEND_ALERT_MESSAGE);
		self.automod_alert = alert.is_some();
		self.automod_alert_channel = alert.and_then(|action| action.channel_id);
		let timeout = rule
			.actions
			.iter()
			.find(|action| action.kind == TIMEOUT_MEMBER);
		self.automod_timeout = timeout.is_some();
		self.automod_timeout_minutes = timeout
			.and_then(|action| action.duration_seconds)
			.map_or_else(String::new, |seconds| (seconds / 60).to_string());
		self.automod_exempt_roles.clone_from(&rule.exempt_roles);
		self.automod_exempt_channels
			.clone_from(&rule.exempt_channels);
		self.automod_enabled = rule.enabled;
		self.automod_editing = Some(rule.id);
		self.automod_delete_confirm = None;
	}

	fn automod_candidate(&self) -> model::auto_moderation::NewRule {
		use model::auto_moderation::{
			BLOCK_MESSAGE, KEYWORD, KEYWORD_PRESET, MEMBER_PROFILE, MENTION_SPAM, PROFANITY,
			SEND_ALERT_MESSAGE, SEXUAL_CONTENT, SLURS, TIMEOUT_MEMBER, TriggerMetadata,
		};
		let trigger = if self.automod_trigger == 0 {
			KEYWORD
		} else {
			self.automod_trigger
		};
		let event_type = automod_event_type_for(trigger);
		let mut metadata = TriggerMetadata::default();
		match trigger {
			KEYWORD | MEMBER_PROFILE => {
				metadata.keyword_filter = automod_lines(&self.automod_keywords);
				metadata.regex_patterns = automod_lines(&self.automod_regex);
				metadata.allow_list = automod_lines(&self.automod_allow_list);
			}
			KEYWORD_PRESET => {
				if self.automod_preset_profanity {
					metadata.presets.push(PROFANITY);
				}
				if self.automod_preset_sexual {
					metadata.presets.push(SEXUAL_CONTENT);
				}
				if self.automod_preset_slurs {
					metadata.presets.push(SLURS);
				}
				metadata.allow_list = automod_lines(&self.automod_allow_list);
			}
			MENTION_SPAM => {
				metadata.mention_total_limit = self.automod_mention_limit.trim().parse().ok();
				metadata.mention_raid_protection_enabled = self.automod_raid_protection;
			}
			_ => {}
		}
		let mut actions = Vec::new();
		if self.automod_block {
			actions.push(model::auto_moderation::RuleAction {
				kind: BLOCK_MESSAGE,
				channel_id: None,
				duration_seconds: None,
				custom_message: (!self.automod_custom_message.trim().is_empty())
					.then(|| self.automod_custom_message.clone()),
			});
		}
		if self.automod_alert
			&& let Some(channel) = self.automod_alert_channel
		{
			actions.push(model::auto_moderation::RuleAction {
				kind: SEND_ALERT_MESSAGE,
				channel_id: Some(channel),
				duration_seconds: None,
				custom_message: None,
			});
		}
		if self.automod_timeout && matches!(trigger, KEYWORD | MENTION_SPAM) {
			let seconds = self
				.automod_timeout_minutes
				.trim()
				.parse::<u32>()
				.ok()
				.and_then(|minutes| minutes.checked_mul(60))
				.unwrap_or(0);
			actions.push(model::auto_moderation::RuleAction {
				kind: TIMEOUT_MEMBER,
				channel_id: None,
				duration_seconds: Some(seconds),
				custom_message: None,
			});
		}
		model::auto_moderation::NewRule {
			name: self.automod_name.clone(),
			event_type,
			trigger_type: trigger,
			trigger_metadata: metadata,
			actions,
			enabled: self.automod_enabled,
			exempt_roles: self.automod_exempt_roles.clone(),
			exempt_channels: self.automod_exempt_channels.clone(),
		}
	}

	fn automod_edit(&self) -> model::auto_moderation::Edit {
		let candidate = self.automod_candidate();
		model::auto_moderation::Edit {
			name: Some(candidate.name),
			event_type: Some(candidate.event_type),
			trigger_metadata: Some(candidate.trigger_metadata),
			actions: Some(candidate.actions),
			enabled: Some(candidate.enabled),
			exempt_roles: Some(candidate.exempt_roles),
			exempt_channels: Some(candidate.exempt_channels),
		}
	}

	/// Server AutoMod administration over Discord's documented auto-moderation API:
	/// list rules, toggle them, create/edit them from one form, and delete them.
	fn automod(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		use model::auto_moderation::{KEYWORD, KEYWORD_PRESET, MEMBER_PROFILE, MENTION_SPAM, SPAM};
		use model::server_admin::Action;
		page_heading(ui, Page::AutoMod);
		ui.set_max_width(ui.available_width().min(850.0));
		if self.automod_trigger == 0 {
			self.automod_trigger = KEYWORD;
			self.automod_event_type = model::auto_moderation::MESSAGE_SEND;
		}
		if self.automod_submitted && !state.server_admin.pending {
			self.automod_submitted = false;
			if state.server_admin.error.is_none() {
				self.automod_reset_form();
			}
		}
		let pending = state.server_admin.pending;
		let mut action: Option<Action> = None;
		let mut submitted_action = false;
		if let Some(error) = state.server_admin.error {
			dialog::notice(ui, dialog::Level::Error, error);
			ui.add_space(8.0);
		}
		design::notice(
			ui,
			design::Level::Info,
			"Discord's auto-moderation API. A rule can block a message, post an alert or time out the member; rules apply unless a role or channel is exempt.",
		);
		ui.add_space(16.0);
		design::section(ui, "Rules in this server", None);
		let rules: Vec<model::auto_moderation::Rule> = state
			.server_admin
			.auto_moderation_rules
			.clone()
			.filter(|_| state.server_admin.guild == Some(guild))
			.unwrap_or_default();
		design::card(ui, |ui| {
			if rules.is_empty() {
				ui.weak(if pending {
					"Loading AutoMod rules…"
				} else {
					"No AutoMod rules yet. Add one below."
				});
				return;
			}
			for (index, rule) in rules.iter().enumerate() {
				if index > 0 {
					design::card_divider(ui);
				}
				ui.horizontal(|ui| {
					ui.vertical(|ui| {
						ui.label(design::semibold(ui, &rule.name, 14.0));
						ui.weak(format!(
							"{} · {} action(s)",
							automod_trigger_label(rule.trigger_type),
							rule.actions.len()
						));
					});
					ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
						ui.add_enabled_ui(!pending, |ui| {
							if self.automod_delete_confirm == Some(rule.id) {
								if design::button(ui, "Confirm delete", design::ButtonKind::Danger)
									.clicked()
								{
									action =
										Some(Action::DeleteAutoModerationRule { rule: rule.id });
									self.automod_delete_confirm = None;
									if self.automod_editing == Some(rule.id) {
										self.automod_reset_form();
									}
								}
								if design::button(ui, "Keep", design::ButtonKind::Neutral).clicked()
								{
									self.automod_delete_confirm = None;
								}
							} else {
								if design::button(ui, "Delete", design::ButtonKind::Danger)
									.clicked()
								{
									self.automod_delete_confirm = Some(rule.id);
								}
								let editing = self.automod_editing == Some(rule.id);
								if design::button(
									ui,
									if editing { "Editing…" } else { "Edit" },
									design::ButtonKind::Outline,
								)
								.clicked() && !editing
								{
									self.automod_load_rule(rule);
								}
							}
							let mut enabled = rule.enabled;
							if ui.checkbox(&mut enabled, "Enabled").changed() {
								action = Some(Action::EditAutoModerationRule {
									rule: rule.id,
									edit: model::auto_moderation::Edit {
										enabled: Some(enabled),
										..Default::default()
									},
								});
							}
						});
					});
				});
			}
		});
		ui.add_space(24.0);
		let editing = self.automod_editing;
		let candidate = self.automod_candidate();
		let within_limit = editing.is_some() || rules.len() < model::auto_moderation::MAX_RULES;
		let valid = candidate.valid()
			&& within_limit
			&& editing.is_none_or(|_| self.automod_edit().valid());
		let started = editing.is_some()
			|| !self.automod_name.trim().is_empty()
			|| !self.automod_keywords.trim().is_empty()
			|| !self.automod_regex.trim().is_empty()
			|| !self.automod_allow_list.trim().is_empty()
			|| self.automod_block
			|| self.automod_alert
			|| self.automod_timeout;
		let role_choices: Vec<(Id, String)> = state
			.guild_roles(guild)
			.map(|roles| {
				roles
					.iter()
					.map(|role| (role.id, role.name.clone()))
					.collect()
			})
			.unwrap_or_default();
		let channel_choices: Vec<(Id, String)> = state
			.channels
			.iter()
			.filter(|channel| {
				channel.guild == Some(guild)
					&& state.can_view(channel.id)
					&& matches!(channel.kind, 0 | 4 | 5)
			})
			.map(|channel| (channel.id, channel.name.clone()))
			.collect();
		design::section(
			ui,
			if editing.is_some() {
				"Edit rule"
			} else {
				"Create a rule"
			},
			Some("Choose a trigger, what happens when it matches, and who is exempt."),
		);
		let mut save_clicked = false;
		let mut cancel_clicked = false;
		design::card(ui, |ui| {
			if started && !valid {
				dialog::notice(
					ui,
					dialog::Level::Error,
					&format!(
						"Check this rule before saving: a name up to 100 characters, keyword entries up to {} characters ({} max), regex patterns up to {} characters ({} max), a custom message up to {} characters, a mention limit of 1–{}, a timeout of at least 1 minute, at least one action, and no more than {} rules in this server.",
						model::auto_moderation::MAX_KEYWORD_CHARS,
						model::auto_moderation::MAX_KEYWORD_FILTER,
						model::auto_moderation::MAX_REGEX_CHARS,
						model::auto_moderation::MAX_REGEX_PATTERNS,
						model::auto_moderation::MAX_CUSTOM_MESSAGE_CHARS,
						model::auto_moderation::MAX_MENTION_TOTAL_LIMIT,
						model::auto_moderation::MAX_RULES,
					),
				);
				ui.add_space(8.0);
			}
			design::input(
				ui,
				egui::TextEdit::singleline(&mut self.automod_name)
					.char_limit(100)
					.hint_text("Rule name"),
			);
			ui.add_space(6.0);
			ui.horizontal_wrapped(|ui| {
				ui.label("Trigger:");
				ui.add_enabled_ui(editing.is_none(), |ui| {
					crate::design::Select::from_id_salt("automod-trigger")
						.selected_text(automod_trigger_label(self.automod_trigger))
						.width(200.0)
						.show_ui(ui, |ui| {
							for (value, label) in [
								(KEYWORD, "Keyword"),
								(SPAM, "Spam"),
								(KEYWORD_PRESET, "Keyword preset"),
								(MENTION_SPAM, "Mention spam"),
								(MEMBER_PROFILE, "Member profile"),
							] {
								ui.selectable_value(&mut self.automod_trigger, value, label);
							}
						});
				});
				if editing.is_some() {
					ui.weak("The trigger type cannot be changed after a rule is created.");
				}
				ui.weak(format!(
					"Applies to: {}",
					if self.automod_trigger == MEMBER_PROFILE {
						"member profile updates"
					} else {
						"message sending"
					}
				));
			});
			self.automod_event_type = automod_event_type_for(self.automod_trigger);
			ui.add_space(6.0);
			match self.automod_trigger {
				KEYWORD | MEMBER_PROFILE => {
					ui.label("Keywords (one per line)");
					design::input(
						ui,
						egui::TextEdit::multiline(&mut self.automod_keywords)
							.desired_width(f32::INFINITY)
							.desired_rows(3)
							.hint_text("One keyword per line"),
					);
					ui.add_space(6.0);
					ui.label("Regex patterns (one per line)");
					design::input(
						ui,
						egui::TextEdit::multiline(&mut self.automod_regex)
							.desired_width(f32::INFINITY)
							.desired_rows(2)
							.hint_text("One regular expression per line"),
					);
				}
				KEYWORD_PRESET => {
					ui.horizontal_wrapped(|ui| {
						ui.checkbox(&mut self.automod_preset_profanity, "Profanity");
						ui.checkbox(&mut self.automod_preset_sexual, "Sexual content");
						ui.checkbox(&mut self.automod_preset_slurs, "Slurs");
					});
				}
				MENTION_SPAM => {
					ui.horizontal_wrapped(|ui| {
						design::input(
							ui,
							egui::TextEdit::singleline(&mut self.automod_mention_limit)
								.char_limit(3)
								.hint_text(format!(
									"Max mentions (1–{})",
									model::auto_moderation::MAX_MENTION_TOTAL_LIMIT
								)),
						);
						ui.checkbox(&mut self.automod_raid_protection, "Raid protection");
					});
				}
				_ => {
					ui.weak(
						"Spam rules use Discord's built-in detection; there is nothing to configure.",
					);
				}
			}
			if matches!(
				self.automod_trigger,
				KEYWORD | MEMBER_PROFILE | KEYWORD_PRESET
			) {
				ui.add_space(6.0);
				ui.label("Allow list (one per line, always allowed)");
				design::input(
					ui,
					egui::TextEdit::multiline(&mut self.automod_allow_list)
						.desired_width(f32::INFINITY)
						.desired_rows(2)
						.hint_text("One allowed word or phrase per line"),
				);
			}
			ui.add_space(10.0);
			ui.checkbox(&mut self.automod_block, "Block the message");
			if self.automod_block {
				design::input(
					ui,
					egui::TextEdit::singleline(&mut self.automod_custom_message)
						.char_limit(model::auto_moderation::MAX_CUSTOM_MESSAGE_CHARS)
						.hint_text("Custom message (optional)"),
				);
			}
			ui.add_space(4.0);
			ui.checkbox(&mut self.automod_alert, "Alert a channel");
			if self.automod_alert {
				ui.horizontal(|ui| {
					ui.label("Alert channel:");
					channel_picker(ui, &*state, guild, &mut self.automod_alert_channel, false);
				});
			}
			ui.add_space(4.0);
			if matches!(self.automod_trigger, KEYWORD | MENTION_SPAM) {
				ui.horizontal_wrapped(|ui| {
					ui.checkbox(&mut self.automod_timeout, "Timeout the member");
					if self.automod_timeout {
						design::input(
							ui,
							egui::TextEdit::singleline(&mut self.automod_timeout_minutes)
								.char_limit(10)
								.hint_text("Minutes"),
						);
					}
				});
			} else {
				ui.weak("Timeout actions are available for keyword and mention spam rules.");
			}
			ui.add_space(8.0);
			let _ = design::switch(ui, "Enabled", None, &mut self.automod_enabled);
			if !role_choices.is_empty() {
				ui.add_space(8.0);
				ui.collapsing(
					format!(
						"Exempt roles ({}/{})",
						self.automod_exempt_roles.len(),
						model::auto_moderation::MAX_EXEMPT_ROLES
					),
					|ui| {
						for (id, name) in &role_choices {
							let mut selected = self.automod_exempt_roles.contains(id);
							if ui.checkbox(&mut selected, name.as_str()).changed() {
								automod_toggle(
									&mut self.automod_exempt_roles,
									*id,
									selected,
									model::auto_moderation::MAX_EXEMPT_ROLES,
								);
							}
						}
					},
				);
			}
			if !channel_choices.is_empty() {
				ui.add_space(4.0);
				ui.collapsing(
					format!(
						"Exempt channels ({}/{})",
						self.automod_exempt_channels.len(),
						model::auto_moderation::MAX_EXEMPT_CHANNELS
					),
					|ui| {
						for (id, name) in &channel_choices {
							let mut selected = self.automod_exempt_channels.contains(id);
							if ui.checkbox(&mut selected, name.as_str()).changed() {
								automod_toggle(
									&mut self.automod_exempt_channels,
									*id,
									selected,
									model::auto_moderation::MAX_EXEMPT_CHANNELS,
								);
							}
						}
					},
				);
			}
			ui.add_space(10.0);
			ui.horizontal(|ui| {
				ui.add_enabled_ui(!pending && valid, |ui| {
					if design::button(
						ui,
						if editing.is_some() {
							"Save changes"
						} else {
							"Create rule"
						},
						design::ButtonKind::Primary,
					)
					.clicked()
					{
						save_clicked = true;
					}
				});
				if editing.is_some()
					&& design::button(ui, "Cancel", design::ButtonKind::Neutral).clicked()
				{
					cancel_clicked = true;
				}
			});
		});
		if save_clicked {
			action = Some(if let Some(id) = editing {
				Action::EditAutoModerationRule {
					rule: id,
					edit: self.automod_edit(),
				}
			} else {
				Action::CreateAutoModerationRule {
					rule: self.automod_candidate(),
				}
			});
			submitted_action = true;
		}
		if cancel_clicked {
			self.automod_reset_form();
		}
		if let Some(action) = action
			&& let Some(command) = state.request_server_admin(guild, action)
		{
			commands.push(command);
			if submitted_action {
				self.automod_submitted = true;
			}
		}
	}

	fn settings_page(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		avatars: &mut Avatars,
		commands: &mut Vec<Command>,
	) {
		if self.page == Page::Profile {
			self.profile(ui, state, avatars);
			return;
		}
		let (Some(draft), Some(baseline)) = (&mut self.draft, &self.baseline) else {
			return;
		};
		match self.page {
			Page::Tag => tag_page(ui, draft),
			Page::Boosts => boost_page(ui, state, draft, commands),
			Page::Access => self.tools.access(ui, state, guild, draft, commands),
			Page::Community => {
				server_pages::community(ui, state, draft, baseline, &mut self.community);
			}
			Page::Engagement => {
				engagement(ui, state, draft);
				ui.add_space(24.0);
				self.tools.widget(ui, state, guild, commands);
			}
			Page::AutoMod => {
				self.tools.automod(ui, state, guild, commands);
				if !self.tools.editing_rule() {
					ui.add_space(12.0);
					content_filter(ui, draft);
				}
			}
			Page::Safety => {
				safety(ui, draft);
				if let Some(error) = state.server_admin.error {
					ui.add_space(16.0);
					design::notice(ui, design::Level::Error, error);
				}
				let busy = state.server_admin.pending;
				if let Some(required) = server_pages::moderation(ui, state, draft, busy) {
					self.tools.moderator_mfa(state, guild, required, commands);
				}
			}
			Page::Onboarding => onboarding_page(ui, state, draft),
			Page::Insights => insights_page(ui, state, draft),
			Page::Web => web_page(ui, state, draft),
			Page::Discovery => discovery_page(ui, draft),
			_ => {}
		}
	}

	fn save_bar(&mut self, ui: &mut egui::Ui, state: &mut State, commands: &mut Vec<Command>) {
		let available = !state.server_settings.pending && !self.icon_pending && self.file.is_none();
		let (save, reset) = design::save_bar(
			ui,
			state
				.server_settings
				.saving
				.then_some("server-settings-save-bar-saving-changes"),
			available
				&& !state.server_settings.needs_refresh
				&& (state.demo || state.gateway_connected),
			available,
		);
		if reset {
			self.reset();
		}
		if save && let (Some(baseline), Some(draft)) = (&self.baseline, &self.draft) {
			let mut edit = Edit::between(baseline, draft);
			if let Some(traits) = &mut edit.traits {
				traits.retain(|entry| !entry.label.is_empty());
			}
			edit.icon = self.icon.clone();
			for (patch, art) in [
				(&mut edit.banner, &self.banner),
				(&mut edit.splash, &self.splash),
			] {
				if !matches!(art.edit, Patch::Absent) {
					patch.clone_from(&art.edit);
				}
			}
			if !edit.valid() {
				self.form_error = Some(
					"Use a server name of 2–100 characters, a description of up to 300 characters, valid traits without control characters, and onboarding prompts that each have a title and at least one option.",
				);
				return;
			}
			if let Some(command) = state.save_server_settings(edit) {
				commands.push(command);
				self.submitted = true;
				self.form_error = None;
			} else {
				self.form_error = Some("server-settings-error-save");
			}
		}
		if state.server_settings.needs_refresh {
			ui.add_space(8.0);
			dialog::notice(
				ui,
				dialog::Level::Warning,
				"server-settings-save-bar-reload-the-server-settings-before-saving-again-your-edits-will",
			);
		}
		if !state.demo && !state.gateway_connected {
			ui.add_space(8.0);
			dialog::notice(
				ui,
				dialog::Level::Warning,
				"server-settings-save-bar-reconnect-to-save-changes",
			);
		}
		if let Some(error) = self.form_error {
			ui.add_space(8.0);
			dialog::notice(ui, dialog::Level::Error, error);
		}
	}

	fn profile(&mut self, ui: &mut egui::Ui, state: &State, avatars: &mut Avatars) {
		page_heading(ui, Page::Profile);
		profile_layout(ui, |ui, column| match column {
			Column::Form => self.profile_form(ui),
			Column::Preview => self.preview(ui, state, avatars),
		});
	}
	fn profile_form(&mut self, ui: &mut egui::Ui) {
		let Some(draft) = &mut self.draft else {
			return;
		};
		let colors = design::palette(ui);
		// Column spacing must not leak into the swatch, trait and button rows.
		ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
		design::group(ui, "server-settings-profile-form-name", |ui| {
			design::input(
				ui,
				egui::TextEdit::singleline(&mut draft.name)
					.char_limit(100)
					.hint_text(crate::i18n::translate("server-settings-profile-form-name")),
			)
			.on_hover_text(crate::i18n::translate("server-settings-profile-form-name"));
		});
		ui.add_space(16.0);
		let icon_pending = self.icon_pending;
		let removable = draft.icon.is_some() || matches!(self.icon, Patch::Value(_));
		let (change, remove) = design::group(ui, "server-settings-profile-form-icon", |ui| {
			design::hint(
				ui,
				"server-settings-profile-form-we-recommend-an-image-of-at-least-512512",
			);
			ui.add_space(4.0);
			ui.horizontal_wrapped(|ui| icon_buttons(ui, icon_pending, removable))
				.inner
		});
		if change {
			self.icon_requested = true;
			self.icon_pending = true;
			self.icon_error = None;
		}
		if remove {
			self.icon = Patch::Null;
			self.icon_preview = None;
			self.icon_pending = false;
			self.icon_requested = false;
		}
		if let Some(error) = self.icon_error {
			ui.add_space(8.0);
			design::notice(ui, design::Level::Error, error);
		}
		ui.add_space(16.0);
		design::group(ui, "server-settings-profile-form-banner", |ui| {
			ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
			let swatch_width = swatch_width(ui.available_width());
			for row in BANNER_SWATCHES.chunks(SWATCHES_PER_ROW) {
				ui.horizontal(|ui| {
					for &color in row {
						banner_swatch(ui, draft, color, swatch_width, &colors);
					}
				});
			}
			design::card_divider(ui);
			let current = draft.banner_color.unwrap_or(BANNER_SWATCHES[0]);
			let mut rgb = [(current >> 16) as u8, (current >> 8) as u8, current as u8];
			design::row(
				ui,
				"server-settings-profile-form-banner-custom",
				Some("server-settings-profile-form-banner-custom-help"),
				|ui| {
					if design::color_edit(ui, &mut rgb).changed() {
						draft.banner_color = Some(u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]]));
					}
				},
			);
		});
		ui.add_space(16.0);
		design::group(ui, "server-settings-profile-form-traits", |ui| {
			design::hint(
				ui,
				"server-settings-profile-form-add-up-to-5-traits-to-show-off-your-server",
			);
			ui.add_space(4.0);
			let columns = trait_columns(ui.available_width());
			let cell_width = (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
			let mut traits = draft.traits.clone();
			traits.resize_with(TRAIT_SLOTS, || Trait {
				label: String::new(),
				emoji: None,
			});
			for (row, cells) in traits.chunks_mut(columns).enumerate() {
				ui.horizontal(|ui| {
					for (column, entry) in cells.iter_mut().enumerate() {
						ui.push_id(("server-trait", row, column), |ui| {
							trait_cell(ui, &mut self.emoji_picker, entry, cell_width, &colors);
						});
					}
				});
			}
			// Keep empty slots in the editor so an emoji can be chosen before typing its label.
			while traits.last().is_some_and(|entry| {
				entry.label.is_empty() && entry.emoji.as_deref().is_none_or(str::is_empty)
			}) {
				traits.pop();
			}
			for entry in &mut traits {
				if entry.emoji.as_deref().is_some_and(str::is_empty) {
					entry.emoji = None;
				}
			}
			draft.traits = traits;
		});
		ui.add_space(16.0);
		design::group(ui, "server-settings-profile-form-description", |ui| {
			design::hint(
				ui,
				"server-settings-profile-form-how-did-your-server-get-started-why-should-people-join",
			);
			ui.add_space(4.0);
			design::input(
				ui,
				egui::TextEdit::multiline(&mut draft.description)
					.hint_text(crate::i18n::translate(
						"server-settings-profile-form-tell-the-world-a-bit-about-this-server",
					))
					.char_limit(300)
					.desired_width(f32::INFINITY)
					.desired_rows(DESCRIPTION_ROWS),
			)
			.on_hover_text(crate::i18n::translate(
				"server-settings-profile-form-description",
			));
			let used = draft.description.chars().count();
			ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
				ui.label(egui::RichText::new(format!("{used}/300")).size(12.0).color(
					if used >= 280 {
						colors.warning
					} else {
						colors.muted
					},
				));
			});
		});
		if let Some(visibility) = draft.visibility {
			ui.add_space(16.0);
			design::group(ui, "server-profile-visibility", |ui| {
				let mut private = visibility == model::server_settings::PROFILE_PRIVATE;
				if design::switch(
					ui,
					"server-profile-private",
					Some("server-profile-private-detail"),
					&mut private,
				)
				.changed()
				{
					draft.visibility = Some(if private {
						model::server_settings::PROFILE_PRIVATE
					} else {
						model::server_settings::PROFILE_PUBLIC
					});
				}
			});
		}
		ui.add_space(16.0);
		server_id_group(ui, draft.guild);
	}
	fn preview(&self, ui: &mut egui::Ui, state: &State, avatars: &mut Avatars) {
		let Some(draft) = &self.draft else {
			return;
		};
		let colors = design::palette(ui);
		ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
		ui.style_mut().override_font_id = Some(egui::FontId::proportional(13.0));
		let width = ui.available_width().min(300.0) - 2.0;
		egui::Frame::new()
			.fill(colors.raised)
			.stroke(egui::Stroke::new(1.0, colors.border))
			.corner_radius(16)
			.show(ui, |ui| {
				ui.set_width(width);
				let (banner, _) =
					ui.allocate_exact_size(egui::vec2(width, PREVIEW_BANNER), egui::Sense::hover());
				gradient(ui, banner, draft.banner_color.unwrap_or(0x2153dc), 16);
				egui::Frame::new().inner_margin(16).show(ui, |ui| {
					ui.set_width(width - 32.0);
					let icon_rect = egui::Rect::from_min_size(
						egui::pos2(ui.cursor().left(), banner.bottom() - 36.0),
						egui::Vec2::splat(72.0),
					);
					ui.painter()
						.rect_filled(icon_rect.expand(4.0), 20, colors.raised);
					if let Some(texture) = &self.icon_preview {
						egui::Image::from_texture(texture)
							.corner_radius(16)
							.paint_at(ui, icon_rect);
					} else if let Some(guild) = state.guild(draft.guild) {
						let mut guild = guild.clone();
						guild.name.clone_from(&draft.name);
						if matches!(self.icon, Patch::Null) {
							guild.icon = None;
						}
						ui.scope_builder(egui::UiBuilder::new().max_rect(icon_rect), |ui| {
							avatars.show_guild_sized(ui, &guild, true, state.demo, 72.0);
						});
					}
					ui.advance_cursor_after_rect(icon_rect);
					ui.horizontal_wrapped(|ui| {
						ui.label(design::semibold(ui, &draft.name, 16.0));
						if !draft.tag.is_empty() {
							ui.add(
								egui::Button::new(
									egui::RichText::new(draft.tag.clone()).size(12.0),
								)
								.sense(egui::Sense::hover())
								.fill(Color32::TRANSPARENT)
								.stroke(egui::Stroke::new(1.0, colors.border))
								.corner_radius(4),
							);
						}
					});
					ui.horizontal_wrapped(|ui| {
						if let Some(count) = draft.online_count {
							ui.colored_label(
								colors.positive,
								format!(
									"● {count} {}",
									crate::i18n::translate("server-settings-preview-online")
								),
							);
						}
						if let Some(count) = draft.member_count {
							ui.weak(format!(
								"● {count} {}",
								crate::i18n::translate("server-settings-preview-members")
							));
						}
					});
					let seconds = ((draft.guild.0 >> 22) + 1_420_070_400_000) / 1000;
					if let Ok(date) = time::OffsetDateTime::from_unix_timestamp(seconds as i64) {
						ui.weak(format!(
							"{} {}/{}",
							crate::i18n::translate("server-settings-preview-established"),
							date.month() as u8,
							date.year()
						));
					}
					ui.horizontal_wrapped(|ui| {
						for entry in &draft.traits {
							if !entry.label.is_empty() {
								ui.add(
									egui::Button::new(format!(
										"{}{}{}",
										entry.emoji.as_deref().unwrap_or(""),
										if entry.emoji.is_some() { " " } else { "" },
										entry.label
									))
									.wrap_mode(egui::TextWrapMode::Wrap)
									.sense(egui::Sense::hover())
									.fill(Color32::TRANSPARENT)
									.stroke(egui::Stroke::new(1.0, colors.border))
									.corner_radius(20),
								);
							}
						}
					});
					let badges: Vec<&str> = draft
						.features
						.iter()
						.filter_map(|feature| match feature.as_str() {
							"VERIFIED" => Some("Verified"),
							"PARTNERED" => Some("Partnered"),
							"DISCOVERABLE" => Some("Discoverable"),
							"COMMUNITY" => Some("Community"),
							"NEWS" => Some("Announcement channels"),
							_ => None,
						})
						.collect();
					if !badges.is_empty() {
						ui.horizontal_wrapped(|ui| {
							for badge in badges {
								ui.add(
									egui::Button::new(
										egui::RichText::new(badge).size(11.0).color(colors.accent),
									)
									.sense(egui::Sense::hover())
									.fill(colors.accent.gamma_multiply(0.12))
									.stroke(egui::Stroke::new(
										1.0,
										colors.accent.gamma_multiply(0.4),
									))
									.corner_radius(4),
								);
							}
						});
					}
					if !draft.description.is_empty() {
						ui.add_space(8.0);
						ui.label(&draft.description);
					}
				});
			});
	}
}

/// `(form, preview)` column widths of the profile page, or `None` when the preview stacks
/// under the form.
fn profile_columns(width: f32) -> Option<(f32, f32)> {
	(width >= 700.0).then(|| {
		let preview = if width >= 820.0 { 300.0 } else { 260.0 };
		(width - preview - 32.0, preview)
	})
}

#[derive(Clone, Copy)]
enum Column {
	Form,
	Preview,
}

/// The profile page's two columns, side by side when wide and stacked otherwise. The loaded
/// page and its loading placeholder share it, so both put the form and preview in one place.
fn profile_layout(ui: &mut egui::Ui, mut add: impl FnMut(&mut egui::Ui, Column)) {
	if let Some((form_width, preview_width)) = profile_columns(ui.available_width()) {
		ui.horizontal_top(|ui| {
			ui.spacing_mut().item_spacing.x = 32.0;
			ui.allocate_ui_with_layout(
				egui::vec2(form_width, 0.0),
				egui::Layout::top_down(egui::Align::Min),
				|ui| {
					ui.set_width(form_width);
					add(ui, Column::Form);
				},
			);
			ui.vertical(|ui| {
				ui.set_width(preview_width);
				ui.add_space(4.0);
				add(ui, Column::Preview);
			});
		});
	} else {
		add(ui, Column::Form);
		ui.add_space(28.0);
		add(ui, Column::Preview);
	}
}

const PREVIEW_BANNER: f32 = 125.0;
const SWATCHES_PER_ROW: usize = 5;
const SWATCH_HEIGHT: f32 = 56.0;
const TRAIT_SLOTS: usize = 5;
const DESCRIPTION_ROWS: usize = 4;

/// Width of one banner swatch in a row of five 8px apart.
fn swatch_width(available: f32) -> f32 {
	((available - 32.0) / SWATCHES_PER_ROW as f32).max(20.0)
}

/// Trait cells per row at this width.
fn trait_columns(width: f32) -> usize {
	if width >= 480.0 {
		3
	} else if width >= 330.0 {
		2
	} else {
		1
	}
}

fn automod_lines(text: &str) -> Vec<String> {
	text.lines()
		.map(str::trim)
		.filter(|line| !line.is_empty())
		.map(str::to_owned)
		.collect()
}

fn automod_event_type_for(trigger: u8) -> u8 {
	if trigger == model::auto_moderation::MEMBER_PROFILE {
		model::auto_moderation::MEMBER_UPDATE
	} else {
		model::auto_moderation::MESSAGE_SEND
	}
}

fn automod_trigger_label(trigger: u8) -> &'static str {
	use model::auto_moderation::{KEYWORD, KEYWORD_PRESET, MEMBER_PROFILE, MENTION_SPAM, SPAM};
	match trigger {
		KEYWORD => "Keyword",
		SPAM => "Spam",
		KEYWORD_PRESET => "Keyword preset",
		MENTION_SPAM => "Mention spam",
		MEMBER_PROFILE => "Member profile",
		_ => "Unknown trigger",
	}
}

fn automod_toggle(list: &mut Vec<Id>, id: Id, selected: bool, max: usize) {
	if selected {
		if list.len() < max && !list.contains(&id) {
			list.push(id);
		}
	} else {
		list.retain(|known| *known != id);
	}
}

fn page_heading(ui: &mut egui::Ui, page: Page) {
	if let Some((title, subtitle)) = page.heading() {
		design::page_header(ui, title, Some(subtitle), |_| {});
	}
}

/// A settings-form page whose settings have not arrived: the page's real headings, group
/// titles and help lines, with placeholders inside the cards sized from the loaded controls.
fn pending_page(ui: &mut egui::Ui, page: Page, guild: Id) {
	let mut label = crate::i18n::translate("server-settings-page-body-loading-server-settings");
	match page {
		Page::Profile => {
			page_heading(ui, page);
			profile_layout(ui, |ui, column| match column {
				Column::Form => pending_profile_form(ui, &std::mem::take(&mut label), guild),
				Column::Preview => pending_preview(ui),
			});
		}
		Page::Engagement => pending_engagement(ui, label),
		Page::Safety => pending_safety(ui, label),
		Page::AutoMod
		| Page::Tag
		| Page::Boosts
		| Page::Access
		| Page::Community
		| Page::Onboarding
		| Page::Insights
		| Page::Web
		| Page::Discovery => {
			page_heading(ui, page);
			ui.add_space(12.0);
			ui.add(egui::Label::new(
				egui::RichText::new(label)
					.size(13.0)
					.color(design::palette(ui).muted),
			));
		}
		// These pages load their own data and sketch it themselves.
		Page::Emoji
		| Page::Stickers
		| Page::Members
		| Page::Roles
		| Page::Invites
		| Page::Integrations
		| Page::Bans
		| Page::AuditLog
		| Page::Soundboard
		| Page::AppDirectory
		| Page::Template => {}
	}
}

fn pending_profile_form(ui: &mut egui::Ui, label: &str, guild: Id) {
	ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
	design::group(ui, "server-settings-profile-form-name", |ui| {
		pending::input(ui, label, None, 1);
	});
	ui.add_space(16.0);
	design::group(ui, "server-settings-profile-form-icon", |ui| {
		design::hint(
			ui,
			"server-settings-profile-form-we-recommend-an-image-of-at-least-512512",
		);
		ui.add_space(4.0);
		// Change Server Icon and Remove Icon.
		pending::controls(ui, "", &[164.0, 120.0], design::BUTTON_HEIGHT);
	});
	ui.add_space(16.0);
	design::group(ui, "server-settings-profile-form-banner", |ui| {
		let width = swatch_width(ui.available_width());
		pending::grid(
			ui,
			"",
			BANNER_SWATCHES.len(),
			SWATCHES_PER_ROW,
			egui::vec2(width, SWATCH_HEIGHT),
		);
		design::card_divider(ui);
		design::row(
			ui,
			"server-settings-profile-form-banner-custom",
			Some("server-settings-profile-form-banner-custom-help"),
			|ui| {
				let height = ui.spacing().interact_size.y;
				pending::controls(ui, "", &[96.0], height);
			},
		);
	});
	ui.add_space(16.0);
	design::group(ui, "server-settings-profile-form-traits", |ui| {
		design::hint(
			ui,
			"server-settings-profile-form-add-up-to-5-traits-to-show-off-your-server",
		);
		ui.add_space(4.0);
		let columns = trait_columns(ui.available_width());
		let cell = (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
		// A cell pads its emoji button and name field by 8px on a row one control tall.
		let height = ui.spacing().interact_size.y.max(28.0) + 16.0;
		pending::grid(ui, "", TRAIT_SLOTS, columns, egui::vec2(cell, height));
	});
	ui.add_space(16.0);
	design::group(ui, "server-settings-profile-form-description", |ui| {
		design::hint(
			ui,
			"server-settings-profile-form-how-did-your-server-get-started-why-should-people-join",
		);
		ui.add_space(4.0);
		pending::input(ui, "", None, DESCRIPTION_ROWS);
		// The character counter's line.
		let line = ui.fonts_mut(|fonts| fonts.row_height(&egui::FontId::proportional(12.0)));
		crate::skeleton::custom(
			ui,
			"",
			egui::vec2(ui.available_width(), line),
			|painter, rect, fill| {
				crate::skeleton::bar(
					painter,
					fill,
					egui::pos2(rect.right() - 44.0, rect.center().y - 5.0),
					egui::vec2(44.0, 10.0),
				);
			},
		);
	});
	ui.add_space(16.0);
	server_id_group(ui, guild);
}

/// The preview card as `preview` lays it out: banner, the server icon on its card-coloured
/// ring, the name and the founding date every preview shows. Online and member counts and
/// traits are optional, so they are not sketched.
fn pending_preview(ui: &mut egui::Ui) {
	use crate::skeleton::{bar, block, frame_tint, outline};
	ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
	let width = ui.available_width().min(300.0) - 2.0;
	let page = design::palette(ui).chat;
	let (name, date) = ui.fonts_mut(|fonts| {
		(
			fonts.row_height(&egui::FontId::new(16.0, design::semibold_family(ui.ctx()))),
			fonts.row_height(&egui::FontId::proportional(13.0)),
		)
	});
	// The icon hangs 36px under the banner; the name and date follow one item spacing apart,
	// inside the card's 16px margin.
	let icon_bottom = PREVIEW_BANNER + 36.0;
	let height = icon_bottom + 6.0 + name + 6.0 + date + 16.0;
	crate::skeleton::custom(ui, "", egui::vec2(width, height), |painter, rect, fill| {
		outline(painter, fill, rect, 16.0);
		let banner = egui::Rect::from_min_size(rect.min, egui::vec2(width, PREVIEW_BANNER));
		outline(painter, fill, banner, 16.0);
		let icon = egui::Rect::from_min_size(
			rect.min + egui::vec2(16.0, icon_bottom - 72.0),
			egui::Vec2::splat(72.0),
		);
		// The ring in the card's own colour: the page colour under the card's frame tint.
		let ring = icon.expand(4.0);
		block(painter, page, ring, 20.0);
		block(painter, frame_tint(fill), ring, 20.0);
		block(painter, fill, icon, 16.0);
		let text = egui::pos2(icon.left(), icon.bottom() + 6.0);
		bar(
			painter,
			fill,
			text + egui::vec2(0.0, (name - 12.0) * 0.5),
			egui::vec2(width * 0.55, 12.0),
		);
		bar(
			painter,
			fill,
			text + egui::vec2(0.0, name + 6.0 + (date - 10.0) * 0.5),
			egui::vec2(width * 0.4, 10.0),
		);
	});
}

fn pending_engagement(ui: &mut egui::Ui, mut label: String) {
	ui.set_max_width(ui.available_width().min(850.0));
	page_heading(ui, Page::Engagement);
	design::section(
		ui,
		"server-settings-engagement-system-messages",
		Some("server-settings-engagement-configure-system-event-messages-sent-to-your-server"),
	);
	design::card(ui, |ui| {
		for (index, (_, text)) in SYSTEM_MESSAGES.into_iter().enumerate() {
			if index > 0 {
				design::card_divider(ui);
			}
			pending::switch(ui, &std::mem::take(&mut label), text, None);
		}
		design::card_divider(ui);
		design::row(
			ui,
			"server-settings-engagement-system-messages-channel",
			Some("server-settings-engagement-this-is-the-channel-we-send-system-event-messages-to"),
			pending_picker,
		);
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-engagement-activity-feed-settings",
		Some("server-settings-engagement-shows-a-feed-of-activity-from-games-and-connected-apps"),
	);
	design::card(ui, |ui| {
		pending::switch(
			ui,
			"",
			"server-settings-engagement-display-activity-feed-in-this-server",
			None,
		);
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-engagement-default-notification-settings",
		Some(
			"server-settings-engagement-this-will-determine-whether-members-who-have-not-explicitly-set",
		),
	);
	design::card(ui, |ui| {
		for (_, title, detail) in NOTIFICATION_LEVELS {
			pending::radio(ui, "", title, detail);
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-engagement-inactive-channel",
		Some(
			"server-settings-engagement-automatically-move-members-to-this-channel-and-mute-them-when",
		),
	);
	design::card(ui, |ui| {
		design::row(
			ui,
			"server-settings-engagement-inactive-channel",
			None,
			pending_picker,
		);
		design::card_divider(ui);
		design::row(
			ui,
			"server-settings-engagement-inactive-timeout",
			None,
			pending_picker,
		);
	});
}

fn pending_safety(ui: &mut egui::Ui, mut label: String) {
	ui.set_max_width(ui.available_width().min(850.0));
	page_heading(ui, Page::Safety);
	design::section(
		ui,
		"server-settings-safety-verification",
		Some("server-settings-safety-verification-help"),
	);
	design::card(ui, |ui| {
		for (title, detail) in VERIFICATION_LEVELS {
			pending::radio(ui, &std::mem::take(&mut label), title, Some(detail));
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-safety-filter",
		Some("server-settings-safety-filter-help"),
	);
	design::card(ui, |ui| {
		for title in CONTENT_FILTERS {
			pending::radio(ui, "", title, None);
		}
	});
}

/// A channel or timeout picker's placeholder at the pickers' width and height.
fn pending_picker(ui: &mut egui::Ui) {
	let width = PICKER_WIDTH.min(ui.available_width());
	pending::controls(ui, "", &[width], design::SELECT_HEIGHT);
}

/// The Server ID group: the ID with its copy button, known before the settings load.
fn server_id_group(ui: &mut egui::Ui, guild: Id) {
	design::group(ui, "server-settings-profile-server-id", |ui| {
		design::row(
			ui,
			&guild.0.to_string(),
			Some("server-settings-profile-server-id-help"),
			|ui| {
				if design::button(
					ui,
					"server-settings-profile-copy-id",
					design::ButtonKind::Outline,
				)
				.clicked()
				{
					ui.ctx().copy_text(guild.0.to_string());
				}
			},
		);
	});
}

const BANNER_SWATCHES: [u32; 10] = [
	0x2153dc, 0xf916a0, 0xed171a, 0xef7912, 0xf1cd29, 0x763a94, 0x04adf1, 0x46dcca, 0x496b00,
	0x282828,
];

/// "Change Server Icon" and "Remove Icon"; returns which one was clicked.
fn icon_buttons(ui: &mut egui::Ui, pending: bool, removable: bool) -> (bool, bool) {
	let change = ui
		.add_enabled_ui(!pending, |ui| {
			design::button(
				ui,
				if pending {
					"server-settings-profile-form-preparing-icon"
				} else {
					"server-settings-profile-form-change-server-icon"
				},
				design::ButtonKind::Primary,
			)
		})
		.inner
		.clicked();
	let remove = ui
		.add_enabled_ui(removable, |ui| {
			design::button(
				ui,
				"server-settings-profile-form-remove-icon",
				design::ButtonKind::Outline,
			)
		})
		.inner
		.clicked();
	(change, remove)
}

fn banner_swatch(
	ui: &mut egui::Ui,
	draft: &mut Settings,
	color: u32,
	width: f32,
	colors: &design::Palette,
) {
	let (rect, response) =
		ui.allocate_exact_size(egui::vec2(width, SWATCH_HEIGHT), egui::Sense::click());
	let selected = draft.banner_color == Some(color);
	let lift = ui.ctx().animate_bool_with_time(
		response.id.with("lift"),
		response.hovered() || response.has_focus(),
		ui.style().animation_time,
	);
	gradient(ui, rect.shrink(2.0 * (1.0 - lift)), color, 8);
	if selected || response.has_focus() {
		ui.painter().rect_stroke(
			rect.expand(3.0),
			10,
			egui::Stroke::new(
				2.0,
				if selected {
					colors.text_strong
				} else {
					colors.accent
				},
			),
			egui::StrokeKind::Outside,
		);
	}
	if selected {
		let badge = egui::Rect::from_center_size(
			rect.right_top() + egui::vec2(-14.0, 14.0),
			egui::Vec2::splat(18.0),
		);
		ui.painter()
			.circle_filled(badge.center(), 9.0, Color32::from_black_alpha(140));
		crate::icons::paint(
			ui.painter(),
			crate::icons::Icon::Check,
			badge.shrink(3.0),
			Color32::WHITE,
		);
	}
	let name = format!("Banner color #{color:06X}");
	response.widget_info(|| {
		egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, &name)
	});
	if response.clicked() {
		draft.banner_color = Some(color);
	}
	response.on_hover_text(name);
}

fn trait_cell(
	ui: &mut egui::Ui,
	picker: &mut crate::emoji_picker::Picker,
	entry: &mut Trait,
	cell_width: f32,
	colors: &design::Palette,
) {
	let filled = !entry.label.is_empty();
	egui::Frame::new()
		.fill(colors.base)
		.stroke(egui::Stroke::new(
			1.0,
			if filled {
				colors.border
			} else {
				colors.border.gamma_multiply(0.6)
			},
		))
		.corner_radius(8)
		.inner_margin(8)
		.show(ui, |ui| {
			ui.set_width((cell_width - 18.0).max(60.0));
			ui.horizontal(|ui| {
				picker.unicode_button(ui, &mut entry.emoji);
				ui.add(
					egui::TextEdit::singleline(&mut entry.label)
						.char_limit(100)
						.hint_text(crate::i18n::translate(
							"server-settings-profile-form-trait-name",
						))
						.desired_width((cell_width - 90.0).max(24.0))
						.frame(egui::Frame::NONE),
				)
				.on_hover_text(crate::i18n::translate(
					"server-settings-profile-form-trait-name",
				));
				if filled
					&& crate::icons::button(
						ui,
						crate::icons::Icon::Close,
						18.0,
						&crate::i18n::translate("server-settings-profile-form-remove-trait"),
					)
					.clicked()
				{
					entry.label.clear();
					entry.emoji = None;
				}
			});
		});
}
fn gradient(ui: &mut egui::Ui, rect: egui::Rect, color: u32, radius: u8) {
	let top = Color32::from_rgb((color >> 16) as u8, (color >> 8) as u8, color as u8);
	let bottom = top.lerp_to_gamma(Color32::WHITE, 0.38);
	ui.painter().rect_filled(rect, radius, top);
	// Match the profile-card gradient: rounded solid caps and an interpolated middle band.
	ui.painter().rect_filled(
		egui::Rect::from_min_max(
			egui::pos2(rect.left(), rect.bottom() - f32::from(radius)),
			rect.right_bottom(),
		),
		egui::CornerRadius {
			nw: 0,
			ne: 0,
			sw: radius,
			se: radius,
		},
		bottom,
	);
	let band = egui::Rect::from_min_max(
		egui::pos2(rect.left(), rect.top() + f32::from(radius) - 1.0),
		egui::pos2(rect.right(), rect.bottom() - f32::from(radius) + 1.0),
	);
	let mut mesh = egui::Mesh::default();
	mesh.colored_vertex(band.left_top(), top);
	mesh.colored_vertex(band.right_top(), top);
	mesh.colored_vertex(band.left_bottom(), bottom);
	mesh.colored_vertex(band.right_bottom(), bottom);
	mesh.add_triangle(0, 1, 2);
	mesh.add_triangle(1, 3, 2);
	ui.painter().add(egui::Shape::mesh(mesh));
}
/// System message toggles: the flag bit is set when the message is suppressed.
const SYSTEM_MESSAGES: [(u64, &str); 4] = [
	(0, "server-settings-engagement-system-welcome"),
	(3, "server-settings-engagement-system-welcome-sticker"),
	(1, "server-settings-engagement-system-boost"),
	(2, "server-settings-engagement-system-tips"),
];
/// Controls sit at a fixed width on the right of a [`design::row`].
const PICKER_WIDTH: f32 = 240.0;

fn engagement(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	ui.set_max_width(ui.available_width().min(850.0));
	page_heading(ui, Page::Engagement);
	design::section(
		ui,
		"server-settings-engagement-system-messages",
		Some("server-settings-engagement-configure-system-event-messages-sent-to-your-server"),
	);
	design::card(ui, |ui| {
		for (index, (bit, text)) in SYSTEM_MESSAGES.into_iter().enumerate() {
			if index > 0 {
				design::card_divider(ui);
			}
			let mask = 1 << bit;
			let mut enabled = draft.system_channel_flags & mask == 0;
			if design::switch(ui, text, None, &mut enabled).changed() {
				if enabled {
					draft.system_channel_flags &= !mask;
				} else {
					draft.system_channel_flags |= mask;
				}
			}
		}
		design::card_divider(ui);
		design::row(
			ui,
			"server-settings-engagement-system-messages-channel",
			Some("server-settings-engagement-this-is-the-channel-we-send-system-event-messages-to"),
			|ui| channel_picker(ui, state, draft.guild, &mut draft.system_channel_id, false),
		);
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-engagement-activity-feed-settings",
		Some("server-settings-engagement-shows-a-feed-of-activity-from-games-and-connected-apps"),
	);
	design::card(ui, |ui| {
		let mut enabled = draft.activity_feed.unwrap_or(false);
		if design::switch(
			ui,
			"server-settings-engagement-display-activity-feed-in-this-server",
			draft
				.activity_feed
				.is_none()
				.then_some("server-settings-engagement-server-default"),
			&mut enabled,
		)
		.changed()
		{
			draft.activity_feed = Some(enabled);
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-engagement-default-notification-settings",
		Some(
			"server-settings-engagement-this-will-determine-whether-members-who-have-not-explicitly-set",
		),
	);
	design::card(ui, |ui| {
		for (value, label, detail) in NOTIFICATION_LEVELS {
			let selected = draft.default_message_notifications == value;
			if design::radio_row(ui, selected, label, detail).clicked() {
				draft.default_message_notifications = value;
			}
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-settings-engagement-inactive-channel",
		Some(
			"server-settings-engagement-automatically-move-members-to-this-channel-and-mute-them-when",
		),
	);
	design::card(ui, |ui| {
		design::row(
			ui,
			"server-settings-engagement-inactive-channel",
			None,
			|ui| channel_picker(ui, state, draft.guild, &mut draft.afk_channel_id, true),
		);
		design::card_divider(ui);
		design::row(
			ui,
			"server-settings-engagement-inactive-timeout",
			None,
			|ui| {
				ui.add_enabled_ui(draft.afk_channel_id.is_some(), |ui| {
					timeout_picker(ui, &mut draft.afk_timeout);
				});
			},
		);
	});
}

/// Verification levels with their documented member requirements.
const VERIFICATION_LEVELS: [(&str, &str); 5] = [
	(
		"server-settings-safety-verification-none",
		"server-settings-safety-verification-none-detail",
	),
	(
		"server-settings-safety-verification-low",
		"server-settings-safety-verification-low-detail",
	),
	(
		"server-settings-safety-verification-medium",
		"server-settings-safety-verification-medium-detail",
	),
	(
		"server-settings-safety-verification-high",
		"server-settings-safety-verification-high-detail",
	),
	(
		"server-settings-safety-verification-highest",
		"server-settings-safety-verification-highest-detail",
	),
];
/// Default notification levels: all messages, or only mentions with its recommendation.
const NOTIFICATION_LEVELS: [(u8, &str, Option<&str>); 2] = [
	(0, "server-settings-engagement-all-messages", None),
	(
		1,
		"server-settings-engagement-only-mentions",
		Some("server-settings-engagement-we-highly-recommend-setting-this-to-only-mentions-for-a"),
	),
];
const CONTENT_FILTERS: [&str; 3] = [
	"server-settings-safety-filter-disabled",
	"server-settings-safety-filter-no-roles",
	"server-settings-safety-filter-all",
];

fn safety(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	ui.set_max_width(ui.available_width().min(850.0));
	page_heading(ui, Page::Safety);
	let community = draft.community();
	if community {
		design::notice(
			ui,
			design::Level::Info,
			"server-settings-safety-community-note",
		);
		ui.add_space(16.0);
	}
	design::section(
		ui,
		"server-settings-safety-verification",
		Some("server-settings-safety-verification-help"),
	);
	design::card(ui, |ui| {
		for (level, (label, detail)) in (0u8..).zip(VERIFICATION_LEVELS) {
			let selected = draft.verification_level == level;
			let allowed = !community || level >= 1;
			if ui
				.add_enabled_ui(allowed, |ui| {
					design::radio_row(ui, selected, label, Some(detail))
				})
				.inner
				.clicked()
			{
				draft.verification_level = level;
			}
		}
	});
	ui.add_space(24.0);
	content_filter(ui, draft);
}
fn content_filter(ui: &mut egui::Ui, draft: &mut Settings) {
	let community = draft.community();
	design::section(
		ui,
		"server-settings-safety-filter",
		Some("server-settings-safety-filter-help"),
	);
	design::card(ui, |ui| {
		for (level, label) in (0u8..).zip(CONTENT_FILTERS) {
			let selected = draft.explicit_content_filter == level;
			let allowed = !community || level == model::server_settings::MAX_CONTENT_FILTER;
			if ui
				.add_enabled_ui(allowed, |ui| design::radio_row(ui, selected, label, None))
				.inner
				.clicked()
			{
				draft.explicit_content_filter = level;
			}
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"Safety alerts",
		Some("Where Discord sends safety and raid alerts for this Community server."),
	);
	design::card(ui, |ui| {
		design::row(ui, "Safety alerts channel", None, |ui| {
			channel_picker(
				ui,
				state,
				draft.guild,
				&mut draft.safety_alerts_channel_id,
				false,
			);
		});
		design::card_divider(ui);
		read_row(
			ui,
			"Invites paused",
			if has_feature(draft, model::server_settings::INVITES_DISABLED) {
				"Yes, indefinitely"
			} else if draft.invites_disabled_until.is_some() {
				"Yes, timed"
			} else {
				"No"
			},
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Timed invite pause ends",
			draft.invites_disabled_until.as_deref().unwrap_or("Not set"),
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Timed DM pause ends",
			draft.dms_disabled_until.as_deref().unwrap_or("Not set"),
		);
	});
	ui.add_space(12.0);
	design::notice(
		ui,
		design::Level::Info,
		"Pause or resume invites and timed raid pauses from Security Actions in the server menu.",
	);
}

/// The channel picker, shared with the server menu's Security Actions dialog.
pub(super) fn channel_picker_pub(
	ui: &mut egui::Ui,
	state: &State,
	guild: Id,
	selected: &mut Option<Id>,
	voice: bool,
) {
	channel_picker(ui, state, guild, selected, voice);
}

fn channel_picker(
	ui: &mut egui::Ui,
	state: &State,
	guild: Id,
	selected: &mut Option<Id>,
	voice: bool,
) {
	let (salt, none) = if voice {
		(
			"inactive",
			"server-settings-channel-picker-no-inactive-channel",
		)
	} else {
		(
			"system",
			"server-settings-channel-picker-no-system-messages-channel",
		)
	};
	pick_channel(ui, state, guild, salt, selected, none, voice);
}
/// A server channel select; `none` names the choice of no channel.
pub(super) fn pick_channel(
	ui: &mut egui::Ui,
	state: &State,
	guild: Id,
	salt: &str,
	selected: &mut Option<Id>,
	none: &str,
	voice: bool,
) {
	let choices: Vec<_> = state
		.channels
		.iter()
		.filter(|channel| {
			channel.guild == Some(guild)
				&& state.can_view(channel.id)
				&& if voice {
					channel.kind == 2
				} else {
					matches!(channel.kind, 0 | 5)
				}
		})
		.collect();
	let muted = design::palette(ui).muted;
	let current = selected.and_then(|id| choices.iter().find(|channel| channel.id == id));
	let created = *selected == Some(model::server_settings::CREATE_CHANNEL);
	let label = current.map_or_else(
		|| {
			crate::i18n::translate_if_key(if created {
				"server-community-create-channel"
			} else if selected.is_some() {
				"server-settings-channel-picker-unavailable-channel"
			} else {
				none
			})
		},
		|channel| channel.name.clone(),
	);
	let mut select = crate::design::Select::from_id_salt(("server-channel", salt));
	if let Some(channel) = current {
		select = select.icon(crate::icons::channel(channel.kind));
	}
	let empty = choices.is_empty();
	let response = select
		.selected_text(label)
		.width(PICKER_WIDTH.min(ui.available_width()))
		.show_ui(ui, |ui| {
			let value = created.then_some(model::server_settings::CREATE_CHANNEL);
			ui.selectable_value(selected, value, crate::i18n::translate_if_key(none));
			for channel in choices {
				ui.selectable_value(
					selected,
					Some(channel.id),
					(
						crate::icons::atom(crate::icons::channel(channel.kind), 16.0, muted),
						channel.name.as_str(),
					),
				);
			}
		})
		.response;
	if empty {
		response.on_hover_text(crate::i18n::translate(
			"server-settings-channel-picker-no-accessible-channels-available",
		));
	}
}
fn timeout_picker(ui: &mut egui::Ui, timeout: &mut u32) {
	crate::design::Select::from_id_salt("server-afk-timeout")
		.selected_text(format!(
			"{} {}",
			*timeout / 60,
			crate::i18n::translate("server-settings-timeout-picker-minutes")
		))
		.width(PICKER_WIDTH.min(ui.available_width()))
		.show_ui(ui, |ui| {
			for seconds in [60, 300, 900, 1800, 3600] {
				ui.selectable_value(
					timeout,
					seconds,
					format!(
						"{} {}",
						seconds / 60,
						crate::i18n::translate("server-settings-timeout-picker-minutes")
					),
				);
			}
		});
}

/// One read-only labelled value inside a settings card.
fn read_row(ui: &mut egui::Ui, label: &str, value: impl Into<String>) {
	let value = value.into();
	design::row(ui, label, None, |ui| {
		ui.add(egui::Label::new(design::medium(ui, value.as_str(), 14.0)).truncate());
	});
}

fn has_feature(draft: &Settings, name: &str) -> bool {
	draft.features.iter().any(|feature| feature == name)
}

fn set_draft_feature(draft: &mut Settings, name: &str, enabled: bool) {
	draft.features.retain(|known| known != name);
	if enabled {
		draft.features.push(name.to_owned());
	}
}

fn verification_name(level: u8) -> &'static str {
	match level {
		1 => "Low",
		2 => "Medium",
		3 => "High",
		4 => "Highest",
		_ => "None",
	}
}

fn tag_badge_name(badge: u8) -> String {
	match badge {
		0 => "Sword".into(),
		1 => "Water drop".into(),
		2 => "Skull".into(),
		27 => "Crown".into(),
		28 => "Trophy".into(),
		29 => "Money bag".into(),
		30 => "Dollar sign".into(),
		other => format!("Badge {other}"),
	}
}

fn tag_page(ui: &mut egui::Ui, draft: &mut Settings) {
	page_heading(ui, Page::Tag);
	ui.set_max_width(ui.available_width().min(850.0));
	if !has_feature(draft, model::server_settings::GUILD_TAGS) {
		design::notice(
			ui,
			design::Level::Info,
			"This server does not have the Server Tags perk. It costs 3 unallocated boosts and is enabled in the official client's Boosting tab.",
		);
		ui.add_space(16.0);
	}
	design::section(
		ui,
		"Current tag",
		Some("The short tag Discord shows beside this server's name."),
	);
	design::card(ui, |ui| {
		if !draft.tag.is_empty() {
			ui.horizontal(|ui| {
				ui.label(design::semibold(ui, format!("#{}", draft.tag), 18.0));
				if design::button(ui, "Copy tag", design::ButtonKind::Outline).clicked() {
					ui.ctx().copy_text(draft.tag.clone());
				}
			});
		} else {
			ui.weak("This server has no tag yet.");
		}
	});
	if has_feature(draft, model::server_settings::GUILD_TAGS) {
		ui.add_space(16.0);
		design::section(
			ui,
			"Edit tag",
			Some(
				"Up to 4 characters. Members opt in to wearing the tag from their server profile.",
			),
		);
		design::card(ui, |ui| {
			design::row(ui, "Tag", None, |ui| {
				let mut tag = draft.tag.clone();
				if design::input(
					ui,
					egui::TextEdit::singleline(&mut tag)
						.char_limit(4)
						.hint_text("e.g. SRN"),
				)
				.changed()
				{
					draft.tag = tag;
				}
			});
			design::card_divider(ui);
			design::row(ui, "Badge", None, |ui| {
				let _ = crate::design::Select::from_id_salt("tag-badge")
					.selected_text(tag_badge_name(draft.tag_badge))
					.width(PICKER_WIDTH.min(ui.available_width()))
					.show_ui(ui, |ui| {
						for badge in 0..=model::server_settings::MAX_TAG_BADGE {
							ui.selectable_value(
								&mut draft.tag_badge,
								badge,
								tag_badge_name(badge),
							);
						}
					});
			});
			design::card_divider(ui);
			design::row(
				ui,
				"Badge color 1",
				Some("Hex color, e.g. #ff8800."),
				|ui| {
					let mut color = draft.tag_badge_color_primary.clone().unwrap_or_default();
					if design::input(
						ui,
						egui::TextEdit::singleline(&mut color)
							.char_limit(7)
							.hint_text("#rrggbb"),
					)
					.changed()
					{
						draft.tag_badge_color_primary = (!color.is_empty()).then_some(color);
					}
				},
			);
			design::card_divider(ui);
			design::row(
				ui,
				"Badge color 2",
				Some("Hex color, e.g. #ff8800."),
				|ui| {
					let mut color = draft.tag_badge_color_secondary.clone().unwrap_or_default();
					if design::input(
						ui,
						egui::TextEdit::singleline(&mut color)
							.char_limit(7)
							.hint_text("#rrggbb"),
					)
					.changed()
					{
						draft.tag_badge_color_secondary = (!color.is_empty()).then_some(color);
					}
				},
			);
		});
	}
	ui.add_space(16.0);
	if design::button(ui, "Open tag help", design::ButtonKind::Outline).clicked() {
		ui.ctx().open_url(egui::OpenUrl::new_tab(
			"https://support.discord.com/hc/en-us",
		));
	}
}

const BOOST_PERKS: [(&str, &str); 4] = [
	("Tier 0", "No perks yet. Two boosts unlock Tier 1."),
	(
		"Tier 1",
		"128 kbps audio, 50 extra emoji slots, animated server icon, invite splash background.",
	),
	(
		"Tier 2",
		"256 kbps audio, 100 extra emoji slots, 50 MB uploads, server banner.",
	),
	(
		"Tier 3",
		"384 kbps audio, 250 extra emoji slots, 100 MB uploads, vanity URL.",
	),
];

fn boost_page(
	ui: &mut egui::Ui,
	state: &mut State,
	draft: &mut Settings,
	commands: &mut Vec<Command>,
) {
	page_heading(ui, Page::Boosts);
	ui.set_max_width(ui.available_width().min(850.0));
	design::notice(
		ui,
		design::Level::Info,
		"Boost counts and tier come from Discord. Applying or removing one of your existing boost slots works here; buying new boosts happens in the official client.",
	);
	let own = state.user.as_ref().map(|user| user.id);
	let pending = state.server_settings.pending;
	let mut apply_slot: Option<Id> = None;
	let mut remove_boost: Option<Id> = None;
	ui.add_space(16.0);
	design::section(
		ui,
		"Your boosts",
		Some(
			"Slots you already own. Applying is immediate; removing starts a 7-day slot cooldown.",
		),
	);
	design::card(ui, |ui| {
		let mine: Vec<Id> = draft
			.boost_subscriptions
			.iter()
			.filter(|(_, user)| Some(*user) == own)
			.map(|(subscription, _)| *subscription)
			.collect();
		if draft.boost_slots.is_empty() && mine.is_empty() {
			ui.weak("No boost slots were reported for this account.");
		}
		for (index, slot) in draft.boost_slots.iter().enumerate() {
			if index > 0 || !mine.is_empty() {
				design::card_divider(ui);
			}
			let applied_here = slot.subscription_id.is_some_and(|id| mine.contains(&id));
			let state_label = if slot.canceled {
				"Canceled"
			} else if let Some(until) = &slot.cooldown_ends_at {
				until.as_str()
			} else if applied_here {
				"Applied to this server"
			} else if slot.subscription_id.is_some() {
				"Applied elsewhere"
			} else {
				"Available"
			};
			ui.horizontal(|ui| {
				ui.vertical(|ui| {
					ui.label(design::semibold(
						ui,
						format!("Boost slot {}", slot.id),
						14.0,
					));
					ui.weak(state_label);
				});
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					ui.add_enabled_ui(!pending, |ui| {
						if applied_here {
							if design::button(ui, "Remove boost", design::ButtonKind::Danger)
								.clicked() && let Some(subscription) = slot.subscription_id
							{
								remove_boost = Some(subscription);
							}
						} else if !slot.canceled
							&& slot.cooldown_ends_at.is_none()
							&& slot.subscription_id.is_none()
							&& design::button(ui, "Boost this server", design::ButtonKind::Primary)
								.clicked()
						{
							apply_slot = Some(slot.id);
						}
					});
				});
			});
		}
		for (index, subscription) in mine.iter().enumerate() {
			if index > 0 || !draft.boost_slots.is_empty() {
				design::card_divider(ui);
			}
			ui.horizontal(|ui| {
				ui.label(design::semibold(
					ui,
					format!("Your boost {subscription}"),
					14.0,
				));
				ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
					ui.add_enabled_ui(!pending, |ui| {
						if design::button(ui, "Remove", design::ButtonKind::Danger).clicked() {
							remove_boost = Some(*subscription);
						}
					});
				});
			});
		}
	});
	if let Some(slot) = apply_slot
		&& let Some(command) = state.save_server_settings(Edit {
			apply_boost_slots: vec![slot],
			..Default::default()
		}) {
		commands.push(command);
	}
	if let Some(subscription) = remove_boost
		&& let Some(command) = state.save_server_settings(Edit {
			remove_boosts: vec![subscription],
			..Default::default()
		}) {
		commands.push(command);
	}
	ui.add_space(16.0);
	design::section(ui, "Boost status", None);
	design::card(ui, |ui| {
		read_row(
			ui,
			"Tier",
			match draft.premium_tier {
				1 => "Tier 1",
				2 => "Tier 2",
				3 => "Tier 3",
				_ => "No tier",
			},
		);
		design::card_divider(ui);
		read_row(ui, "Boosts", draft.premium_subscription_count.to_string());
		design::card_divider(ui);
		let mut progress = draft.premium_progress_bar_enabled;
		if design::switch(
			ui,
			"Show boost progress bar",
			Some("Members see how close the server is to the next tier."),
			&mut progress,
		)
		.changed()
		{
			draft.premium_progress_bar_enabled = progress;
		}
	});
	ui.add_space(24.0);
	design::section(ui, "Tier perks", Some("Documented Discord boost perks."));
	design::card(ui, |ui| {
		for (index, (tier, perks)) in BOOST_PERKS.into_iter().enumerate() {
			if index > 0 {
				design::card_divider(ui);
			}
			ui.label(design::semibold(ui, tier, 14.0));
			ui.weak(perks);
		}
	});
	ui.add_space(16.0);
	if design::button(ui, "Open Boosting help", design::ButtonKind::Outline).clicked() {
		ui.ctx().open_url(egui::OpenUrl::new_tab(
			"https://support.discord.com/hc/en-us/articles/360028038352",
		));
	}
}

fn access_page(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	page_heading(ui, Page::Access);
	ui.set_max_width(ui.available_width().min(850.0));
	ui.add_space(4.0);
	design::section(
		ui,
		"Join requirements",
		Some("The level a member must reach before they can talk in this server."),
	);
	design::card(ui, |ui| {
		for (level, (label, detail)) in (0u8..).zip(VERIFICATION_LEVELS) {
			if design::radio_row(ui, draft.verification_level == level, label, Some(detail))
				.clicked()
			{
				draft.verification_level = level;
			}
		}
	});
	ui.add_space(24.0);
	design::section(ui, "Access overview", None);
	design::card(ui, |ui| {
		read_row(
			ui,
			"Public directory",
			if has_feature(draft, "DISCOVERABLE") {
				"Listed"
			} else {
				"Not listed"
			},
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Required verification",
			verification_name(draft.verification_level),
		);
		design::card_divider(ui);
		read_row(ui, "Server ID", draft.guild.to_string());
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"Invite links",
		Some("Real invite data this account can read."),
	);
	design::card(ui, |ui| {
		if let Some(snapshot) = state
			.server_admin
			.invites
			.as_ref()
			.filter(|snapshot| snapshot.guild == draft.guild)
		{
			read_row(ui, "Active invites", snapshot.items.len().to_string());
			if snapshot.paused() {
				ui.add_space(8.0);
				design::notice(
					ui,
					design::Level::Warning,
					"Discord reports that invites are paused for this server.",
				);
			}
		} else if state.server_admin.pending {
			ui.weak("Loading invites…");
		} else {
			ui.weak("Invite links have not been loaded yet.");
		}
	});
	ui.add_space(16.0);
	design::notice(
		ui,
		design::Level::Info,
		"Join requests and membership screening are not exposed to user accounts by Discord, so they are not shown here.",
	);
}

const LOCALES: [&str; 34] = [
	"en-US", "en-GB", "es-ES", "es-419", "pt-BR", "fr", "de", "it", "nl", "pl", "ru", "tr", "ja",
	"ko", "zh-CN", "zh-TW", "vi", "cs", "da", "fi", "nb-NO", "sv-SE", "th", "uk", "hu", "ro", "el",
	"bg", "hr", "lt", "lv", "et", "sl", "sk",
];

fn community_page(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	page_heading(ui, Page::Community);
	ui.set_max_width(ui.available_width().min(850.0));
	if !draft.community() {
		design::notice(
			ui,
			design::Level::Warning,
			"This server is not a Community server. Enabling Community requires accepting Discord's Community Guidelines in the official client.",
		);
		ui.add_space(12.0);
		if design::button(ui, "Open Community help", design::ButtonKind::Outline).clicked() {
			ui.ctx().open_url(egui::OpenUrl::new_tab(
				"https://support.discord.com/hc/en-us/articles/360047206211",
			));
		}
		return;
	}
	design::section(
		ui,
		"Community channels",
		Some("Rules and public updates are published from these channels."),
	);
	design::card(ui, |ui| {
		design::row(ui, "Rules channel", None, |ui| {
			channel_picker(ui, state, draft.guild, &mut draft.rules_channel_id, false);
		});
		design::card_divider(ui);
		design::row(ui, "Public updates channel", None, |ui| {
			channel_picker(
				ui,
				state,
				draft.guild,
				&mut draft.public_updates_channel_id,
				false,
			);
		});
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"Language",
		Some("The language Discord uses for this server's system messages."),
	);
	design::card(ui, |ui| {
		let _ = crate::design::Select::from_id_salt("server-locale")
			.selected_text(draft.preferred_locale.clone())
			.width(PICKER_WIDTH.min(ui.available_width()))
			.show_ui(ui, |ui| {
				for locale in LOCALES {
					ui.selectable_value(&mut draft.preferred_locale, locale.to_owned(), locale);
				}
			});
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"Server features",
		Some("Features Discord reports for this server."),
	);
	design::card(ui, |ui| {
		if draft.features.is_empty() {
			ui.weak("Discord reports no public features for this server.");
		} else {
			ui.horizontal_wrapped(|ui| {
				for feature in &draft.features {
					ui.label(
						egui::RichText::new(feature)
							.size(12.0)
							.color(design::palette(ui).muted),
					);
				}
			});
		}
	});
}

fn new_snowflake() -> Id {
	let millis = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |duration| duration.as_millis() as u64);
	Id(((millis.saturating_sub(1_420_070_400_000)) << 22) | 1)
}

fn onboarding_page(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	page_heading(ui, Page::Onboarding);
	ui.set_max_width(ui.available_width().min(850.0));
	let guild = draft.guild;
	let community = draft.community();
	let Some(config) = draft.onboarding.as_mut() else {
		design::notice(
			ui,
			design::Level::Warning,
			if community {
				"Discord did not return this server's onboarding configuration, or this account cannot read it."
			} else {
				"Onboarding is available for Community servers. This server is not a Community server yet."
			},
		);
		return;
	};
	let mut enabled = config.enabled;
	if design::switch(
		ui,
		"Onboarding",
		Some("New members answer these prompts before they can talk."),
		&mut enabled,
	)
	.changed()
	{
		config.enabled = enabled;
	}
	ui.add_space(20.0);
	design::section(
		ui,
		"Default channels",
		Some("The channels new members see first, up to seven."),
	);
	design::card(ui, |ui| {
		let channels: Vec<(Id, String)> = state
			.channels
			.iter()
			.filter(|channel| {
				channel.guild == Some(guild)
					&& state.can_view(channel.id)
					&& matches!(channel.kind, 0 | 5)
			})
			.map(|channel| (channel.id, channel.name.clone()))
			.collect();
		if channels.is_empty() {
			ui.weak("No visible text channels.");
			return;
		}
		for (id, name) in channels {
			let mut selected = config.default_channel_ids.contains(&id);
			if ui.checkbox(&mut selected, name.as_str()).changed() {
				if selected {
					if config.default_channel_ids.len()
						< model::server_settings::MAX_ONBOARDING_DEFAULT_CHANNELS
					{
						config.default_channel_ids.push(id);
					}
				} else {
					config.default_channel_ids.retain(|known| *known != id);
				}
			}
		}
	});
	ui.add_space(20.0);
	design::section(ui, "Mode", None);
	design::card(ui, |ui| {
		for (mode, label) in [(0u8, "Default"), (1u8, "Advanced")] {
			if design::radio_row(ui, config.mode == mode, label, None).clicked() {
				config.mode = mode;
			}
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"Prompts",
		Some("Questions new members answer. Each prompt needs at least one option."),
	);
	let mut remove_prompt = None;
	let mut add_option = None;
	let mut remove_option = None;
	for (prompt_index, prompt) in config.prompts.iter_mut().enumerate() {
		let option_count = prompt.options.len();
		let mut remove = false;
		design::card(ui, |ui| {
			ui.horizontal(|ui| {
				design::input(
					ui,
					egui::TextEdit::singleline(&mut prompt.title)
						.char_limit(120)
						.hint_text("Prompt title"),
				);
				if design::button(ui, "Remove prompt", design::ButtonKind::Danger).clicked() {
					remove = true;
				}
			});
			ui.add_space(6.0);
			ui.horizontal_wrapped(|ui| {
				ui.checkbox(&mut prompt.single_select, "Single select");
				ui.checkbox(&mut prompt.required, "Required");
				ui.checkbox(&mut prompt.in_onboarding, "Show in onboarding");
			});
			ui.add_space(6.0);
			crate::design::Select::from_id_salt(("prompt-kind", prompt_index))
				.selected_text(if prompt.kind == 1 {
					"Dropdown"
				} else {
					"Multiple choice"
				})
				.width(200.0)
				.show_ui(ui, |ui| {
					ui.selectable_value(&mut prompt.kind, 0u8, "Multiple choice");
					ui.selectable_value(&mut prompt.kind, 1u8, "Dropdown");
				});
			ui.add_space(10.0);
			let mut remove_option_here = None;
			for (option_index, option) in prompt.options.iter_mut().enumerate() {
				ui.add_space(6.0);
				ui.label(design::eyebrow(
					ui,
					format!("Option {}", option_index + 1),
					design::palette(ui).muted,
				));
				design::input(
					ui,
					egui::TextEdit::singleline(&mut option.title)
						.char_limit(150)
						.hint_text("Option title"),
				);
				design::input(
					ui,
					egui::TextEdit::multiline(&mut option.description)
						.char_limit(150)
						.desired_rows(2)
						.hint_text("Optional description"),
				);
				if !option.channel_ids.is_empty() || !option.role_ids.is_empty() {
					ui.weak(format!(
						"Grants {} channel(s) and {} role(s).",
						option.channel_ids.len(),
						option.role_ids.len()
					));
				}
				if let Some(channels) =
					onboarding_channel_choices(state, guild, &option.channel_ids)
				{
					ui.collapsing("Edit channels", |ui| {
						for (id, name) in channels {
							let mut selected = option.channel_ids.contains(&id);
							if ui.checkbox(&mut selected, name.as_str()).changed() {
								if selected {
									if option.channel_ids.len()
										< model::server_settings::MAX_ONBOARDING_OPTION_CHANNELS
									{
										option.channel_ids.push(id);
									}
								} else {
									option.channel_ids.retain(|known| *known != id);
								}
							}
						}
					});
				}
				if let Some(roles) = onboarding_role_choices(state, guild, &option.role_ids) {
					ui.collapsing("Edit roles", |ui| {
						for (id, name) in roles {
							let mut selected = option.role_ids.contains(&id);
							if ui.checkbox(&mut selected, name.as_str()).changed() {
								if selected {
									if option.role_ids.len() < 50 {
										option.role_ids.push(id);
									}
								} else {
									option.role_ids.retain(|known| *known != id);
								}
							}
						}
					});
				}
				if option_count > 1
					&& design::button(ui, "Remove option", design::ButtonKind::Outline).clicked()
				{
					remove_option_here = Some(option_index);
				}
			}
			ui.add_space(8.0);
			if design::button(ui, "Add option", design::ButtonKind::Outline).clicked() {
				add_option = Some(prompt_index);
			}
			if remove {
				remove_prompt = Some(prompt_index);
			}
			if let Some(option_index) = remove_option_here {
				remove_option = Some((prompt_index, option_index));
			}
		});
		ui.add_space(12.0);
	}
	if let Some(index) = remove_prompt {
		config.prompts.remove(index);
	}
	if let Some(index) = add_option
		&& let Some(prompt) = config.prompts.get_mut(index)
		&& prompt.options.len() < model::server_settings::MAX_ONBOARDING_OPTIONS
	{
		prompt.options.push(OnboardingOption {
			id: new_snowflake(),
			title: "New option".into(),
			..Default::default()
		});
	}
	if let Some((prompt_index, option_index)) = remove_option
		&& let Some(prompt) = config.prompts.get_mut(prompt_index)
		&& prompt.options.len() > 1
	{
		prompt.options.remove(option_index);
	}
	let at_limit = config.prompts.len() >= model::server_settings::MAX_ONBOARDING_PROMPTS;
	let add_prompt = ui
		.add_enabled_ui(!at_limit, |ui| {
			design::button(ui, "Add prompt", design::ButtonKind::Outline)
		})
		.inner
		.clicked();
	if add_prompt {
		config.prompts.push(OnboardingPrompt {
			id: new_snowflake(),
			title: "New prompt".into(),
			options: vec![OnboardingOption {
				id: new_snowflake(),
				title: "New option".into(),
				..Default::default()
			}],
			..Default::default()
		});
	}
	ui.add_space(16.0);
	design::notice(
		ui,
		design::Level::Info,
		"Onboarding is saved with the rest of this page's settings. Discord requires every prompt to keep its existing options.",
	);
}

fn onboarding_channel_choices(
	state: &State,
	guild: Id,
	selected: &[Id],
) -> Option<Vec<(Id, String)>> {
	let mut choices: Vec<(Id, String)> = state
		.channels
		.iter()
		.filter(|channel| {
			channel.guild == Some(guild)
				&& state.can_view(channel.id)
				&& matches!(channel.kind, 0 | 4 | 5)
		})
		.map(|channel| (channel.id, channel.name.clone()))
		.collect();
	// Keep a channel the account can no longer see selectable so a save cannot silently drop it.
	for id in selected {
		if !choices.iter().any(|(known, _)| known == id)
			&& let Some(channel) = state.channel(*id)
		{
			choices.push((*id, channel.name.clone()));
		}
	}
	(!choices.is_empty()).then_some(choices)
}

fn onboarding_role_choices(state: &State, guild: Id, selected: &[Id]) -> Option<Vec<(Id, String)>> {
	let mut choices: Vec<(Id, String)> = Vec::new();
	if let Some(roles) = state.guild_roles(guild) {
		choices.extend(roles.iter().map(|role| (role.id, role.name.clone())));
	}
	for id in selected {
		if !choices.iter().any(|(known, _)| known == id)
			&& let Some(role) = state
				.guild_roles(guild)
				.and_then(|roles| roles.iter().find(|role| role.id == *id))
		{
			choices.push((role.id, role.name.clone()));
		}
	}
	(!choices.is_empty()).then_some(choices)
}

fn insights_page(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	page_heading(ui, Page::Insights);
	ui.set_max_width(ui.available_width().min(850.0));
	design::notice(
		ui,
		design::Level::Info,
		"Discord does not expose server analytics such as message counts, retention or growth to user accounts. This page shows only counts this client can observe.",
	);
	ui.add_space(16.0);
	let guild = draft.guild;
	design::section(ui, "Members", None);
	design::card(ui, |ui| {
		read_row(
			ui,
			"Members",
			draft
				.member_count
				.map_or_else(|| "Not reported".to_owned(), |count| count.to_string()),
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Online",
			draft
				.online_count
				.map_or_else(|| "Not reported".to_owned(), |count| count.to_string()),
		);
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"Structure",
		Some("Channels and roles this account can see."),
	);
	design::card(ui, |ui| {
		let visible = |kinds: &[u8]| {
			state
				.channels
				.iter()
				.filter(|channel| {
					channel.guild == Some(guild)
						&& state.can_view(channel.id)
						&& kinds.contains(&channel.kind)
				})
				.count()
		};
		read_row(
			ui,
			"Visible channels",
			state
				.channels
				.iter()
				.filter(|channel| channel.guild == Some(guild) && state.can_view(channel.id))
				.count()
				.to_string(),
		);
		design::card_divider(ui);
		read_row(ui, "Text channels", visible(&[0, 5]).to_string());
		design::card_divider(ui);
		read_row(ui, "Voice channels", visible(&[2, 13]).to_string());
		design::card_divider(ui);
		read_row(ui, "Forums", visible(&[15, 16]).to_string());
		design::card_divider(ui);
		read_row(
			ui,
			"Roles",
			state
				.guild_roles(guild)
				.map_or(0, |roles| roles.len())
				.to_string(),
		);
	});
	ui.add_space(24.0);
	design::section(ui, "Expression and boosts", None);
	design::card(ui, |ui| {
		read_row(
			ui,
			"Emoji",
			state
				.guild(guild)
				.and_then(|guild| guild.emojis.as_ref())
				.map_or(0, Vec::len)
				.to_string(),
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Stickers",
			state
				.guild(guild)
				.and_then(|guild| guild.stickers.as_ref())
				.map_or(0, Vec::len)
				.to_string(),
		);
		design::card_divider(ui);
		read_row(ui, "Boosts", draft.premium_subscription_count.to_string());
		design::card_divider(ui);
		read_row(
			ui,
			"Boost tier",
			match draft.premium_tier {
				1 => "Tier 1",
				2 => "Tier 2",
				3 => "Tier 3",
				_ => "No tier",
			},
		);
	});
}

fn web_page(ui: &mut egui::Ui, state: &State, draft: &mut Settings) {
	page_heading(ui, Page::Web);
	ui.set_max_width(ui.available_width().min(850.0));
	design::section(
		ui,
		"Public page",
		Some("How this server appears when Discord lists it publicly."),
	);
	design::card(ui, |ui| {
		read_row(
			ui,
			"Listed in the server directory",
			if has_feature(draft, "DISCOVERABLE") {
				"Yes"
			} else {
				"No"
			},
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Vanity URL",
			draft
				.vanity_url_code
				.as_ref()
				.map_or_else(|| "Not set".to_owned(), |code| format!("discord.gg/{code}")),
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Public updates channel",
			draft
				.public_updates_channel_id
				.and_then(|id| state.channel(id))
				.map_or_else(|| "Not set".to_owned(), |channel| channel.name.clone()),
		);
	});
	ui.add_space(16.0);
	let can_claim = draft.premium_tier >= 3 || has_feature(draft, "VANITY_URL");
	design::section(
		ui,
		"Vanity URL",
		Some("The custom discord.gg link for this server. Claiming needs Boost Level 3."),
	);
	design::card(ui, |ui| {
		if can_claim {
			design::row(ui, "Custom link", None, |ui| {
				let mut code = draft.vanity_url_code.clone().unwrap_or_default();
				if design::input(
					ui,
					egui::TextEdit::singleline(&mut code)
						.char_limit(32)
						.hint_text("my-server"),
				)
				.changed()
				{
					draft.vanity_url_code = (!code.is_empty()).then_some(code);
				}
			});
			ui.weak("Saved with the rest of this page. The code is claimed exactly as typed (letters, numbers, dashes).");
		} else {
			ui.weak("A vanity URL needs Boost Level 3 (14 boosts). This server is at tier.");
			ui.label(design::medium(
				ui,
				format!("Tier {}", draft.premium_tier),
				14.0,
			));
		}
	});
	ui.add_space(12.0);
	ui.horizontal_wrapped(|ui| {
		if let Some(code) = &draft.vanity_url_code
			&& design::button(ui, "Copy vanity URL", design::ButtonKind::Outline).clicked()
		{
			ui.ctx().copy_text(format!("https://discord.gg/{code}"));
		}
		if design::button(ui, "Open server directory", design::ButtonKind::Outline).clicked() {
			ui.ctx()
				.open_url(egui::OpenUrl::new_tab("https://discord.com/servers"));
		}
	});
}

fn discovery_page(ui: &mut egui::Ui, draft: &mut Settings) {
	page_heading(ui, Page::Discovery);
	ui.set_max_width(ui.available_width().min(850.0));
	let discoverable = has_feature(draft, "DISCOVERABLE");
	design::notice(
		ui,
		if discoverable {
			design::Level::Success
		} else {
			design::Level::Info
		},
		if discoverable {
			"This server is listed in Discord's public server directory."
		} else {
			"This server is not listed in Discord's public server directory."
		},
	);
	ui.add_space(16.0);
	design::section(
		ui,
		"Listing",
		Some(
			"Discord lists eligible Community servers in its public directory. Listing requires Administrator and Discord's eligibility review.",
		),
	);
	design::card(ui, |ui| {
		let mut listed = discoverable;
		if design::switch(
			ui,
			"List server in the public directory",
			Some("Shown in discord.com/servers once Discord approves the listing."),
			&mut listed,
		)
		.changed()
		{
			set_draft_feature(draft, model::server_settings::DISCOVERABLE, listed);
		}
	});
	ui.add_space(16.0);
	design::section(ui, "Status", None);
	design::card(ui, |ui| {
		read_row(ui, "Discoverable", if discoverable { "Yes" } else { "No" });
		design::card_divider(ui);
		read_row(
			ui,
			"Members",
			draft
				.member_count
				.map_or_else(|| "Not reported".to_owned(), |count| count.to_string()),
		);
		design::card_divider(ui);
		read_row(
			ui,
			"Verification level",
			verification_name(draft.verification_level),
		);
	});
	ui.add_space(16.0);
	design::section(
		ui,
		"Requirements",
		Some("Discord's documented Discovery requirements."),
	);
	design::card(ui, |ui| {
		for requirement in [
			"At least 1,000 members.",
			"An active Community server with rules and moderation.",
			"Safe-for-work content and a clear server description.",
			"Two-factor authentication required for moderators.",
		] {
			ui.label(egui::RichText::new(requirement).size(13.0));
			ui.add_space(4.0);
		}
	});
	ui.add_space(16.0);
	design::notice(
		ui,
		design::Level::Info,
		"Toggling the listing uses Discord's documented guild feature. Discord still reviews eligibility (1,000+ members, Community, safety requirements) before showing the server.",
	);
	ui.add_space(12.0);
	if design::button(ui, "Open Discovery help", design::ButtonKind::Outline).clicked() {
		ui.ctx().open_url(egui::OpenUrl::new_tab(
			"https://support.discord.com/hc/en-us/articles/360030843331",
		));
	}
}
