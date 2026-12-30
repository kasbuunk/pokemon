//! Gen 2 labels and selectors, plus everything from [`crate::widgets`].

use pksave::gen2::data::{ITEM_NAMES, MOVES, SPECIES_NAMES, TYPE_NAMES};
use pksave::gen2::mon::{Gender, SPECIES_COUNT};
use pksave::gen2::text::{self, TextError};

pub use crate::widgets::*;

/// [`crate::widgets::name_edit`] for a Gen 2 name of at most `max`
/// characters.
pub fn name_edit(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    current: &str,
    max: usize,
) -> Option<String> {
    crate::widgets::name_edit(
        ui,
        id_salt,
        current,
        &format!("Letters and signs of the game, up to {max} characters"),
        |s| text::encode(s, max + 1).map(|_| ()) as Result<(), TextError>,
    )
}

/// Species name without its number.
pub fn species_name(species: u8) -> &'static str {
    match SPECIES_NAMES.get(usize::from(species)) {
        Some(name) if !name.is_empty() => name,
        _ => "glitch",
    }
}

/// "#025 PIKACHU".
pub fn species_label(species: u8) -> String {
    format!("#{species:03} {}", species_name(species))
}

/// Searchable species picker. Returns the new species, if changed.
pub fn species_combo(ui: &mut egui::Ui, id_salt: impl egui::AsIdSalt, current: u8) -> Option<u8> {
    let options: Vec<(u16, String)> = (1..=SPECIES_COUNT)
        .map(|species| (u16::from(species), species_label(species)))
        .collect();
    search_combo(ui, id_salt, &species_label(current), &options)
        .map(|species| species as u8)
        .filter(|&species| species != current)
}

/// Name of an item, "none" for 0.
pub fn item_label(id: u8) -> String {
    match ITEM_NAMES[usize::from(id)] {
        _ if id == 0 => "— none —".to_owned(),
        "" => format!("unknown 0x{id:02X}"),
        name => name.to_owned(),
    }
}

/// The items `accept` lets through, by name.
pub fn item_options(accept: impl Fn(u8) -> bool) -> Vec<(u16, String)> {
    let mut options: Vec<(u16, String)> = (1..=u8::MAX)
        .filter(|&id| !ITEM_NAMES[usize::from(id)].is_empty() && accept(id))
        .map(|id| (u16::from(id), item_label(id)))
        .collect();
    options.sort_by(|a, b| a.1.cmp(&b.1));
    options
}

/// Every move, after "none".
pub fn move_options() -> Vec<(u16, String)> {
    let mut out = vec![(0, "— none —".to_owned())];
    out.extend(
        (1u16..)
            .zip(MOVES.iter().skip(1))
            .map(|(id, info)| (id, format!("{} ({} PP)", info.name, info.pp))),
    );
    out
}

/// Name of a move.
pub fn move_label(id: u8) -> String {
    match MOVES.get(usize::from(id)) {
        _ if id == 0 => "— none —".to_owned(),
        Some(info) => info.name.to_owned(),
        None => format!("glitch 0x{id:02X}"),
    }
}

/// Name of a type.
pub fn type_label(id: u8) -> &'static str {
    match TYPE_NAMES.get(usize::from(id)) {
        Some(name) if !name.is_empty() => name,
        _ => "?",
    }
}

/// A type's name on its color.
pub fn type_chip(ui: &mut egui::Ui, id: u8) -> egui::Response {
    let name = type_label(id);
    crate::theme::chip(ui, name, crate::theme::type_color(name))
}

/// ♂, ♀ or nothing.
pub fn gender_mark(gender: Gender) -> &'static str {
    match gender {
        Gender::Male => "♂",
        Gender::Female => "♀",
        Gender::Genderless => "",
    }
}

/// A pull-down over a few fixed choices. Returns a newly picked one.
pub fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    current: T,
    options: &[(T, &str)],
) -> Option<T> {
    let label = options
        .iter()
        .find(|(value, _)| *value == current)
        .map_or("?", |(_, label)| label);
    let mut picked = current;
    egui::ComboBox::from_id_salt(ui.scope_id().with(id_salt))
        .selected_text(label)
        .width(100.0)
        .show_ui(ui, |ui| {
            for (value, label) in options {
                ui.selectable_value(&mut picked, *value, *label);
            }
        });
    (picked != current).then_some(picked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_options() {
        assert_eq!(species_label(25), "#025 PIKACHU");
        assert_eq!(species_name(0), "glitch");
        assert_eq!(species_name(252), "glitch");
        assert_eq!(move_options().len(), 252);
        assert_eq!(move_label(255), "glitch 0xFF");
        assert_eq!(item_label(0), "— none —");
        assert!(item_options(|_| true).len() > 200);
        assert_eq!(type_label(8), "GHOST");
        assert_eq!(type_label(200), "?");
    }
}
