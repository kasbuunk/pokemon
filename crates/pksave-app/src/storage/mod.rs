//! The Pokémon storage screen of every generation: party strip and
//! daycare, box tabs, a full-height box grid and a resizable detail
//! panel. Pokémon move by drag-and-drop (party ⇄ box, box ⇄ box,
//! daycare), context menu or the action-row buttons; all three go through
//! the same rules in [`transfer`]. What is in the slots, and the detail
//! panel, comes from the generation through [`Storage`].

pub mod slots;
pub mod transfer;

use pksave::Diagnostic;

use slots::{Action, SlotId, SlotInfo};
use transfer::{DropAction, DropTarget};

/// Pokémon in a full party, in every generation so far.
pub const PARTY_CAPACITY: usize = 6;
/// Pokémon in a full box, likewise.
pub const BOX_CAPACITY: usize = 20;

/// Which slots a save has and which are taken.
pub trait Slots {
    fn num_boxes(&self) -> usize;
    fn party_len(&self) -> usize;
    fn box_len(&self, n: usize) -> usize;
    /// The box the game has open.
    fn current_box(&self) -> usize;
    fn daycare_places(&self) -> usize;
    fn daycare_occupied(&self, k: usize) -> bool;
    /// Why the game does not take party member `i` into a box or the
    /// daycare, if it does not.
    fn party_only(&self, _i: usize, _daycare: bool) -> Option<&'static str> {
        None
    }
}

/// A document whose Pokémon this screen can show and move.
pub trait Storage {
    fn slots(&self) -> &dyn Slots;
    /// What a slot's cell shows; `None` for an empty slot.
    fn slot_info(&self, slot: SlotId) -> Option<SlotInfo>;
    fn box_name(&self, n: usize) -> String {
        format!("Box {}", n + 1)
    }
    fn daycare_name(&self, _k: usize) -> &'static str {
        "Daycare"
    }
    /// What is special about the current box, for the user.
    fn current_box_note(&self) -> &'static str;
    /// The species offered first in the "add" row.
    fn default_species(&self) -> u8;
    /// Species picker; returns a newly picked one.
    fn species_combo(&self, ui: &mut egui::Ui, current: u8) -> Option<u8>;
    /// What a newly added Pokémon is like.
    fn add_hint(&self) -> &'static str;
    /// Warnings above the party. Returns whether anything changed.
    fn notes(&mut self, ui: &mut egui::Ui, tab: usize, diagnostics: &[Diagnostic]) -> bool;
    /// Controls for the viewed box. Returns whether anything changed.
    fn box_tools(&mut self, _ui: &mut egui::Ui, _tab: usize) -> bool {
        false
    }
    /// The editor of one slot. Returns whether anything changed.
    fn detail(&mut self, ui: &mut egui::Ui, slot: SlotId) -> bool;
    /// Apply a validated move. Returns where the Pokémon ended up, or
    /// what to tell the user.
    fn perform(&mut self, action: DropAction) -> Result<Option<SlotId>, String>;
    /// Remove a Pokémon. Returns whether there was one.
    fn delete(&mut self, slot: SlotId) -> bool;
    /// Add a new Pokémon to a box, or to the party.
    fn add(&mut self, species: u8, box_n: Option<usize>) -> Option<SlotId>;
    /// Called once after all edits of a frame, with the boxes written to.
    fn finish(&mut self, touched_boxes: &[usize]);
}

/// How long a refused-drop notice stays visible.
const NOTICE_SECONDS: f64 = 4.0;

/// The center column (party strip + box grid) never gets squeezed below
/// this by the detail panel; the panel's width range is derived from it
/// every frame, so window shrinking takes space from the panel first.
pub const CENTER_MIN_WIDTH: f32 = 380.0;
/// Below this the side-by-side detail panel stops being useful; when
/// even that doesn't fit next to [`CENTER_MIN_WIDTH`], the detail
/// stacks under the grid instead.
pub const DETAIL_MIN_WIDTH: f32 = 240.0;
/// Preferred detail-panel width when there is room for it.
pub const DETAIL_DEFAULT_WIDTH: f32 = 460.0;
/// Below this center-column height or width the chrome compacts (numbered
/// box tabs on one row, tighter grid floor) so the whole column — action
/// row included — fits the viewport without scrolling (issue #43).
const COMPACT_MAX_HEIGHT: f32 = 430.0;
const COMPACT_MAX_WIDTH: f32 = 480.0;
/// Below this width the party takes two rows, so names stay readable, if
/// the column is at least this high.
const TWO_ROW_PARTY_MAX_WIDTH: f32 = 620.0;
const TWO_ROW_PARTY_MIN_HEIGHT: f32 = 540.0;
/// Height of the box grid when the screen scrolls as one page.
const STACKED_GRID_HEIGHT: f32 = 250.0;

#[derive(Default)]
pub struct StorageState {
    pub selected: Option<SlotId>,
    /// The viewed box.
    pub tab: usize,
    /// Species id picked in the "add" row, once one is.
    pub add_species: Option<u8>,
    /// A transient refusal/notice banner: message + expiry time.
    pub notice: Option<(String, f64)>,
}

pub fn ui(
    ui: &mut egui::Ui,
    doc: &mut dyn Storage,
    state: &mut StorageState,
    diagnostics: &[Diagnostic],
) {
    state.tab = state.tab.min(doc.slots().num_boxes() - 1);
    clamp_selection(doc, state);

    let mut queued: Vec<Action> = Vec::new();

    // ---- detail editor (the screen's one scroll container): beside the
    // grid when it fits, stacked under it at very narrow viewports ----
    let mut touched = false;
    let mut synced = false;
    let mut touched_boxes: Vec<usize> = Vec::new();
    let selected = state.selected;
    let mut detail_contents = |ui: &mut egui::Ui, doc: &mut dyn Storage| {
        if detail(ui, doc, selected) {
            touched = true;
            if let Some(SlotId::Box { box_n, .. }) = selected {
                touched_boxes.push(box_n);
            }
        }
    };
    let avail = ui.available_width();
    if avail < CENTER_MIN_WIDTH + DETAIL_MIN_WIDTH {
        // One page: the storage, then the selected Pokémon under it.
        egui::ScrollArea::vertical()
            .id_salt("storage_stacked")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                storage(
                    ui,
                    doc,
                    state,
                    diagnostics,
                    &mut queued,
                    &mut synced,
                    Some(STACKED_GRID_HEIGHT),
                );
                ui.add_space(8.0);
                detail_contents(ui, doc);
            });
    } else {
        let max_w = avail - CENTER_MIN_WIDTH;
        egui::Panel::right("storage_detail")
            .resizable(true)
            .min_size(DETAIL_MIN_WIDTH.min(max_w))
            .max_size(max_w)
            .default_size(DETAIL_DEFAULT_WIDTH.min(max_w))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("storage_detail_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| detail_contents(ui, doc));
            });
        egui::CentralPanel::default().show(ui, |ui| {
            storage(ui, doc, state, diagnostics, &mut queued, &mut synced, None);
        });
    }
    touched |= synced;

    // ---- apply queued mutations after everything is drawn ----
    for action in queued {
        apply_action(doc, state, action, &mut touched, &mut touched_boxes);
    }

    if touched {
        doc.finish(&touched_boxes);
    }
}

/// Header, party strip, box tabs, box grid and action row. The grid fills
/// the available height unless `grid_height` fixes it.
fn storage(
    ui: &mut egui::Ui,
    doc: &mut dyn Storage,
    state: &mut StorageState,
    diagnostics: &[Diagnostic],
    queued: &mut Vec<Action>,
    touched: &mut bool,
    grid_height: Option<f32>,
) {
    let compact = ui.available_width() < COMPACT_MAX_WIDTH
        || (grid_height.is_none() && ui.available_height() < COMPACT_MAX_HEIGHT);
    let roomy = grid_height.is_some() || ui.available_height() >= TWO_ROW_PARTY_MIN_HEIGHT;
    let two_rows = roomy && ui.available_width() < TWO_ROW_PARTY_MAX_WIDTH;
    header(ui, doc, state, diagnostics, touched);
    ui.add_space(6.0);
    party_strip(ui, doc, state, queued, two_rows);
    ui.add_space(8.0);
    box_tabs(ui, doc, state, queued, compact);
    *touched |= doc.box_tools(ui, state.tab);
    ui.add_space(4.0);

    let grid_height = grid_height.unwrap_or_else(|| {
        // Reserve room for the action row below the grid.
        let action_row_reserve = 72.0;
        (ui.available_height() - action_row_reserve).max(120.0)
    });
    box_grid(ui, doc, state, grid_height, queued);
    ui.add_space(6.0);
    action_row(ui, doc, state, queued);
}

/// The detail panel: the generation's editor, or how to get one.
fn detail(ui: &mut egui::Ui, doc: &mut dyn Storage, slot: Option<SlotId>) -> bool {
    if let Some(slot) = slot {
        return doc.detail(ui, slot);
    }
    ui.weak("Select a Pokémon to edit it.");
    ui.weak(if ui.input(|i| i.has_touch_screen()) {
        "Hold one for actions."
    } else {
        "Drag slots to move; right-click for actions."
    });
    false
}

/// Drop a selection that no longer points at an occupied slot.
fn clamp_selection(doc: &dyn Storage, state: &mut StorageState) {
    let slots = doc.slots();
    let valid = match state.selected {
        Some(SlotId::Party(i)) => i < slots.party_len(),
        Some(SlotId::Box { box_n, index }) => {
            box_n < slots.num_boxes() && index < slots.box_len(box_n)
        }
        Some(SlotId::Daycare(k)) => k < slots.daycare_places() && slots.daycare_occupied(k),
        None => false,
    };
    if !valid {
        state.selected = None;
    }
}

fn header(
    ui: &mut egui::Ui,
    doc: &mut dyn Storage,
    state: &mut StorageState,
    diagnostics: &[Diagnostic],
    touched: &mut bool,
) {
    ui.heading(egui::RichText::new("Pokémon").strong());
    *touched |= doc.notes(ui, state.tab, diagnostics);
    // Transient refused-drop notice. A fresh notice is stored with the
    // f64::MAX sentinel (the apply step has no clock); stamp its real
    // expiry on first display.
    if let Some((message, expires_at)) = &mut state.notice {
        let now = ui.input(|i| i.time);
        if *expires_at == f64::MAX {
            *expires_at = now + NOTICE_SECONDS;
        }
        if now < *expires_at {
            let message = message.clone();
            ui.colored_label(ui.visuals().warn_fg_color, message);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
        } else {
            state.notice = None;
        }
    }
}

/// The 6 party cells plus the daycare cell, sized to the full width, on
/// one row or two.
fn party_strip(
    ui: &mut egui::Ui,
    doc: &dyn Storage,
    state: &mut StorageState,
    queued: &mut Vec<Action>,
    two_rows: bool,
) {
    let party_len = doc.slots().party_len();
    let hint = if ui.input(|i| i.has_touch_screen()) {
        "tap to edit · hold for actions"
    } else {
        "drag to move · right-click for actions"
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Party {party_len} / {}", PARTY_CAPACITY));
        ui.weak(hint);
    });
    ui.add_space(2.0);

    let mut slots: Vec<SlotId> = (0..PARTY_CAPACITY).map(SlotId::Party).collect();
    slots.extend((0..doc.slots().daycare_places()).map(SlotId::Daycare));
    let per_row = if two_rows { 4 } else { slots.len() };
    let spacing = ui.spacing().item_spacing.x;
    // The lower clamp must keep the whole strip (8 cells in Gen 2) inside
    // [`CENTER_MIN_WIDTH`]:
    // a strip wider than the column expands this `Ui`'s layout width, so
    // the box grid below lays out under the detail panel and its clipped
    // right columns stop taking clicks and drops (issue #47).
    let slot_w = ((ui.available_width() - spacing * (per_row - 1) as f32) / per_row as f32)
        .clamp(34.0, 190.0);
    let size = egui::vec2(slot_w, 44.0);
    for row in slots.chunks(per_row) {
        ui.horizontal(|ui| {
            for &slot in row {
                slots::slot_cell(
                    ui,
                    doc,
                    slot,
                    size,
                    doc.slot_info(slot),
                    &mut state.selected,
                    queued,
                );
            }
        });
    }
}

/// The 12 box tabs; every tab is also a drop target ("move to box N").
/// Compact mode fits all tabs on one row — full labels wrap to three
/// rows at the minimum center width and overflow short viewports.
fn box_tabs(
    ui: &mut egui::Ui,
    doc: &dyn Storage,
    state: &mut StorageState,
    queued: &mut Vec<Action>,
    compact: bool,
) {
    let current = doc.slots().current_box();
    ui.horizontal_wrapped(|ui| {
        if compact {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.weak("Box");
        }
        for n in 0..doc.slots().num_boxes() {
            let star = if n == current { " ★" } else { "" };
            let count = doc.slots().box_len(n);
            let label = if compact {
                format!("{}{star}", n + 1)
            } else {
                format!("{}{star} ({count})", doc.box_name(n))
            };
            let mut response = ui.selectable_label(state.tab == n, label);
            if compact {
                // The dropped count — and the live-box note that compact
                // mode has no room for below the strip — move up here.
                let live = if n == current {
                    format!("\n{}", doc.current_box_note())
                } else {
                    String::new()
                };
                response = response.on_hover_text(format!(
                    "{} ({count} / {}){live}",
                    doc.box_name(n),
                    BOX_CAPACITY
                ));
            }
            if response.clicked() && state.tab != n {
                state.tab = n;
            }
            slots::handle_drop_target(ui, &response, doc, DropTarget::BoxTab(n), queued);
        }
    });
    if !compact && state.tab == current {
        ui.weak(doc.current_box_note());
    }
}

/// The 4×5 grid of the viewed box, filling the available height. All 20
/// cells render; trailing empties accept drops as "append".
fn box_grid(
    ui: &mut egui::Ui,
    doc: &dyn Storage,
    state: &mut StorageState,
    height: f32,
    queued: &mut Vec<Action>,
) {
    const COLS: usize = 4;
    const ROWS: usize = 5;
    debug_assert_eq!(COLS * ROWS, BOX_CAPACITY);

    let spacing = ui.spacing().item_spacing;
    let slot_w = (ui.available_width() - spacing.x * (COLS as f32 - 1.0)) / COLS as f32;
    // The floor is the two text lines plus the cell's 4pt inner margins:
    // anything higher pushes the action row off short viewports.
    let slot_h = ((height - spacing.y * (ROWS as f32 - 1.0)) / ROWS as f32).clamp(34.0, 84.0);
    let size = egui::vec2(slot_w, slot_h);

    let n = state.tab;
    for row in 0..ROWS {
        ui.horizontal(|ui| {
            for col in 0..COLS {
                let index = row * COLS + col;
                let slot = SlotId::Box { box_n: n, index };
                slots::slot_cell(
                    ui,
                    doc,
                    slot,
                    size,
                    doc.slot_info(slot),
                    &mut state.selected,
                    queued,
                );
            }
        });
    }
}

/// Button fallbacks for the selected slot plus the "add Pokémon" group —
/// everything the drags do, reachable without a mouse drag.
fn action_row(
    ui: &mut egui::Ui,
    doc: &dyn Storage,
    state: &mut StorageState,
    queued: &mut Vec<Action>,
) {
    let party_full = doc.slots().party_len() >= PARTY_CAPACITY;
    let box_full = doc.slots().box_len(state.tab) >= BOX_CAPACITY;

    // Two deliberate rows, each of which fits the center column at its
    // minimum width: a single row overflows under the detail panel at
    // narrow sizes (a widget that merely *starts* inside a wrapped row
    // still sticks out past the edge).
    ui.horizontal_wrapped(|ui| match state.selected {
        Some(slot @ SlotId::Party(_)) => {
            if ui
                .add_enabled(!box_full, egui::Button::new("Deposit ➡ this box"))
                .clicked()
            {
                queued.push(Action::Transfer(slot, DropTarget::BoxTab(state.tab)));
            }
            for k in 0..doc.slots().daycare_places() {
                let label = format!("Move ➡ {}", doc.daycare_name(k).to_lowercase());
                let free = !doc.slots().daycare_occupied(k);
                if ui.add_enabled(free, egui::Button::new(label)).clicked() {
                    queued.push(Action::Transfer(slot, DropTarget::Slot(SlotId::Daycare(k))));
                }
            }
            if ui.button("🗑 Delete").clicked() {
                queued.push(Action::Delete(slot));
            }
        }
        Some(slot @ SlotId::Box { .. }) => {
            if ui
                .add_enabled(!party_full, egui::Button::new("Withdraw ➡ party"))
                .clicked()
            {
                queued.push(Action::Transfer(slot, DropTarget::Party));
            }
            if ui.button("🗑 Delete").clicked() {
                queued.push(Action::Delete(slot));
            }
        }
        Some(slot @ SlotId::Daycare(_)) => {
            if ui
                .add_enabled(!party_full, egui::Button::new("Take ➡ party"))
                .clicked()
            {
                queued.push(Action::Transfer(slot, DropTarget::Party));
            }
            if ui.button("🗑 Clear daycare").clicked() {
                queued.push(Action::Delete(slot));
            }
        }
        None => {
            ui.weak(if ui.input(|i| i.has_touch_screen()) {
                "Tap a Pokémon to move it."
            } else {
                "Select a slot or drag to move Pokémon."
            });
        }
    });
    ui.horizontal_wrapped(|ui| {
        let species = state.add_species.unwrap_or(doc.default_species());
        if let Some(picked) = doc.species_combo(ui, species) {
            state.add_species = Some(picked);
        }
        if ui
            .add_enabled(!party_full, egui::Button::new("✚ party"))
            .on_hover_text(doc.add_hint())
            .clicked()
        {
            queued.push(Action::AddToParty(species));
        }
        if ui
            .add_enabled(!box_full, egui::Button::new("✚ this box"))
            .on_hover_text(doc.add_hint())
            .clicked()
        {
            queued.push(Action::AddToBox(species, state.tab));
        }
    });
}

/// Apply one queued action, updating selection, dirty state and the
/// notice banner.
fn apply_action(
    doc: &mut dyn Storage,
    state: &mut StorageState,
    action: Action,
    touched: &mut bool,
    touched_boxes: &mut Vec<usize>,
) {
    let notice = |state: &mut StorageState, message: String| {
        // Expiry is set on the next frame's clock via egui time; store
        // f64::MAX-safe sentinel handled in header().
        state.notice = Some((message, f64::MAX));
    };
    match action {
        Action::Drop(from, to) | Action::Transfer(from, to) => {
            match transfer::validate_drop(doc.slots(), from, to) {
                Ok(transfer::DropAction::NoOp) => {}
                Ok(action) => match doc.perform(action) {
                    Ok(new_slot) => {
                        if let Some(slot) = new_slot {
                            state.selected = Some(slot);
                        }
                        *touched = true;
                        touched_boxes.extend(transfer::boxes_touched(action));
                    }
                    Err(message) => notice(state, message),
                },
                Err(e) => notice(state, e.message()),
            }
        }
        Action::Delete(slot) => {
            if doc.delete(slot) {
                *touched = true;
                if let SlotId::Box { box_n, .. } = slot {
                    touched_boxes.push(box_n);
                }
            }
        }
        Action::AddToParty(species) => {
            if let Some(slot) = doc.add(species, None) {
                state.selected = Some(slot);
                *touched = true;
            }
        }
        Action::AddToBox(species, n) => {
            if let Some(slot) = doc.add(species, Some(n)) {
                state.selected = Some(slot);
                *touched = true;
                touched_boxes.push(n);
            }
        }
    }
}
