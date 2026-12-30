//! The Gen 2 part of the overview: the trainer and the party.

use pksave::gen2::mon::SPECIES_COUNT;
use pksave::gen2::storage::Slot;
use pksave::gen2::trainer::BADGE_NAMES;

use super::{widgets, Gen2Doc};
use crate::theme;

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc) {
    damaged(ui, doc);
    trainer(ui, doc);
    party(ui, doc);
}

/// Offer the good backup of a damaged save, as the game would take it.
fn damaged(ui: &mut egui::Ui, doc: &mut Gen2Doc) {
    let state = doc.save.copy_state();
    if state.main || !state.backup || doc.save.is_edited() {
        return;
    }
    theme::card(ui, "This save is damaged", |ui| {
        ui.label(
            "The main copy of your progress has a wrong checksum, but the game's own backup \
             is intact. The game would load the backup.",
        );
        if ui
            .add(theme::primary_button(ui, "Restore the backup"))
            .clicked()
        {
            doc.save.restore_backup();
            doc.touch();
        }
    });
}

fn trainer(ui: &mut egui::Ui, doc: &Gen2Doc) {
    let save = &doc.save;
    theme::card(ui, &save.player_name(), |ui| {
        let t = save.play_time();
        ui.horizontal_wrapped(|ui| {
            ui.weak("ID");
            ui.label(format!("{:05}", save.player_id()));
            ui.weak("  Money");
            ui.label(format!("${}", save.money()));
            ui.weak("  Played");
            ui.label(format!("{}:{:02}", t.hours, t.minutes));
            ui.weak("  Pokédex");
            ui.label(format!("{} / {SPECIES_COUNT}", save.dex_counts().0));
        });
        for (region, range) in [("Johto", 0..8), ("Kanto", 8..16)] {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.weak(region);
                for i in range {
                    let name = BADGE_NAMES[i];
                    if save.badge(i) {
                        theme::chip(ui, name, theme::accent_fill(ui));
                    } else {
                        theme::chip_off(ui, name)
                            .on_hover_text(format!("{name} Badge: not obtained yet"));
                    }
                }
            });
        }
    });
}

fn party(ui: &mut egui::Ui, doc: &Gen2Doc) {
    theme::card(ui, "Party", |ui| {
        if doc.save.party_len() == 0 {
            ui.weak("No Pokémon yet. Add one on the Pokémon screen.");
        }
        for i in 0..doc.save.party_len() {
            let Some(mon) = doc.save.mon(Slot::Party(i)) else {
                continue;
            };
            if i > 0 {
                ui.separator();
            }
            ui.horizontal_wrapped(|ui| {
                ui.strong(mon.nickname());
                if mon.is_egg() {
                    ui.weak(format!("{} inside", mon.species_name()));
                    return;
                }
                ui.label(format!(
                    "Lv.{} {}",
                    mon.level(),
                    widgets::gender_mark(mon.gender())
                ));
                ui.weak(widgets::species_label(mon.species()));
                let (type1, type2) = mon.types();
                widgets::type_chip(ui, type1);
                if type2 != type1 {
                    widgets::type_chip(ui, type2);
                }
                if mon.is_shiny() {
                    theme::chip(ui, "★ Shiny", theme::accent_fill(ui));
                }
            });
            if !mon.is_egg() {
                ui.horizontal_wrapped(|ui| {
                    let (hp, max) = (mon.hp(), mon.stats().max_hp);
                    let fraction = f32::from(hp) / f32::from(max.max(1));
                    theme::bar(ui, 140.0, fraction, theme::hp_color(fraction));
                    ui.weak(format!("{hp} / {max} HP"));
                    if mon.item() != 0 {
                        ui.weak(format!("· {}", widgets::item_label(mon.item())));
                    }
                });
            }
        }
    });
}
