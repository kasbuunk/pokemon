//! The generation-independent side of a save file: the [`SaveGame`]
//! interface every generation implements, plus the errors and byte-diff
//! helper they share.

use core::ops::Range;

use thiserror::Error;

use crate::Diagnostic;

/// Failure to load a save image. The only fatal condition is a buffer too
/// short to be a 32 KiB SRAM dump.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LoadError {
    /// The buffer is shorter than one 32 KiB SRAM image.
    #[error("save file is {len} bytes; a Gen 1 save is at least 0x8000 (32768) bytes")]
    TooShort {
        /// Actual length of the rejected buffer.
        len: usize,
    },
}

/// A raw write ([`SaveGame::set_bytes`]) that
/// reaches past the end of the buffer. The check is all-or-nothing: on
/// error the buffer is untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("offset {offset:#06X} out of range for a {len}-byte save")]
pub struct RawOffsetError {
    /// First offset of the write that falls outside the buffer.
    pub offset: usize,
    /// Length of the buffer the write was attempted on.
    pub len: usize,
}

/// Headline facts about a save, for lists and previews. Everything here
/// exists in every generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSummary {
    /// Decoded player name.
    pub player_name: String,
    /// Number of badges obtained.
    pub badges: u32,
    /// Play time, whole hours.
    pub hours: u16,
    /// Play time, minutes past the hour.
    pub minutes: u8,
    /// Level of each party member, in party order.
    pub party_levels: Vec<u8>,
}

/// What every generation's save file can do. Anything about *fields*
/// (party, items, flags, …) differs per generation and lives on the
/// concrete type, e.g. [`gen1::save::SaveFile`](crate::gen1::save::SaveFile).
///
/// The contract, shared by all implementations: untouched files
/// round-trip byte-identically, edits touch only their own bytes, and
/// checksums are recomputed in [`SaveGame::to_bytes`] once anything was
/// edited, except where the user pinned one by hand.
pub trait SaveGame {
    /// Human-readable label, e.g. "Pokémon Red/Blue".
    fn game_label(&self) -> &str;

    /// The live buffer; stored checksums may lag behind edits.
    fn as_bytes(&self) -> &[u8];

    /// Serialize back to bytes (recomputing checksums once anything was
    /// edited, minus any pinned regions).
    fn to_bytes(&self) -> Vec<u8>;

    /// Raw hex-editor write, all-or-nothing. Writing a stored checksum
    /// byte pins it.
    fn set_bytes(&mut self, offset: usize, values: &[u8]) -> Result<(), RawOffsetError>;

    /// Recompute and store every checksum now, dropping all pins.
    fn fix_checksums(&mut self);

    /// Current diagnostics for the live buffer.
    fn diagnostics(&self) -> Vec<Diagnostic>;

    /// Diagnostics of the file as [`SaveGame::to_bytes`] would write it.
    /// Unlike [`SaveGame::diagnostics`] this does not report checksums
    /// that are only stale until the next save; pinned mismatches still
    /// surface.
    fn diagnostics_as_saved(&self) -> Vec<Diagnostic>;

    /// Why the main data cannot be trusted, or `None` when its checksum
    /// is valid.
    fn main_checksum_error(&self) -> Option<String>;

    /// Headline facts for lists and previews.
    fn summary(&self) -> SaveSummary;
}

/// Maximal ranges where `original` and `current` differ (for UI dirty
/// highlighting). If the lengths differ, the trailing
/// `min(len)..max(len)` region counts as changed (merged with a
/// preceding range when adjacent).
pub fn changed_ranges(original: &[u8], current: &[u8]) -> Vec<Range<usize>> {
    let common = original.len().min(current.len());
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut run_start: Option<usize> = None;
    for (i, (&a, &b)) in original.iter().zip(current).enumerate() {
        if a != b {
            run_start.get_or_insert(i);
        } else if let Some(start) = run_start.take() {
            ranges.push(start..i);
        }
    }
    if let Some(start) = run_start {
        ranges.push(start..common);
    }
    let longest = original.len().max(current.len());
    if longest > common {
        match ranges.last_mut() {
            Some(last) if last.end == common => last.end = longest,
            _ => ranges.push(common..longest),
        }
    }
    ranges
}
