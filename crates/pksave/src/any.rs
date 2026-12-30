//! Choosing a generation: which games exist and which one a file is.
//!
//! This is the one place in the crate that knows about all generations.
//! Adding one means a new variant on [`Game`] and [`AnySave`]; the
//! compiler then points at every `match` that needs an arm.

use crate::gen1;
use crate::gen2;
use crate::save_game::{LoadError, SaveGame};

/// A game the editor can create a save for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    /// Generation 1: Red/Blue or Yellow.
    Gen1(gen1::save::GameVariant),
    /// Generation 2: Gold/Silver or Crystal.
    Gen2(gen2::save::Version),
}

impl Game {
    /// Every supported game, in release order.
    pub const ALL: [Game; 4] = [
        Game::Gen1(gen1::save::GameVariant::RedBlue),
        Game::Gen1(gen1::save::GameVariant::Yellow),
        Game::Gen2(gen2::save::Version::GoldSilver),
        Game::Gen2(gen2::save::Version::Crystal),
    ];

    /// The generation this game belongs to, for grouping in menus.
    pub fn generation(self) -> u8 {
        match self {
            Game::Gen1(_) => 1,
            Game::Gen2(_) => 2,
        }
    }

    /// Short display name, e.g. "Red/Blue".
    pub fn label(self) -> &'static str {
        match self {
            Game::Gen1(gen1::save::GameVariant::RedBlue) => "Red/Blue",
            Game::Gen1(gen1::save::GameVariant::Yellow) => "Yellow",
            Game::Gen2(gen2::save::Version::GoldSilver) => "Gold/Silver",
            Game::Gen2(gen2::save::Version::Crystal) => "Crystal",
        }
    }
}

/// A loaded save of any supported generation.
#[derive(Debug, Clone)]
pub enum AnySave {
    /// Generation 1 (Red/Blue/Yellow).
    Gen1(gen1::save::SaveFile),
    /// Generation 2 (Gold/Silver/Crystal).
    Gen2(gen2::save::SaveFile),
}

impl AnySave {
    /// Load save bytes, picking the generation from their content.
    ///
    /// Size cannot decide it: every game has 32 KiB of save RAM and
    /// emulators may append a footer. A right checksum does. A file with
    /// none is Gen 2 if it has that generation's marker bytes, and else
    /// opens as Gen 1.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<AnySave, LoadError> {
        let version = gen2::save::detect(&bytes);
        let gen1 = gen1::save::SaveFile::from_bytes(bytes)?;
        let version = match version {
            Some(version) => Some(version),
            None if gen1.main_checksum_error().is_none() => None,
            None => gen2::save::detect_damaged(gen1.as_bytes()),
        };
        match version {
            None => Ok(AnySave::Gen1(gen1)),
            Some(version) => {
                gen2::save::SaveFile::from_bytes(gen1.to_bytes(), version).map(AnySave::Gen2)
            }
        }
    }

    /// A blank save for `game`.
    pub fn new_empty(game: Game) -> AnySave {
        match game {
            Game::Gen1(variant) => AnySave::Gen1(gen1::save::SaveFile::new_empty(variant)),
            Game::Gen2(version) => AnySave::Gen2(gen2::save::SaveFile::new_empty(version)),
        }
    }

    /// The generation-independent interface.
    pub fn as_save_game(&self) -> &dyn SaveGame {
        match self {
            AnySave::Gen1(save) => save,
            AnySave::Gen2(save) => save,
        }
    }
}
