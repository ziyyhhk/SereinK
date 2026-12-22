//! On-demand emoji administration inside the shared server settings shell.
use crate::{avatars::Avatars, design, icons};
use client_core::{Command, State};
use egui::RichText;
use model::{Id, server_admin::Action};

struct Upload {
	name: String,
	image: String,
	animated: bool,
	texture: egui::TextureHandle,
}
enum Dialog {
	Rename { id: Id, name: String },
	Delete { id: Id, name: String },
}
#[derive(Default)]
pub(super) struct Admin {
	pub request: u64,
	files: Option<Vec<std::path::PathBuf>>,
	preparing: bool,
	uploads: Vec<Upload>,
	uploading: bool,
	submitted_upload: bool,
	error: Option<&'static str>,
	dialog: Option<Dialog>,
	dialog_submitted: bool,
}
impl Admin {
	pub fn preparing(&self) -> bool {
		self.preparing || self.uploading
	}
	pub fn has_changes(&self) -> bool {
		self.preparing || !self.uploads.is_empty() || self.dialog_submitted
	}
	pub fn queue_files(&mut self, paths: Vec<std::path::PathBuf>) {
		if self.preparing() {
			self.error = Some("server-admin-error-emoji-preparing");
			return;
		}
		if paths.len() > 10
			|| paths.iter().any(|path| path.as_os_str().len() > 32768)
			|| !self.uploads.is_empty()
		{
			self.error = Some("server-admin-error-finish-uploads");
			return;
		}
		self.files = Some(paths);
		self.preparing = true;
		self.error = None;
	}
	pub fn take_files(&mut self) -> Option<Vec<std::path::PathBuf>> {
		self.files.take()
	}
	pub fn navigation_error(&mut self) {
		self.error = Some("server-admin-error-unsaved-navigation");
	}
	pub fn accept_files(
		&mut self,
		ctx: &egui::Context,
		result: Result<Vec<(String, String, bool, egui::ColorImage)>, &'static str>,
	) {
		if !self.preparing {
			return;
		}
		self.preparing = false;
		match result {
			Err(error) => self.error = Some(error),
			Ok(files)
				if files.len() <= 10
					&& files.iter().all(|(name, data, _, image)| {
						name.len() <= 128
							&& data.len() <= model::server_admin::MAX_IMAGE_URI
							&& (1..=128).contains(&image.resolution()[0])
							&& (1..=128).contains(&image.resolution()[1])
							&& image.pixels().len() == image.resolution()[0] * image.resolution()[1]
					}) =>
			{
				self.uploads = files
					.into_iter()
					.enumerate()
					.map(|(i, (name, image, animated, preview))| Upload {
						name,
						image,
						animated,
						texture: ctx.load_texture(
							format!("server-emoji-upload-{i}"),
							preview,
							egui::TextureOptions::LINEAR,
						),
					})
					.collect();
			}
			Ok(_) => self.error = Some("server-admin-error-emoji-limits"),
		}
	}
	pub fn load(&self, state: &mut State, guild: Id) -> Option<Command> {
		if state.server_admin.pending
			|| (state.server_admin.guild == Some(guild)
				&& (state.server_admin.error.is_some() || state.server_admin.emojis.is_some()))
		{
			return None;
		}
		state.request_server_admin(guild, Action::LoadEmojis)
	}
	pub fn show(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		avatars: &mut Avatars,
		profile: &mut crate::profiles::ProfileSession,
		commands: &mut Vec<Command>,
	) {
		ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
		if self.submitted_upload && !state.server_admin.pending {
			self.submitted_upload = false;
			if state.server_admin.error.is_none() {
				if !self.uploads.is_empty() {
					self.uploads.remove(0);
				}
			} else {
				self.uploading = false;
			}
		}
		if self.dialog_submitted && !state.server_admin.pending {
			self.dialog_submitted = false;
			if state.server_admin.error.is_none() {
				self.dialog = None;
			}
		}
		if !state.can_create_guild_emoji(guild) {
			self.uploads.clear();
			self.uploading = false;
			self.preparing = false;
			self.files = None;
		}
		if self.uploading && !state.server_admin.pending {
			if let Some(upload) = self.uploads.first() {
				if let Some(command) = state.request_server_admin(
					guild,
					Action::CreateEmoji {
						name: upload.name.clone(),
						image: upload.image.clone(),
					},
				) {
					self.submitted_upload = true;
					commands.push(command);
				} else {
					self.uploading = false;
					self.error = Some("server-admin-error-emoji-upload");
				}
			} else {
				self.uploading = false;
			}
		}
		design::page_header(
			ui,
			"server-admin-emojis-emoji",
			Some("server-admin-emojis-add-custom-emoji-that-anyone-can-use-in-this-server"),
			|ui| {
				if state.can_create_guild_emoji(guild)
					&& ui
						.add_enabled_ui(
							!self.preparing()
								&& self.uploads.is_empty()
								&& !state.server_admin.pending
								&& !state.server_admin.needs_refresh,
							|ui| {
								design::button(
									ui,
									"server-admin-emojis-upload-emoji",
									design::ButtonKind::Primary,
								)
							},
						)
						.inner
						.clicked()
				{
					self.queue_files(Vec::new());
				}
			},
		);
		if let Some(error) = state.server_admin.error.or(self.error) {
			design::notice(ui, design::Level::Error, error);
			if ui
				.add_enabled(
					!state.server_admin.pending,
					egui::Button::new(crate::i18n::translate("server-admin-show-reload")),
				)
				.clicked()
				&& let Some(command) = state.request_server_admin(guild, Action::LoadEmojis)
			{
				commands.push(command);
				self.error = None;
			}
		}
		let loaded = state.server_admin.emojis.is_some();
		// A first load sketches the list where it will appear; saves and reloads keep this line.
		if state.server_admin.pending && (loaded || state.server_admin.saving) {
			ui.horizontal(|ui| {
				ui.spinner();
				ui.weak(crate::i18n::translate_if_key(
					if state.server_admin.saving {
						"server-admin-show-saving-changes"
					} else {
						"server-admin-show-loading"
					},
				));
			});
		}
		ui.add_enabled_ui(!state.server_admin.needs_refresh, |ui| {
			self.emojis(ui, state, guild, avatars, profile);
		});
		self.dialog(ui.ctx(), state, guild, commands);
	}
	fn emojis(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		avatars: &mut Avatars,
		profile: &mut crate::profiles::ProfileSession,
	) {
		let colors = design::palette(ui);
		if state.can_create_guild_emoji(guild) {
			design::hint(
				ui,
				"server-admin-emojis-drag-and-drop-up-to-10-images-onto-this-page",
			);
			ui.add_space(12.0);
		}
		if self.preparing {
			ui.weak(crate::i18n::translate(
				"server-admin-emojis-preparing-emoji-images",
			));
		}
		if !self.uploads.is_empty() {
			design::group(ui, "server-admin-emojis-review-uploads", |ui| {
				let mut remove = None;
				for (index, upload) in self.uploads.iter_mut().enumerate() {
					ui.push_id(index, |ui| {
						ui.horizontal(|ui| {
							ui.add(
								egui::Image::from_texture(&upload.texture)
									.fit_to_exact_size(egui::Vec2::splat(32.0)),
							);
							ui.add_enabled(
								!self.uploading,
								egui::TextEdit::singleline(&mut upload.name)
									.desired_width((ui.available_width() - 130.0).max(60.0))
									.char_limit(32),
							)
							.on_hover_text(crate::i18n::translate(
								"server-admin-emojis-emoji-name-232-letters-numbers-or-underscores",
							));
							ui.weak(crate::i18n::translate_if_key(if upload.animated {
								"server-admin-emojis-animated"
							} else {
								"server-admin-emojis-static"
							}));
							if ui
								.add_enabled(
									!self.uploading,
									egui::Button::new(crate::i18n::translate(
										"server-admin-emojis-remove",
									)),
								)
								.clicked()
							{
								remove = Some(index);
							}
						});
					});
				}
				if let Some(index) = remove {
					self.uploads.remove(index);
				}
				let valid = self
					.uploads
					.iter()
					.all(|upload| model::server_admin::valid_emoji_name(&upload.name));
				if !valid {
					design::notice(
						ui,
						design::Level::Error,
						&crate::i18n::translate(
							"server-admin-emojis-emoji-names-must-use-232-letters-numbers-or-underscores",
						),
					);
				}
				ui.horizontal(|ui| {
					if ui
						.add_enabled_ui(
							valid && !self.uploading && !state.server_admin.pending,
							|ui| {
								design::button(
									ui,
									"server-admin-emojis-upload",
									design::ButtonKind::Primary,
								)
							},
						)
						.inner
						.clicked()
					{
						self.uploading = true;
					}
					if ui
						.add_enabled_ui(!self.uploading, |ui| {
							design::button(
								ui,
								"server-admin-emojis-cancel",
								design::ButtonKind::Neutral,
							)
						})
						.inner
						.clicked()
					{
						self.uploads.clear();
					}
				});
			});
		}
		ui.add_space(24.0);
		let Some(catalog) = state.server_admin.emojis.as_ref() else {
			if first_load(state, state.server_admin.emojis.is_some()) {
				pending_emojis(ui);
			}
			return;
		};
		let mut counts = [0usize; 2];
		for row in &catalog.items {
			counts[row.emoji.animated as usize] += 1;
		}
		for animated in [false, true] {
			let count = counts[animated as usize];
			let limit = if animated {
				catalog.animated_limit
			} else {
				catalog.static_limit
			};
			let available = limit.map_or_else(
				|| {
					format!(
						"{count} {}",
						crate::i18n::translate("server-admin-emojis-emoji-2")
					)
				},
				|limit| {
					format!(
						"{} {}",
						limit.saturating_sub(count),
						crate::i18n::translate("server-admin-emojis-slots-available")
					)
				},
			);
			design::section(
				ui,
				if animated {
					"server-admin-emojis-animated-emoji"
				} else {
					"server-emoji-section-static"
				},
				Some(&available),
			);
			if count == 0 {
				design::card(ui, |ui| {
					design::empty_state(
						ui,
						icons::Icon::Smile,
						if animated {
							"server-emoji-empty-animated"
						} else {
							"server-emoji-empty-static"
						},
						if state.can_create_guild_emoji(guild) {
							"server-emoji-empty-detail"
						} else {
							""
						},
					);
				});
			} else {
				design::card(ui, |ui| {
					let (name_width, by_width) = emoji_table_header(ui);
					let pitch = ROW + ui.spacing().item_spacing.y;
					let range = visible_rows(ui, pitch, count);
					ui.add_space(range.start as f32 * pitch);
					for row in catalog
						.items
						.iter()
						.filter(|row| row.emoji.animated == animated)
						.skip(range.start)
						.take(range.len())
					{
						ui.push_id(row.emoji.id, |ui| {
							ui.horizontal(|ui| {
								ui.allocate_ui_with_layout(
									egui::vec2(IMAGE_COLUMN, ROW),
									egui::Layout::left_to_right(egui::Align::Center),
									|ui| {
										if let Some(image) = avatars.custom_image(
											ui.ctx(),
											row.emoji.id,
											36.0,
											state.demo,
										) {
											ui.add(image);
										}
									},
								);
								cell_text(ui, &format!(":{}:", row.emoji.name), name_width, false);
								ui.allocate_ui_with_layout(
									egui::vec2(by_width, ROW),
									egui::Layout::left_to_right(egui::Align::Center),
									|ui| {
										ui.set_max_width(by_width);
										if let Some(user) = &row.uploader {
											let avatar = avatars.show(ui, user, 24.0, state.demo);
											profile.person_click(ui, &avatar, None, user);
											ui.add(egui::Label::new(&user.name).truncate());
										} else {
											ui.weak(crate::i18n::translate(
												"server-admin-emojis-unknown",
											));
										}
									},
								);
								if state.can_edit_guild_emoji(guild, row.emoji.id) {
									let button = icons::button(
										ui,
										icons::Icon::More,
										24.0,
										&crate::i18n::translate(
											"server-admin-emojis-emoji-actions",
										),
									);
									egui::Popup::menu(&button).show(|ui| {
										if ui
											.button(crate::i18n::translate(
												"server-admin-emojis-rename",
											))
											.clicked()
										{
											self.dialog = Some(Dialog::Rename {
												id: row.emoji.id,
												name: row.emoji.name.clone(),
											});
											ui.close();
										}
										if ui
											.button(
												RichText::new(crate::i18n::translate(
													"server-admin-emojis-delete-emoji",
												))
												.color(colors.danger),
											)
											.clicked()
										{
											self.dialog = Some(Dialog::Delete {
												id: row.emoji.id,
												name: row.emoji.name.clone(),
											});
											ui.close();
										}
									});
								}
							});
						});
					}
					let trailing = (count - range.end) as f32 * pitch
						- if range.end < count {
							ui.spacing().item_spacing.y
						} else {
							0.0
						};
					ui.add_space(trailing);
				});
			}
			ui.add_space(24.0);
		}
	}
	fn dialog(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		let Some(dialog) = &mut self.dialog else {
			return;
		};
		let mut close = false;
		let mut action = None;
		let ready = !state.server_admin.pending && !state.server_admin.needs_refresh;
		let (title, subtitle) = match &*dialog {
			Dialog::Rename { .. } => (
				crate::i18n::translate("server-admin-rename-emoji-title"),
				crate::i18n::translate("server-admin-rename-emoji-subtitle"),
			),
			Dialog::Delete { name, .. } => (
				crate::i18n::translate("server-admin-delete-emoji-title"),
				crate::i18n::translate_args(
					"server-admin-delete-emoji-subtitle",
					&[("name", name)],
				),
			),
		};
		let destructive = matches!(&*dialog, Dialog::Delete { .. });
		let mut builder = crate::dialog::Dialog::new("server-admin-confirmation", title)
			.subtitle(subtitle)
			.width(440.0);
		if destructive {
			builder = builder.danger();
		}
		let response = builder.show(ctx, |d| {
			d.content(|ui| {
				ui.spacing_mut().item_spacing.y = 10.0;
				match dialog {
					Dialog::Rename { name, .. } => {
						let label = crate::dialog::label(ui, "server-admin-dialog-emoji-name");
						crate::dialog::input(ui, egui::TextEdit::singleline(name).char_limit(32))
							.labelled_by(label.id);
					}
					Dialog::Delete { .. } => {}
				}
				if let Some(error) = state.server_admin.error {
					crate::dialog::notice(ui, crate::dialog::Level::Error, error);
				}
			});
			d.footer(|ui| {
				let kind = if destructive {
					crate::dialog::Action::Danger
				} else {
					crate::dialog::Action::Primary
				};
				match dialog {
					Dialog::Rename { id, name } => {
						ui.add_enabled_ui(
							ready
								&& state.can_edit_guild_emoji(guild, *id)
								&& model::server_admin::valid_emoji_name(name),
							|ui| {
								if crate::dialog::action(ui, "server-admin-dialog-save", kind)
									.clicked()
								{
									action = Some(Action::RenameEmoji {
										id: *id,
										name: name.clone(),
									});
								}
							},
						);
					}
					Dialog::Delete { id, .. } => {
						ui.add_enabled_ui(ready && state.can_edit_guild_emoji(guild, *id), |ui| {
							if crate::dialog::action(ui, "server-admin-dialog-delete-emoji", kind)
								.clicked()
							{
								action = Some(Action::DeleteEmoji { id: *id });
							}
						});
					}
				}
				ui.add_enabled_ui(!state.server_admin.saving, |ui| {
					close |= crate::dialog::action(
						ui,
						"server-admin-dialog-cancel",
						crate::dialog::Action::Neutral,
					)
					.clicked();
				});
			});
		});
		if let Some(action) = action
			&& let Some(command) = state.request_server_admin(guild, action)
		{
			commands.push(command);
			self.dialog_submitted = true;
		}
		if close || (response.close && !state.server_admin.saving) {
			self.dialog = None;
		}
	}
}
/// The Moderation > Bans page: a bounded, searchable ban directory with confirmed unbans.
#[derive(Default)]
pub(super) struct BansUi {
	search: String,
	unban: Option<Id>,
	unban_submitted: bool,
}

impl BansUi {
	pub fn load(&mut self, state: &mut State, guild: Id) -> Option<Command> {
		if state.server_admin.pending
			|| state.server_admin.error.is_some()
			|| (state.server_admin.guild == Some(guild) && state.server_admin.bans.is_some())
		{
			return None;
		}
		state.request_server_admin(guild, Action::LoadBans { after: None })
	}
	fn matches(row: &model::server_admin::BanEntry, needle: &str) -> bool {
		needle.is_empty()
			|| row.username.to_lowercase().contains(needle)
			|| row
				.global_name
				.as_ref()
				.is_some_and(|name| name.to_lowercase().contains(needle))
			|| row.user_id.to_string().contains(needle)
	}
	pub fn show(
		&mut self,
		ui: &mut egui::Ui,
		state: &mut State,
		guild: Id,
		avatars: &mut Avatars,
		commands: &mut Vec<Command>,
	) {
		if self.unban_submitted && !state.server_admin.pending {
			self.unban_submitted = false;
			if state.server_admin.error.is_none() {
				self.unban = None;
			}
		}
		if self
			.unban
			.is_some_and(|user| !state.can_unban_guild_member(guild, user))
			&& !state.server_admin.saving
		{
			self.unban = None;
		}
		let colors = design::palette(ui);
		let mut action = None;
		design::page_header(
			ui,
			"Bans",
			Some("Banned members cannot rejoin this server until you unban them."),
			|ui| {
				if ui
					.add_enabled_ui(!state.server_admin.pending, |ui| {
						design::text_action(ui, "server-admin-show-reload")
					})
					.inner
					.clicked()
				{
					action = Some(Action::LoadBans { after: None });
				}
			},
		);
		let search_width = (ui.available_width() - 44.0).clamp(100.0, 260.0);
		ui.horizontal(|ui| {
			egui::Frame::new()
				.stroke(egui::Stroke::new(1.0, colors.border))
				.corner_radius(7)
				.inner_margin(egui::Margin::symmetric(8, 5))
				.show(ui, |ui| {
					ui.horizontal(|ui| {
						icons::inline(ui, icons::Icon::Search, 14.0, colors.muted);
						ui.add(
							egui::TextEdit::singleline(&mut self.search)
								.align(egui::Align2::LEFT_CENTER)
								.frame(egui::Frame::NONE)
								.font(egui::FontId::proportional(13.0))
								.hint_text("Search banned members")
								.desired_width(search_width)
								.char_limit(100),
						);
					});
				});
		});
		ui.add_space(10.0);
		ui.separator();
		if let Some(error) = state.server_admin.error {
			design::notice(ui, design::Level::Error, error);
			if ui
				.add_enabled(
					!state.server_admin.pending,
					egui::Button::new(crate::i18n::translate("server-admin-show-reload")),
				)
				.clicked()
			{
				action = Some(Action::LoadBans { after: None });
			}
		}
		let loaded = state.server_admin.bans.is_some();
		if state.server_admin.pending {
			ui.horizontal(|ui| {
				ui.spinner();
				ui.weak(if loaded {
					crate::i18n::translate("server-admin-show-loading")
				} else {
					"Loading bans…".to_owned()
				});
			});
		}
		if !loaded && !state.server_admin.pending && state.server_admin.error.is_none() {
			if !state.gateway_connected && !state.demo {
				ui.weak("Reconnect to load the ban list.");
			} else if ui.button("Load bans").clicked() {
				action = Some(Action::LoadBans { after: None });
			}
		}
		if let Some(page) = &state.server_admin.bans {
			let needle = self.search.trim().to_lowercase();
			let rows: Vec<_> = page
				.items
				.iter()
				.filter(|row| Self::matches(row, &needle))
				.collect();
			if page.items.is_empty() {
				design::empty_state(
					ui,
					icons::Icon::ShieldWarning,
					"No banned members",
					"Members you ban will appear here.",
				);
			} else if rows.is_empty() {
				design::empty_state(ui, icons::Icon::Search, "No bans match this search.", "");
			} else {
				let paging = page.has_more || state.server_admin.ban_limit_reached;
				let height = design::list_height(ui, if paging { 60.0 } else { 32.0 });
				self.table(ui, state, guild, &rows, avatars, height);
			}
			ui.horizontal_wrapped(|ui| {
				ui.weak(format!(
					"{} {} {} {}",
					crate::i18n::translate("server-admin-members-showing"),
					rows.len(),
					crate::i18n::translate("server-admin-members-of"),
					page.items.len()
				));
				if paging_more(page, state)
					&& ui
						.add_enabled(
							!state.server_admin.pending && !state.server_settings.saving,
							egui::Button::new(crate::i18n::translate(
								"server-audit-log-show-load-more",
							)),
						)
						.clicked()
					&& let Some(last) = page.items.last()
				{
					action = Some(Action::LoadBans {
						after: Some(last.user_id),
					});
				}
			});
			if state.server_admin.ban_limit_reached {
				ui.weak("The ban list reached its local entry or memory limit.");
			}
		}
		if let Some(action) = action
			&& let Some(command) = state.request_server_admin(guild, action)
		{
			commands.push(command);
		}
		self.dialog(ui.ctx(), state, guild, commands);
	}
	fn table(
		&mut self,
		ui: &mut egui::Ui,
		state: &State,
		guild: Id,
		rows: &[&model::server_admin::BanEntry],
		avatars: &mut Avatars,
		height: f32,
	) {
		let colors = design::palette(ui);
		let width = ui.available_width();
		let shares = BAN_COLUMNS;
		ui.horizontal(|ui| {
			for (index, heading) in ["Member", "Reason", ""].into_iter().enumerate() {
				let (rect, _) = ui.allocate_exact_size(
					egui::vec2(width * shares[index], HEADING_ROW),
					egui::Sense::hover(),
				);
				if !heading.is_empty() {
					let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
					let text = design::medium(&child, heading, 12.0);
					child.label(text);
				}
			}
		});
		ui.separator();
		ui.spacing_mut().item_spacing.y = 0.0;
		egui::ScrollArea::vertical()
			.id_salt("server-bans")
			.max_height(height)
			.auto_shrink([false, true])
			.show_rows(ui, BAN_ROW, rows.len(), |ui, range| {
				for &row in &rows[range] {
					let (rect, _) =
						ui.allocate_exact_size(egui::vec2(width, BAN_ROW), egui::Sense::hover());
					if ui.rect_contains_pointer(rect) {
						ui.painter().rect_filled(rect.shrink(1.0), 6, colors.raised);
					}
					ui.painter().hline(
						rect.x_range(),
						rect.bottom(),
						egui::Stroke::new(1.0, colors.border),
					);
					self.row(ui, state, guild, row, avatars, rect, shares);
				}
			});
	}
	#[allow(clippy::too_many_arguments)]
	fn row(
		&mut self,
		ui: &mut egui::Ui,
		state: &State,
		guild: Id,
		row: &model::server_admin::BanEntry,
		avatars: &mut Avatars,
		rect: egui::Rect,
		shares: [f32; 3],
	) {
		let colors = design::palette(ui);
		ban_cell(ui, rect, shares, 0, |ui| {
			let user = model::User {
				kind: Default::default(),
				webhook: false,
				id: row.user_id,
				name: row
					.global_name
					.clone()
					.unwrap_or_else(|| row.username.clone()),
				username: Some(row.username.clone().into_boxed_str()),
				avatar: row.avatar.clone(),
				discriminator: 0,
				primary_guild: None,
				cosmetics: None,
			};
			avatars.show_quiet(ui, &user, 32.0, state.demo);
			ui.add_space(4.0);
			ui.vertical(|ui| {
				ui.spacing_mut().item_spacing.y = 1.0;
				ui.add(egui::Label::new(design::medium(ui, &user.name, 14.0)).truncate());
				ui.add(
					egui::Label::new(
						RichText::new(format!("@{}", row.username))
							.size(11.0)
							.color(colors.muted),
					)
					.truncate(),
				)
				.on_hover_text(format!("@{} · {}", row.username, row.user_id));
			});
		});
		ban_cell(ui, rect, shares, 1, |ui| {
			if row.reason.is_empty() {
				ui.weak("No reason provided");
			} else {
				ui.add(egui::Label::new(RichText::new(&row.reason).size(12.0)).truncate())
					.on_hover_text(&row.reason);
			}
		});
		ban_cell(ui, rect, shares, 2, |ui| {
			if state.can_unban_guild_member(guild, row.user_id)
				&& ui
					.add_enabled(
						!state.server_admin.pending && !state.server_admin.needs_refresh,
						egui::Button::new("Unban"),
					)
					.clicked()
			{
				self.unban = Some(row.user_id);
			}
		});
	}
	fn dialog(
		&mut self,
		ctx: &egui::Context,
		state: &mut State,
		guild: Id,
		commands: &mut Vec<Command>,
	) {
		let Some(user) = self.unban else {
			return;
		};
		let name = state
			.server_admin
			.bans
			.as_ref()
			.and_then(|page| page.items.iter().find(|row| row.user_id == user))
			.map_or_else(
				|| user.to_string(),
				|row| {
					row.global_name
						.clone()
						.unwrap_or_else(|| row.username.clone())
				},
			);
		let mut confirm = crate::dialog::Confirm::new(
			"unban-server-member",
			format!("Unban {name}?"),
			"They will be able to rejoin this server with a new invite.",
		)
		.danger()
		.confirm_label("Unban Member")
		.enabled(!state.server_admin.pending && !state.server_admin.needs_refresh);
		if let Some(error) = state.server_admin.error {
			confirm = confirm.note(crate::dialog::Level::Error, error);
		}
		match confirm.show(ctx) {
			Some(crate::dialog::Choice::Confirmed) => {
				if let Some(command) = state.request_server_admin(guild, Action::Unban { user }) {
					commands.push(command);
					self.unban_submitted = true;
				}
			}
			Some(crate::dialog::Choice::Cancelled) if !state.server_admin.saving => {
				self.unban = None;
			}
			_ => {}
		}
	}
}

/// Member, reason and action shares of the ban table width.
const BAN_COLUMNS: [f32; 3] = [0.42, 0.46, 0.12];

/// Places `add` in one ban table column of `rect`, clipped to that column.
fn ban_cell(
	ui: &mut egui::Ui,
	rect: egui::Rect,
	shares: [f32; 3],
	index: usize,
	add: impl FnOnce(&mut egui::Ui),
) {
	let x = rect.left() + rect.width() * shares[..index].iter().sum::<f32>();
	let area = egui::Rect::from_min_size(
		egui::pos2(x, rect.top()),
		egui::vec2(rect.width() * shares[index], rect.height()),
	)
	.shrink2(egui::vec2(8.0, 0.0));
	ui.scope_builder(
		egui::UiBuilder::new()
			.max_rect(area)
			.layout(egui::Layout::left_to_right(egui::Align::Center)),
		|ui| {
			ui.set_width(area.width());
			ui.set_clip_rect(ui.clip_rect().intersect(area));
			add(ui);
		},
	);
}

fn paging_more(page: &model::server_admin::Bans, state: &State) -> bool {
	page.has_more && !state.server_admin.ban_limit_reached
}

/// Height of an emoji table row, and of the table's heading row.
const ROW: f32 = 44.0;
const HEADING_ROW: f32 = 32.0;
/// Height of one ban directory row.
const BAN_ROW: f32 = 56.0;
/// Width of the emoji table's image column.
const IMAGE_COLUMN: f32 = 44.0;
/// The rows of a fixed-pitch list that intersect the enclosing scroll area's viewport.
///
/// Settings pages scroll in `dialog::settings_page`, outside this module, so a nested
/// `ScrollArea::show_rows` would see an unbounded height and render every row. Reading the
/// inherited clip rect gives the same visible range; callers pad the skipped and remaining
/// rows so the page keeps its full height.
pub(crate) fn visible_rows(ui: &egui::Ui, pitch: f32, rows: usize) -> std::ops::Range<usize> {
	let clip = ui.clip_rect();
	let top = ui.cursor().min.y;
	if rows == 0 || pitch <= 0.0 || clip.bottom() <= top {
		return 0..0;
	}
	let first = (((clip.top() - top).max(0.0)) / pitch).floor() as usize;
	let last = (((clip.bottom() - top) / pitch).ceil() as usize)
		.saturating_add(1)
		.min(rows);
	let first = first.min(rows);
	first..last.max(first)
}

/// An emoji section's table headings and separator; returns the name and uploader widths.
fn emoji_table_header(ui: &mut egui::Ui) -> (f32, f32) {
	let width = ui.available_width();
	let name_width = ((width - 116.0) * 0.47).max(60.0);
	let by_width = (width - name_width - 116.0).max(40.0);
	ui.horizontal(|ui| {
		cell_text(ui, "server-admin-emojis-image", IMAGE_COLUMN, true);
		cell_text(ui, "server-admin-emojis-name", name_width, true);
		cell_text(ui, "server-admin-emojis-uploaded-by", by_width, true);
	});
	ui.separator();
	(name_width, by_width)
}

/// Whether a server settings page waits on its first data, not yet `loaded`, rather than on a
/// save or a reload. A first load is sketched in place; saves and reloads keep their spinner line.
pub(crate) fn first_load(state: &State, loaded: bool) -> bool {
	state.server_admin.pending && !state.server_admin.saving && !loaded
}

/// Height of the 12px cell text, which sits at the top of its cell.
fn cell_line(ui: &egui::Ui) -> f32 {
	ui.fonts_mut(|fonts| fonts.row_height(&egui::FontId::proportional(12.0)))
}

/// Both emoji sections while the catalog loads: each real title over its slot count and a
/// card with the real table headings and two rows of image, name and uploader.
fn pending_emojis(ui: &mut egui::Ui) {
	use crate::skeleton::{bar, block, custom, width_factor};
	use egui::vec2;
	const ROWS: usize = 2;
	let colors = design::palette(ui);
	let mut label = crate::i18n::translate("server-admin-show-loading");
	let help = ui.fonts_mut(|fonts| fonts.row_height(&egui::FontId::proportional(13.0)));
	let line = cell_line(ui);
	let gap = ui.spacing().item_spacing.x;
	for (section, title) in [
		"server-emoji-section-static",
		"server-admin-emojis-animated-emoji",
	]
	.into_iter()
	.enumerate()
	{
		// The section heading, with its slot count as a placeholder line.
		ui.label(design::medium(ui, crate::i18n::translate(title), 16.0).color(colors.text_strong));
		custom(
			ui,
			&std::mem::take(&mut label),
			vec2(ui.available_width(), help),
			|painter, rect, fill| {
				bar(
					painter,
					fill,
					rect.min + vec2(0.0, (help - 10.0) * 0.5),
					vec2(104.0, 10.0),
				);
			},
		);
		ui.add_space(6.0);
		design::card(ui, |ui| {
			let (name_width, _) = emoji_table_header(ui);
			for row in 0..ROWS {
				custom(
					ui,
					"",
					vec2(ui.available_width(), ROW),
					|painter, rect, fill| {
						let factor = width_factor(section * ROWS + row);
						block(
							painter,
							fill,
							egui::Rect::from_min_size(
								rect.min + vec2(0.0, (ROW - 36.0) * 0.5),
								vec2(36.0, 36.0),
							),
							8.0,
						);
						let name = IMAGE_COLUMN + gap;
						bar(
							painter,
							fill,
							rect.min + vec2(name, (line - 10.0) * 0.5),
							vec2((name_width * 0.4 * factor).max(40.0), 10.0),
						);
						bar(
							painter,
							fill,
							rect.min + vec2(name + name_width + gap, ROW * 0.5 - 6.0),
							vec2(80.0 + 40.0 * factor, 12.0),
						);
					},
				);
			}
		});
		ui.add_space(24.0);
	}
}

fn cell_text(ui: &mut egui::Ui, text: &str, width: f32, heading: bool) {
	let translated = heading.then(|| crate::i18n::translate_if_key(text));
	let text = translated.as_deref().unwrap_or(text);
	ui.allocate_ui_with_layout(
		egui::vec2(width, if heading { HEADING_ROW } else { ROW }),
		egui::Layout::left_to_right(egui::Align::Center),
		|ui| {
			ui.set_width(width);
			ui.set_min_height(if heading { HEADING_ROW } else { ROW });
			ui.vertical(|ui| {
				ui.set_width(width);
				ui.spacing_mut().item_spacing.y = 0.0;
				for line in text.lines().take(2) {
					ui.add(
						egui::Label::new(if heading {
							design::semibold(ui, line, 11.0)
						} else {
							RichText::new(line).size(12.0)
						})
						.truncate(),
					)
					.on_hover_text(text);
				}
			});
		},
	);
}
