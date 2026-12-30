//! Choosing a generation: which games exist and which one a file is.
//!
//! This is the one place in the crate that knows about all generations.
//! Adding one means a new variant on [`Game`] and [`AnySave`]; the
//! compiler then points at every `match` that needs an arm.

use crate::gen1;
use crate::save_game::{LoadError, SaveGame};

/// A game the editor can create a save for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    /// Generation 1: Red/Blue or Yellow.
    Gen1(gen1::save::GameVariant),
}

impl Game {
    /// Every supported game, in release order.
    pub const ALL: [Game; 2] = [
        Game::Gen1(gen1::save::GameVariant::RedBlue),
        Game::Gen1(gen1::save::GameVariant::Yellow),
    ];

    /// Short display name, e.g. "Red/Blue".
    pub fn label(self) -> &'static str {
        match self {
            Game::Gen1(gen1::save::GameVariant::RedBlue) => "Red/Blue",
            Game::Gen1(gen1::save::GameVariant::Yellow) => "Yellow",
        }
    }
}

/// A loaded save of any supported generation.
#[derive(Debug, Clone)]
pub enum AnySave {
    /// Generation 1 (Red/Blue/Yellow).
    Gen1(gen1::save::SaveFile),
}

impl AnySave {
    /// Load save bytes, picking the generation from their content.
    ///
    /// With one generation supported there is nothing to pick yet. File
    /// size cannot decide it later: both generations use 32 KiB of SRAM
    /// and emulators may append a footer. Compare the main checksums, and
    /// fall back to Gen 1 so that corrupt files still open.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<AnySave, LoadError> {
        gen1::save::SaveFile::from_bytes(bytes).map(AnySave::Gen1)
    }

    /// A blank save for `game`.
    pub fn new_empty(game: Game) -> AnySave {
        match game {
            Game::Gen1(variant) => AnySave::Gen1(gen1::save::SaveFile::new_empty(variant)),
        }
    }

    /// The generation-independent interface.
    pub fn as_save_game(&self) -> &dyn SaveGame {
        match self {
            AnySave::Gen1(save) => save,
        }
    }
}
