//! Pokédex screen: seen and caught for all 251, and the Unown letters.

use egui_extras::{Column, TableBuilder};
use pksave::gen2::data::SPECIES_NAMES;
use pksave::gen2::mon::SPECIES_COUNT;

use super::Gen2Doc;
use crate::theme;

/// Which entries the list shows.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Show {
    #[default]
    All,
    Missing,
    Caught,
    Unown,
}

#[derive(Default)]
pub struct PokedexState {
    confirm_clear: bool,
    search: String,
    show: Show,
}

fn matches(dex: u8, caught: bool, search: &str, show: Show) -> bool {
    let shown = match show {
        Show::All | Show::Unown => true,
        Show::Missing => !caught,
        Show::Caught => caught,
    };
    let needle = search.trim().trim_start_matches('#').to_uppercase();
    shown
        && (SPECIES_NAMES[usize::from(dex)].contains(&needle)
            || format!("{dex:03}").contains(&needle))
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut PokedexState) {
    theme::title(ui, "Pokédex", "Which Pokémon you have seen and caught.");
    let mut touched = false;

    let (caught, seen) = doc.save.dex_counts();
    egui::Grid::new("dex_progress").show(ui, |ui| {
        for (label, count) in [("Caught", caught), ("Seen", seen)] {
            ui.label(label);
            let fraction = count as f32 / f32::from(SPECIES_COUNT);
            theme::bar(ui, 200.0, fraction, theme::accent_fill(ui));
            ui.label(format!("{count} / {SPECIES_COUNT}"));
            ui.end_row();
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.search)
                .hint_text("Search name or number")
                .desired_width(180.0),
        );
        for (show, label) in [
            (Show::All, "All"),
            (Show::Missing, "Missing"),
            (Show::Caught, "Caught"),
            (Show::Unown, "Unown letters"),
        ] {
            ui.selectable_value(&mut state.show, show, label);
        }
    });
    if state.show == Show::Unown {
        touched |= unown(ui, doc);
    } else {
        touched |= buttons(ui, doc, state);
        touched |= table(ui, doc, state);
    }
    if touched {
        doc.touch();
    }
}

fn buttons(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut PokedexState) -> bool {
    let mut set_all = None;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Complete Pokédex").clicked() {
            set_all = Some(true);
        }
        if !state.confirm_clear {
            if ui.button("Clear all").clicked() {
                state.confirm_clear = true;
            }
        } else {
            ui.colored_label(ui.visuals().warn_fg_color, "Clear every entry?");
            if ui.button("Yes, clear all").clicked() {
                set_all = Some(false);
            }
            if ui.button("Cancel").clicked() {
                state.confirm_clear = false;
            }
        }
    });
    let Some(value) = set_all else { return false };
    state.confirm_clear = false;
    for dex in 1..=SPECIES_COUNT {
        doc.save.set_dex_caught(dex, value);
        doc.save.set_dex_seen(dex, value);
    }
    true
}

fn table(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &PokedexState) -> bool {
    let mut touched = false;
    ui.add_space(4.0);
    let entries: Vec<u8> = (1..=SPECIES_COUNT)
        .filter(|&dex| matches(dex, doc.save.dex_caught(dex), &state.search, state.show))
        .collect();
    if entries.is_empty() {
        ui.weak("No Pokémon match.");
    }
    TableBuilder::new(ui)
        .id_salt("pokedex_table")
        .striped(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::exact(44.0))
        .column(Column::exact(130.0))
        .column(Column::exact(60.0))
        .column(Column::exact(60.0))
        .header(20.0, |mut header| {
            for title in ["#", "Species", "Seen", "Caught"] {
                header.col(|ui| {
                    ui.strong(title);
                });
            }
        })
        .body(|body| {
            body.rows(24.0, entries.len(), |mut row| {
                let dex = entries[row.index()];
                row.col(|ui| {
                    ui.monospace(format!("{dex:03}"));
                });
                row.col(|ui| {
                    ui.label(SPECIES_NAMES[usize::from(dex)]);
                });
                row.col(|ui| {
                    let mut seen = doc.save.dex_seen(dex);
                    if ui.checkbox(&mut seen, "").changed() {
                        doc.save.set_dex_seen(dex, seen);
                        touched = true;
                    }
                });
                row.col(|ui| {
                    let mut caught = doc.save.dex_caught(dex);
                    if ui.checkbox(&mut caught, "").changed() {
                        doc.save.set_dex_caught(dex, caught);
                        touched = true;
                    }
                });
            });
        });
    touched
}

fn unown(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let mut touched = false;
    ui.add_space(4.0);
    theme::card(ui, "Unown letters caught", |ui| {
        let caught = doc.save.unown_dex();
        ui.horizontal_wrapped(|ui| {
            for (letter, name) in (0u8..26).zip('A'..='Z') {
                let mut has = caught.contains(&letter);
                if ui.toggle_value(&mut has, name.to_string()).changed() {
                    doc.save.set_unown_caught(letter, has);
                    touched = true;
                }
            }
        });
        if ui.button("All letters").clicked() {
            (0..26).for_each(|letter| doc.save.set_unown_caught(letter, true));
            touched = true;
        }
    });
    theme::card(ui, "Puzzles in the Ruins of Alph", |ui| {
        ui.weak("Each solved puzzle lets more letters appear.");
        for (i, letters) in ["A to K", "L to R", "S to W", "X to Z"].iter().enumerate() {
            let mut open = doc.save.unowns_unlocked(i);
            if ui.checkbox(&mut open, *letters).changed() {
                doc.save.set_unowns_unlocked(i, open);
                touched = true;
            }
        }
    });
    touched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_and_filter_combine() {
        assert!(matches(251, false, "cel", Show::All));
        assert!(matches(251, false, "#251", Show::Missing));
        assert!(!matches(251, false, "", Show::Caught));
        assert!(!matches(1, true, "cel", Show::All));
    }
}
