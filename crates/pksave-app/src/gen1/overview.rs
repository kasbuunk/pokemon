//! The Gen 1 part of the overview: the trainer and the party.

use pksave::gen1::pokemon::{MonView, PartyMon};
use pksave::gen1::trainer::Badge;

use super::Gen1Doc;
use crate::gen1::widgets;
use crate::theme;

const BADGE_NAMES: [&str; 8] = [
    "Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth",
];

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen1Doc) {
    trainer(ui, doc);
    party(ui, doc);
}

fn trainer(ui: &mut egui::Ui, doc: &Gen1Doc) {
    theme::card(ui, &doc.save.player_name(), |ui| {
        let t = doc.save.play_time();
        ui.horizontal_wrapped(|ui| {
            ui.weak("ID");
            ui.label(format!("{:05}", doc.save.player_id()));
            ui.weak("  Money");
            ui.label(format!("${}", doc.save.money_lossy()));
            ui.weak("  Played");
            ui.label(format!(
                "{}:{:02}{}",
                t.hours,
                t.minutes,
                if t.maxed { " (maxed)" } else { "" }
            ));
            ui.weak("  Pokédex");
            ui.label(format!("{} / 151", doc.save.owned_count()));
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (badge, name) in Badge::ALL.into_iter().zip(BADGE_NAMES) {
                if doc.save.has_badge(badge) {
                    theme::chip(ui, name, theme::accent_fill(ui));
                } else {
                    theme::chip_off(ui, name)
                        .on_hover_text(format!("{name} Badge: not obtained yet"));
                }
            }
        });
    });
}

fn party(ui: &mut egui::Ui, doc: &Gen1Doc) {
    let party = doc.save.party();
    theme::card(ui, "Party", |ui| {
        if party.is_empty() {
            ui.weak("No Pokémon yet. Add one on the Pokémon screen.");
        }
        for i in 0..party.len() {
            let mon = party.mon(i);
            if i > 0 {
                ui.separator();
            }
            ui.horizontal_wrapped(|ui| {
                ui.strong(party.nickname(i));
                ui.label(format!("Lv.{}", mon.level()));
                ui.weak(widgets::species_label(mon.species()));
                let (type1, type2) = mon.types();
                widgets::type_chip(ui, type1);
                if type2 != type1 {
                    widgets::type_chip(ui, type2);
                }
            });
            ui.horizontal(|ui| {
                let (hp, max) = (mon.current_hp(), mon.max_hp());
                let fraction = f32::from(hp) / f32::from(max.max(1));
                theme::bar(ui, 140.0, fraction, theme::hp_color(fraction));
                ui.weak(format!("{hp} / {max} HP"));
            });
        }
    });
}
