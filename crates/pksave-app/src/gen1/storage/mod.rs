//! Gen 1 behind the shared [storage screen](crate::storage).

pub mod detail;
pub mod editor;
pub mod transfer;
#[cfg(test)]
mod widget_tests;

use pksave::gen1::offsets;
use pksave::gen1::pokemon::{MonView, PartyMon};
use pksave::gen1::save::SaveFile;
use pksave::Diagnostic;

use crate::gen1::widgets;
use crate::gen1::Gen1Doc;
use crate::storage::slots::{SlotId, SlotInfo};
use crate::storage::transfer::DropAction;
pub use crate::storage::{ui, StorageState};
use crate::storage::{Slots, Storage};

const _: () = assert!(offsets::PARTY_CAPACITY == crate::storage::PARTY_CAPACITY);
const _: () = assert!(offsets::MONS_PER_BOX == crate::storage::BOX_CAPACITY);

impl Slots for SaveFile {
    fn num_boxes(&self) -> usize {
        offsets::NUM_BOXES
    }

    fn party_len(&self) -> usize {
        self.party().len()
    }

    fn box_len(&self, n: usize) -> usize {
        self.box_(n).len()
    }

    fn current_box(&self) -> usize {
        usize::from(self.current_box_number())
    }

    fn daycare_places(&self) -> usize {
        1
    }

    fn daycare_occupied(&self, _k: usize) -> bool {
        self.daycare().is_some()
    }
}

impl Storage for Gen1Doc {
    fn slots(&self) -> &dyn Slots {
        &self.save
    }

    fn slot_info(&self, slot: SlotId) -> Option<SlotInfo> {
        slot_info(self, slot)
    }

    fn current_box_note(&self) -> &'static str {
        "This is the current box: edits go to the live working copy, exactly as the game \
         reads it."
    }

    fn default_species(&self) -> u8 {
        0x99 // Bulbasaur
    }

    fn species_combo(&self, ui: &mut egui::Ui, current: u8) -> Option<u8> {
        widgets::species_combo(ui, "add_species", current)
    }

    fn add_hint(&self) -> &'static str {
        "Add at level 5 with zero DVs and no moves — set moves in the editor"
    }

    fn notes(&mut self, ui: &mut egui::Ui, tab: usize, diagnostics: &[Diagnostic]) -> bool {
        notes(self, ui, tab, diagnostics)
    }

    fn detail(&mut self, ui: &mut egui::Ui, slot: SlotId) -> bool {
        detail::ui(ui, self, slot)
    }

    fn perform(&mut self, action: DropAction) -> Result<Option<SlotId>, String> {
        transfer::perform_drop(&mut self.save, action)
    }

    fn delete(&mut self, slot: SlotId) -> bool {
        if self.slot_info(slot).is_none() {
            return false;
        }
        match slot {
            SlotId::Party(i) => self.save.party_mut().remove(i),
            SlotId::Box { box_n, index } => self.save.box_mut(box_n).remove(index),
            SlotId::Daycare(_) => {
                let _ = self.save.set_daycare(None);
            }
        }
        true
    }

    fn add(&mut self, species: u8, box_n: Option<usize>) -> Option<SlotId> {
        match box_n {
            None => detail::add_mon_to_party(self, species)
                .then(|| SlotId::Party(self.save.party().len().saturating_sub(1))),
            Some(box_n) => detail::add_mon_to_box(self, species, box_n).then(|| SlotId::Box {
                box_n,
                index: self.save.box_(box_n).len().saturating_sub(1),
            }),
        }
    }

    fn finish(&mut self, touched_boxes: &[usize]) {
        // An edit of the current box changed the live working copy: flush
        // it to its bank slot right away (as an in-game box switch would),
        // so the app never raises W-BOX-STALE about its own action. Files
        // that were already stale on load keep their warning (and the
        // manual sync button) until this box is edited or synced.
        if touched_boxes.iter().any(|&n| self.save.box_is_live(n)) {
            self.save.sync_current_box_to_bank();
        }
        self.touch();
    }
}

/// Warnings about the state of the boxes.
fn notes(doc: &mut Gen1Doc, ui: &mut egui::Ui, tab: usize, diagnostics: &[Diagnostic]) -> bool {
    let mut touched = false;
    if !doc.save.boxes_initialized() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ Boxes-initialized flag is clear: the game will wipe all boxes on load \
             (see W-BOX-INIT in Overview).",
        );
    }
    if doc.save.box_is_live(tab) && diagnostics.iter().any(|d| d.code == "W-BOX-STALE") {
        ui.horizontal(|ui| {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "⚠ The bank copy of the current box is stale (differs from the working copy).",
            );
            if ui
                .button("Sync working copy ➡ bank")
                .on_hover_text(
                    "Copy the live working copy into its bank slot, as a box switch does",
                )
                .clicked()
            {
                doc.save.sync_current_box_to_bank();
                touched = true;
            }
        });
    }
    touched
}

/// Copy a slot's display info out of the save.
fn slot_info(doc: &Gen1Doc, slot: SlotId) -> Option<SlotInfo> {
    let (nickname, species, types, level, exp_level) = match slot {
        SlotId::Party(i) => {
            let party = doc.save.party();
            if i >= party.len() {
                return None;
            }
            let mon = party.mon(i);
            (
                party.nickname(i),
                mon.species(),
                mon.types(),
                mon.level(),
                mon.level_from_exp(),
            )
        }
        SlotId::Box { box_n, index } => {
            let view = doc.save.box_(box_n);
            if index >= view.len() {
                return None;
            }
            let mon = view.mon(index);
            (
                view.nickname(index),
                mon.species(),
                mon.types(),
                mon.box_level(),
                mon.level_from_exp(),
            )
        }
        SlotId::Daycare(_) => {
            let view = doc.save.daycare()?;
            let mon = view.mon();
            (
                view.nickname(),
                mon.species(),
                mon.types(),
                mon.box_level(),
                mon.level_from_exp(),
            )
        }
    };
    Some(SlotInfo {
        nickname,
        species: widgets::species_name(species),
        types: (widgets::type_label(types.0), widgets::type_label(types.1)),
        marks: String::new(),
        level,
        level_from_exp: (exp_level != level).then_some(exp_level),
    })
}

#[cfg(test)]
mod layout_tests {
    //! Headless layout regressions (issue #38): the detail panel must
    //! never squeeze the center column below a working grid width.

    use pksave::gen1::save::GameVariant;

    use super::*;
    use crate::storage::{CENTER_MIN_WIDTH, DETAIL_DEFAULT_WIDTH, DETAIL_MIN_WIDTH};

    struct Layout {
        /// `available_width()` handed to the screen by its parent.
        avail: f32,
        /// Width of the side-by-side detail panel; `None` when stacked.
        side_panel_w: Option<f32>,
    }

    /// Render the storage screen for a few frames at the given viewport
    /// size in a headless egui context and report the resulting layout.
    fn layout_at(size: egui::Vec2) -> Layout {
        let ctx = egui::Context::default();
        let mut doc = Gen1Doc::new_empty(GameVariant::RedBlue);
        let mut state = StorageState::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut avail = 0.0;
        for _ in 0..3 {
            let mut output = ctx.run_ui(input.clone(), |ui| {
                avail = ui.available_width();
                super::widget_tests::remember_host(ui);
                super::ui(ui, &mut doc, &mut state, &[]);
            });
            output.textures_delta.clear(); // nothing is painted
        }
        let panel = super::widget_tests::panel_state(&ctx, "storage_detail");
        Layout {
            avail,
            side_panel_w: panel.map(|s| s.outer_rect.width()),
        }
    }

    /// Next to the detail panel, the center column keeps a usable width.
    fn assert_center_keeps_width(layout: &Layout, size: egui::Vec2) {
        let w = layout.side_panel_w.expect("side-by-side");
        let center = layout.avail - w;
        assert!(
            center >= CENTER_MIN_WIDTH - 0.5,
            "detail panel ({w}px) squeezes the center to {center}px at {size:?}"
        );
    }

    #[test]
    fn wide_viewport_keeps_default_panel_width() {
        let layout = layout_at(egui::vec2(1100.0, 740.0));
        let w = layout.side_panel_w.expect("side-by-side at 1100pt");
        assert!(
            (w - DETAIL_DEFAULT_WIDTH).abs() < 1.0,
            "default width regressed: {w}"
        );
        assert_center_keeps_width(&layout, egui::vec2(1100.0, 740.0));
    }

    #[test]
    fn narrow_640x400_keeps_grid_width() {
        // The issue #38 repro: at 640×400 the panel's old fixed 460pt
        // default collapsed the grid to a ~20pt sliver.
        let layout = layout_at(egui::vec2(640.0, 400.0));
        assert_center_keeps_width(&layout, egui::vec2(640.0, 400.0));
    }

    #[test]
    fn very_narrow_viewport_stacks_the_detail() {
        let layout = layout_at(egui::vec2(500.0, 400.0));
        assert!(
            layout.side_panel_w.is_none(),
            "expected the stacked layout below {}pt",
            CENTER_MIN_WIDTH + DETAIL_MIN_WIDTH
        );
    }
}
