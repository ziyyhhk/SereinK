//! Server actions start from explicit menu choices, with one session-scoped dialog.
use crate::{avatars::Avatars, design, dialog, icons, server_invite::InviteDialog};
use client_core::{
	Command, State,
	channel_actions::{Action, CreateKind},
};
use model::Id;
use std::time::Instant;

/// Discord's support form, the official destination for reporting a server.
const REPORT_URL: &str = "https://support.discord.com/hc/en-us/requests/new";

#[derive(Clone, Copy)]
enum Dialog {
	Invite {
		guild: Id,
		channel: Option<Id>,
	},
	Leave(Id),
	Notifications(Id),
	Info(Id),
	Threads(Id),
	OwnProfile(Id),
	Security(Id),
	Events(Id),
	Create {
		guild: Id,
		anchor: Id,
		category: bool,
	},
	Privacy(Id),
}

impl Dialog {
	fn guild(self) -> Id {
		match self {
			Self::Invite { guild, .. }
			| Self::Leave(guild)
			| Self::Notifications(guild)
			| Self::Info(guild)
			| Self::Threads(guild)
			| Self::OwnProfile(guild)
			| Self::Security(guild)
			| Self::Events(guild)
			| Self::Create { guild, .. }
			| Self::Privacy(guild) => guild,
		}
	}
}

/// The state a cached invite channel was found for, and that channel.
type InviteTarget = ((Id, Option<Id>, u64), Option<Id>);

#[derive(Default)]
pub(super) struct ServerMenu {
	pub settings_requested: Option<Id>,
	/// A context-menu shortcut asking for one server settings page.
	pub page_requested: Option<(Id, &'static str)>,
	/// A thread chosen from the Active Threads dialog.
	pub threads_requested: Option<Id>,
	/// Privacy Settings is account-scoped; the app opens the settings modal.
	pub privacy_requested: bool,
	pub mark_read_requested: Option<Id>,
	pub mark_all_read_requested: bool,
	pub mark_read_folder_requested: Option<Vec<Id>>,
	/// Browse Channels was chosen for this server.
	pub browse_requested: Option<Id>,
	pub channel_list_requested: Option<(Id, client_core::channel_list::Change)>,
	/// Hide Muted Channels requested from a menu; the app drains it into commands.
	pub hide_muted_requested: Option<Command>,
	/// Guild whose member counts the open Server Info dialog already asked for.
	info_counts_requested: Option<Id>,
	create_name: String,
	create_kind: CreateKind,
	dialog: Option<Dialog>,
	generation: u64,
	/// Where the header's invite shortcut creates its invite, found once per state revision.
	invite_target: Option<InviteTarget>,
	invite: InviteDialog,
	notifications: crate::server_notifications::Editor,
	// Per-server profile editor state.
	profile_nick: String,
	profile_nick_seed: String,
	profile_bio: String,
	profile_bio_seed: String,
	profile_avatar: Option<Option<String>>,
	profile_banner: Option<Option<String>>,
	profile_avatar_preview: Option<egui::TextureHandle>,
	profile_banner_preview: Option<egui::TextureHandle>,
	profile_submitted: bool,
	profile_error: Option<&'static str>,
	profile_image_request: Option<(u64, Id, u64, bool)>,
	profile_image_sequence: u64,
	// Security Actions dialog state.
	security_load_guild: Option<Id>,
	security_channel: Option<Id>,
	security_channel_seeded: bool,
	// Server events dialog state.
	events_load_guild: Option<Id>,
	event_name: String,
	event_description: String,
	event_type: u8,
	event_channel: Option<Id>,
	event_location: String,
	event_start: String,
	event_end: String,
	event_submitted: bool,
	event_error: Option<&'static str>,
	event_delete_confirm: Option<Id>,
	event_image: Option<String>,
	event_image_preview: Option<egui::TextureHandle>,
	event_image_request: Option<(u64, Id, u64)>,
	event_image_sequence: u64,
	privacy: crate::server_privacy::Editor,
}

impl ServerMenu {
	pub fn open_notifications(&mut self, state: &mut State, guild: Id) {
		state.clear_server_action_result(guild);
		self.dialog = Some(Dialog::Notifications(guild));
		self.generation = state.generation;
		self.notifications = crate::server_notifications::Editor::default();
	}
	pub fn notifications_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		let settings = state.server_notification_settings(guild);
		let subtext = match settings.muted {
			Some(true) => Some(crate::i18n::translate("server-notifications-muted")),
			Some(false) | None => match settings.level {
				Some(0) => Some(crate::i18n::translate("server-notifications-all")),
				Some(1) => Some(crate::i18n::translate("server-notifications-mentions")),
				Some(2) => Some(crate::i18n::translate("server-notifications-nothing")),
				Some(3) => Some(crate::i18n::translate("server-notifications-default")),
				_ => None,
			},
		};
		if menu_row_sub(
			ui,
			icons::Icon::Bell,
			"server-notifications-title",
			subtext.as_deref(),
			design::palette(ui).text,
		)
		.clicked()
		{
			self.open_notifications(state, guild);
			ui.close();
			return true;
		}
		false
	}
	/// The account's DM, request and activity choices for this one server.
	pub fn privacy_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		if menu_row(
			ui,
			icons::Icon::Lock,
			"server-privacy-title",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.open_privacy(state, guild);
			ui.close();
			return true;
		}
		false
	}
	pub fn open_privacy(&mut self, state: &mut State, guild: Id) {
		state.clear_server_action_result(guild);
		self.dialog = Some(Dialog::Privacy(guild));
		self.generation = state.generation;
		self.privacy = crate::server_privacy::Editor::default();
	}
	/// "Show All Channels" and "Browse Channels", once the opt-in settings are known.
	pub fn channel_list_items(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) {
		let Some(opt_in) = state.channel_list_opt_in(guild) else {
			return;
		};
		let colors = design::palette(ui);
		let show_all = !opt_in;
		let response = ui
			.add_enabled_ui(state.can_change_channel_list(guild), |ui| {
				menu_row(
					ui,
					icons::Icon::Hash,
					"channel-browser-show-all-channels",
					colors.text,
				)
			})
			.inner;
		response.widget_info(|| {
			egui::WidgetInfo::selected(
				egui::Role::CheckBox,
				state.can_change_channel_list(guild),
				show_all,
				crate::i18n::translate("channel-browser-show-all-channels"),
			)
		});
		let mark = egui::Rect::from_center_size(
			egui::pos2(response.rect.right() - 16.0, response.rect.center().y),
			egui::Vec2::splat(20.0),
		);
		ui.painter().rect(
			mark,
			4,
			if show_all { colors.accent } else { colors.base },
			egui::Stroke::new(1.0, colors.border),
			egui::StrokeKind::Inside,
		);
		if show_all {
			icons::paint(
				ui.painter(),
				icons::Icon::Check,
				mark.shrink(4.0),
				colors.accent_text,
			);
		}
		if response.clicked() {
			self.channel_list_requested =
				Some((guild, client_core::channel_list::Change::ShowAll(!show_all)));
			ui.close();
		}
		if menu_row(
			ui,
			icons::Icon::Search,
			"channel-browser-title",
			colors.text,
		)
		.clicked()
		{
			self.browse_requested = Some(guild);
			ui.close();
		}
	}
	/// Opens the compact Server Info dialog. Its member counts are read once by `show`.
	pub fn info_item(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) -> bool {
		if state.guild(guild).is_none() {
			return false;
		}
		if menu_row(
			ui,
			icons::Icon::Help,
			"server-menu-info-item-server-info",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.dialog = Some(Dialog::Info(guild));
			self.generation = state.generation;
			self.info_counts_requested = None;
			ui.close();
			return true;
		}
		false
	}
	/// Copy Server ID and Copy Server Name from the guild the menu was opened on.
	pub fn copy_info_menu(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) {
		let Some(name) = state.guild(guild).map(|guild| guild.name.clone()) else {
			return;
		};
		ui.menu_button(
			crate::i18n::translate("server-menu-info-copy-server-info"),
			|ui| {
				if ui
					.button(crate::i18n::translate("server-menu-info-copy-server-id"))
					.clicked()
				{
					ui.ctx().copy_text(guild.to_string());
					ui.close();
				}
				if ui
					.button(crate::i18n::translate("server-menu-info-copy-server-name"))
					.clicked()
				{
					ui.ctx().copy_text(name.clone());
					ui.close();
				}
			},
		);
	}
	/// Hide Muted Channels, applied through the same channel action as the sidebar menu.
	pub fn hide_muted_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) {
		if state.guild(guild).is_none() {
			return;
		}
		let Some(channel) = state
			.channels
			.iter()
			.find(|channel| channel.guild == Some(guild) && state.can_view(channel.id))
			.map(|channel| channel.id)
		else {
			return;
		};
		let mut hide = state.hides_muted_channels(guild) == Some(true);
		if crate::channel_menu::toggle_row(
			ui,
			"channel-menu-sidebar-context-hide-muted-channels",
			&mut hide,
		)
		.changed()
		{
			if let Some(command) = state.request_channel_action(channel, Action::HideMuted(hide)) {
				self.hide_muted_requested = Some(command);
			}
			ui.close();
		}
	}
	/// Create Channel and Create Category, anchored like the channel sidebar menu.
	pub fn create_items(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		if state.guild(guild).is_none() {
			return false;
		}
		let available = (state.demo || state.gateway_connected) && !state.channel_action_pending();
		let Some(anchor) = state
			.channels
			.iter()
			.find(|channel| channel.guild == Some(guild) && state.can_manage_channel(channel.id))
			.map(|channel| channel.id)
		else {
			return false;
		};
		let colors = design::palette(ui);
		for (label, category) in [
			("channel-menu-context-create-channel", false),
			("channel-menu-context-create-category", true),
		] {
			if ui
				.add_enabled_ui(available, |ui| {
					menu_row(ui, icons::Icon::Plus, label, colors.text)
				})
				.inner
				.clicked()
			{
				self.open_create(state, guild, anchor, category);
				ui.close();
			}
		}
		true
	}
	fn open_create(&mut self, state: &mut State, guild: Id, anchor: Id, category: bool) {
		state.clear_channel_action_result(anchor);
		self.dialog = Some(Dialog::Create {
			guild,
			anchor,
			category,
		});
		self.generation = state.generation;
		self.create_name.clear();
		self.create_kind = CreateKind::Text;
	}
	/// Discord's support form, opened as a convenience link with the server ID copied.
	pub fn report_item(&mut self, ui: &mut egui::Ui, guild: Id) {
		if menu_row(
			ui,
			icons::Icon::ShieldWarning,
			"server-menu-report-item-report-server",
			design::palette(ui).danger,
		)
		.on_hover_text(crate::i18n::translate("server-menu-report-hint"))
		.clicked()
		{
			ui.ctx().copy_text(guild.to_string());
			ui.ctx().open_url(egui::OpenUrl::new_tab(REPORT_URL));
			ui.close();
		}
	}
	pub fn read_item(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) -> bool {
		if ui
			.add_enabled_ui(state.can_mark_guild_read(guild), |ui| {
				menu_row(
					ui,
					icons::Icon::Check,
					&crate::i18n::translate("server-menu-read-item-mark-as-read"),
					design::palette(ui).text,
				)
			})
			.inner
			.clicked()
		{
			self.mark_read_requested = Some(guild);
			ui.close();
			return true;
		}
		false
	}
	/// Every server in a folder, as one bulk acknowledgement.
	pub fn folder_read_item(&mut self, ui: &mut egui::Ui, state: &State, guilds: &[Id]) {
		if ui
			.add_enabled_ui(state.can_mark_guilds_read(guilds), |ui| {
				menu_row(
					ui,
					icons::Icon::Check,
					"server-menu-read-item-mark-as-read",
					design::palette(ui).text,
				)
			})
			.inner
			.clicked()
		{
			self.mark_read_folder_requested = Some(guilds.to_vec());
			ui.close();
		}
	}
	/// Every server and direct message, from the home tile.
	pub fn all_read_item(&mut self, ui: &mut egui::Ui, state: &State) {
		if ui
			.add_enabled_ui(state.can_mark_all_read(), |ui| {
				menu_row(
					ui,
					icons::Icon::Check,
					"server-menu-all-read-item-mark-all-as-read",
					design::palette(ui).text,
				)
			})
			.inner
			.clicked()
		{
			self.mark_all_read_requested = true;
			ui.close();
		}
	}
	pub fn settings_item(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) -> bool {
		if (state.can_manage_guild(guild)
			|| state.can_open_role_settings(guild)
			|| state.can_open_emoji_settings(guild)
			|| state.can_open_integration_settings(guild)
			|| state.can_open_audit_log_settings(guild)
			|| state.can_open_member_settings(guild))
			&& menu_row(
				ui,
				icons::Icon::Gear,
				&crate::i18n::translate("server-menu-settings-item-server-settings"),
				design::palette(ui).text,
			)
			.clicked()
		{
			self.settings_requested = Some(guild);
			ui.close();
			return true;
		}
		false
	}
	/// Boost, Insights and App Directory open the real settings pages that back them.
	pub fn page_items(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) {
		if state.can_manage_guild(guild) {
			self.page_item(ui, guild, icons::Icon::Crown, "Server Boost", "boost");
			self.page_item(
				ui,
				guild,
				icons::Icon::ChartBar,
				"Server Insights",
				"insights",
			);
		}
		if state.can_open_integration_settings(guild) {
			self.page_item(
				ui,
				guild,
				icons::Icon::Compass,
				"App Directory",
				"app-directory",
			);
		}
	}
	fn page_item(
		&mut self,
		ui: &mut egui::Ui,
		guild: Id,
		icon: icons::Icon,
		label: &'static str,
		page: &'static str,
	) {
		if menu_row(ui, icon, label, design::palette(ui).text).clicked() {
			self.page_requested = Some((guild, page));
			ui.close();
		}
	}
	/// The server's loaded threads, opened in place instead of guessing a parent channel.
	pub fn threads_item(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) {
		if state.guild(guild).is_none() {
			return;
		}
		if menu_row(
			ui,
			icons::Icon::Threads,
			"Active Threads",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.dialog = Some(Dialog::Threads(guild));
			self.generation = state.generation;
			ui.close();
		}
	}
	/// Raid reports go to Discord's official support form with this server's ID copied.
	pub fn report_raid_item(&mut self, ui: &mut egui::Ui, guild: Id) {
		if menu_row(
			ui,
			icons::Icon::ShieldWarning,
			"Report Raid",
			design::palette(ui).danger,
		)
		.on_hover_text("Opens Discord's support form with this server's ID copied.")
		.clicked()
		{
			ui.ctx().copy_text(guild.to_string());
			ui.ctx().open_url(egui::OpenUrl::new_tab(REPORT_URL));
			ui.close();
		}
	}
	/// Own nickname, avatar, banner and bio for this server (Modify Current Member).
	pub fn own_profile_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		if state.guild(guild).is_none() || state.user.is_none() {
			return false;
		}
		if menu_row(
			ui,
			icons::Icon::Pencil,
			"Edit Per-server Profile",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.open_own_profile(state, guild);
			ui.close();
			return true;
		}
		false
	}
	fn open_own_profile(&mut self, state: &mut State, guild: Id) {
		let own = state.user.as_ref().map(|user| user.id);
		let nick = own
			.and_then(|own| {
				state
					.server_admin
					.members
					.as_ref()
					.filter(|_| state.server_admin.guild == Some(guild))
					.and_then(|page| page.items.iter().find(|item| item.user.id == own))
					.and_then(|item| item.nick.clone())
			})
			.unwrap_or_default();
		let bio = state
			.profile
			.as_ref()
			.filter(|view| view.user == own.unwrap_or_default() && view.guild == Some(guild))
			.and_then(|view| view.data.as_ref())
			.and_then(|data| data.guild.as_ref())
			.map(|member| member.bio.clone())
			.unwrap_or_default();
		self.profile_nick_seed.clone_from(&nick);
		self.profile_nick = nick;
		self.profile_bio_seed.clone_from(&bio);
		self.profile_bio = bio;
		self.profile_avatar = None;
		self.profile_banner = None;
		self.profile_avatar_preview = None;
		self.profile_banner_preview = None;
		self.profile_submitted = false;
		self.profile_error = None;
		self.profile_image_request = None;
		state.clear_server_action_result(guild);
		self.dialog = Some(Dialog::OwnProfile(guild));
		self.generation = state.generation;
	}
	/// Pending avatar (false) or banner (true) selection: (generation, guild, sequence, banner).
	pub fn take_profile_image_request(&mut self) -> Option<(u64, Id, u64, bool)> {
		self.profile_image_request.take()
	}
	pub fn accept_profile_image(
		&mut self,
		ctx: &egui::Context,
		request: (u64, Id, u64, bool),
		result: Result<Option<(String, egui::ColorImage)>, &'static str>,
	) {
		if request.0 != self.generation || request.2 != self.profile_image_sequence {
			return;
		}
		match result {
			Ok(Some((uri, image))) => {
				let texture = ctx.load_texture(
					if request.3 {
						"guild-member-banner-draft"
					} else {
						"guild-member-avatar-draft"
					},
					image,
					egui::TextureOptions::LINEAR,
				);
				if request.3 {
					self.profile_banner = Some(Some(uri));
					self.profile_banner_preview = Some(texture);
				} else {
					self.profile_avatar = Some(Some(uri));
					self.profile_avatar_preview = Some(texture);
				}
				self.profile_error = None;
			}
			Ok(None) => {}
			Err(error) => self.profile_error = Some(error),
		}
	}
	/// Pending event cover selection: (generation, guild, sequence).
	pub fn take_event_image_request(&mut self) -> Option<(u64, Id, u64)> {
		self.event_image_request.take()
	}
	pub fn accept_event_image(
		&mut self,
		ctx: &egui::Context,
		request: (u64, Id, u64),
		result: Result<Option<(String, egui::ColorImage)>, &'static str>,
	) {
		if request.0 != self.generation || request.2 != self.event_image_sequence {
			return;
		}
		match result {
			Ok(Some((uri, image))) => {
				let texture = ctx.load_texture(
					"guild-event-cover-draft",
					image,
					egui::TextureOptions::LINEAR,
				);
				self.event_image = Some(uri);
				self.event_image_preview = Some(texture);
				self.event_error = None;
			}
			Ok(None) => {}
			Err(error) => self.event_error = Some(error),
		}
	}
	/// Raid and invite safety actions for this server (Safety Setup, documented routes).
	pub fn security_item(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) -> bool {
		if state.guild(guild).is_none() {
			return false;
		}
		if menu_row(
			ui,
			icons::Icon::ShieldWarning,
			"Security Actions",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.security_load_guild = None;
			self.security_channel = None;
			self.security_channel_seeded = false;
			self.dialog = Some(Dialog::Security(guild));
			self.generation = state.generation;
			ui.close();
			return true;
		}
		false
	}
	/// Server events: list, start/end/cancel/delete and create, in one dialog.
	pub fn events_item(&mut self, ui: &mut egui::Ui, state: &State, guild: Id) -> bool {
		if state.guild(guild).is_none() {
			return false;
		}
		if self.event_type == 0 {
			self.event_type = model::scheduled_events::VOICE;
		}
		if menu_row(
			ui,
			icons::Icon::Calendar,
			"Create Event",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.events_load_guild = None;
			self.event_name.clear();
			self.event_description.clear();
			self.event_channel = None;
			self.event_location.clear();
			self.event_start = iso_after_hours(1);
			self.event_end = iso_after_hours(2);
			self.event_submitted = false;
			self.event_error = None;
			self.event_delete_confirm = None;
			self.event_image = None;
			self.event_image_preview = None;
			self.event_image_request = None;
			self.dialog = Some(Dialog::Events(guild));
			self.generation = state.generation;
			ui.close();
			return true;
		}
		false
	}
	pub fn leave_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		if state.leave_server_reason(guild).is_some() {
			return false;
		}
		let available = !state.server_action_pending()
			&& !state.server_invite_pending()
			&& (state.demo || state.gateway_connected);
		if ui
			.add_enabled_ui(available, |ui| {
				menu_row(
					ui,
					icons::Icon::ArrowRight,
					&crate::i18n::translate("server-menu-leave-item-leave-server"),
					design::palette(ui).danger,
				)
			})
			.inner
			.clicked()
		{
			state.clear_server_action_result(guild);
			self.dialog = Some(Dialog::Leave(guild));
			self.generation = state.generation;
			ui.close();
			return true;
		}
		false
	}
	/// Copies the server's raw ID, the last row of a server menu.
	pub fn copy_id_item(&mut self, ui: &mut egui::Ui, guild: Id) {
		if menu_row(
			ui,
			icons::Icon::Copy,
			&crate::i18n::translate("server-menu-copy-id-item-copy-server-id"),
			design::palette(ui).text,
		)
		.clicked()
		{
			ui.ctx().copy_text(guild.to_string());
			ui.close();
		}
	}
	/// Create invite for `guild`, shown only where the account may create one.
	pub fn invite_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		let Some(channel) = state.invite_channel(guild) else {
			return false;
		};
		let available = !state.server_action_pending()
			&& !state.server_invite_pending()
			&& (state.demo || state.gateway_connected);
		if ui
			.add_enabled_ui(available, |ui| {
				menu_row(
					ui,
					icons::Icon::AddPeople,
					&crate::i18n::translate("server-menu-header-create-invite"),
					design::palette(ui).accent,
				)
			})
			.inner
			.clicked()
		{
			self.open_invite(state, guild, channel);
			ui.close();
			return true;
		}
		false
	}
	pub fn open_invite(&mut self, state: &mut State, guild: Id, channel: Id) {
		if !state.can_create_server_invite(guild, channel) {
			return;
		}
		state.clear_server_action_result(guild);
		self.dialog = Some(Dialog::Invite {
			guild,
			channel: Some(channel),
		});
		self.generation = state.generation;
		self.invite.open();
	}
	fn invite_target(&mut self, state: &State, guild: Id) -> Option<Id> {
		let key = (guild, state.selected, state.revision);
		match self.invite_target {
			Some((cached, channel)) if cached == key => channel,
			_ => {
				let channel = state.invite_channel(guild);
				self.invite_target = Some((key, channel));
				channel
			}
		}
	}
	/// Draws the server name header, its invite shortcut and its dropdown menu, including plugin
	/// server actions. `on_banner` lights them for the banner painted behind the header.
	pub fn header(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		title: &str,
		title_size: f32,
		on_banner: bool,
	) -> egui::Response {
		ui.push_id(("server-menu", guild), |ui| {
			let colors = design::palette(ui);
			let (strong, muted, hover) = if on_banner {
				(
					egui::Color32::WHITE,
					egui::Color32::WHITE,
					egui::Color32::from_black_alpha(96),
				)
			} else {
				(colors.text_strong, colors.muted, colors.hover)
			};
			let name_color = if on_banner || !ui.visuals().dark_mode {
				muted
			} else {
				strong
			};
			const INVITE: f32 = 28.0;
			let invite = self.invite_target(state, guild);
			let reserved = if invite.is_some() {
				INVITE + ui.spacing().item_spacing.x
			} else {
				0.0
			};
			let button = ui.add_sized(
				[(ui.available_width() - reserved).max(0.0), 40.0],
				egui::Button::new(()).frame(false),
			);
			egui::ContainerAtom::new((
				design::semibold(ui, title, title_size).color(name_color),
				egui::Atom::paint(egui::Vec2::splat(14.0), |ui, args| {
					icons::paint(ui.painter(), icons::Icon::ChevronDown, args.rect, muted);
				}),
			))
			.gap(5.0)
			.align2(egui::Align2::LEFT_CENTER)
			.wrap_mode(egui::TextWrapMode::Truncate)
			.fallback_text_color(name_color)
			.measure(ui, button.rect.size())
			.paint_at(ui, button.rect);
			button.widget_info(|| {
				egui::WidgetInfo::labeled(
					egui::Role::Button,
					ui.is_enabled(),
					format!(
						"{}, {title}",
						crate::i18n::translate("server-menu-header-server-menu")
					),
				)
			});
			egui::Popup::menu(&button)
				.frame(design::menu_frame(ui))
				.show(|ui| {
					crate::design::menu_scroll(ui, |ui| {
						let available = !state.server_action_pending()
							&& !state.server_invite_pending()
							&& (state.demo || state.gateway_connected);
						crate::extensions_ui::context_menu_items(
							ui,
							extensions::MenuTarget::Server {
								guild_id: guild.to_string(),
							},
						);
						self.read_item(ui, state, guild);
						ui.separator();
						self.page_items(ui, state, guild);
						self.settings_item(ui, state, guild);
						ui.separator();
						self.notifications_item(ui, state, guild);
						self.privacy_item(ui, state, guild);
						self.info_item(ui, state, guild);
						self.copy_info_menu(ui, state, guild);
						self.own_profile_item(ui, state, guild);
						self.hide_muted_item(ui, state, guild);
						self.channel_list_items(ui, state, guild);
						ui.separator();
						if self.create_items(ui, state, guild) {
							ui.separator();
						}
						self.events_item(ui, state, guild);
						self.threads_item(ui, state, guild);
						if ui
							.add_enabled_ui(available, |ui| {
								menu_row(
									ui,
									icons::Icon::AddPeople,
									&crate::i18n::translate("server-menu-header-create-invite"),
									colors.text,
								)
							})
							.inner
							.clicked()
						{
							state.clear_server_action_result(guild);
							self.dialog = Some(Dialog::Invite {
								guild,
								channel: state.invite_channel(guild),
							});
							self.generation = state.generation;
							self.invite.open();
							ui.close();
						}
						ui.separator();
						self.security_item(ui, state, guild);
						self.report_raid_item(ui, guild);
						self.report_item(ui, guild);
						crate::extensions_ui::context_menu_bottom(
							ui,
							&[extensions::MenuTarget::Server {
								guild_id: guild.to_string(),
							}],
						);
						ui.separator();
						self.leave_item(ui, state, guild);
						// Leave draws nothing for the owner, whose menu already ends in a separator.
						if state.leave_server_reason(guild).is_none() {
							ui.separator();
						}
						self.copy_id_item(ui, guild);
						if !available {
							ui.small(crate::i18n::translate_if_key(
								if state.server_action_pending() {
									"server-menu-header-a-server-action-is-in-progress"
								} else {
									"server-menu-header-reconnect-to-manage-this-server"
								},
							));
						}
					});
				});
			if let Some(channel) = invite {
				let label = crate::i18n::translate("server-menu-header-create-invite");
				let available = !state.server_action_pending()
					&& !state.server_invite_pending()
					&& (state.demo || state.gateway_connected);
				let (rect, response) =
					ui.allocate_exact_size(egui::Vec2::splat(INVITE), egui::Sense::click());
				let hot = response.hovered() || response.has_focus();
				if hot {
					ui.painter().rect_filled(rect, 6, hover);
				}
				icons::paint(
					ui.painter(),
					icons::Icon::AddPeople,
					egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(18.0)),
					if !available {
						muted.gamma_multiply(0.5)
					} else if hot {
						strong
					} else {
						muted
					},
				);
				response.widget_info(|| {
					egui::WidgetInfo::labeled(egui::Role::Button, available, &label)
				});
				if icons::immediate_tooltip(response, &label).clicked() && available {
					self.open_invite(state, guild, channel);
				}
			}
			button
		})
		.inner
	}

	pub fn show(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		active: Option<Id>,
		commands: &mut Vec<Command>,
		avatars: &mut Avatars,
	) {
		let Some(mut dialog) = self.dialog else {
			return;
		};
		let guild = dialog.guild();
		if self.generation != state.generation {
			self.reset();
			return;
		}
		// Info and creation are guild-scoped, so the rail menu can open them for a server
		// that is not the active one.
		match dialog {
			Dialog::Info(_) => {
				self.show_info(ctx, state, avatars, guild, commands);
				return;
			}
			Dialog::Threads(_) => {
				self.show_threads(ctx, state, guild);
				return;
			}
			Dialog::OwnProfile(_) => {
				self.show_own_profile(ctx, state, avatars, guild, commands);
				return;
			}
			Dialog::Security(_) => {
				self.show_security(ctx, state, guild, commands);
				return;
			}
			Dialog::Events(_) => {
				self.show_events(ctx, state, guild, commands);
				return;
			}
			Dialog::Create {
				anchor, category, ..
			} => {
				self.show_create(ctx, state, guild, anchor, category, commands);
				return;
			}
			_ => {}
		}
		if active != Some(guild) {
			self.dialog = None;
			self.invite = InviteDialog::default();
			self.notifications = crate::server_notifications::Editor::default();
			self.privacy = crate::server_privacy::Editor::default();
			return;
		}
		let Some(name) = state
			.guilds
			.iter()
			.find(|g| g.id == guild)
			.map(|g| g.name.clone())
		else {
			self.reset();
			self.privacy = crate::server_privacy::Editor::default();
			return;
		};
		if let Dialog::Invite { channel, .. } = &mut dialog {
			let close = self
				.invite
				.show(ctx, state, (guild, &name), channel, avatars, commands);
			self.dialog = if close { None } else { Some(dialog) };
			if close {
				self.invite = InviteDialog::default();
			}
			return;
		}
		if let Dialog::Privacy(_) = dialog {
			if self.privacy.show(ctx, state, guild, &name, commands) {
				self.dialog = None;
				self.privacy = crate::server_privacy::Editor::default();
			}
			return;
		}
		if let Dialog::Notifications(_) = dialog {
			if self.notifications.show(ctx, state, guild, &name, commands) {
				self.dialog = None;
				self.notifications = crate::server_notifications::Editor::default();
			}
			return;
		}
		let pending = state.server_action_pending();
		let reason = state.leave_server_reason(guild);
		let mut leave = false;
		let mut close = false;
		let response = dialog::Dialog::new(
			"server-action-dialog",
			crate::i18n::translate("server-menu-show-leave-server"),
		)
		.danger()
		.width(440.0)
		.show(ctx, |d| {
			d.content(|ui| {
				let colors = design::palette(ui);
				ui.spacing_mut().item_spacing.y = 10.0;
				ui.add(
					egui::Label::new(
						egui::RichText::new(format!(
							"{} {name}? {}",
							crate::i18n::translate(
								"server-menu-show-are-you-sure-you-want-to-leave"
							),
							crate::i18n::translate(
								"server-menu-show-you-will-not-be-able-to-rejoin-this-server-unless"
							)
						))
						.size(14.0)
						.color(colors.text),
					)
					.wrap(),
				);
				if let Some(reason) = reason {
					dialog::notice(ui, dialog::Level::Warning, reason);
				}
				if let Some(status) = state.server_action_status(guild) {
					dialog::notice(ui, dialog::Level::Error, status);
				}
				if state.demo {
					dialog::hint(ui, "server-menu-show-offline-preview-no-server-changes");
				}
			});
			d.footer(|ui| {
				ui.add_enabled_ui(!pending && reason.is_none(), |ui| {
					leave = dialog::action(
						ui,
						if pending {
							"server-menu-show-leaving"
						} else {
							"server-menu-show-leave-server-2"
						},
						dialog::Action::Danger,
					)
					.clicked();
				});
				close |= dialog::action(
					ui,
					if pending {
						"server-menu-show-close"
					} else {
						"server-menu-show-cancel"
					},
					dialog::Action::Neutral,
				)
				.clicked();
			});
		});
		if leave && let Some(command) = state.leave_server(guild) {
			commands.push(command);
		}
		self.dialog = if close || response.close {
			None
		} else {
			Some(dialog)
		};
	}

	fn reset(&mut self) {
		self.dialog = None;
		self.invite = InviteDialog::default();
		self.notifications = crate::server_notifications::Editor::default();
		self.info_counts_requested = None;
		self.page_requested = None;
		self.threads_requested = None;
		self.privacy_requested = false;
		self.profile_nick.clear();
		self.profile_nick_seed.clear();
		self.profile_bio.clear();
		self.profile_bio_seed.clear();
		self.profile_avatar = None;
		self.profile_banner = None;
		self.profile_avatar_preview = None;
		self.profile_banner_preview = None;
		self.profile_submitted = false;
		self.profile_error = None;
		self.profile_image_request = None;
		self.security_load_guild = None;
		self.security_channel = None;
		self.security_channel_seeded = false;
		self.events_load_guild = None;
		self.event_name.clear();
		self.event_description.clear();
		self.event_channel = None;
		self.event_location.clear();
		self.event_start.clear();
		self.event_end.clear();
		self.event_submitted = false;
		self.event_error = None;
		self.event_delete_confirm = None;
		self.event_image = None;
		self.event_image_preview = None;
		self.event_image_request = None;
		self.create_name.clear();
		self.create_kind = CreateKind::Text;
	}

	/// Loaded threads for this server, opened through the ordinary channel selection path.
	fn show_threads(&mut self, ctx: &egui::Context, state: &State, guild: Id) {
		let mut threads: Vec<(Id, String, Option<String>)> = state
			.channels
			.iter()
			.filter(|channel| {
				channel.guild == Some(guild)
					&& matches!(channel.kind, 10..=12)
					&& state.can_view(channel.id)
			})
			.take(200)
			.map(|channel| {
				(
					channel.id,
					channel.name.clone(),
					channel
						.parent_id
						.and_then(|parent| state.channel(parent))
						.map(|parent| parent.name.clone()),
				)
			})
			.collect();
		// Parent first, then thread name, so one channel's threads stay together.
		threads
			.sort_by_cached_key(|thread| (thread.2.clone().unwrap_or_default(), thread.1.clone()));
		let mut close = false;
		let mut open = None;
		let response = dialog::Dialog::new(("server-threads", self.generation), "Active Threads")
			.icon(icons::Icon::Threads)
			.width(460.0)
			.show(ctx, |d| {
				d.content(|ui| {
					if threads.is_empty() {
						dialog::hint(
							ui,
							"No active threads are loaded for this server. Open a channel's threads and return here.",
						);
					}
					for (id, name, parent) in &threads {
						let label = parent
							.as_ref()
							.map_or_else(|| name.clone(), |parent| format!("#{parent} / {name}"));
						if ui.selectable_label(false, label).clicked() {
							open = Some(*id);
						}
					}
				});
				d.footer(|ui| {
					close = dialog::action(ui, "server-menu-show-close", dialog::Action::Neutral)
						.clicked();
				});
			});
		if let Some(thread) = open {
			self.threads_requested = Some(thread);
			self.dialog = None;
		} else if close || response.close {
			self.dialog = None;
		}
	}

	fn show_own_profile(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		avatars: &mut Avatars,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		if self.profile_submitted && !state.server_admin.pending {
			self.profile_submitted = false;
			if state.server_admin.error.is_none() {
				self.dialog = None;
				return;
			}
		}
		let saving = state.server_admin.saving;
		let generation = state.generation;
		let mut close = false;
		let mut save = false;
		let mut clan: Option<model::ProfileEdit> = None;
		let wearing = state
			.user
			.as_ref()
			.and_then(|own| own.primary_guild.as_ref())
			.is_some_and(|tag| tag.guild == guild);
		let tags_enabled = wearing
			|| state
				.server_settings
				.snapshot
				.as_ref()
				.filter(|settings| settings.guild == guild)
				.is_some_and(|settings| {
					settings
						.features
						.iter()
						.any(|feature| feature == model::server_settings::GUILD_TAGS)
				});
		let response = dialog::Dialog::new(
			("server-own-profile", self.generation, guild.0),
			"Edit Per-server Profile",
		)
		.icon(icons::Icon::Pencil)
		.width(480.0)
		.show(ctx, |d| {
			d.content(|ui| {
				ui.horizontal(|ui| {
					if let Some(texture) = &self.profile_avatar_preview {
						ui.add(
							egui::Image::from_texture(texture)
								.max_size(egui::vec2(64.0, 64.0))
								.corner_radius(32),
						);
					} else if self.profile_avatar == Some(None) {
						ui.weak("Avatar removed");
					} else if let Some(profile) = state
						.profile
						.as_ref()
						.filter(|view| {
							view.guild == Some(guild)
								&& state.user.as_ref().is_some_and(|own| view.user == own.id)
						})
						.and_then(|view| view.data.as_ref())
						&& profile.guild.is_some()
					{
						avatars.show_profile_avatar(ui, profile, 64.0, state.demo);
					} else {
						ui.weak("No server avatar preview loaded.");
					}
					ui.vertical(|ui| {
						let mut pick_avatar = false;
						let mut pick_banner = false;
						ui.horizontal_wrapped(|ui| {
							if design::button(ui, "Change avatar", design::ButtonKind::Outline)
								.clicked()
							{
								pick_avatar = true;
							}
							if self.profile_avatar != Some(None)
								&& design::button(ui, "Remove", design::ButtonKind::Outline)
									.clicked()
							{
								self.profile_avatar = Some(None);
								self.profile_avatar_preview = None;
							}
						});
						ui.horizontal_wrapped(|ui| {
							if design::button(ui, "Change banner", design::ButtonKind::Outline)
								.clicked()
							{
								pick_banner = true;
							}
							if self.profile_banner != Some(None)
								&& design::button(ui, "Remove", design::ButtonKind::Outline)
									.clicked()
							{
								self.profile_banner = Some(None);
								self.profile_banner_preview = None;
							}
						});
						if pick_avatar || pick_banner {
							self.profile_image_sequence =
								self.profile_image_sequence.wrapping_add(1);
							self.profile_image_request =
								Some((generation, guild, self.profile_image_sequence, pick_banner));
						}
					});
				});
				if let Some(texture) = &self.profile_banner_preview {
					ui.add_space(8.0);
					ui.add(
						egui::Image::from_texture(texture)
							.max_size(egui::vec2(448.0, 120.0))
							.corner_radius(8),
					);
				}
				ui.add_space(12.0);
				dialog::label(ui, "Nickname");
				dialog::input(
					ui,
					egui::TextEdit::singleline(&mut self.profile_nick)
						.char_limit(32)
						.hint_text("Leave blank to use your username"),
				);
				ui.add_space(8.0);
				dialog::label(ui, "Bio");
				dialog::input(
					ui,
					egui::TextEdit::multiline(&mut self.profile_bio)
						.char_limit(190)
						.desired_rows(2)
						.hint_text("Shown on your member profile in this server"),
				);
				if tags_enabled {
					ui.add_space(12.0);
					if design::button(
						ui,
						if wearing {
							"Stop wearing this server's tag"
						} else {
							"Wear this server's tag"
						},
						design::ButtonKind::Outline,
					)
					.clicked()
					{
						clan = Some(model::ProfileEdit {
							primary_guild_id: if wearing {
								Some(None)
							} else {
								Some(Some(guild))
							},
							primary_guild_enabled: Some(!wearing),
							..Default::default()
						});
					}
				}
				if let Some(error) = state.server_admin.error {
					ui.add_space(8.0);
					dialog::notice(ui, dialog::Level::Error, error);
				}
				if let Some(error) = self.profile_error {
					ui.add_space(8.0);
					dialog::notice(ui, dialog::Level::Error, error);
				}
			});
			d.footer(|ui| {
				ui.add_enabled_ui(!saving, |ui| {
					close = dialog::action(ui, "server-menu-show-close", dialog::Action::Neutral)
						.clicked();
					save = dialog::action(ui, "Save", dialog::Action::Primary).clicked();
				});
			});
		});
		if let Some(edit) = clan
			&& let Some(command) = state.save_own_profile(edit)
		{
			commands.push(command);
		}
		if save {
			let nick = if self.profile_nick == self.profile_nick_seed {
				None
			} else if self.profile_nick.is_empty() {
				Some(None)
			} else {
				Some(Some(self.profile_nick.clone()))
			};
			let bio = if self.profile_bio == self.profile_bio_seed {
				None
			} else if self.profile_bio.is_empty() {
				Some(None)
			} else {
				Some(Some(self.profile_bio.clone()))
			};
			let unchanged = nick.is_none()
				&& self.profile_avatar.is_none()
				&& self.profile_banner.is_none()
				&& bio.is_none();
			let action = model::server_admin::Action::EditOwnGuildMember {
				nick,
				avatar: self.profile_avatar.clone(),
				banner: self.profile_banner.clone(),
				bio,
			};
			if unchanged {
				self.profile_error = Some("Nothing changed yet.");
			} else if let Some(command) = state.request_server_admin(guild, action) {
				commands.push(command);
				self.profile_submitted = true;
				self.profile_error = None;
			} else {
				self.profile_error = Some(
					"Could not save this profile. Check your nickname permission and connection.",
				);
			}
		} else if (close || response.close) && !saving {
			self.dialog = None;
		}
	}

	fn show_security(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		if self.security_load_guild != Some(guild) {
			self.security_load_guild = Some(guild);
			self.security_channel_seeded = false;
			if state.server_settings.guild != Some(guild)
				&& let Some(command) = state.load_server_settings(guild)
			{
				commands.push(command);
			}
		}
		let snapshot = state
			.server_settings
			.snapshot
			.clone()
			.filter(|settings| settings.guild == guild);
		if let Some(settings) = &snapshot
			&& !self.security_channel_seeded
		{
			self.security_channel = settings.safety_alerts_channel_id;
			self.security_channel_seeded = true;
		}
		let pending = state.server_settings.pending || state.server_settings.saving;
		let mut close = false;
		let mut edit: Option<model::server_settings::Edit> = None;
		let response = dialog::Dialog::new(
			("server-security", self.generation, guild.0),
			"Security Actions",
		)
		.icon(icons::Icon::ShieldWarning)
		.width(480.0)
		.show(ctx, |d| {
			d.content(|ui| {
				if let Some(error) = state.server_settings.error {
					dialog::notice(ui, dialog::Level::Error, error);
					ui.add_space(8.0);
				}
				let Some(settings) = &snapshot else {
					dialog::hint(ui, "Loading this server's safety settings…");
					return;
				};
				let paused = settings
					.features
					.iter()
					.any(|feature| feature == model::server_settings::INVITES_DISABLED);
				let timed = settings.invites_disabled_until.is_some()
					|| settings.dms_disabled_until.is_some();
				dialog::label(ui, "Invites");
				dialog::hint(
					ui,
					if paused {
						"Invites are paused indefinitely."
					} else if settings.invites_disabled_until.is_some() {
						"Invites are paused until the timed pause ends."
					} else {
						"Invites are open."
					},
				);
				if let Some(at) = &settings.raid_detected_at {
					dialog::hint(ui, &format!("Discord detected a raid at {at}."));
				}
				ui.add_enabled_ui(!pending, |ui| {
					ui.horizontal_wrapped(|ui| {
						if paused {
							if design::button(ui, "Resume invites", design::ButtonKind::Primary)
								.clicked()
							{
								edit = Some(model::server_settings::Edit {
									invites_paused: Some(false),
									..Default::default()
								});
							}
						} else if design::button(ui, "Pause invites", design::ButtonKind::Danger)
							.clicked()
						{
							edit = Some(model::server_settings::Edit {
								invites_paused: Some(true),
								..Default::default()
							});
						}
						if design::button(
							ui,
							"Pause invites for 1 hour",
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							edit = Some(model::server_settings::Edit {
								invites_disabled_until: Some(Some(incident_stamp(1))),
								..Default::default()
							});
						}
						if design::button(
							ui,
							"Pause invites for 24 hours",
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							edit = Some(model::server_settings::Edit {
								invites_disabled_until: Some(Some(incident_stamp(24))),
								..Default::default()
							});
						}
						if design::button(ui, "Pause DMs for 24 hours", design::ButtonKind::Outline)
							.clicked()
						{
							edit = Some(model::server_settings::Edit {
								dms_disabled_until: Some(Some(incident_stamp(24))),
								..Default::default()
							});
						}
						if timed
							&& design::button(
								ui,
								"Cancel timed pauses",
								design::ButtonKind::Outline,
							)
							.clicked()
						{
							edit = Some(model::server_settings::Edit {
								invites_disabled_until: Some(None),
								dms_disabled_until: Some(None),
								..Default::default()
							});
						}
					});
				});
				ui.add_space(16.0);
				dialog::label(ui, "Raid alerts");
				let alerts_off = settings
					.features
					.iter()
					.any(|feature| feature == model::server_settings::RAID_ALERTS_DISABLED);
				dialog::hint(
					ui,
					if alerts_off {
						"Join-raid alerts are off for this server."
					} else {
						"Discord alerts moderators when a join raid is detected."
					},
				);
				ui.add_enabled_ui(!pending, |ui| {
					if design::button(
						ui,
						if alerts_off {
							"Enable raid alerts"
						} else {
							"Disable raid alerts"
						},
						design::ButtonKind::Outline,
					)
					.clicked()
					{
						edit = Some(model::server_settings::Edit {
							raid_alerts_disabled: Some(!alerts_off),
							..Default::default()
						});
					}
				});
				ui.add_space(16.0);
				dialog::label(ui, "Safety alerts channel");
				crate::server_settings::channel_picker_pub(
					ui,
					state,
					guild,
					&mut self.security_channel,
					false,
				);
				ui.add_enabled_ui(
					!pending && self.security_channel != settings.safety_alerts_channel_id,
					|ui| {
						if design::button(ui, "Save channel", design::ButtonKind::Primary).clicked()
						{
							edit = Some(model::server_settings::Edit {
								safety_alerts_channel_id: match self.security_channel {
									Some(id) => model::Patch::Value(id),
									None => model::Patch::Null,
								},
								..Default::default()
							});
						}
					},
				);
				if let Some(until) = &settings.invites_disabled_until {
					ui.add_space(8.0);
					dialog::hint(ui, &format!("Timed invite pause ends at {until}."));
				}
				if let Some(until) = &settings.dms_disabled_until {
					dialog::hint(ui, &format!("Timed DM pause ends at {until}."));
				}
			});
			d.footer(|ui| {
				close =
					dialog::action(ui, "server-menu-show-close", dialog::Action::Neutral).clicked();
			});
		});
		if let Some(edit) = edit
			&& let Some(command) = state.save_server_settings(edit)
		{
			commands.push(command);
		}
		if close || response.close {
			self.dialog = None;
		}
	}

	fn show_events(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		use model::server_admin::Action;
		if self.events_load_guild != Some(guild) {
			self.events_load_guild = Some(guild);
			if state.server_admin.guild != Some(guild)
				&& let Some(command) =
					state.request_server_admin(guild, Action::LoadScheduledEvents)
			{
				commands.push(command);
			}
		}
		if self.event_submitted && !state.server_admin.pending {
			self.event_submitted = false;
			if state.server_admin.error.is_none() {
				self.event_name.clear();
				self.event_description.clear();
				self.event_location.clear();
				self.event_image = None;
				self.event_image_preview = None;
				self.event_image_request = None;
			}
		}
		let pending = state.server_admin.pending;
		let mut close = false;
		let mut action: Option<Action> = None;
		let events: Vec<model::scheduled_events::Event> = state
			.server_admin
			.scheduled_events
			.clone()
			.filter(|_| state.server_admin.guild == Some(guild))
			.unwrap_or_default();
		let external = self.event_type == model::scheduled_events::EXTERNAL;
		let response = dialog::Dialog::new(
			("server-events", self.generation, guild.0),
			"Server Events",
		)
		.icon(icons::Icon::Calendar)
		.width(520.0)
		.show(ctx, |d| {
			d.content(|ui| {
				if let Some(error) = state.server_admin.error {
					dialog::notice(ui, dialog::Level::Error, error);
					ui.add_space(8.0);
				}
				dialog::label(ui, "Upcoming events");
				if events.is_empty() {
					dialog::hint(ui, "No events are loaded for this server yet.");
				}
				for event in &events {
					ui.add_space(4.0);
					ui.horizontal(|ui| {
						ui.vertical(|ui| {
							ui.label(design::semibold(ui, &event.name, 14.0));
							ui.weak(format!(
								"{} · {}",
								event_status_label(event.status),
								event.start_time
							));
						});
					});
					ui.add_enabled_ui(!pending, |ui| {
						ui.horizontal_wrapped(|ui| {
							if event.status == model::scheduled_events::SCHEDULED
								&& design::button(ui, "Start", design::ButtonKind::Primary)
									.clicked()
							{
								action = Some(Action::EditScheduledEvent {
									event: event.id,
									edit: model::scheduled_events::Edit {
										status: Some(model::scheduled_events::ACTIVE),
										..Default::default()
									},
								});
							}
							if event.status == model::scheduled_events::ACTIVE
								&& design::button(ui, "End", design::ButtonKind::Outline)
									.clicked()
							{
								action = Some(Action::EditScheduledEvent {
									event: event.id,
									edit: model::scheduled_events::Edit {
										status: Some(model::scheduled_events::COMPLETED),
										..Default::default()
									},
								});
							}
							if event.status == model::scheduled_events::SCHEDULED
								&& design::button(ui, "Cancel", design::ButtonKind::Outline)
									.clicked()
							{
								action = Some(Action::EditScheduledEvent {
									event: event.id,
									edit: model::scheduled_events::Edit {
										status: Some(model::scheduled_events::CANCELED),
										..Default::default()
									},
								});
							}
							if self.event_delete_confirm == Some(event.id) {
								if design::button(ui, "Confirm delete", design::ButtonKind::Danger)
									.clicked()
								{
									action = Some(Action::DeleteScheduledEvent { event: event.id });
									self.event_delete_confirm = None;
								}
								if design::button(ui, "Keep", design::ButtonKind::Neutral).clicked() {
									self.event_delete_confirm = None;
								}
							} else if design::button(ui, "Delete", design::ButtonKind::Danger)
								.clicked()
							{
								self.event_delete_confirm = Some(event.id);
							}
						});
					});
				}
				ui.add_space(16.0);
				dialog::label(ui, "Create event");
				dialog::input(
					ui,
					egui::TextEdit::singleline(&mut self.event_name)
						.char_limit(100)
						.hint_text("Event name"),
				);
				dialog::input(
					ui,
					egui::TextEdit::multiline(&mut self.event_description)
						.char_limit(1000)
						.desired_rows(2)
						.hint_text("Description (optional)"),
				);
				for (kind, label) in [
					(model::scheduled_events::VOICE, "Voice channel"),
					(model::scheduled_events::STAGE_INSTANCE, "Stage"),
					(model::scheduled_events::EXTERNAL, "External / other place"),
				] {
					if design::radio_row(ui, self.event_type == kind, label, None).clicked() {
						self.event_type = kind;
					}
				}
				if external {
					dialog::input(
						ui,
						egui::TextEdit::singleline(&mut self.event_location)
							.char_limit(100)
							.hint_text("Location (real-world place or link)"),
					);
				} else {
					event_channel_select(ui, state, guild, &mut self.event_channel);
				}
				ui.horizontal(|ui| {
					ui.label("Starts");
					dialog::input(
						ui,
						egui::TextEdit::singleline(&mut self.event_start)
							.char_limit(64)
							.hint_text("2026-12-07T20:00:00Z"),
					);
				});
				ui.horizontal(|ui| {
					ui.label("Ends");
					dialog::input(
						ui,
						egui::TextEdit::singleline(&mut self.event_end)
							.char_limit(64)
							.hint_text("2026-12-07T21:00:00Z"),
					);
				});
				ui.horizontal_wrapped(|ui| {
					if design::button(ui, "In 1 hour", design::ButtonKind::Outline).clicked() {
						self.event_start = iso_after_hours(1);
						self.event_end = iso_after_hours(2);
					}
					if design::button(ui, "Tomorrow 20:00", design::ButtonKind::Outline).clicked() {
						self.event_start = iso_tomorrow_evening();
						self.event_end = iso_tomorrow_evening_plus(1);
					}
				});
				ui.add_space(8.0);
				dialog::label(ui, "Cover image");
				if let Some(texture) = &self.event_image_preview {
					ui.add(
						egui::Image::from_texture(texture)
							.max_size(egui::vec2(160.0, 160.0))
							.corner_radius(8),
					);
					ui.add_space(4.0);
				}
				ui.add_enabled_ui(!pending, |ui| {
					ui.horizontal_wrapped(|ui| {
						let has_cover = self.event_image.is_some();
						if design::button(
							ui,
							if has_cover {
								"Change cover"
							} else {
								"Add cover image"
							},
							design::ButtonKind::Outline,
						)
						.clicked()
						{
							self.event_image_sequence =
								self.event_image_sequence.wrapping_add(1);
							self.event_image_request = Some((
								self.generation,
								guild,
								self.event_image_sequence,
							));
						}
						if has_cover
							&& design::button(ui, "Remove cover", design::ButtonKind::Outline)
								.clicked()
						{
							self.event_image = None;
							self.event_image_preview = None;
						}
					});
				});
				if let Some(error) = self.event_error {
					ui.add_space(8.0);
					dialog::notice(ui, dialog::Level::Error, error);
				}
			});
			d.footer(|ui| {
				ui.add_enabled_ui(!pending, |ui| {
					close = dialog::action(
						ui,
						"server-menu-show-close",
						dialog::Action::Neutral,
					)
					.clicked();
					if design::button(ui, "Create event", design::ButtonKind::Primary).clicked() {
						let new_event = model::scheduled_events::NewEvent {
							name: self.event_name.clone(),
							description: (!self.event_description.is_empty())
								.then(|| self.event_description.clone()),
							start_time: self.event_start.clone(),
							end_time: if external || !self.event_end.is_empty() {
								(!self.event_end.is_empty()).then(|| self.event_end.clone())
							} else {
								None
							},
							channel_id: if external { None } else { self.event_channel },
							entity_type: self.event_type,
							location: if external {
								Some(self.event_location.clone())
							} else {
								None
							},
							image: self.event_image.clone(),
						};
						if new_event.valid() {
							action = Some(Action::CreateScheduledEvent { event: new_event });
							self.event_error = None;
						} else {
							self.event_error = Some(
								"Check the name, channel or location, and that the start and end times are ISO 8601 (for example 2026-12-07T20:00:00Z) with the end after the start.",
							);
						}
					}
				});
			});
		});
		if let Some(action) = action
			&& let Some(command) = state.request_server_admin(guild, action)
		{
			commands.push(command);
			self.event_submitted = true;
		}
		if close || response.close {
			self.dialog = None;
		}
	}

	fn show_info(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		avatars: &mut Avatars,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		let Some(guild_data) = state.guild(guild).cloned() else {
			self.dialog = None;
			return;
		};
		if self.info_counts_requested != Some(guild) {
			self.info_counts_requested = Some(guild);
			if state.guild_count(guild).is_none()
				&& let Some(command) = state.hover_guild_counts(guild, Instant::now())
			{
				commands.push(command);
			}
		}
		let count = state.guild_count(guild);
		let demo = state.demo;
		let mut close = false;
		let response = dialog::Dialog::new(
			("server-info", self.generation),
			crate::i18n::translate("server-menu-info-item-server-info"),
		)
		.icon(icons::Icon::Help)
		.width(420.0)
		.show(ctx, |d| {
			d.content(|ui| {
				ui.horizontal(|ui| {
					let _ = avatars.show_guild_sized(ui, &guild_data, false, demo, 48.0);
					ui.add(
						egui::Label::new(design::semibold(ui, &guild_data.name, 16.0)).truncate(),
					);
				});
				ui.add_space(6.0);
				info_field(ui, "server-menu-info-server-name", &guild_data.name);
				info_field(ui, "server-menu-info-server-id", &guild.to_string());
				if let Some(count) = count {
					info_field(ui, "server-menu-info-members", &count.members.to_string());
					info_field(ui, "server-menu-info-online", &count.online.to_string());
				} else {
					dialog::hint(ui, "server-menu-info-not-reported");
				}
			});
			d.footer(|ui| {
				close =
					dialog::action(ui, "server-menu-show-close", dialog::Action::Neutral).clicked();
			});
		});
		if close || response.close {
			self.dialog = None;
			self.info_counts_requested = None;
		}
	}

	fn show_create(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		guild: Id,
		anchor: Id,
		category: bool,
		commands: &mut Vec<Command>,
	) {
		if state.guild(guild).is_none() || state.channel(anchor).is_none() {
			self.dialog = None;
			return;
		}
		let allowed = state.can_manage_channel(anchor);
		let pending = state.channel_action_pending();
		let status = state.channel_action_status(anchor);
		let succeeded = state.channel_action_succeeded(anchor);
		let demo = state.demo;
		let connected = state.gateway_connected;
		let valid = client_core::channel_actions::valid_name(&self.create_name);
		let title = crate::i18n::translate(if category {
			"channel-menu-context-create-category"
		} else {
			"channel-menu-report-capacity-create-channel"
		});
		let mut close = false;
		let mut submit = false;
		let response = dialog::Dialog::new(("server-create", self.generation), title)
			.icon(icons::Icon::Plus)
			.width(420.0)
			.show(ctx, |d| {
				d.content(|ui| {
					if !allowed {
						dialog::notice(
							ui,
							dialog::Level::Warning,
							"channel-menu-show-you-no-longer-have-permission-to-manage-this-channel",
						);
					}
					let label = dialog::label(
						ui,
						if category {
							"channel-menu-overview-category-name"
						} else {
							"channel-menu-overview-channel-name"
						},
					);
					dialog::input(
						ui,
						egui::TextEdit::singleline(&mut self.create_name)
							.hint_text(crate::i18n::translate(if category {
								"channel-menu-overview-new-category"
							} else {
								"channel-menu-overview-new-channel"
							}))
							.char_limit(100),
					)
					.labelled_by(label.id);
					if !category {
						ui.add_space(10.0);
						dialog::label(ui, "channel-menu-overview-channel-type");
						for (kind, key) in [
							(CreateKind::Text, "server-menu-create-type-text"),
							(CreateKind::Voice, "server-menu-create-type-voice"),
							(CreateKind::Forum, "server-menu-create-type-forum"),
							(
								CreateKind::Announcement,
								"server-menu-create-type-announcement",
							),
						] {
							if design::radio_row(ui, self.create_kind == kind, key, None).clicked()
							{
								self.create_kind = kind;
							}
						}
					}
					if let Some(status) = status {
						dialog::notice(ui, dialog::Level::Error, status);
					}
				});
				d.footer(|ui| {
					submit = ui
						.add_enabled_ui(allowed && valid && !pending && (demo || connected), |ui| {
							dialog::action(
								ui,
								if pending {
									"theme-editor-toolbar-working"
								} else if category {
									"channel-menu-context-create-category"
								} else {
									"channel-menu-report-capacity-create-channel"
								},
								dialog::Action::Primary,
							)
						})
						.inner
						.clicked();
					close |= dialog::action(
						ui,
						if pending {
							"channel-menu-show-close"
						} else {
							"channel-menu-show-cancel"
						},
						dialog::Action::Neutral,
					)
					.clicked();
				});
			});
		if submit {
			let action = if category {
				Action::CreateCategory {
					name: self.create_name.clone(),
				}
			} else {
				Action::Create {
					name: self.create_name.clone(),
					kind: self.create_kind,
				}
			};
			if let Some(command) = state.request_channel_action(anchor, action) {
				commands.push(command);
			}
		}
		if succeeded || close || response.close {
			state.clear_channel_action_result(anchor);
			self.dialog = None;
			self.create_name.clear();
			self.create_kind = CreateKind::Text;
		}
	}
}

/// A labelled guild field with its own Copy button.
fn info_field(ui: &mut egui::Ui, label: &str, value: &str) {
	let colors = design::palette(ui);
	ui.horizontal(|ui| {
		ui.label(
			design::medium(ui, crate::i18n::translate_if_key(label), 12.0).color(colors.muted),
		);
		ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
			if ui
				.button(crate::i18n::translate("server-menu-info-copy"))
				.clicked()
			{
				ui.ctx().copy_text(value.to_owned());
			}
		});
	});
	ui.add(egui::Label::new(design::medium(ui, value, 14.0).color(colors.text)).truncate());
	ui.separator();
}

/// RFC 3339 timestamp `hours` from now, for timed incident pauses (max 24h server-side).
fn incident_stamp(hours: i64) -> String {
	format_rfc3339(time::OffsetDateTime::now_utc() + time::Duration::hours(hours.clamp(1, 24)))
}

fn format_rfc3339(at: time::OffsetDateTime) -> String {
	at.format(&time::format_description::well_known::Rfc3339)
		.unwrap_or_default()
}

fn iso_after_hours(hours: i64) -> String {
	format_rfc3339(time::OffsetDateTime::now_utc() + time::Duration::hours(hours))
}

fn iso_tomorrow_evening() -> String {
	format_rfc3339(tomorrow_evening())
}

fn iso_tomorrow_evening_plus(hours: i64) -> String {
	format_rfc3339(tomorrow_evening() + time::Duration::hours(hours))
}

fn tomorrow_evening() -> time::OffsetDateTime {
	let now = time::OffsetDateTime::now_utc();
	now.replace_time(time::Time::from_hms(20, 0, 0).unwrap_or(now.time())) + time::Duration::days(1)
}

fn event_status_label(status: u8) -> &'static str {
	match status {
		model::scheduled_events::ACTIVE => "Live now",
		model::scheduled_events::COMPLETED => "Ended",
		model::scheduled_events::CANCELED => "Canceled",
		_ => "Scheduled",
	}
}

/// Voice/stage channel picker for the event form.
fn event_channel_select(ui: &mut egui::Ui, state: &State, guild: Id, selected: &mut Option<Id>) {
	let choices: Vec<(Id, String)> = state
		.channels
		.iter()
		.filter(|channel| {
			channel.guild == Some(guild)
				&& state.can_view(channel.id)
				&& matches!(channel.kind, 2 | 13)
		})
		.map(|channel| (channel.id, channel.name.clone()))
		.collect();
	let current = selected.and_then(|id| {
		choices
			.iter()
			.find(|(known, _)| *known == id)
			.map(|(_, name)| name.clone())
	});
	let _ = design::Select::from_id_salt("event-channel")
		.selected_text(current.unwrap_or_else(|| "Choose a voice or stage channel".into()))
		.width(280.0)
		.show_ui(ui, |ui| {
			for (id, name) in &choices {
				ui.selectable_value(selected, Some(*id), name.as_str());
			}
		});
}

fn menu_row(
	ui: &mut egui::Ui,
	icon: icons::Icon,
	label: &str,
	color: egui::Color32,
) -> egui::Response {
	menu_row_sub(ui, icon, label, None, color)
}

/// A server-menu row with an optional muted subtext under the title
/// (e.g. the active notification level under "Notification Settings").
fn menu_row_sub(
	ui: &mut egui::Ui,
	icon: icons::Icon,
	label: &str,
	subtext: Option<&str>,
	color: egui::Color32,
) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	ui.scope(|ui| {
		ui.spacing_mut().button_padding = egui::vec2(36.0, 8.0);
		let atoms = design::menu_two_line(ui, &label, subtext, color);
		let response = ui.add_sized(
			[ui.available_width(), design::MENU_ROW_HEIGHT],
			design::menu_finish(ui, egui::Button::new(()).left_text(atoms)),
		);
		let name = design::menu_button_name(&label, subtext);
		let enabled = ui.is_enabled();
		response.widget_info(move || {
			egui::WidgetInfo::labeled(egui::Role::Button, enabled, name.clone())
		});
		icons::paint(
			ui.painter(),
			icon,
			egui::Rect::from_center_size(
				egui::pos2(response.rect.left() + 16.0, response.rect.center().y),
				egui::Vec2::splat(18.0),
			),
			if ui.is_enabled() {
				color
			} else {
				color.gamma_multiply(0.5)
			},
		);
		response
	})
	.inner
}

#[cfg(test)]
mod tests {
	use super::*;
	use egui::{Event, Pos2, Rect};

	fn labels(shape: &egui::Shape, text: &mut Vec<(String, Rect)>) {
		match shape {
			egui::Shape::Text(t) => text.push((
				t.galley.job.text.clone(),
				t.galley.rect.translate(t.pos.to_vec2()),
			)),
			egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| labels(s, text)),
			_ => {}
		}
	}
	thread_local! {
		static COPIED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
	}
	fn pointer(pos: Pos2, pressed: bool) -> Vec<Event> {
		vec![
			Event::PointerMoved(pos),
			Event::PointerButton {
				pos,
				button: egui::PointerButton::Primary,
				pressed,
				modifiers: egui::Modifiers::NONE,
			},
		]
	}
	fn frame(
		ctx: &egui::Context,
		width: f32,
		menu: &mut ServerMenu,
		state: &mut State,
		events: Vec<Event>,
		commands: &mut Vec<Command>,
	) -> (egui::Response, Vec<(String, Rect)>) {
		let copied_before = menu.invite.copied;
		let mut response = None;
		let output = ctx.run_ui(
			egui::RawInput {
				// Tall enough for the full server menu; the narrow width is what this covers.
				screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 1400.0))),
				events,
				..Default::default()
			},
			|ui| {
				response = Some(menu.header(
					ui,
					state,
					Id(10),
					"A long synthetic server name for the narrow sidebar",
					15.0,
					false,
				));
				menu.show(
					ui.ctx(),
					state,
					Some(Id(10)),
					commands,
					&mut Avatars::default(),
				);
			},
		);
		let mut text = vec![];
		for shape in &output.shapes {
			labels(&shape.shape, &mut text);
		}
		if menu.invite.copied && !copied_before {
			assert!(output.platform_output.commands.iter().any(|command| {
				matches!(command, egui::OutputCommand::CopyText(link) if link == "https://discord.gg/synthetic-invite")
			}));
		}
		for command in &output.platform_output.commands {
			if let egui::OutputCommand::CopyText(value) = command {
				COPIED.with_borrow_mut(|copied| copied.push(value.clone()));
			}
		}
		output.drop_without_applying_deltas();
		(response.unwrap(), text)
	}
	#[test]
	fn shared_server_items_hide_settings_without_access_and_leave_for_owners() {
		for (owner, known) in [(false, true), (true, true), (false, false)] {
			let ctx = egui::Context::default();
			design::apply(&ctx);
			let mut state = test_support::chat_demo_state();
			let guild = Id(10);
			let mut snapshot = test_support::permission_snapshot(&state);
			for permissions in &mut snapshot.guilds {
				permissions.owner = known.then_some(if owner {
					state.user.as_ref().unwrap().id
				} else {
					Id(u64::MAX)
				});
				if let Some(roles) = &mut permissions.roles {
					for role in roles {
						role.bits = 0;
					}
				}
			}
			state.apply(client_core::Envelope {
				generation: state.generation,
				event: client_core::Event::Permissions(client_core::permissions::Event::Snapshot(
					snapshot,
				)),
			});
			let mut menu = ServerMenu::default();
			let output = ctx.run_ui(egui::RawInput::default(), |ui| {
				ui.set_width(232.0);
				menu.settings_item(ui, &state, guild);
				menu.leave_item(ui, &mut state, guild);
			});
			let mut text = vec![];
			for shape in &output.shapes {
				labels(&shape.shape, &mut text);
			}
			assert_eq!(
				text.iter().any(|(label, _)| label == "Server Settings"),
				owner && known
			);
			assert_eq!(
				text.iter().any(|(label, _)| label == "Leave server"),
				!owner && known
			);
			assert!(menu.settings_requested.is_none() && menu.dialog.is_none());
			output.drop_without_applying_deltas();
		}
	}
	#[test]
	fn server_menu_requires_explicit_invite_and_leave_confirmation() {
		for (light, width) in [(false, 320.0), (true, 320.0), (false, 960.0), (true, 960.0)] {
			for action in ["Create invite", "Leave server", "Copy Server ID"] {
				let ctx = egui::Context::default();
				design::apply(&ctx);
				ctx.set_visuals(if light {
					egui::Visuals::light()
				} else {
					egui::Visuals::dark()
				});
				let mut state = test_support::chat_demo_state();
				let mut menu = ServerMenu::default();
				let mut commands = vec![];
				let (button, _) = frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				if light {
					button.request_focus();
					frame(
						&ctx,
						width,
						&mut menu,
						&mut state,
						vec![Event::Key {
							key: egui::Key::Enter,
							physical_key: None,
							pressed: true,
							repeat: false,
							modifiers: egui::Modifiers::NONE,
						}],
						&mut commands,
					);
				} else {
					for pressed in [true, false] {
						frame(
							&ctx,
							width,
							&mut menu,
							&mut state,
							pointer(button.rect.center(), pressed),
							&mut commands,
						);
					}
				}
				let (_, mut text) =
					frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				assert!(commands.is_empty());
				COPIED.with_borrow_mut(Vec::clear);
				// The menu scrolls on short viewports; wheel down like a user until the
				// requested row is painted.
				for _ in 0..12 {
					if text.iter().any(|(t, _)| t == action) {
						break;
					}
					let hover = Pos2::new(120.0, 200.0);
					frame(
						&ctx,
						width,
						&mut menu,
						&mut state,
						vec![
							Event::PointerMoved(hover),
							Event::MouseWheel {
								unit: egui::MouseWheelUnit::Line,
								delta: egui::vec2(0.0, -10.0),
								modifiers: egui::Modifiers::NONE,
								phase: egui::TouchPhase::Move,
								source: egui::MouseWheelSource::Unknown,
							},
						],
						&mut commands,
					);
					(_, text) = frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				}
				let position = text
					.iter()
					.find(|(t, _)| t == action)
					.unwrap_or_else(|| panic!("Missing {action}: {text:?}"))
					.1
					.center();
				for pressed in [true, false] {
					frame(
						&ctx,
						width,
						&mut menu,
						&mut state,
						pointer(position, pressed),
						&mut commands,
					);
				}
				let (_, text) = frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				if action == "Copy Server ID" {
					assert!(commands.is_empty());
					assert_eq!(COPIED.with_borrow_mut(std::mem::take), ["10"]);
					continue;
				}
				assert_eq!(
					commands.len(),
					usize::from(action == "Create invite"),
					"Create invite is deliberate; Leave still requires confirmation"
				);
				if action == "Create invite" {
					assert!(
						text.iter()
							.any(|(t, _)| t.starts_with("Invite friends to "))
					);
					// The title sits beside the dialog icon; body sections share one left edge.
					let body = text
						.iter()
						.find(|(t, _)| t == "Recipients will land in")
						.unwrap()
						.1;
					let footer = text
						.iter()
						.find(|(t, _)| t == "OR, SEND A SERVER INVITE LINK TO A FRIEND")
						.unwrap()
						.1;
					assert!(
						(body.left() - footer.left()).abs() < 1.0,
						"body sections align left: {body:?} {footer:?}"
					);
				}
				if action == "Leave server" {
					let position = text
						.iter()
						.rev()
						.find(|(t, _)| t == "Leave Server")
						.unwrap()
						.1
						.center();
					for pressed in [true, false] {
						frame(
							&ctx,
							width,
							&mut menu,
							&mut state,
							pointer(position, pressed),
							&mut commands,
						);
					}
				}
				assert_eq!(
					commands.len(),
					1,
					"one explicit confirmation sends one command"
				);
				assert!(matches!(&commands[0], Command::ServerAction { .. }));
				frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				assert_eq!(commands.len(), 1);
				if action == "Create invite" {
					let Command::ServerAction { action, request } = commands[0] else {
						unreachable!()
					};
					state.apply(client_core::Envelope {
						generation: state.generation,
						event: client_core::Event::ServerAction(
							client_core::server_actions::Event::Written {
								action,
								request,
								result: Ok(Some("synthetic-invite".into())),
							},
						),
					});
					let (_, text) =
						frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
					let copy = text.iter().find(|(t, _)| t == "Copy").unwrap().1;
					assert!(
						copy.left() >= 0.0 && copy.right() <= width,
						"copy stays inside the viewport"
					);
					for pressed in [true, false] {
						frame(
							&ctx,
							width,
							&mut menu,
							&mut state,
							pointer(copy.center(), pressed),
							&mut commands,
						);
					}
					assert!(menu.invite.copied);
					assert_eq!(commands.len(), 1, "copying does not create another invite");
				}
				state.generation += 1;
				frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				assert!(menu.dialog.is_none(), "old account dialogs close");
			}
		}
	}
	#[test]
	fn hide_muted_from_the_header_requests_the_guild_setting() {
		let ctx = egui::Context::default();
		design::apply(&ctx);
		let mut state = test_support::chat_demo_state();
		let guild = Id(10);
		let before = state.hides_muted_channels(guild) == Some(true);
		let mut menu = ServerMenu::default();
		let mut commands = vec![];
		let (button, _) = frame(&ctx, 320.0, &mut menu, &mut state, vec![], &mut commands);
		for pressed in [true, false] {
			frame(
				&ctx,
				320.0,
				&mut menu,
				&mut state,
				pointer(button.rect.center(), pressed),
				&mut commands,
			);
		}
		let (_, text) = frame(&ctx, 320.0, &mut menu, &mut state, vec![], &mut commands);
		let position = text
			.iter()
			.find(|(label, _)| label == "Hide Muted Channels")
			.unwrap_or_else(|| panic!("Missing Hide Muted Channels: {text:?}"))
			.1
			.center();
		for pressed in [true, false] {
			frame(
				&ctx,
				320.0,
				&mut menu,
				&mut state,
				pointer(position, pressed),
				&mut commands,
			);
		}
		assert!(matches!(
			menu.hide_muted_requested,
			Some(Command::ChannelAction {
				action: Action::HideMuted(hide),
				..
			}) if hide == !before
		));
	}
}
