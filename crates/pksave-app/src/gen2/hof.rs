//! Hall of Fame screen: the last thirty winning teams.

use pksave::gen2::hof::HofMon;
use pksave::gen2::mon::Mon;
use pksave::gen2::offsets::{HOF_TEAMS, PARTY_CAPACITY};

use super::{widgets, Gen2Doc};
use crate::theme;

#[derive(Default)]
pub struct HofState {
    team: usize,
    confirm_remove: bool,
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut HofState) {
    egui::ScrollArea::vertical()
        .id_salt("hof_screen")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::limit_width(ui);
            theme::title(
                ui,
                "Hall of Fame",
                "The teams you beat the Champion with, newest first.",
            );
            let mut touched = false;
            theme::card(ui, "", |ui| touched = body(ui, doc, state));
            if touched {
                doc.touch();
            }
        });
}

fn body(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut HofState) -> bool {
    let mut touched = false;
    ui.horizontal_wrapped(|ui| {
        ui.label("Times entered:");
        let mut count = doc.save.hof_count();
        if widgets::byte_stepper(ui, &mut count, 0..=255) {
            doc.save.set_hof_count(count);
            touched = true;
        }
        if ui
            .add_enabled(
                doc.save.party_len() > 0,
                egui::Button::new("Enter the party"),
            )
            .on_hover_text("Adds your current party as the newest team, as winning does")
            .clicked()
        {
            doc.save.enter_hall_of_fame();
            state.team = 0;
            touched = true;
        }
    });
    let stored = doc.save.hof_len();
    if stored == 0 {
        ui.weak("No teams yet.");
        return touched;
    }
    state.team = state.team.min(stored - 1);

    ui.horizontal_wrapped(|ui| {
        ui.label("Team");
        let mut shown = state.team + 1;
        if ui
            .add(egui::DragValue::new(&mut shown).range(1..=stored))
            .changed()
        {
            state.team = shown - 1;
            state.confirm_remove = false;
        }
        ui.weak(format!("of {stored} (at most {HOF_TEAMS})"));
        if !state.confirm_remove {
            if ui.button("Remove team").clicked() {
                state.confirm_remove = true;
            }
        } else {
            ui.colored_label(ui.visuals().warn_fg_color, "Remove this team?");
            if ui.button("Yes, remove").clicked() {
                doc.save.remove_hof_team(state.team);
                state.confirm_remove = false;
                touched = true;
            }
            if ui.button("Cancel").clicked() {
                state.confirm_remove = false;
            }
        }
    });
    if state.team >= doc.save.hof_len() {
        return touched;
    }
    ui.add_space(6.0);

    let before = doc.save.hof_team(state.team);
    let mut team = before.clone();
    ui.horizontal(|ui| {
        ui.label("Win number");
        widgets::byte_stepper(ui, &mut team.win, 1..=255);
    });
    let mut removed = None;
    for (i, mon) in team.mons.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("{}.", i + 1));
            if let Some(species) = widgets::species_combo(ui, ("hof", i), mon.species) {
                mon.species = species;
            }
            ui.label("Lv.");
            widgets::byte_stepper(ui, &mut mon.level, 1..=100);
            let salt = ("hof_nick", state.team, i);
            if let Some(name) = widgets::name_edit(ui, salt, &mon.nickname, 10) {
                mon.nickname = name;
            }
            if ui.small_button("🗑").on_hover_text("Remove").clicked() {
                removed = Some(i);
            }
        });
    }
    if let Some(i) = removed {
        team.mons.remove(i);
    }
    if team.mons.len() < PARTY_CAPACITY && ui.button("+ Add").clicked() {
        let mon = Mon::new(1, 50, "", doc.save.player_id());
        team.mons.push(HofMon {
            species: mon.species(),
            ot_id: mon.ot_id(),
            dvs: mon.dvs(),
            level: mon.level(),
            nickname: mon.nickname(),
        });
    }
    if team != before {
        touched |= doc.save.set_hof_team(state.team, &team).is_ok();
    }
    touched
}
