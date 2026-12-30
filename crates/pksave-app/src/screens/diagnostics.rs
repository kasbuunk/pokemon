//! The findings about the file, on the overview (click a byte range to
//! inspect it in the hex view).

use pksave::{Diagnostic, Severity};

use super::Screen;

pub fn ui(ui: &mut egui::Ui, diagnostics: &[Diagnostic], goto: &mut Option<(Screen, usize)>) {
    if diagnostics.is_empty() {
        ui.weak("No problems found.");
        return;
    }
    for diag in diagnostics {
        ui.horizontal_wrapped(|ui| {
            let (icon, color) = match diag.severity {
                Severity::Info => ("ℹ", ui.visuals().weak_text_color()),
                Severity::Warning => ("⚠", ui.visuals().warn_fg_color),
                Severity::Error => ("⛔", ui.visuals().error_fg_color),
            };
            ui.colored_label(color, icon);
            ui.label(&diag.message).on_hover_text(diag.code);
            if let Some(span) = &diag.span {
                let text = format!("0x{:04X}..0x{:04X}", span.start, span.end);
                if ui
                    .link(text)
                    .on_hover_text("Show in the hex editor")
                    .clicked()
                {
                    *goto = Some((Screen::Hex, span.start));
                }
            }
        });
    }
}
