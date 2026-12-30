//! Trainer screen: names, money, Pokégear, options and play time.

use pksave::gen2::offsets::PLAYER_NAME_MAX;
use pksave::gen2::trainer::{Pokegear, TextSpeed, MAX_COINS, MAX_HOURS, MAX_MONEY};

use super::{widgets, Gen2Doc};
use crate::theme;

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc) {
    egui::ScrollArea::vertical()
        .id_salt("trainer_screen")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::limit_width(ui);
            theme::title(ui, "Trainer", "Who you are in the game, and its options.");
            let mut touched = false;
            theme::two_columns(ui, |ui, column| {
                if column == 0 {
                    touched |= identity(ui, doc);
                    touched |= play_time(ui, doc);
                } else {
                    touched |= gear(ui, doc);
                    touched |= options(ui, doc);
                }
            });
            if touched {
                doc.touch();
            }
        });
}

fn identity(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let save = &mut doc.save;
    let mut touched = false;
    theme::card(ui, "Identity", |ui| {
        egui::Grid::new("trainer_grid")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Player name");
                let name = save.player_name();
                if let Some(name) = widgets::name_edit(ui, "player_name", &name, PLAYER_NAME_MAX) {
                    touched |= save.set_player_name(&name).is_ok();
                }
                ui.end_row();

                if let Some(female) = save.player_female() {
                    ui.label("You are");
                    ui.horizontal(|ui| {
                        for (value, label) in [(false, "a boy"), (true, "a girl")] {
                            if ui.radio(female == value, label).clicked() && female != value {
                                save.set_player_female(value);
                                touched = true;
                            }
                        }
                    });
                    ui.end_row();
                }

                ui.label("Rival name");
                let name = save.rival_name();
                if let Some(name) = widgets::name_edit(ui, "rival_name", &name, PLAYER_NAME_MAX) {
                    touched |= save.set_rival_name(&name).is_ok();
                }
                ui.end_row();

                ui.label("Trainer ID");
                let mut id = save.player_id();
                if widgets::word_stepper(ui, &mut id, 0..=u16::MAX) {
                    save.set_player_id(id);
                    touched = true;
                }
                ui.end_row();

                ui.label("Money");
                if let Some(v) = widgets::bcd_editor(ui, save.money(), MAX_MONEY) {
                    save.set_money(v);
                    touched = true;
                }
                ui.end_row();

                ui.label("Saved by Mom");
                if let Some(v) = widgets::bcd_editor(ui, save.moms_money(), MAX_MONEY) {
                    save.set_moms_money(v);
                    touched = true;
                }
                ui.end_row();

                ui.label("Coins");
                let mut coins = save.coins();
                if widgets::word_stepper(ui, &mut coins, 0..=MAX_COINS) {
                    save.set_coins(coins);
                    touched = true;
                }
                ui.end_row();
            });
    });
    touched
}

fn gear(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let save = &mut doc.save;
    let mut touched = false;
    theme::card(ui, "Equipment", |ui| {
        let mut dex = save.has_pokedex();
        if ui.checkbox(&mut dex, "Pokédex").changed() {
            save.set_has_pokedex(dex);
            touched = true;
        }
        for (part, label) in [
            (Pokegear::Obtained, "Pokégear"),
            (Pokegear::MapCard, "Map card"),
            (Pokegear::PhoneCard, "Phone card"),
            (Pokegear::RadioCard, "Radio card"),
            (Pokegear::ExpnCard, "EXPN card (radio in Kanto)"),
        ] {
            let mut has = save.pokegear(part);
            if ui.checkbox(&mut has, label).changed() {
                save.set_pokegear(part, has);
                touched = true;
            }
        }
    });
    touched
}

fn options(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let save = &mut doc.save;
    let mut touched = false;
    theme::card(ui, "Options", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Text speed:");
            let current = save.text_speed();
            for (speed, label) in [
                (TextSpeed::Fast, "Fast"),
                (TextSpeed::Medium, "Medium"),
                (TextSpeed::Slow, "Slow"),
            ] {
                if ui.radio(current == Some(speed), label).clicked() && current != Some(speed) {
                    save.set_text_speed(speed);
                    touched = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Battle style:");
            let set = save.battle_style_set();
            for (value, label) in [(false, "Shift"), (true, "Set")] {
                if ui.radio(set == value, label).clicked() && set != value {
                    save.set_battle_style_set(value);
                    touched = true;
                }
            }
        });
        let mut scene = save.battle_scene();
        if ui.checkbox(&mut scene, "Battle animations").changed() {
            save.set_battle_scene(scene);
            touched = true;
        }
        let mut stereo = save.stereo();
        if ui.checkbox(&mut stereo, "Stereo sound").changed() {
            save.set_stereo(stereo);
            touched = true;
        }
        ui.horizontal(|ui| {
            ui.label("Text box frame:");
            let mut frame = save.frame() + 1;
            if widgets::byte_stepper(ui, &mut frame, 1..=8) {
                save.set_frame(frame - 1);
                touched = true;
            }
        });
    });
    touched
}

fn play_time(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let mut touched = false;
    theme::card(ui, "Play time", |ui| {
        let mut t = doc.save.play_time();
        ui.horizontal_wrapped(|ui| {
            ui.label("H");
            touched |= widgets::word_stepper(ui, &mut t.hours, 0..=MAX_HOURS);
            ui.label("M");
            touched |= widgets::byte_stepper(ui, &mut t.minutes, 0..=59);
            ui.label("S");
            touched |= widgets::byte_stepper(ui, &mut t.seconds, 0..=59);
        });
        if touched {
            doc.save.set_play_time(t);
        }
    });
    touched
}
