//! Pokédex screen: progress, search, and seen/owned checkboxes for all
//! 151 entries.

use egui_extras::{Column, TableBuilder};
use pksave::gen1::data::SPECIES_NAMES;
use pksave::gen1::pokedex::DEX_COUNT;

use crate::gen1::Gen1Doc;
use crate::theme;

/// Which entries the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    All,
    Missing,
    Owned,
}

#[derive(Default)]
pub struct PokedexState {
    /// "Clear all" was clicked once; waiting for the confirming click.
    pub confirm_clear: bool,
    pub search: String,
    pub show: Show,
}

/// Whether an entry matches the search text (name or number) and filter.
fn matches(dex: u8, owned: bool, search: &str, show: Show) -> bool {
    let shown = match show {
        Show::All => true,
        Show::Missing => !owned,
        Show::Owned => owned,
    };
    let needle = search.trim().trim_start_matches('#').to_uppercase();
    shown
        && (SPECIES_NAMES[usize::from(dex)].contains(&needle)
            || format!("{dex:03}").contains(&needle))
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen1Doc, state: &mut PokedexState) {
    theme::title(ui, "Pokédex", "Which Pokémon you have seen and owned.");
    let mut touched = false;

    egui::Grid::new("dex_progress").show(ui, |ui| {
        for (label, count) in [
            ("Owned", doc.save.owned_count()),
            ("Seen", doc.save.seen_count()),
        ] {
            ui.label(label);
            let fraction = count as f32 / f32::from(DEX_COUNT);
            theme::bar(ui, 200.0, fraction, theme::accent_fill(ui));
            ui.label(format!("{count} / {DEX_COUNT}"));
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
            (Show::Owned, "Owned"),
        ] {
            ui.selectable_value(&mut state.show, show, label);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Complete Pokédex").clicked() {
            doc.save.complete_dex();
            state.confirm_clear = false;
            touched = true;
        }
        if !state.confirm_clear {
            if ui.button("Clear all").clicked() {
                state.confirm_clear = true;
            }
        } else {
            ui.colored_label(ui.visuals().warn_fg_color, "Clear every seen/owned flag?");
            if ui.button("Yes, clear all").clicked() {
                for dex in 1..=DEX_COUNT {
                    doc.save.set_dex_owned(dex, false);
                    doc.save.set_dex_seen(dex, false);
                }
                state.confirm_clear = false;
                touched = true;
            }
            if ui.button("Cancel").clicked() {
                state.confirm_clear = false;
            }
        }
    });
    ui.add_space(4.0);

    let entries: Vec<u8> = (1..=DEX_COUNT)
        .filter(|&dex| matches(dex, doc.save.dex_owned(dex), &state.search, state.show))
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
            header.col(|ui| {
                ui.strong("#");
            });
            header.col(|ui| {
                ui.strong("Species");
            });
            header.col(|ui| {
                ui.strong("Seen");
            });
            header.col(|ui| {
                ui.strong("Owned");
            });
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
                    let mut owned = doc.save.dex_owned(dex);
                    if ui.checkbox(&mut owned, "").changed() {
                        doc.save.set_dex_owned(dex, owned);
                        // Owning implies having seen it, as in the game.
                        if owned {
                            doc.save.set_dex_seen(dex, true);
                        }
                        touched = true;
                    }
                });
            });
        });

    if touched {
        doc.touch();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_matches_names_and_numbers() {
        assert!(matches(25, false, "pika", Show::All));
        assert!(matches(25, false, "#025", Show::All));
        assert!(matches(25, false, " 25 ", Show::All));
        assert!(!matches(25, false, "mew", Show::All));
        assert!(matches(150, false, "mew", Show::All));
        assert!(matches(1, false, "", Show::All));
    }

    #[test]
    fn the_filter_combines_with_the_search() {
        assert!(matches(25, true, "", Show::Owned));
        assert!(!matches(25, true, "", Show::Missing));
        assert!(!matches(25, false, "pika", Show::Owned));
        assert!(matches(25, false, "pika", Show::Missing));
    }
}
