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

/// One menu row that opens an exact limitation dialog.
pub(super) struct Limitation {
	pub icon: icons::Icon,
	pub label: &'static str,
	pub body: &'static str,
	pub link: Option<&'static str>,
}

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
	/// An action this client cannot perform, stated exactly instead of faked.
	Limitation {
		guild: Id,
		title: &'static str,
		body: &'static str,
		link: Option<&'static str>,
	},
	Create {
		guild: Id,
		anchor: Id,
		category: bool,
	},
}

impl Dialog {
	fn guild(self) -> Id {
		match self {
			Self::Invite { guild, .. }
			| Self::Leave(guild)
			| Self::Notifications(guild)
			| Self::Info(guild)
			| Self::Threads(guild)
			| Self::Limitation { guild, .. }
			| Self::Create { guild, .. } => guild,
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
}

impl ServerMenu {
	pub fn open_notifications(&mut self, state: &mut State, guild: Id) {
		state.clear_server_action_result(guild);
		self.dialog = Some(Dialog::Notifications(guild));
		self.generation = state.generation;
		self.notifications = crate::server_notifications::Editor::default();
	}
	pub fn notifications_item(&mut self, ui: &mut egui::Ui, state: &mut State, guild: Id) -> bool {
		if menu_row(
			ui,
			icons::Icon::Bell,
			"server-notifications-title",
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
				colors.text_strong,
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
	/// Account privacy lives in the settings modal's Messaging Permissions page.
	pub fn privacy_item(&mut self, ui: &mut egui::Ui) {
		if menu_row(
			ui,
			icons::Icon::Lock,
			"Privacy Settings",
			design::palette(ui).text,
		)
		.clicked()
		{
			self.privacy_requested = true;
			ui.close();
		}
	}
	/// A row that opens an exact limitation instead of pretending the action exists.
	pub fn limitation_item(
		&mut self,
		ui: &mut egui::Ui,
		state: &State,
		guild: Id,
		limitation: Limitation,
	) {
		let Limitation {
			icon,
			label,
			body,
			link,
		} = limitation;
		if menu_row(ui, icon, label, design::palette(ui).text).clicked() {
			self.dialog = Some(Dialog::Limitation {
				guild,
				title: label,
				body,
				link,
			});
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
				design::semibold(ui, title, 15.0),
				egui::Atom::paint(egui::Vec2::splat(14.0), |ui, args| {
					icons::paint(ui.painter(), icons::Icon::ChevronDown, args.rect, muted);
				}),
			))
			.gap(5.0)
			.align2(egui::Align2::LEFT_CENTER)
			.wrap_mode(egui::TextWrapMode::Truncate)
			.fallback_text_color(strong)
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
				.frame(
					egui::Frame::popup(ui.style())
						.fill(colors.chat)
						.inner_margin(8)
						.corner_radius(8),
				)
				.show(|ui| {
					ui.set_width(232.0);
					// The full menu is taller than short windows; scroll instead of
					// clipping the last actions.
					let max_height =
						(ui.ctx().screen_rect().height() - ui.cursor().top() - 24.0).max(160.0);
					egui::ScrollArea::vertical()
						.max_height(max_height)
						.auto_shrink([false, true])
						.show(ui, |ui| {
					ui.set_width(232.0);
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
					self.privacy_item(ui);
					self.info_item(ui, state, guild);
					self.copy_info_menu(ui, state, guild);
					self.limitation_item(
						ui,
						state,
						guild,
						Limitation {
							icon: icons::Icon::Pencil,
							label: "Edit Per-server Profile",
							body: "SereinK does not implement per-server nicknames or avatars. Change your server nickname and avatar in the official Discord client.",
							link: None,
						},
					);
					self.hide_muted_item(ui, state, guild);
					self.channel_list_items(ui, state, guild);
					ui.separator();
					if self.create_items(ui, state, guild) {
						ui.separator();
					}
					self.limitation_item(
						ui,
						state,
						guild,
						Limitation {
							icon: icons::Icon::Calendar,
							label: "Create Event",
							body: "SereinK does not implement scheduled server events. Create and manage events in the official Discord client.",
							link: Some("https://support.discord.com/hc/en-us/articles/4409494123927"),
						},
					);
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
					self.limitation_item(
						ui,
						state,
						guild,
						Limitation {
							icon: icons::Icon::Sliders,
							label: "Security Actions",
							body: "Discord does not expose raid protection actions such as pausing invites or locking the server to user accounts through a documented API. Use the official Discord client.",
							link: None,
						},
					);
					self.report_raid_item(ui, guild);
					self.report_item(ui, guild);
					self.leave_item(ui, state, guild);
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
			Dialog::Limitation { .. } => {
				self.show_limitation(ctx);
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
			return;
		}
		let Some(name) = state
			.guilds
			.iter()
			.find(|g| g.id == guild)
			.map(|g| g.name.clone())
		else {
			self.reset();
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

	fn show_limitation(&mut self, ctx: &egui::Context) {
		let Some(Dialog::Limitation {
			title, body, link, ..
		}) = self.dialog
		else {
			return;
		};
		let mut close = false;
		let response = dialog::Dialog::new(("server-limitation", self.generation, title), title)
			.icon(icons::Icon::Help)
			.width(460.0)
			.show(ctx, |d| {
				d.content(|ui| {
					dialog::notice(ui, dialog::Level::Info, body);
					if let Some(link) = link
						&& dialog::action(ui, "Open official page", dialog::Action::Outline)
							.clicked()
					{
						ui.ctx().open_url(egui::OpenUrl::new_tab(link));
					}
				});
				d.footer(|ui| {
					close = dialog::action(ui, "server-menu-show-close", dialog::Action::Neutral)
						.clicked();
				});
			});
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

fn menu_row(
	ui: &mut egui::Ui,
	icon: icons::Icon,
	label: &str,
	color: egui::Color32,
) -> egui::Response {
	let label = crate::i18n::translate_if_key(label);
	ui.scope(|ui| {
		ui.spacing_mut().button_padding = egui::vec2(36.0, 8.0);
		let response = ui.add_sized(
			[ui.available_width(), 36.0],
			egui::Button::new(())
				.left_text(design::medium(ui, label, 14.0).color(color))
				.frame_when_inactive(false)
				.corner_radius(4),
		);
		icons::paint(
			ui.painter(),
			icon,
			egui::Rect::from_center_size(
				egui::pos2(response.rect.left() + 18.0, response.rect.center().y),
				egui::Vec2::splat(20.0),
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
			for action in ["Create invite", "Leave server"] {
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
				let (_, text) = frame(&ctx, width, &mut menu, &mut state, vec![], &mut commands);
				assert!(commands.is_empty());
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
