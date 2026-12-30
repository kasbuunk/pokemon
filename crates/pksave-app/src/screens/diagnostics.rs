//! The diagnostics table under the Overview screen (click a span to
//! inspect it in the hex view).

use egui_extras::{Column, TableBuilder};
use pksave::{Diagnostic, Severity};

use super::Screen;

pub fn ui(ui: &mut egui::Ui, diagnostics: &[Diagnostic], goto: &mut Option<(Screen, usize)>) {
    ui.add_space(8.0);
    ui.strong(format!("Diagnostics ({})", diagnostics.len()));
    if diagnostics.is_empty() {
        ui.weak("No findings — the file looks healthy.");
        return;
    }

    TableBuilder::new(ui)
        .id_salt("overview_diagnostics")
        .striped(true)
        .column(Column::auto())
        .column(Column::auto())
        .column(Column::remainder())
        .column(Column::auto())
        .header(20.0, |mut header| {
            header.col(|ui| {
                ui.strong("Sev");
            });
            header.col(|ui| {
                ui.strong("Code");
            });
            header.col(|ui| {
                ui.strong("Message");
            });
            header.col(|ui| {
                ui.strong("Span");
            });
        })
        .body(|mut body| {
            for diag in diagnostics {
                body.row(20.0, |mut row| {
                    row.col(|ui| {
                        let (icon, color) = match diag.severity {
                            Severity::Info => ("ℹ", ui.visuals().weak_text_color()),
                            Severity::Warning => ("⚠", ui.visuals().warn_fg_color),
                            Severity::Error => ("⛔", ui.visuals().error_fg_color),
                        };
                        ui.colored_label(color, icon);
                    });
                    row.col(|ui| {
                        // Codes like W-CHECKSUM-MAIN must not wrap
                        // mid-token in the auto-sized column.
                        ui.add(
                            egui::Label::new(egui::RichText::new(diag.code).monospace()).extend(),
                        );
                    });
                    row.col(|ui| {
                        ui.label(&diag.message);
                    });
                    row.col(|ui| {
                        if let Some(span) = &diag.span {
                            let text = format!("0x{:04X}..0x{:04X}", span.start, span.end);
                            if ui.link(text).on_hover_text("Show in hex view").clicked() {
                                *goto = Some((Screen::Hex, span.start));
                            }
                        } else {
                            ui.weak("—");
                        }
                    });
                });
            }
        });
}
