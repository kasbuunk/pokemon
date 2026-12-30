//! The unified Pokémon storage screen: party strip + daycare, box tabs,
//! a full-height box grid and a resizable detail panel. Pokémon move by
//! drag-and-drop (party ⇄ box, box ⇄ box, daycare), context menu or the
//! action-row buttons; all three funnel through the same validated
//! transfer semantics in [`transfer`].

pub mod detail;
pub mod editor;
pub mod slots;
pub mod transfer;
#[cfg(test)]
mod widget_tests;

use pksave::gen1::offsets;
use pksave::gen1::pokemon::{MonView, PartyMon};
use pksave::Diagnostic;

use crate::gen1::widgets;
use crate::gen1::Gen1Doc;
use slots::{Action, SlotId, SlotInfo};
use transfer::DropTarget;

/// How long a refused-drop notice stays visible.
const NOTICE_SECONDS: f64 = 4.0;

/// The center column (party strip + box grid) never gets squeezed below
/// this by the detail panel; the panel's width range is derived from it
/// every frame, so window shrinking takes space from the panel first.
const CENTER_MIN_WIDTH: f32 = 380.0;
/// Below this the side-by-side detail panel stops being useful; when
/// even that doesn't fit next to [`CENTER_MIN_WIDTH`], the detail
/// stacks under the grid instead.
const DETAIL_MIN_WIDTH: f32 = 240.0;
/// Preferred detail-panel width when there is room for it.
const DETAIL_DEFAULT_WIDTH: f32 = 460.0;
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

pub struct StorageState {
    pub selected: Option<SlotId>,
    /// The viewed box.
    pub tab: usize,
    /// Internal species index picked in the "add" row.
    pub add_species: u8,
    /// A transient refusal/notice banner: message + expiry time.
    pub notice: Option<(String, f64)>,
}

impl Default for StorageState {
    fn default() -> Self {
        StorageState {
            selected: None,
            tab: 0,
            add_species: 0x99, // Bulbasaur
            notice: None,
        }
    }
}

pub fn ui(
    ui: &mut egui::Ui,
    doc: &mut Gen1Doc,
    state: &mut StorageState,
    diagnostics: &[Diagnostic],
) {
    state.tab = state.tab.min(offsets::NUM_BOXES - 1);
    clamp_selection(doc, state);

    let mut queued: Vec<Action> = Vec::new();

    // ---- detail editor (the screen's one scroll container): beside the
    // grid when it fits, stacked under it at very narrow viewports ----
    let mut touched = false;
    let mut synced = false;
    let mut touched_boxes: Vec<usize> = Vec::new();
    let selected = state.selected;
    let mut detail_contents = |ui: &mut egui::Ui, doc: &mut Gen1Doc| {
        if detail::ui(ui, doc, selected) {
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
        // A UI-initiated mutation of the current box changed the live
        // working copy: flush it to its bank slot right away (as an
        // in-game box switch would), so the app never raises
        // W-BOX-STALE about its own action. Files that were already
        // stale on load keep their warning (and the manual sync button)
        // until this box is edited or synced.
        if touched_boxes.iter().any(|&n| doc.save.box_is_live(n)) {
            doc.save.sync_current_box_to_bank();
        }
        doc.touch();
    }
}

/// Header, party strip, box tabs, box grid and action row. The grid fills
/// the available height unless `grid_height` fixes it.
fn storage(
    ui: &mut egui::Ui,
    doc: &mut Gen1Doc,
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

/// Drop a selection that no longer points at an occupied slot.
fn clamp_selection(doc: &Gen1Doc, state: &mut StorageState) {
    let valid = match state.selected {
        Some(SlotId::Party(i)) => i < doc.save.party().len(),
        Some(SlotId::Box { box_n, index }) => {
            box_n < offsets::NUM_BOXES && index < doc.save.box_(box_n).len()
        }
        Some(SlotId::Daycare) => doc.save.daycare().is_some(),
        None => false,
    };
    if !valid {
        state.selected = None;
    }
}

fn header(
    ui: &mut egui::Ui,
    doc: &mut Gen1Doc,
    state: &mut StorageState,
    diagnostics: &[Diagnostic],
    touched: &mut bool,
) {
    ui.heading(egui::RichText::new("Pokémon").strong());
    if !doc.save.boxes_initialized() {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ Boxes-initialized flag is clear: the game will wipe all boxes on load \
             (see W-BOX-INIT in Overview).",
        );
    }
    if doc.save.box_is_live(state.tab) && diagnostics.iter().any(|d| d.code == "W-BOX-STALE") {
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
                *touched = true;
            }
        });
    }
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
        SlotId::Daycare => {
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
        species,
        types,
        level,
        level_from_exp: (exp_level != level).then_some(exp_level),
    })
}

/// The 6 party cells plus the daycare cell, sized to the full width, on
/// one row or two.
fn party_strip(
    ui: &mut egui::Ui,
    doc: &Gen1Doc,
    state: &mut StorageState,
    queued: &mut Vec<Action>,
    two_rows: bool,
) {
    let party_len = doc.save.party().len();
    let hint = if ui.input(|i| i.has_touch_screen()) {
        "tap to edit · hold for actions"
    } else {
        "drag to move · right-click for actions"
    };
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!("Party {party_len} / {}", offsets::PARTY_CAPACITY));
        ui.weak(hint);
    });
    ui.add_space(2.0);

    let mut slots: Vec<SlotId> = (0..offsets::PARTY_CAPACITY).map(SlotId::Party).collect();
    slots.push(SlotId::Daycare);
    let per_row = if two_rows { 4 } else { slots.len() };
    let spacing = ui.spacing().item_spacing.x;
    // The lower clamp must keep the whole strip inside [`CENTER_MIN_WIDTH`]:
    // a strip wider than the column expands this `Ui`'s layout width, so
    // the box grid below lays out under the detail panel and its clipped
    // right columns stop taking clicks and drops (issue #47).
    let slot_w = ((ui.available_width() - spacing * (per_row - 1) as f32) / per_row as f32)
        .clamp(40.0, 190.0);
    let size = egui::vec2(slot_w, 44.0);
    for row in slots.chunks(per_row) {
        ui.horizontal(|ui| {
            for &slot in row {
                slots::slot_cell(
                    ui,
                    doc,
                    slot,
                    size,
                    slot_info(doc, slot),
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
    doc: &Gen1Doc,
    state: &mut StorageState,
    queued: &mut Vec<Action>,
    compact: bool,
) {
    let current = usize::from(doc.save.current_box_number());
    ui.horizontal_wrapped(|ui| {
        if compact {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.weak("Box");
        }
        for n in 0..offsets::NUM_BOXES {
            let star = if n == current { " ★" } else { "" };
            let count = doc.save.box_(n).len();
            let label = if compact {
                format!("{}{star}", n + 1)
            } else {
                format!("Box {}{star} ({count})", n + 1)
            };
            let mut response = ui.selectable_label(state.tab == n, label);
            if compact {
                // The dropped count — and the live-box note that compact
                // mode has no room for below the strip — move up here.
                let live = if doc.save.box_is_live(n) {
                    "\nThis is the current box: edits go to the live working copy, \
                     exactly as the game reads it."
                } else {
                    ""
                };
                response = response.on_hover_text(format!(
                    "Box {} ({count} / {}){live}",
                    n + 1,
                    offsets::MONS_PER_BOX
                ));
            }
            if response.clicked() && state.tab != n {
                state.tab = n;
            }
            slots::handle_drop_target(ui, &response, doc, DropTarget::BoxTab(n), queued);
        }
    });
    if !compact && doc.save.box_is_live(state.tab) {
        ui.weak(
            "This is the current box: edits go to the live working copy, exactly as the \
             game reads it.",
        );
    }
}

/// The 4×5 grid of the viewed box, filling the available height. All 20
/// cells render; trailing empties accept drops as "append".
fn box_grid(
    ui: &mut egui::Ui,
    doc: &Gen1Doc,
    state: &mut StorageState,
    height: f32,
    queued: &mut Vec<Action>,
) {
    const COLS: usize = 4;
    const ROWS: usize = 5;
    debug_assert_eq!(COLS * ROWS, offsets::MONS_PER_BOX);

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
                    slot_info(doc, slot),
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
    doc: &Gen1Doc,
    state: &mut StorageState,
    queued: &mut Vec<Action>,
) {
    let party_full = doc.save.party().len() >= offsets::PARTY_CAPACITY;
    let box_full = doc.save.box_(state.tab).len() >= offsets::MONS_PER_BOX;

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
            if ui
                .add_enabled(
                    doc.save.daycare().is_none(),
                    egui::Button::new("Move ➡ daycare"),
                )
                .clicked()
            {
                queued.push(Action::Transfer(slot, DropTarget::Slot(SlotId::Daycare)));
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
        Some(SlotId::Daycare) => {
            if ui
                .add_enabled(!party_full, egui::Button::new("Take ➡ party"))
                .clicked()
            {
                queued.push(Action::Transfer(SlotId::Daycare, DropTarget::Party));
            }
            if ui.button("🗑 Clear daycare").clicked() {
                queued.push(Action::Delete(SlotId::Daycare));
            }
        }
        None => {
            ui.weak("Select a slot or drag to move Pokémon.");
        }
    });
    ui.horizontal_wrapped(|ui| {
        if let Some(picked) = widgets::species_combo(ui, "add_species", state.add_species) {
            state.add_species = picked;
        }
        if ui
            .add_enabled(!party_full, egui::Button::new("✚ party"))
            .on_hover_text("Add at level 5 with zero DVs and no moves — set moves in the editor")
            .clicked()
        {
            queued.push(Action::AddToParty(state.add_species));
        }
        if ui
            .add_enabled(!box_full, egui::Button::new("✚ this box"))
            .on_hover_text("Add at level 5 with zero DVs and no moves — set moves in the editor")
            .clicked()
        {
            queued.push(Action::AddToBox(state.add_species, state.tab));
        }
    });
}

/// Apply one queued action, updating selection, dirty state and the
/// notice banner.
fn apply_action(
    doc: &mut Gen1Doc,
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
            match transfer::validate_drop(&doc.save, from, to) {
                Ok(transfer::DropAction::NoOp) => {}
                Ok(action) => match transfer::perform_drop(&mut doc.save, action) {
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
        Action::Delete(slot) => match slot {
            SlotId::Party(i) => {
                if i < doc.save.party().len() {
                    doc.save.party_mut().remove(i);
                    *touched = true;
                }
            }
            SlotId::Box { box_n, index } => {
                if index < doc.save.box_(box_n).len() {
                    doc.save.box_mut(box_n).remove(index);
                    *touched = true;
                    touched_boxes.push(box_n);
                }
            }
            SlotId::Daycare => {
                let _ = doc.save.set_daycare(None);
                *touched = true;
            }
        },
        Action::AddToParty(species) => {
            if detail::add_mon_to_party(doc, species) {
                state.selected = Some(SlotId::Party(doc.save.party().len().saturating_sub(1)));
                *touched = true;
            }
        }
        Action::AddToBox(species, n) => {
            if detail::add_mon_to_box(doc, species, n) {
                state.selected = Some(SlotId::Box {
                    box_n: n,
                    index: doc.save.box_(n).len().saturating_sub(1),
                });
                *touched = true;
                touched_boxes.push(n);
            }
        }
    }
}

#[cfg(test)]
mod layout_tests {
    //! Headless layout regressions (issue #38): the detail panel must
    //! never squeeze the center column below a working grid width.

    use pksave::gen1::save::GameVariant;

    use super::*;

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
