//! The frame around the screens: menus and toolbar, sidebar, status bar
//! and the landing page. Everything here is generation-independent; what
//! a game offers (screens, quick actions) comes from its
//! [`GameEditor`](crate::editor::GameEditor).

use pksave::Game;

use super::{App, PendingAction, DEFAULT_GAME, DEFAULT_MAX_VERSIONS, TOAST_SECONDS};
use super::{SHORTCUT_NEW, SHORTCUT_OPEN, SHORTCUT_REDO, SHORTCUT_SAVE, SHORTCUT_UNDO};
use crate::screens::{Screen, ScreenGroup};
use crate::theme;

const SOURCE_URL: &str = "https://github.com/kasbuunk/pokemon";
const RELEASE: &str = include_str!("../../../../.release-version");

const PRIVACY: &str = if cfg!(target_arch = "wasm32") {
    "Your save never leaves this device: everything runs in your browser."
} else {
    "Your save never leaves this device."
};

/// Whether the window is too narrow for a sidebar.
fn is_narrow(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < theme::NARROW_WIDTH
}

/// The supported games by generation, in release order.
fn games_by_generation() -> Vec<(u8, Vec<Game>)> {
    let mut groups: Vec<(u8, Vec<Game>)> = Vec::new();
    for game in Game::ALL {
        match groups.last_mut() {
            Some((generation, games)) if *generation == game.generation() => games.push(game),
            _ => groups.push((game.generation(), vec![game])),
        }
    }
    groups
}

/// "Red/Blue/Yellow": every supported game, for prose.
fn supported_games() -> String {
    Game::ALL.map(Game::label).join("/")
}

impl App {
    /// Menus on the left, undo/redo/save on the right. A narrow window
    /// gets a second row with the screen menu.
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let narrow = is_narrow(ui.ctx());
        egui::Panel::top("menu_bar").show(ui, |ui| {
            ui.add_space(4.0);
            egui::MenuBar::new().ui(ui, |ui| {
                if !narrow {
                    theme::logo(ui, 20.0);
                }
                self.menus(ui);
                if !narrow && self.doc.is_some() {
                    self.toolbar(ui);
                }
            });
            if narrow && self.doc.is_some() {
                ui.horizontal(|ui| {
                    self.screen_menu(ui);
                    self.toolbar(ui);
                });
            }
            ui.add_space(4.0);
        });
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("File", |ui| self.file_menu(ui));
        ui.menu_button("Edit", |ui| self.edit_menu(ui));
        if self.doc.is_some() {
            ui.menu_button("Tools", |ui| self.tools_menu(ui));
        }
        ui.menu_button("Settings", |ui| self.settings_menu(ui));
        ui.menu_button("Help", |ui| {
            if ui.button("Keyboard shortcuts").clicked() {
                self.shortcuts_open = true;
            }
            ui.hyperlink_to("Source code and downloads", SOURCE_URL);
            ui.hyperlink_to("Report a problem", format!("{SOURCE_URL}/issues"));
            ui.separator();
            if ui.button("About").clicked() {
                self.about_open = true;
            }
        });
    }

    fn file_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        ui.menu_button("New", |ui| {
            for (generation, games) in games_by_generation() {
                ui.weak(format!("Generation {generation}"));
                for game in games {
                    let mut button = egui::Button::new(game.label());
                    if game == DEFAULT_GAME {
                        button = button.shortcut_text(ctx.format_shortcut(&SHORTCUT_NEW));
                    }
                    if ui.add(button).clicked() {
                        self.request(ctx, PendingAction::New(game));
                    }
                }
            }
        });
        if menu_item(ui, true, "Open…", Some(&SHORTCUT_OPEN)) {
            self.request(ctx, PendingAction::Open);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ui
            .add_enabled(
                !self.sd.cards.is_empty(),
                egui::Button::new("SD card saves…"),
            )
            .on_disabled_hover_text("No OnionOS/Miyoo SD card detected")
            .clicked()
        {
            self.sd.panel_open = true;
        }
        ui.separator();
        let has_doc = self.doc.is_some();
        if menu_item(ui, has_doc, "Save…", Some(&SHORTCUT_SAVE)) {
            self.start_save(ctx, true);
        }
        let copy_label = if cfg!(target_arch = "wasm32") {
            "Download original"
        } else {
            "Save copy of original…"
        };
        if menu_item(ui, has_doc, copy_label, None) {
            self.start_save(ctx, false);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.separator();
            if ui.button("Quit").clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let can_undo = self.doc.as_ref().is_some_and(|d| d.can_undo());
        let can_redo = self.doc.as_ref().is_some_and(|d| d.can_redo());
        if menu_item(ui, can_undo, "Undo", Some(&SHORTCUT_UNDO)) {
            self.undo();
        }
        if menu_item(ui, can_redo, "Redo", Some(&SHORTCUT_REDO)) {
            self.redo();
        }
        ui.separator();
        if menu_item(ui, self.is_dirty(), "Revert all changes…", None) {
            self.request(ctx, PendingAction::Revert);
        }
    }

    fn tools_menu(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = &mut self.doc else { return };
        ui.weak("Quick actions");
        let mut run = None;
        for (index, action) in doc.editor.quick_actions().iter().enumerate() {
            if ui.button(action.label).on_hover_text(action.hint).clicked() {
                run = Some(index);
            }
        }
        ui.separator();
        ui.weak("Repair");
        if ui
            .button("Fix all checksums now")
            .on_hover_text(doc.editor.repair_hint())
            .clicked()
        {
            doc.editor.save_mut().fix_checksums();
            doc.touch();
        }
        if let Some(index) = run {
            let now = ui.input(|i| i.time);
            self.run_quick_action(now, index);
        }
    }

    fn settings_menu(&mut self, ui: &mut egui::Ui) {
        ui.weak("Appearance");
        let mut theme = ui.ctx().options(|o| o.theme_preference);
        for (preference, label) in [
            (egui::ThemePreference::System, "Follow the system"),
            (egui::ThemePreference::Light, "Light"),
            (egui::ThemePreference::Dark, "Dark"),
        ] {
            if ui.radio_value(&mut theme, preference, label).changed() {
                ui.ctx().set_theme(preference);
            }
        }
        ui.separator();
        ui.weak("Version history");
        self.history_settings_menu(ui);
    }

    /// Undo, redo and save, right-aligned.
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        // Regular buttons, not the frameless ones of the menu bar.
        ui.set_style(ctx.global_style());
        let Some(doc) = &self.doc else { return };
        let (dirty, can_undo, can_redo) = (doc.dirty, doc.can_undo(), doc.can_redo());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = if dirty {
                theme::primary_button(ui, "💾 Save")
            } else {
                egui::Button::new("💾 Save")
            };
            let hint = if dirty {
                "Save your changes"
            } else {
                "Nothing has changed since the last save"
            };
            if ui
                .add(button)
                .on_hover_text(format!("{hint} ({})", ctx.format_shortcut(&SHORTCUT_SAVE)))
                .clicked()
            {
                self.start_save(ctx, true);
            }
            if icon_button(ui, can_redo, "⟳", "Redo", &SHORTCUT_REDO) {
                self.redo();
            }
            if icon_button(ui, can_undo, "⟲", "Undo", &SHORTCUT_UNDO) {
                self.undo();
            }
        });
    }

    /// The sidebar as a dropdown, for narrow windows.
    fn screen_menu(&mut self, ui: &mut egui::Ui) {
        let current = format!("☰ {}", self.screen.label());
        ui.menu_button(current, |ui| {
            ui.set_min_width(190.0);
            if self.nav_items(ui) {
                ui.close();
            }
        });
    }

    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) {
        if self.doc.is_none() || is_narrow(ui.ctx()) {
            return;
        }
        egui::Panel::left("nav")
            .resizable(true)
            .default_size(172.0)
            .size_range(150.0..=260.0)
            .show(ui, |ui| {
                ui.add_space(6.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.nav_items(ui);
                });
            });
    }

    /// The screens of the open game under their group headings, with a
    /// warning count where there is something to look at. Returns whether
    /// one was picked.
    fn nav_items(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(doc) = &self.doc else { return false };
        let mut picked = false;
        let mut group = ScreenGroup::Top;
        // Justified: each row is clickable across the full width, not
        // just on its text.
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            for &screen in doc.editor.screens() {
                if screen.group() != group {
                    group = screen.group();
                    if let Some(label) = group.label() {
                        ui.add_space(10.0);
                        ui.weak(egui::RichText::new(label.to_uppercase()).size(10.5));
                    }
                }
                let badge = doc.badge_count(screen);
                let mut label = format!("{}  {}", screen.icon(), screen.label());
                if badge > 0 {
                    label.push_str(&format!("  ⚠{badge}"));
                }
                if ui.selectable_label(self.screen == screen, label).clicked() {
                    self.screen = screen;
                    picked = true;
                }
            }
        });
        picked
    }

    /// The Settings → Version history submenu: history on/off and the
    /// max-versions limit. (A history-location override is deliberately
    /// deferred — the history always lives beside the file for v1.)
    fn history_settings_menu(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.history.settings.enabled, "Record version history")
            .on_hover_text(
                "Every Save records a restorable snapshot beside the file \
             (in the browser: IndexedDB). Off: only the plain .bak backup is written.",
            );
        let mut limited = self.history.settings.max_versions.is_some();
        let mut changed_max: Option<usize> = None;
        if ui
            .checkbox(&mut limited, "Limit stored versions")
            .on_hover_text(
                "Past the limit, the oldest unnamed versions are pruned. \
                 Named versions are never auto-pruned; if only named versions \
                 remain, nothing more is pruned.",
            )
            .changed()
        {
            self.history.settings.max_versions = limited.then_some(DEFAULT_MAX_VERSIONS);
            if limited {
                changed_max = Some(DEFAULT_MAX_VERSIONS);
            }
        }
        if let Some(max) = &mut self.history.settings.max_versions {
            let response = ui.add(
                egui::DragValue::new(max)
                    .range(1..=100_000)
                    .prefix("keep ")
                    .suffix(" versions"),
            );
            if response.changed() {
                changed_max = Some(*max);
            }
        }
        // Apply a (new) limit to the existing history right away.
        if let (Some(max), Some(store)) = (changed_max, &mut self.history.store) {
            store.prune(max);
        }
    }

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        if self.toast.as_ref().is_some_and(|t| t.expires_at <= now) {
            self.toast = None;
            // The optional naming field lives in the toast area and
            // goes with it (versions can still be renamed in History).
            self.history.naming = None;
        }
        let narrow = is_narrow(ui.ctx());
        if narrow && self.doc.is_none() && self.toast.is_none() {
            return;
        }
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            ui.add_space(3.0);
            // On a narrow window a message gets its own line.
            if narrow {
                if self.toast.is_some() {
                    ui.horizontal(|ui| self.toast_message(ui, now));
                }
                ui.horizontal(|ui| self.file_status(ui, narrow));
            } else {
                ui.horizontal(|ui| {
                    self.file_status(ui, narrow);
                    if self.toast.is_some() {
                        ui.separator();
                        self.toast_message(ui, now);
                    }
                    self.legacy_offer_button(ui);
                });
            }
            ui.add_space(3.0);
        });
    }

    fn file_status(&mut self, ui: &mut egui::Ui, narrow: bool) {
        let Some(doc) = &mut self.doc else {
            ui.weak("No file open. Open one, or drop it here.");
            return;
        };
        ui.add(egui::Label::new(&doc.file_name).truncate());
        ui.separator();
        if doc.dirty {
            if ui
                .link(egui::RichText::new("• Unsaved changes").color(ui.visuals().warn_fg_color))
                .on_hover_text("Show what changed")
                .clicked()
            {
                self.screen = Screen::Overview;
            }
        } else {
            ui.weak("No changes");
        }
        let warnings = doc.warning_count();
        if warnings > 0 {
            ui.separator();
            let plural = if warnings == 1 { "" } else { "s" };
            if ui.link(format!("⚠ {warnings} warning{plural}")).clicked() {
                self.screen = Screen::Overview;
            }
        }
        if !narrow {
            ui.separator();
            doc.editor.variant_selector(ui);
        }
    }

    fn toast_message(&mut self, ui: &mut egui::Ui, now: f64) {
        let Some(toast) = &self.toast else { return };
        let message = toast.message.clone();
        // Long messages truncate (full text on hover) so the naming field
        // and dismiss button stay reachable.
        let reserved = if self.history.naming.is_some() {
            230.0
        } else {
            40.0
        };
        ui.scope(|ui| {
            ui.set_max_width((ui.available_width() - reserved).max(120.0));
            ui.add(
                egui::Label::new(egui::RichText::new(&message).color(ui.visuals().hyperlink_color))
                    .truncate(),
            )
            .on_hover_text(&message);
        });
        self.naming_field(ui, now);
        if ui.small_button("×").on_hover_text("Dismiss").clicked() {
            self.toast = None;
            self.history.naming = None;
        } else {
            // Wake up in time to expire the toast.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
        }
    }

    /// The unobtrusive, optional "name this version" input next to the
    /// save toast. Never required, never blocks: OK/Enter with text
    /// names the just-saved version, anything else just goes away.
    fn naming_field(&mut self, ui: &mut egui::Ui, now: f64) {
        let Some(id) = self.history.naming else {
            return;
        };
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.history.name_text)
                .desired_width(150.0)
                .hint_text("name this version (optional)"),
        );
        if response.has_focus() {
            // Don't expire the toast mid-typing.
            if let Some(toast) = &mut self.toast {
                toast.expires_at = now + TOAST_SECONDS;
            }
        }
        let submit = ui.small_button("OK").clicked()
            || (response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        if submit {
            let name = self.history.name_text.trim().to_owned();
            if !name.is_empty() {
                if let Some(store) = &mut self.history.store {
                    store.set_label(id, Some(name));
                }
            }
            self.history.naming = None;
            self.history.name_text.clear();
        }
    }

    /// Non-blocking offer to import legacy `.bak-*` siblings into the
    /// history (shown after a save discovered them).
    fn legacy_offer_button(&mut self, ui: &mut egui::Ui) {
        let Some(count) = self.history.legacy_offer else {
            return;
        };
        ui.separator();
        let plural = if count == 1 { "" } else { "s" };
        if ui
            .button(format!("Import {count} old .bak backup{plural}"))
            .on_hover_text(
                "Add the legacy .bak-<timestamp> files beside this save to the \
                 version history (timestamps are taken from the file names).",
            )
            .clicked()
        {
            self.history.legacy_offer = None;
            if let Some(store) = &mut self.history.store {
                store.import_legacy();
            }
        }
        if ui.small_button("×").on_hover_text("Not now").clicked() {
            self.history.legacy_offer = None;
            self.history.legacy_dismissed = true;
        }
    }

    /// The no-document landing page: open a file, start a new one, or
    /// drop one anywhere.
    pub(super) fn empty_state(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                let width = ui.available_width().min(460.0);
                let margin = (ui.available_width() - width) / 2.0;
                ui.add_space(ui.available_height() * 0.12);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(margin);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_width(width);
                        self.landing(ui, ctx);
                    });
                });
            });
    }

    fn landing(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let width = ui.available_width();
        ui.vertical_centered(|ui| {
            theme::logo(ui, 64.0);
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Pokémon SRM Editor")
                    .size(28.0)
                    .strong(),
            );
            ui.label(format!(
                "Edit your Pokémon {} save: team, boxes, items, Pokédex and more.",
                supported_games()
            ));
            ui.add_space(14.0);
            let open = theme::primary_button(ui, "📂 Open a save file…")
                .min_size(egui::vec2(width.min(320.0), 40.0));
            if ui.add(open).clicked() {
                self.request(ctx, PendingAction::Open);
            }
            ui.weak("or drop a .sav or .srm file anywhere in this window");
        });
        ui.add_space(18.0);
        theme::card(ui, "Start with a blank save", |ui| {
            for (generation, games) in games_by_generation() {
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!("Generation {generation}"));
                    for game in games {
                        if ui.button(format!("✚ {}", game.label())).clicked() {
                            self.request(ctx, PendingAction::New(game));
                        }
                    }
                });
            }
        });
        ui.vertical_centered(|ui| {
            ui.label(PRIVACY);
            ui.add_space(10.0);
            ui.weak(
                egui::RichText::new(
                    "Fan-made and open source. Not affiliated with Nintendo, Game Freak or \
                     The Pokémon Company.",
                )
                .size(11.5),
            );
        });
    }

    /// The windows opened from the Help menu.
    pub(super) fn help_modals(&mut self, ctx: &egui::Context) {
        if self.shortcuts_open {
            let modal = egui::Modal::new(egui::Id::unique("shortcuts_modal")).show(ctx, |ui| {
                ui.heading("Keyboard shortcuts");
                ui.add_space(8.0);
                egui::Grid::new("shortcuts")
                    .num_columns(2)
                    .spacing([32.0, 6.0])
                    .show(ui, |ui| {
                        for (what, shortcut) in [
                            ("Open a file", SHORTCUT_OPEN),
                            ("Save", SHORTCUT_SAVE),
                            ("New save", SHORTCUT_NEW),
                            ("Undo", SHORTCUT_UNDO),
                            ("Redo", SHORTCUT_REDO),
                        ] {
                            ui.label(what);
                            ui.monospace(ctx.format_shortcut(&shortcut));
                            ui.end_row();
                        }
                        ui.label("Change a number");
                        ui.label("Drag it, or click to type");
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.button("Close").clicked()
            });
            if modal.inner || modal.should_close() {
                self.shortcuts_open = false;
            }
        }
        if self.about_open {
            let modal = egui::Modal::new(egui::Id::unique("about_modal")).show(ctx, |ui| {
                ui.set_max_width(360.0);
                ui.horizontal(|ui| {
                    theme::logo(ui, 32.0);
                    ui.heading("Pokémon SRM Editor");
                });
                ui.weak(format!("Release {}", RELEASE.trim()));
                ui.add_space(8.0);
                ui.label(PRIVACY);
                ui.label(format!("Supports Pokémon {}.", supported_games()));
                ui.hyperlink_to("Source code (MIT)", SOURCE_URL);
                ui.add_space(8.0);
                ui.weak(
                    "Fan-made. Pokémon is a trademark of Nintendo, Creatures Inc. and \
                     GAME FREAK inc., who are not involved in this project.",
                );
                ui.add_space(8.0);
                ui.button("Close").clicked()
            });
            if modal.inner || modal.should_close() {
                self.about_open = false;
            }
        }
    }
}

/// A menu entry with its shortcut. Returns whether it was clicked.
fn menu_item(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    shortcut: Option<&egui::KeyboardShortcut>,
) -> bool {
    let mut button = egui::Button::new(label);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(ui.ctx().format_shortcut(shortcut));
    }
    ui.add_enabled(enabled, button).clicked()
}

/// A toolbar button that shows only an icon; its name is in the tooltip
/// and, for screen readers, the accessible label.
fn icon_button(
    ui: &mut egui::Ui,
    enabled: bool,
    icon: &str,
    name: &str,
    shortcut: &egui::KeyboardShortcut,
) -> bool {
    let response = ui
        .add_enabled(enabled, egui::Button::new(icon))
        .on_hover_text(format!("{name} ({})", ui.ctx().format_shortcut(shortcut)));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Doc;

    #[test]
    fn each_sidebar_group_appears_once() {
        for game in Game::ALL {
            let doc = Doc::new_empty(game);
            let mut groups: Vec<ScreenGroup> =
                doc.editor.screens().iter().map(|s| s.group()).collect();
            groups.dedup();
            let headings = groups.len();
            groups.sort_by_key(|g| *g as u8);
            groups.dedup();
            assert_eq!(groups.len(), headings, "{} splits a group", game.label());
        }
    }

    #[test]
    fn games_are_grouped_without_losing_any() {
        let games: Vec<Game> = games_by_generation()
            .into_iter()
            .flat_map(|(_, games)| games)
            .collect();
        assert_eq!(games, Game::ALL);
    }
}
