//! Gen 1 widgets: name editor and species/move/item selectors, plus
//! everything from [`crate::widgets`].

use pksave::gen1::data::{
    DEX_TO_INDEX, INDEX_TO_DEX, ITEM_NAMES, MOVES, SPECIES_NAMES, TYPE_NAMES,
};
use pksave::gen1::offsets::NAME_LEN;
use pksave::gen1::text::{self, TextError};

pub use crate::widgets::*;

/// Validate a name for a standard 11-byte field (10 chars + terminator).
pub fn validate_name(s: &str) -> Result<(), TextError> {
    text::encode(s, NAME_LEN).map(|_| ())
}

/// [`crate::widgets::name_edit`] for a Gen 1 name field.
pub fn name_edit(ui: &mut egui::Ui, id_salt: impl egui::AsIdSalt, current: &str) -> Option<String> {
    crate::widgets::name_edit(
        ui,
        id_salt,
        current,
        "Gen 1 charset, up to 10 characters",
        validate_name,
    )
}

/// Label for an internal species index: the dex name, `(none)` for the
/// empty byte 0x00 (e.g. an unset starter on a fresh save), or a hex
/// marker for MissingNo/glitch indexes.
pub fn species_label(internal: u8) -> String {
    if internal == 0 {
        return "(none)".to_owned();
    }
    let dex = INDEX_TO_DEX[usize::from(internal)];
    if dex == 0 {
        format!("glitch 0x{internal:02X}")
    } else {
        format!("#{dex:03} {}", SPECIES_NAMES[usize::from(dex)])
    }
}

/// [`species_label`] without the number, for tight places.
pub fn species_name(internal: u8) -> &'static str {
    match INDEX_TO_DEX[usize::from(internal)] {
        0 => "glitch",
        dex => SPECIES_NAMES[usize::from(dex)],
    }
}

/// Searchable species picker over the 151 real Pokémon in dex order.
/// Returns the newly selected *internal* index, if changed.
pub fn species_combo(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    current_internal: u8,
) -> Option<u8> {
    let options: Vec<(u16, String)> = (1..=151u8)
        .map(|dex| {
            let internal = DEX_TO_INDEX[usize::from(dex)];
            (u16::from(internal), species_label(internal))
        })
        .collect();
    search_combo(ui, id_salt, &species_label(current_internal), &options)
        .map(|internal| internal as u8)
        .filter(|&internal| internal != current_internal)
}

/// A type's name on its color.
pub fn type_chip(ui: &mut egui::Ui, type_id: u8) -> egui::Response {
    let name = type_label(type_id);
    crate::theme::chip(ui, name, crate::theme::type_color(name))
}

/// All valid item ids with display labels, for [`search_combo`].
pub fn item_options() -> Vec<(u16, String)> {
    ITEM_NAMES
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty())
        .map(|(id, name)| (id as u16, format!("0x{id:02X} {name}")))
        .collect()
}

/// Display label for an item id.
pub fn item_label(id: u8) -> String {
    let name = ITEM_NAMES[usize::from(id)];
    if name.is_empty() {
        format!("unknown 0x{id:02X}")
    } else {
        name.to_owned()
    }
}

/// Move ids 0 ("—") plus 1..=165 with names, for [`search_combo`].
pub fn move_options() -> Vec<(u16, String)> {
    let mut out = vec![(0u16, "— none —".to_owned())];
    out.extend(
        MOVES
            .iter()
            .enumerate()
            .skip(1)
            .map(|(id, info)| (id as u16, format!("{} ({} PP)", info.name, info.pp))),
    );
    out
}

/// Display label for a move id.
pub fn move_label(id: u8) -> String {
    match usize::from(id) {
        0 => "— none —".to_owned(),
        i if i < MOVES.len() => MOVES[i].name.to_owned(),
        _ => format!("glitch 0x{id:02X}"),
    }
}

/// Display name for a Gen 1 type id.
pub fn type_label(type_id: u8) -> &'static str {
    TYPE_NAMES
        .get(usize::from(type_id))
        .copied()
        .filter(|n| !n.is_empty())
        .unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_name_accepts_gen1_text() {
        assert!(validate_name("RED").is_ok());
        assert!(validate_name("Weepinbell").is_ok());
        assert!(validate_name("MR.MIME").is_ok());
        assert!(validate_name("'d'l's").is_ok());
        assert!(validate_name("").is_ok());
        // Exactly 10 characters fits (field is 11 with terminator).
        assert!(validate_name("ABCDEFGHIJ").is_ok());
    }

    #[test]
    fn validate_name_rejects_unencodable_and_too_long() {
        assert!(matches!(
            validate_name("naïve"),
            Err(TextError::Unencodable('ï'))
        ));
        assert!(matches!(
            validate_name("ABCDEFGHIJK"),
            Err(TextError::TooLong { .. })
        ));
        // '@' is the terminator glyph and deliberately unencodable.
        assert!(validate_name("A@B").is_err());
    }

    #[test]
    fn species_labels() {
        // Internal 0x99 is Bulbasaur (#001).
        assert_eq!(species_label(0x99), "#001 BULBASAUR");
        // Internal 0x1F maps to no dex entry (MissingNo family).
        assert_eq!(species_label(0x1F), "glitch 0x1F");
        // 0x00 is the empty byte (unset starter on a fresh save), not a
        // glitch species.
        assert_eq!(species_label(0x00), "(none)");
    }

    #[test]
    fn option_tables_are_populated() {
        assert!(item_options().len() > 90);
        assert_eq!(move_options().len(), 166);
        assert_eq!(move_options()[1].1, "POUND (35 PP)");
        assert_eq!(type_label(0), "NORMAL");
        assert_eq!(type_label(0x14), "FIRE");
        assert_eq!(type_label(0x09), "?");
        assert_eq!(type_label(0xFF), "?");
    }
}
