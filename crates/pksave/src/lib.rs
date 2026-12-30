//! Fault-tolerant Pokémon save file editing.
//!
//! Supports Generation 1 (Red/Blue/Yellow) and Generation 2
//! (Gold/Silver/Crystal) battery saves (`.srm`/`.sav`, raw 32 KiB SRAM
//! dumps) via [`gen1`] and [`gen2`]. [`AnySave`] opens a
//! file of any supported generation and [`SaveGame`] is what they have in
//! common; field editing is per generation. The crate performs no I/O, contains no unsafe code, and compiles unchanged to
//! `wasm32-unknown-unknown`.
//!
//! The anti-corruption model: the entire input buffer is held verbatim and
//! every edit mutates only the bytes of the field being changed. A single
//! global *edited* flag gates serialization: an untouched file always
//! round-trips byte-identically, while `to_bytes()` on an edited file
//! recomputes its checksums — except regions pinned via a checksum
//! override, whose stored byte is kept verbatim. See `docs/FORMAT.md` in
//! the repository for the format reference.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod any;
pub mod flags;
pub mod gen1;
pub mod gen2;
mod save_game;

pub use any::{recognize_unsupported, AnySave, Game};
pub use save_game::{changed_ranges, LoadError, RawOffsetError, SaveGame, SaveSummary};

#[doc(hidden)]
pub mod fuzz_support;

/// Severity of a [`Diagnostic`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Informational note; the file is fine (e.g. a detected game variant).
    Info,
    /// Something is off (e.g. a stale bank copy or bad checksum) but the
    /// file remains fully editable.
    Warning,
    /// Structurally wrong data that the editor tolerates but the game may
    /// not; still never blocks editing.
    Error,
}

/// A non-fatal finding about a save file. Diagnostics never block editing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// How serious the finding is.
    pub severity: Severity,
    /// Stable machine-readable code, e.g. `W-CHECKSUM-MAIN`.
    pub code: &'static str,
    /// Human-readable description of the finding.
    pub message: String,
    /// Byte range in the file this concerns, if applicable.
    pub span: Option<core::ops::Range<usize>>,
}
