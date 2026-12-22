//! Server Tag, Boost Perks and Community pages, edited through the settings draft and save bar.
use crate::{design, icons::Icon};
use client_core::State;
use egui::{RichText, Vec2};
use model::{Id, Patch, server_settings as settings, server_settings::Settings};


fn t(key: &str) -> String {
	crate::i18n::translate_if_key(key)
}

/// A replacement banner or invite background waiting for the save bar.
#[derive(Default)]
pub(super) struct Art {
	pub edit: Patch<String>,
	pub preview: Option<egui::TextureHandle>,
}

// ---- Server tag ----



// ---- Boosts ----


pub(super) fn vanity_unlocked(draft: &Settings) -> bool {
	draft.boost_tier >= 3 || draft.has("VANITY_URL")
}

// ---- Community ----

/// Locales Discord offers as a server's primary language, by their own names.
const LOCALES: [(&str, &str); 32] = [
	("id", "Bahasa Indonesia"),
	("da", "Dansk"),
	("de", "Deutsch"),
	("en-GB", "English, UK"),
	("en-US", "English, US"),
	("es-ES", "Español"),
	("es-419", "Español, LATAM"),
	("fr", "Français"),
	("hr", "Hrvatski"),
	("it", "Italiano"),
	("lt", "Lietuviškai"),
	("hu", "Magyar"),
	("nl", "Nederlands"),
	("no", "Norsk"),
	("pl", "Polski"),
	("pt-BR", "Português do Brasil"),
	("ro", "Română"),
	("fi", "Suomi"),
	("sv-SE", "Svenska"),
	("vi", "Tiếng Việt"),
	("tr", "Türkçe"),
	("cs", "Čeština"),
	("el", "Ελληνικά"),
	("bg", "Български"),
	("ru", "Pусский"),
	("uk", "Українська"),
	("hi", "हिन्दी"),
	("th", "ไทย"),
	("zh-CN", "中文"),
	("ja", "日本語"),
	("zh-TW", "繁體中文"),
	("ko", "한국어"),
];

#[derive(Default)]
pub(super) struct CommunityDraft {
	rules: Option<Id>,
	updates: Option<Id>,
	agreed: bool,
}

pub(super) fn community(
	ui: &mut egui::Ui,
	state: &State,
	draft: &mut Settings,
	baseline: &Settings,
	setup: &mut CommunityDraft,
) {
	ui.set_max_width(ui.available_width().min(850.0));
	if draft.community() {
		community_overview(ui, state, draft, baseline);
	} else {
		community_setup(ui, state, draft, baseline, setup);
	}
}
fn community_setup(
	ui: &mut egui::Ui,
	state: &State,
	draft: &mut Settings,
	baseline: &Settings,
	setup: &mut CommunityDraft,
) {
	design::page_header(
		ui,
		"server-community-enable-title",
		Some("server-community-enable-subtitle"),
		|_| {},
	);
	if baseline.community() {
		design::notice(
			ui,
			design::Level::Warning,
			"server-community-disabling-note",
		);
		ui.add_space(16.0);
	}
	design::card(ui, |ui| {
		for (index, (icon, title, detail)) in [
			(
				Icon::ChartBar,
				"server-community-grow",
				"server-community-grow-detail",
			),
			(
				Icon::People,
				"server-community-engage",
				"server-community-engage-detail",
			),
			(
				Icon::Bell,
				"server-community-updates",
				"server-community-updates-detail",
			),
		]
		.into_iter()
		.enumerate()
		{
			if index > 0 {
				design::card_divider(ui);
			}
			ui.horizontal(|ui| {
				let p = design::palette(ui);
				ui.spacing_mut().item_spacing.x = 14.0;
				crate::server_tools::icon_disc(ui, icon);
				ui.vertical(|ui| {
					ui.spacing_mut().item_spacing.y = 2.0;
					ui.add(
						egui::Label::new(design::medium(ui, t(title), 15.0).color(p.text_strong))
							.wrap(),
					);
					ui.add(
						egui::Label::new(RichText::new(t(detail)).size(13.0).color(p.muted)).wrap(),
					);
				});
			});
		}
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-community-setup",
		Some("server-community-setup-detail"),
	);
	design::card(ui, |ui| {
		channel_rows(
			ui,
			state,
			draft.guild,
			&mut setup.rules,
			&mut setup.updates,
			"server-community-create-channel",
		);
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-community-changes",
		Some("server-community-changes-detail"),
	);
	design::card(ui, |ui| {
		let p = design::palette(ui);
		ui.spacing_mut().item_spacing.y = 8.0;
		for text in [
			"server-community-change-verification",
			"server-community-change-filter",
			"server-community-change-notifications",
		] {
			ui.horizontal(|ui| {
				ui.spacing_mut().item_spacing.x = 8.0;
				let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
				crate::icons::paint(ui.painter(), Icon::Check, rect, p.positive);
				ui.add(egui::Label::new(RichText::new(t(text)).size(14.0).color(p.text)).wrap());
			});
		}
		design::hint(ui, "server-community-review-everyone");
	});
	ui.add_space(20.0);
	design::card(ui, |ui| {
		design::switch(
			ui,
			"server-community-agree",
			Some("server-community-agree-detail"),
			&mut setup.agreed,
		);
		if design::text_action(ui, "server-community-guidelines").clicked() {
			ui.ctx()
				.open_url(egui::OpenUrl::new_tab("https://discord.com/guidelines"));
		}
	});
	ui.add_space(16.0);
	if ui
		.add_enabled_ui(setup.agreed, |ui| {
			design::button(ui, "server-community-enable", design::ButtonKind::Primary)
		})
		.inner
		.clicked()
	{
		draft.rules_channel_id = setup.rules;
		draft.updates_channel_id = setup.updates;
		draft.enable_community();
		*setup = CommunityDraft::default();
	}
}
fn community_overview(ui: &mut egui::Ui, state: &State, draft: &mut Settings, baseline: &Settings) {
	design::page_header(
		ui,
		"server-community-title",
		Some("server-community-subtitle"),
		|_| {},
	);
	if !baseline.community() {
		design::notice(ui, design::Level::Info, "server-community-save-to-finish");
		ui.add_space(16.0);
	}
	design::card(ui, |ui| {
		channel_rows(
			ui,
			state,
			draft.guild,
			&mut draft.rules_channel_id,
			&mut draft.updates_channel_id,
			"server-safety-channel-none",
		);
		design::card_divider(ui);
		design::row(
			ui,
			"server-community-language",
			Some("server-community-language-detail"),
			|ui| {
				let current = LOCALES
					.iter()
					.find(|(code, _)| *code == draft.locale)
					.map_or(draft.locale.clone(), |(_, name)| (*name).to_owned());
				design::Select::from_id_salt("server-locale")
					.selected_text(current)
					.width(240.0_f32.min(ui.available_width()))
					.show_ui(ui, |ui| {
						for (code, name) in LOCALES {
							ui.selectable_value(&mut draft.locale, code.to_owned(), name);
						}
					});
			},
		);
	});
	ui.add_space(24.0);
	design::card(ui, |ui| {
		design::row(
			ui,
			"server-community-disable",
			Some("server-community-disable-detail"),
			|ui| {
				if design::button(ui, "server-community-disable", design::ButtonKind::Danger)
					.clicked()
				{
					draft.set(settings::COMMUNITY, false);
					// Undoing an unsaved setup also drops the channels it would have created.
					for id in [&mut draft.rules_channel_id, &mut draft.updates_channel_id] {
						if *id == Some(settings::CREATE_CHANNEL) {
							*id = None;
						}
					}
				}
			},
		);
	});
}
fn channel_rows(
	ui: &mut egui::Ui,
	state: &State,
	guild: Id,
	rules: &mut Option<Id>,
	updates: &mut Option<Id>,
	none: &str,
) {
	for (salt, title, detail, id) in [
		(
			"community-rules",
			"server-community-rules-channel",
			"server-community-rules-channel-detail",
			rules,
		),
		(
			"community-updates",
			"server-community-updates-channel",
			"server-community-updates-channel-detail",
			updates,
		),
	] {
		if salt == "community-updates" {
			design::card_divider(ui);
		}
		design::row(ui, title, Some(detail), |ui| {
			crate::server_settings::pick_channel(ui, state, guild, salt, id, none, false);
		});
	}
}

// ---- Safety ----

/// Moderation switches under the verification and filter levels. Returns a requested change of
/// the two-factor requirement, which is not part of the saved draft.
pub(super) fn moderation(
	ui: &mut egui::Ui,
	state: &State,
	draft: &mut Settings,
	busy: bool,
) -> Option<bool> {
	let mut mfa = None;
	ui.add_space(24.0);
	design::section(ui, "server-safety-moderators", None);
	design::card(ui, |ui| {
		let owner = state.owns_guild(draft.guild);
		let mut required = draft.moderator_mfa;
		ui.add_enabled_ui(owner && !busy, |ui| {
			if design::switch(
				ui,
				"server-safety-mfa",
				Some(if owner {
					"server-safety-mfa-detail"
				} else {
					"server-safety-mfa-owner"
				}),
				&mut required,
			)
			.changed()
			{
				mfa = Some(required);
			}
		});
		design::card_divider(ui);
		let mut admin = draft.has(settings::PRUNE_REQUIRES_ADMIN);
		if design::switch(
			ui,
			"server-safety-prune",
			Some("server-safety-prune-detail"),
			&mut admin,
		)
		.changed()
		{
			draft.set(settings::PRUNE_REQUIRES_ADMIN, admin);
		}
		design::card_divider(ui);
		let community = draft.community();
		let mut listed = community || draft.has(settings::MEMBER_LIST);
		ui.add_enabled_ui(!community, |ui| {
			if design::switch(
				ui,
				"server-safety-members",
				Some(if community {
					"server-safety-members-community"
				} else {
					"server-safety-members-detail"
				}),
				&mut listed,
			)
			.changed()
			{
				draft.set(settings::MEMBER_LIST, listed);
			}
		});
	});
	ui.add_space(24.0);
	design::section(
		ui,
		"server-safety-alerts",
		Some("server-safety-alerts-detail"),
	);
	design::card(ui, |ui| {
		design::row(
			ui,
			"server-safety-channel",
			Some("server-safety-channel-detail"),
			|ui| {
				crate::server_settings::pick_channel(
					ui,
					state,
					draft.guild,
					"server-safety",
					&mut draft.safety_channel_id,
					"server-safety-channel-none",
					false,
				);
			},
		);
		design::card_divider(ui);
		let ready = draft.safety_channel_id.is_some() || draft.community();
		let mut alerts = draft.activity_alerts();
		ui.add_enabled_ui(ready || alerts, |ui| {
			if design::switch(
				ui,
				"server-safety-activity",
				Some(if ready {
					"server-safety-activity-detail"
				} else {
					"server-safety-activity-needs-channel"
				}),
				&mut alerts,
			)
			.changed()
			{
				draft.set_activity_alerts(alerts);
			}
		});
	});
	mfa
}
