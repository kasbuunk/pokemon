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

    /// The generation this game belongs to, for grouping in menus.
    pub fn generation(self) -> u8 {
        match self {
            Game::Gen1(_) => 1,
        }
    }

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

/// The game a save belongs to when it is recognizably one the editor
/// does *not* support, e.g. "Pokémon Crystal". Such a file is as long as
/// a Gen 1 save and would open as one, showing nothing but garbage.
///
/// Only answers when the file proves it: both marker bytes and the main
/// checksum of that game must be right, and the Gen 1 checksum wrong.
/// Offsets are those of the international releases, from the symbol files
/// of pret/pokegold and pret/pokecrystal (`sCheckValue1`, `sGameData`,
/// `sChecksum`, `sCheckValue2`).
pub fn recognize_unsupported(bytes: &[u8]) -> Option<&'static str> {
    const CHECK_VALUE_1: (usize, u8) = (0x2008, 99);
    const CHECK_VALUE_2: u8 = 127;
    const GAME_DATA: usize = 0x2009;
    /// Label, end of the summed data, offset of the 16-bit checksum. The
    /// second marker byte follows the checksum.
    const GAMES: [(&str, usize, usize); 2] = [
        ("Pokémon Gold/Silver", 0x2D69, 0x2D69),
        ("Pokémon Crystal", 0x2B83, 0x2D0D),
    ];

    if bytes.get(CHECK_VALUE_1.0) != Some(&CHECK_VALUE_1.1) {
        return None;
    }
    let (label, ..) = GAMES.into_iter().find(|&(_, end, checksum)| {
        let (Some(data), Some(tail)) =
            (bytes.get(GAME_DATA..end), bytes.get(checksum..checksum + 3))
        else {
            return false;
        };
        let sum = data
            .iter()
            .fold(0u16, |sum, &b| sum.wrapping_add(u16::from(b)));
        sum == u16::from_le_bytes([tail[0], tail[1]]) && tail[2] == CHECK_VALUE_2
    })?;
    let gen1 = AnySave::from_bytes(bytes.to_vec()).ok()?;
    gen1.as_save_game().main_checksum_error().map(|_| label)
}
