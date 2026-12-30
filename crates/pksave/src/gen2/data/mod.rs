//! Static Gen 2 game data, generated from the pret disassemblies with
//! `cargo xtask gen2-tables`.

/// Base stats and other constants of a species.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaseStats {
    /// Base HP.
    pub hp: u8,
    /// Base Attack.
    pub attack: u8,
    /// Base Defense.
    pub defense: u8,
    /// Base Speed.
    pub speed: u8,
    /// Base Special Attack.
    pub sp_attack: u8,
    /// Base Special Defense.
    pub sp_defense: u8,
    /// Primary type id.
    pub type1: u8,
    /// Secondary type id (same as `type1` for single-type species).
    pub type2: u8,
    /// Catch rate (higher = easier to catch).
    pub catch_rate: u8,
    /// Share of females out of 255: 0 = always male, 254 = always
    /// female, 255 = genderless.
    pub gender_ratio: u8,
    /// Egg cycles until a fresh egg hatches.
    pub hatch_cycles: u8,
    /// Experience curve, as in Gen 1 (see [`crate::gen1::stats`]).
    pub growth_rate: u8,
}

impl BaseStats {
    /// Placeholder for ids that are not a species.
    pub const NONE: BaseStats = BaseStats {
        hp: 0,
        attack: 0,
        defense: 0,
        speed: 0,
        sp_attack: 0,
        sp_defense: 0,
        type1: 0,
        type2: 0,
        catch_rate: 0,
        gender_ratio: 255,
        hatch_cycles: 0,
        growth_rate: 0,
    };
}

/// One entry of the move table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveInfo {
    /// Display name.
    pub name: &'static str,
    /// Base power (0 for status moves).
    pub power: u8,
    /// Type id.
    pub type_: u8,
    /// Maximum PP before PP Ups.
    pub pp: u8,
}

/// The bag pocket an item belongs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pocket {
    /// Not an item.
    None,
    /// The regular item pocket.
    Items,
    /// Key items, held without a quantity.
    KeyItems,
    /// Poké Balls.
    Balls,
    /// TMs and HMs, stored as one count per machine.
    TmHm,
}

/// One map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapInfo {
    /// Map group.
    pub group: u8,
    /// Number within the group.
    pub number: u8,
    /// Constant name, e.g. `NEW_BARK_TOWN`.
    pub name: &'static str,
    /// Width in blocks of two by two steps.
    pub width: u8,
    /// Height in blocks of two by two steps.
    pub height: u8,
}

/// Generated tables; do not edit by hand.
pub mod generated {
    /// Crystal event flag names.
    pub mod events_crystal;
    /// Gold/Silver event flag names.
    pub mod events_gold;
    /// Item tables.
    pub mod items;
    /// Landmark names.
    pub mod landmarks;
    /// Crystal maps.
    pub mod maps_crystal;
    /// Gold/Silver maps.
    pub mod maps_gold;
    /// Move table.
    pub mod moves;
    /// Species tables.
    pub mod species;
    /// Type names.
    pub mod types;
}

pub use generated::items::{ITEM_NAMES, ITEM_POCKETS, TM_HM_ITEMS};
pub use generated::landmarks::LANDMARK_NAMES;
pub use generated::moves::MOVES;
pub use generated::species::{BASE_STATS, SPECIES_NAMES};
pub use generated::types::TYPE_NAMES;

/// Base stats for a species id; [`BaseStats::NONE`] for anything else.
pub fn base_stats(species: u8) -> &'static BaseStats {
    static NONE: BaseStats = BaseStats::NONE;
    BASE_STATS.get(usize::from(species)).unwrap_or(&NONE)
}

/// Move data for a move id, or the empty move for an unknown one.
pub fn move_info(id: u8) -> &'static MoveInfo {
    MOVES.get(usize::from(id)).unwrap_or(&MOVES[0])
}
