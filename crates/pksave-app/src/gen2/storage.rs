//! Gen 2 behind the shared [storage screen](crate::storage), and the
//! editor of one Pokémon.

use pksave::gen2::data::LANDMARK_NAMES;
use pksave::gen2::mon::{is_mail, Dvs, Gender, Mon, Pokerus, Stats, UNOWN};
use pksave::gen2::offsets::{BOX_CAPACITY, NUM_BOXES, PARTY_CAPACITY};
use pksave::gen2::save::{SaveFile, Version};
use pksave::gen2::storage::Slot;
use pksave::gen2::text;
use pksave::Diagnostic;

use super::{widgets, Gen2Doc};
use crate::storage::slots::{SlotId, SlotInfo};
use crate::storage::transfer::DropAction;
use crate::storage::{Slots, Storage};
use crate::theme;

const _: () = assert!(PARTY_CAPACITY == crate::storage::PARTY_CAPACITY);
const _: () = assert!(BOX_CAPACITY == crate::storage::BOX_CAPACITY);

const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The core's name for a slot of the shared screen.
fn slot_of(id: SlotId) -> Slot {
    match id {
        SlotId::Party(i) => Slot::Party(i),
        SlotId::Box { box_n, index } => Slot::Box(box_n, index),
        SlotId::Daycare(k) => Slot::DayCare(k),
    }
}

fn id_of(slot: Slot) -> SlotId {
    match slot {
        Slot::Party(i) => SlotId::Party(i),
        Slot::Box(box_n, index) => SlotId::Box { box_n, index },
        Slot::DayCare(k) => SlotId::Daycare(k),
    }
}

impl Slots for SaveFile {
    fn num_boxes(&self) -> usize {
        NUM_BOXES
    }

    fn party_len(&self) -> usize {
        SaveFile::party_len(self)
    }

    fn box_len(&self, n: usize) -> usize {
        SaveFile::box_len(self, n)
    }

    fn current_box(&self) -> usize {
        SaveFile::current_box(self)
    }

    fn daycare_places(&self) -> usize {
        2
    }

    fn daycare_occupied(&self, k: usize) -> bool {
        self.has_mon(Slot::DayCare(k))
    }

    fn party_only(&self, i: usize, daycare: bool) -> Option<&'static str> {
        let mon = self.mon(Slot::Party(i))?;
        if is_mail(mon.item()) {
            Some("It holds mail; take that off first")
        } else if daycare && mon.is_egg() {
            Some("The Day-Care does not take eggs")
        } else {
            None
        }
    }
}

impl Storage for Gen2Doc {
    fn slots(&self) -> &dyn Slots {
        &self.save
    }

    fn slot_info(&self, slot: SlotId) -> Option<SlotInfo> {
        let mon = self.save.mon(slot_of(slot))?;
        let types = mon.types();
        let mut marks = String::new();
        if mon.is_egg() {
            marks.push_str("Egg: ");
        } else {
            marks.push_str(widgets::gender_mark(mon.gender()));
            if mon.is_shiny() {
                marks.push('★');
            }
            if !marks.is_empty() {
                marks.push(' ');
            }
        }
        let from_exp = mon.level_from_exp();
        Some(SlotInfo {
            nickname: mon.nickname(),
            species: widgets::species_name(mon.species()),
            types: (widgets::type_label(types.0), widgets::type_label(types.1)),
            marks,
            level: mon.level(),
            level_from_exp: (from_exp != mon.level()).then_some(from_exp),
        })
    }

    fn box_name(&self, n: usize) -> String {
        let name = self.save.box_name(n);
        if name.trim().is_empty() {
            format!("Box {}", n + 1)
        } else {
            name
        }
    }

    fn daycare_name(&self, k: usize) -> &'static str {
        if k == 0 {
            "Day-Care man"
        } else {
            "Day-Care lady"
        }
    }

    fn current_box_note(&self) -> &'static str {
        "The PC is set to this box: a Pokémon you catch goes here."
    }

    fn default_species(&self) -> u8 {
        152 // Chikorita
    }

    fn species_combo(&self, ui: &mut egui::Ui, current: u8) -> Option<u8> {
        widgets::species_combo(ui, "add_species", current)
    }

    fn add_hint(&self) -> &'static str {
        "Add at level 5 with average DVs, knowing Pound. Set its moves in the editor"
    }

    fn notes(&mut self, ui: &mut egui::Ui, _tab: usize, _diagnostics: &[Diagnostic]) -> bool {
        if self.save.day_care_has_egg() {
            ui.weak("The Day-Care man has an egg for you.");
        }
        false
    }

    fn box_tools(&mut self, ui: &mut egui::Ui, tab: usize) -> bool {
        let mut touched = false;
        ui.horizontal_wrapped(|ui| {
            ui.weak("Name");
            let name = self.save.box_name(tab);
            if let Some(name) = widgets::name_edit(ui, ("box_name", tab), &name, 8) {
                touched |= self.save.set_box_name(tab, &name).is_ok();
            }
            if tab != self.save.current_box()
                && ui
                    .button("Use this box")
                    .on_hover_text("Set the PC to this box, so that new Pokémon go here")
                    .clicked()
            {
                self.save.set_current_box(tab);
                touched = true;
            }
        });
        touched
    }

    fn detail(&mut self, ui: &mut egui::Ui, slot: SlotId) -> bool {
        let slot = slot_of(slot);
        let Some(mon) = self.save.mon(slot) else {
            return false;
        };
        let mut edited = mon.clone();
        editor(ui, &mut edited, slot, self.save.version());
        edited != mon && self.save.set_mon(slot, &edited).is_ok()
    }

    fn perform(&mut self, action: DropAction) -> Result<Option<SlotId>, String> {
        let save = &mut self.save;
        let (party, boxed) = (Slot::Party, Slot::Box);
        let moved = match action {
            DropAction::NoOp => return Ok(None),
            DropAction::PartyReorder(i, j) => save.swap(party(i), party(j)).map(|()| party(j)),
            DropAction::BoxReorder(n, i, j) => {
                save.swap(boxed(n, i), boxed(n, j)).map(|()| boxed(n, j))
            }
            DropAction::SwapPartyBox {
                party: p,
                box_n,
                box_i,
            } => save.swap(party(p), boxed(box_n, box_i)).map(|()| party(p)),
            DropAction::Deposit { party: p, box_n } => save.move_to_box(party(p), box_n),
            DropAction::Withdraw { box_n, box_i } => save.move_to_party(boxed(box_n, box_i)),
            DropAction::MoveBoxToBox {
                from_box,
                from_i,
                to_box,
            } => save.move_to_box(boxed(from_box, from_i), to_box),
            DropAction::DepositDaycare(p, k) => save.move_to_day_care(party(p), k),
            DropAction::TakeDaycare(k) => save.move_to_party(Slot::DayCare(k)),
        };
        moved
            .map(|slot| Some(id_of(slot)))
            .map_err(|e| format!("Could not move the Pokémon: {e}"))
    }

    fn delete(&mut self, slot: SlotId) -> bool {
        self.save.remove(slot_of(slot)).is_some()
    }

    fn add(&mut self, species: u8, box_n: Option<usize>) -> Option<SlotId> {
        let name = self.save.player_name();
        let name = if text::encode(&name, pksave::gen2::offsets::NAME_LEN).is_ok() {
            name
        } else {
            "TRAINER".to_owned()
        };
        let mon = Mon::new(species, 5, &name, self.save.player_id());
        let added = match box_n {
            None => self.save.add_to_party(&mon),
            Some(n) => self.save.add_to_box(n, &mon),
        };
        added.ok().map(id_of)
    }

    fn finish(&mut self, _touched_boxes: &[usize]) {
        self.touch();
    }
}

/// All fields of a Pokémon. `slot` decides what exists there: only the
/// party stores HP and status, and only the party can hold mail or eggs.
fn editor(ui: &mut egui::Ui, mon: &mut Mon, slot: Slot, version: Version) {
    let in_party = matches!(slot, Slot::Party(_));
    identity(ui, mon, slot);
    if !mon.is_egg() {
        looks(ui, mon);
    }
    condition(ui, mon, in_party);
    theme::card(ui, "Moves", |ui| moves(ui, mon));
    theme::card(ui, "DVs", |ui| dvs(ui, mon));
    theme::card(ui, "Stat experience", |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut values = mon.stat_exp();
            let mut changed = false;
            for (label, value) in ["HP", "Atk", "Def", "Spd", "Spc"]
                .into_iter()
                .zip(&mut values)
            {
                ui.label(label);
                changed |= widgets::word_stepper(ui, value, 0..=u16::MAX);
            }
            if ui.button("Max").clicked() {
                values = [u16::MAX; 5];
                changed = true;
            }
            if changed {
                mon.set_stat_exp(values);
            }
        });
    });
    theme::card(ui, "Stats", |ui| stats(ui, mon, in_party));
    if version == Version::Crystal {
        theme::card(ui, "Caught", |ui| caught(ui, mon));
    }
}

fn identity(ui: &mut egui::Ui, mon: &mut Mon, slot: Slot) {
    theme::card(ui, &mon.nickname(), |ui| {
        egui::Grid::new("identity").num_columns(2).show(ui, |ui| {
            ui.label("Species");
            if let Some(species) = widgets::species_combo(ui, "species", mon.species()) {
                mon.set_species(species);
            }
            ui.end_row();
            ui.label("Nickname");
            if let Some(name) = widgets::name_edit(ui, ("nick", slot), &mon.nickname(), 10) {
                let _ = mon.set_nickname(&name);
            }
            ui.end_row();
            ui.label("Trainer");
            if let Some(name) = widgets::name_edit(ui, ("ot", slot), &mon.ot_name(), 10) {
                let _ = mon.set_ot_name(&name);
            }
            ui.end_row();
            // Its own row: next to the name it is too wide for a small window.
            ui.label("Trainer ID");
            let mut id = mon.ot_id();
            if widgets::word_stepper(ui, &mut id, 0..=u16::MAX) {
                mon.set_ot_id(id);
            }
            ui.end_row();
            ui.label("Holds");
            let in_party = matches!(slot, Slot::Party(_));
            let mut options = widgets::item_options(|id| in_party || !is_mail(id));
            options.insert(0, (0, widgets::item_label(0)));
            let held = widgets::item_label(mon.item());
            if let Some(id) = widgets::search_combo(ui, "held_item", &held, &options) {
                mon.set_item(id as u8);
            }
            ui.end_row();
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Level");
            let mut level = mon.level();
            if widgets::byte_stepper(ui, &mut level, 1..=100) {
                mon.set_level(level);
            }
            ui.label("Exp");
            let mut exp = mon.exp();
            let range = 0..=mon.max_exp().max(exp);
            if ui
                .add(egui::DragValue::new(&mut exp).range(range).speed(100))
                .changed()
            {
                mon.set_exp(exp);
            }
        });
        let from_exp = mon.level_from_exp();
        if from_exp != mon.level() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    format!("⚠ Its experience is worth level {from_exp}; the game goes by that."),
                );
                if ui.button(format!("Set level {from_exp}")).clicked() {
                    mon.set_exp(mon.exp());
                }
            });
        }
        if !matches!(slot, Slot::DayCare(_)) {
            let mut egg = mon.is_egg();
            if ui
                .checkbox(&mut egg, "Egg")
                .on_hover_text(
                    "An egg shows neither species nor stats in the game until it hatches",
                )
                .changed()
            {
                mon.set_egg(egg);
            }
        }
    });
}

/// What follows from the DVs and is easier picked than calculated.
fn looks(ui: &mut egui::Ui, mon: &mut Mon) {
    theme::card(ui, "Appearance", |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut shiny = mon.is_shiny();
            if ui
                .checkbox(&mut shiny, "Shiny")
                .on_hover_text("Follows from the DVs, so this changes them")
                .changed()
            {
                mon.set_shiny(shiny);
            }
            ui.separator();
            let gender = mon.gender();
            if mon.can_change_gender() {
                for (value, label) in [(Gender::Male, "♂ Male"), (Gender::Female, "♀ Female")] {
                    if ui
                        .radio(gender == value, label)
                        .on_hover_text("Follows from the Attack DV, so this changes it")
                        .clicked()
                        && gender != value
                    {
                        mon.set_gender(value);
                    }
                }
            } else {
                ui.weak(match gender {
                    Gender::Male => "Always male",
                    Gender::Female => "Always female",
                    Gender::Genderless => "No gender",
                });
            }
            if mon.species() == UNOWN {
                ui.separator();
                ui.label("Letter");
                let options: Vec<(u8, &str)> = (0..26)
                    .map(|i| (i, &LETTERS[usize::from(i)..][..1]))
                    .collect();
                if let Some(letter) = widgets::choice(ui, "letter", mon.unown_letter(), &options) {
                    mon.set_unown_letter(letter);
                }
            }
        });
        let (type1, type2) = mon.types();
        ui.horizontal_wrapped(|ui| {
            widgets::type_chip(ui, type1);
            if type2 != type1 {
                widgets::type_chip(ui, type2);
            }
            let (hidden, power) = mon.hidden_power();
            ui.weak("Hidden Power");
            widgets::type_chip(ui, hidden);
            ui.weak(format!("power {power}"));
        });
    });
}

fn condition(ui: &mut egui::Ui, mon: &mut Mon, in_party: bool) {
    theme::card(ui, "Condition", |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut value = mon.happiness();
            if mon.is_egg() {
                ui.label("Egg cycles left");
                if widgets::byte_stepper(ui, &mut value, 1..=255) {
                    mon.set_happiness(value);
                }
                ui.weak("of about 256 steps each");
                return;
            }
            ui.label("Happiness");
            if widgets::byte_stepper(ui, &mut value, 0..=255) {
                mon.set_happiness(value);
            }
            if ui.button("Max").clicked() {
                mon.set_happiness(255);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Pokérus");
            let current = mon.pokerus();
            let kind = match current {
                Pokerus::None => 0,
                Pokerus::Active(_) => 1,
                Pokerus::Cured => 2,
            };
            let kinds = [(0, "Never had it"), (1, "Infected"), (2, "Cured")];
            if let Some(kind) = widgets::choice(ui, "pokerus", kind, &kinds) {
                mon.set_pokerus(match kind {
                    0 => Pokerus::None,
                    1 => Pokerus::Active(4),
                    _ => Pokerus::Cured,
                });
            } else if let Pokerus::Active(mut days) = current {
                if widgets::byte_stepper(ui, &mut days, 1..=15) {
                    mon.set_pokerus(Pokerus::Active(days));
                }
                ui.label("days left");
            }
        });
        if !in_party || mon.is_egg() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("HP");
            let mut hp = mon.hp();
            let max = mon.stats().max_hp;
            let limit = max.max(hp);
            if widgets::word_stepper(ui, &mut hp, 0..=limit) {
                mon.set_hp(hp);
            }
            ui.weak(format!("/ {max}"));
            ui.label("Status");
            let status = match mon.status() {
                s if s & 7 != 0 => 1,
                s => s & 0x78,
            };
            let options = [
                (0, "OK"),
                (1, "Asleep"),
                (0x08, "Poisoned"),
                (0x10, "Burned"),
                (0x20, "Frozen"),
                (0x40, "Paralyzed"),
            ];
            if let Some(status) = widgets::choice(ui, "status", status, &options) {
                // Asleep for three turns.
                mon.set_status(if status == 1 { 3 } else { status });
            }
            if ui.button("Heal").clicked() {
                mon.heal();
            }
        });
    });
}

fn moves(ui: &mut egui::Ui, mon: &mut Mon) {
    let options = widgets::move_options();
    for i in 0..4 {
        let id = mon.moves()[i];
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("{}.", i + 1));
            if let Some(id) =
                widgets::search_combo(ui, ("move", i), &widgets::move_label(id), &options)
            {
                mon.set_move(i, id as u8);
            }
            if id == 0 {
                return;
            }
            let (mut pp, mut ups) = mon.pp(i);
            let max = mon.max_pp(i);
            ui.label("PP");
            let limit = max.max(pp);
            if widgets::byte_stepper(ui, &mut pp, 0..=limit) {
                mon.set_pp(i, pp);
            }
            ui.weak(format!("/ {max}"));
            ui.label("PP Up");
            if widgets::byte_stepper(ui, &mut ups, 0..=3) {
                mon.set_pp_ups(i, ups);
            }
        });
    }
}

fn dvs(ui: &mut egui::Ui, mon: &mut Mon) {
    let mut dvs = mon.dvs();
    let mut changed = false;
    egui::Grid::new("dvs").num_columns(2).show(ui, |ui| {
        for (label, dv) in [
            ("Attack", &mut dvs.attack),
            ("Defense", &mut dvs.defense),
            ("Speed", &mut dvs.speed),
            ("Special", &mut dvs.special),
        ] {
            ui.label(label);
            changed |= ui.add(egui::Slider::new(dv, 0..=15)).changed();
            ui.end_row();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.weak(format!("HP DV (follows from these): {}", dvs.hp_dv()));
        if ui.button("All 15").clicked() {
            dvs = Dvs {
                attack: 15,
                defense: 15,
                speed: 15,
                special: 15,
            };
            changed = true;
        }
    });
    if changed {
        mon.set_dvs(dvs);
    }
}

fn stats(ui: &mut egui::Ui, mon: &mut Mon, in_party: bool) {
    let show = |ui: &mut egui::Ui, s: Stats| {
        ui.horizontal_wrapped(|ui| {
            for (label, value) in [
                ("HP", s.max_hp),
                ("Atk", s.attack),
                ("Def", s.defense),
                ("Spd", s.speed),
                ("Sp.Atk", s.sp_attack),
                ("Sp.Def", s.sp_defense),
            ] {
                ui.weak(label);
                ui.label(value.to_string());
            }
        });
    };
    show(ui, mon.stats());
    if !in_party {
        ui.weak("The game works these out when you take it out.");
    } else if mon.stats() != mon.expected_stats() {
        // Normal: stat experience only counts at the next level.
        ui.weak("After the next level-up or a visit to the PC:");
        show(ui, mon.expected_stats());
        if ui.button("Recalculate now").clicked() {
            mon.recalculate();
        }
    }
}

fn caught(ui: &mut egui::Ui, mon: &mut Mon) {
    let mut data = mon.caught();
    let before = data;
    ui.horizontal_wrapped(|ui| {
        let options: Vec<(u16, String)> = (0u16..)
            .zip(LANDMARK_NAMES)
            .map(|(id, name)| (id, landmark(id as u8, name)))
            .collect();
        let name = LANDMARK_NAMES.get(usize::from(data.landmark));
        let label = landmark(data.landmark, name.unwrap_or(&""));
        if let Some(id) = widgets::search_combo(ui, "landmark", &label, &options) {
            data.landmark = id as u8;
        }
        ui.label("at level");
        widgets::byte_stepper(ui, &mut data.level, 0..=63);
        let times = [(0, "unknown"), (1, "morning"), (2, "day"), (3, "night")];
        if let Some(time) = widgets::choice(ui, "caught_time", data.time, &times) {
            data.time = time;
        }
        ui.checkbox(&mut data.trainer_female, "by a girl");
    });
    if data != before {
        mon.set_caught(data);
    }
}

fn landmark(id: u8, name: &str) -> String {
    match (id, name) {
        (0, _) => "Unknown place".to_owned(),
        (0x7F, _) => "In a trade".to_owned(),
        (0x7E, _) => "At an event".to_owned(),
        (_, "") => format!("Place {id}"),
        _ => widgets::humanize(name),
    }
}

#[cfg(test)]
mod tests {
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    use super::*;
    use crate::storage::StorageState;

    fn harness(doc: Gen2Doc) -> Harness<'static, (Gen2Doc, StorageState)> {
        harness_sized(doc, egui::vec2(1200.0, 1400.0))
    }

    fn harness_sized(doc: Gen2Doc, size: egui::Vec2) -> Harness<'static, (Gen2Doc, StorageState)> {
        Harness::builder()
            .with_size(size)
            // TODO: name the pickers and steppers, as on the Gen 1 screens.
            .with_accessibility_check(false)
            .build_ui_state(
                |ui, state: &mut (Gen2Doc, StorageState)| {
                    crate::storage::ui(ui, &mut state.0, &mut state.1, &[]);
                },
                (doc, StorageState::default()),
            )
    }

    fn blank() -> Gen2Doc {
        Gen2Doc::new(SaveFile::new_empty(Version::Crystal))
    }

    #[test]
    fn add_make_shiny_and_store() {
        let mut harness = harness(blank());
        harness.get_by_label("✚ party").click();
        harness.run();
        harness.get_by_label("Shiny").click();
        harness.run();
        let mon = |h: &Harness<'_, (Gen2Doc, StorageState)>, slot| h.state().0.save.mon(slot);
        assert!(mon(&harness, Slot::Party(0)).is_some_and(|m| m.is_shiny()));

        harness.get_by_label("Move ➡ day-care lady").click();
        harness.run();
        assert_eq!(harness.state().1.selected, Some(SlotId::Daycare(1)));
        harness.get_by_label("Take ➡ party").click();
        harness.run();
        harness.get_by_label("Deposit ➡ this box").click();
        harness.run();
        assert!(mon(&harness, Slot::Box(0, 0)).is_some_and(|m| m.is_shiny()));
        assert_eq!(harness.state().0.save.party_len(), 0);
    }

    #[test]
    fn a_small_window_shows_boxes_and_editor_side_by_side() {
        for width in [640.0, 680.0, 1024.0] {
            let mut harness = harness_sized(blank(), egui::vec2(width, 520.0));
            harness.get_by_label("✚ party").click();
            harness.run();
            harness.run();
            let grid = harness.get_by_label("Empty box 1 slot 4").rect();
            let editor = harness.get_by_label("Nickname").rect();
            assert!(
                grid.right() < editor.left(),
                "{width}: the grid ends at {}, the editor starts at {}",
                grid.right(),
                editor.left()
            );
        }
    }

    #[test]
    fn mail_and_eggs_stay_where_the_game_keeps_them() {
        use crate::storage::transfer::{validate_drop, DropError, DropTarget};

        let mut doc = blank();
        let mut mail = Mon::new(1, 5, "KAY", 1);
        mail.set_item(0x9E);
        let mut egg = Mon::new(1, 5, "KAY", 1);
        egg.set_egg(true);
        for mon in [mail, egg] {
            doc.save.add_to_party(&mon).expect("room");
        }
        let to_box = DropTarget::BoxTab(3);
        let to_day_care = DropTarget::Slot(SlotId::Daycare(0));
        let check = |i, to| validate_drop(&doc.save, SlotId::Party(i), to);
        assert!(matches!(check(0, to_box), Err(DropError::PartyOnly(_))));
        assert!(check(1, to_box).is_ok());
        assert!(matches!(
            check(1, to_day_care),
            Err(DropError::PartyOnly(_))
        ));
    }
}
