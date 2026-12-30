//! The overview: what is in the save at a glance (drawn by the game's
//! module), next to what the app adds for every game: quick actions,
//! unsaved changes and findings.

use super::{diagnostics, Screen};
use crate::doc::Doc;
use crate::theme;

/// Changed fields listed by name before the rest is only counted.
const MAX_LISTED: usize = 12;

pub fn ui(
    ui: &mut egui::Ui,
    doc: &mut Doc,
    goto: &mut Option<(Screen, usize)>,
    quick_action: &mut Option<usize>,
) {
    egui::ScrollArea::vertical()
        .id_salt("overview_screen")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::limit_width(ui);
            theme::title(ui, "Overview", doc.editor.save().game_label());
            theme::two_columns(ui, |ui, column| {
                if column == 0 {
                    doc.editor.ui(ui, Screen::Overview, &doc.diagnostics);
                } else {
                    quick_actions(ui, doc, quick_action);
                    changes(ui, doc);
                }
            });
            theme::card(ui, "File health", |ui| {
                diagnostics::ui(ui, &doc.diagnostics, goto);
            });
        });
}

fn quick_actions(ui: &mut egui::Ui, doc: &Doc, run: &mut Option<usize>) {
    theme::card(ui, "Quick actions", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (index, action) in doc.editor.quick_actions().iter().enumerate() {
                if ui.button(action.label).on_hover_text(action.hint).clicked() {
                    *run = Some(index);
                }
            }
        });
    });
}

fn changes(ui: &mut egui::Ui, doc: &Doc) {
    theme::card(ui, "Unsaved changes", |ui| {
        if !doc.dirty {
            ui.weak("None. The file is as you opened or last saved it.");
            return;
        }
        let fields = doc.changed_fields();
        ui.horizontal_wrapped(|ui| {
            for field in fields.iter().take(MAX_LISTED) {
                theme::chip(ui, field, theme::accent_fill(ui));
            }
            if fields.len() > MAX_LISTED {
                ui.weak(format!("and {} more", fields.len() - MAX_LISTED));
            }
            if fields.is_empty() {
                ui.weak("Only checksums.");
            }
        });
    });
}
