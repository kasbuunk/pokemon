//! Overview screen: player summary and party capsules. The app draws the
//! diagnostics table below it.

use pksave::gen1::pokemon::{MonView, PartyMon};
use pksave::gen1::trainer::Badge;

use super::Gen1Doc;
use crate::gen1::widgets;

const BADGE_NAMES: [&str; 8] = [
    "Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth",
];

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen1Doc) {
    ui.heading("Overview");
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.strong(doc.save.player_name());
        ui.label(format!("(ID {:05})", doc.save.player_id()));
        ui.separator();
        ui.label(format!("${}", doc.save.money_lossy()));
        ui.separator();
        let t = doc.save.play_time();
        ui.label(format!(
            "{}:{:02}:{:02} played{}",
            t.hours,
            t.minutes,
            t.seconds,
            if t.maxed { " (maxed)" } else { "" }
        ));
    });

    ui.horizontal(|ui| {
        ui.label("Badges:");
        for (badge, name) in Badge::ALL.into_iter().zip(BADGE_NAMES) {
            let has = doc.save.has_badge(badge);
            let text = if has {
                egui::RichText::new(name).strong()
            } else {
                egui::RichText::new(name).weak().strikethrough()
            };
            ui.label(text);
        }
    });

    ui.add_space(8.0);
    ui.group(|ui| {
        ui.strong("Party");
        let party = doc.save.party();
        if party.is_empty() {
            ui.weak("(empty)");
        }
        for i in 0..party.len() {
            let mon = party.mon(i);
            ui.horizontal(|ui| {
                ui.monospace(format!("{}.", i + 1));
                ui.label(party.nickname(i));
                ui.weak(widgets::species_label(mon.species()));
                ui.label(format!("Lv.{}", mon.level()));
                ui.weak(format!("{}/{} HP", mon.current_hp(), mon.max_hp()));
            });
        }
    });
}
