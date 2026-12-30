//! Events screen: story events, badges, fly points and special events.

use egui_extras::{Column, TableBuilder};
use pksave::gen2::trainer::BADGE_NAMES;
use pksave::gen2::world::FLY_POINTS;

use super::Gen2Doc;
use crate::theme;
use crate::widgets::humanize;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    BadgesFly,
    Events,
}

#[derive(Default)]
pub struct FlagsState {
    tab: Tab,
    filter: String,
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut FlagsState) {
    theme::title(ui, "Events", "What has happened in your adventure so far.");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut state.tab, Tab::BadgesFly, "Badges and Fly");
        ui.selectable_value(&mut state.tab, Tab::Events, "Story events");
    });
    ui.separator();
    let touched = match state.tab {
        Tab::BadgesFly => {
            egui::ScrollArea::vertical()
                .id_salt("badges_fly")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    theme::limit_width(ui);
                    badges_fly(ui, doc)
                })
                .inner
        }
        Tab::Events => events(ui, doc, state),
    };
    if touched {
        doc.touch();
    }
}

fn badges_fly(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let save = &mut doc.save;
    let mut touched = false;
    if let Some(mut available) = save.gs_ball_available() {
        theme::card(ui, "Celebi event", |ui| {
            if ui
                .checkbox(&mut available, "GS Ball waits in Goldenrod")
                .on_hover_text(
                    "A woman in the Goldenrod Pokémon Center gives you the GS Ball. Outside \
                     Japan this was never available.",
                )
                .changed()
            {
                save.set_gs_ball_available(available);
                touched = true;
            }
        });
    }
    theme::two_columns(ui, |ui, column| {
        // The first half of both lists is Johto, the second Kanto.
        let (region, badges, points) = if column == 0 {
            ("Johto", 0..8, &FLY_POINTS[..12])
        } else {
            ("Kanto", 8..16, &FLY_POINTS[12..])
        };
        theme::card(ui, &format!("{region} badges"), |ui| {
            for i in badges {
                let mut has = save.badge(i);
                if ui.checkbox(&mut has, BADGE_NAMES[i]).changed() {
                    save.set_badge(i, has);
                    touched = true;
                }
            }
        });
        theme::card(ui, &format!("Fly to in {region}"), |ui| {
            for point in points {
                let mut open = save.can_fly_to(point);
                if ui.checkbox(&mut open, point.name).changed() {
                    save.set_can_fly_to(point, open);
                    touched = true;
                }
            }
        });
    });
    touched
}

fn events(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut FlagsState) -> bool {
    let mut touched = false;
    ui.horizontal(|ui| {
        ui.label("Filter:");
        ui.add(
            egui::TextEdit::singleline(&mut state.filter)
                .hint_text("e.g. rocket, falkner, got…")
                .desired_width(260.0),
        );
    });
    ui.add_space(4.0);

    // Matches the name as shown and as the disassembly spells it.
    let needle = state.filter.trim().to_uppercase().replace(' ', "_");
    let flags: Vec<(usize, &'static str)> = doc
        .save
        .event_names()
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty() && name.contains(&needle))
        .map(|(i, name)| (i, *name))
        .collect();
    ui.weak(format!("{} events", flags.len()));

    TableBuilder::new(ui)
        .id_salt("flags_events")
        .striped(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::exact(60.0))
        .column(Column::exact(50.0))
        .column(Column::remainder())
        .header(20.0, |mut header| {
            for title in ["Bit", "Set", "Event"] {
                header.col(|ui| {
                    ui.strong(title);
                });
            }
        })
        .body(|body| {
            body.rows(24.0, flags.len(), |mut row| {
                let (i, name) = flags[row.index()];
                row.col(|ui| {
                    ui.monospace(i.to_string());
                });
                row.col(|ui| {
                    let mut value = doc.save.event(i);
                    if ui.checkbox(&mut value, "").changed() {
                        doc.save.set_event(i, value);
                        touched = true;
                    }
                });
                row.col(|ui| {
                    let title = humanize(name.trim_start_matches("EVENT_"));
                    ui.add(egui::Label::new(title).truncate())
                        .on_hover_text(name);
                });
            });
        });
    touched
}
