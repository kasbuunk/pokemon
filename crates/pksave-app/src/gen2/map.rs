//! Map screen: where the player is, and moving somewhere else.

use pksave::gen2::world::{Position, FLY_POINTS};

use super::{widgets, Gen2Doc};
use crate::theme;

#[derive(Default)]
pub struct MapState {
    /// Destination being picked; starts as the current position.
    target: Option<Position>,
}

/// Group and number as one id for the picker.
fn id_of(group: u8, number: u8) -> u16 {
    u16::from_be_bytes([group, number])
}

fn map_label(doc: &Gen2Doc, position: Position) -> String {
    doc.save
        .map_info(position.group, position.number)
        .map_or_else(
            || format!("unknown map {}.{}", position.group, position.number),
            |map| widgets::humanize(map.name),
        )
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut MapState) {
    egui::ScrollArea::vertical()
        .id_salt("map_screen")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::limit_width(ui);
            theme::title(ui, "Map", "Where you are when the game continues.");
            towns(ui, doc, state);
            anywhere(ui, doc, state);
        });
}

fn towns(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut MapState) {
    let now = doc.save.position();
    let title = format!("Now: {} at ({}, {})", map_label(doc, now), now.x, now.y);
    theme::card(ui, &title, |ui| {
        ui.weak("Go to where Fly would land:");
        for (region, points) in [("Johto", &FLY_POINTS[..12]), ("Kanto", &FLY_POINTS[12..])] {
            ui.horizontal_wrapped(|ui| {
                ui.strong(region);
                for point in points {
                    if !ui.button(point.name).clicked() {
                        continue;
                    }
                    let map = doc.save.maps().iter().find(|m| m.name == point.map);
                    if let Some(map) = map {
                        let to = Position {
                            group: map.group,
                            number: map.number,
                            x: point.x,
                            y: point.y,
                        };
                        doc.save.warp_to(to);
                        state.target = Some(to);
                        doc.touch();
                    }
                }
            });
        }
        ui.weak("Nobody is on the map you arrive on until you leave it and come back.");
    });
}

fn anywhere(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut MapState) {
    let mut target = state.target.unwrap_or_else(|| doc.save.position());
    theme::card(ui, "Any map", |ui| {
        ui.horizontal_wrapped(|ui| {
            let options: Vec<(u16, String)> = doc
                .save
                .maps()
                .iter()
                .map(|m| (id_of(m.group, m.number), widgets::humanize(m.name)))
                .collect();
            let label = map_label(doc, target);
            if let Some(id) = widgets::search_combo(ui, "warp_map", &label, &options) {
                [target.group, target.number] = id.to_be_bytes();
                state.target = Some(target);
            }
            // Coordinates count steps, two to a block.
            let map = doc.save.map_info(target.group, target.number);
            let last =
                |blocks: Option<u8>| blocks.map_or(255, |n| n.saturating_mul(2).saturating_sub(1));
            let mut moved = false;
            for (label, value, max) in [
                ("X", &mut target.x, last(map.map(|m| m.width))),
                ("Y", &mut target.y, last(map.map(|m| m.height))),
            ] {
                ui.label(label);
                moved |= widgets::byte_stepper(ui, value, 0..=max);
            }
            if moved {
                state.target = Some(target);
            }
            if ui.button("Go there").clicked() {
                let map = doc.save.map_info(target.group, target.number);
                target.x = target.x.min(last(map.map(|m| m.width)));
                target.y = target.y.min(last(map.map(|m| m.height)));
                doc.save.warp_to(target);
                doc.touch();
            }
        });
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "⚠ Pick a spot you can walk on: inside a wall you are stuck.",
        );
    });
}
