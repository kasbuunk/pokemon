//! The Gen 2 save-file buffer: verbatim bytes plus lazy checksum and
//! backup repair.
//!
//! The games keep two copies of the main data, each with a checksum.
//! They load the first if its checksum is right, else the second. Once
//! anything was edited, [`SaveFile::to_bytes`] therefore writes both, as
//! saving in the game does, except:
//!
//! - a copy whose checksum the user wrote by hand is left as it is, and
//!   so is a backup the user edited in the hex view;
//! - when the main data was damaged on load but the backup was good, the
//!   backup is left alone, since it may be the better file. See
//!   [`SaveFile::restore_backup`].

use super::mon::Mon;
use super::offsets::{self, Layout};
use super::storage::Slot;
use super::{blank, text, validate};
use crate::save_game::{LoadError, RawOffsetError, SaveGame, SaveSummary};
use crate::Diagnostic;

/// Which games a save belongs to. Gold and Silver files are the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// Pokémon Gold or Silver.
    GoldSilver,
    /// Pokémon Crystal.
    Crystal,
}

impl Version {
    /// Both, in release order.
    pub const ALL: [Version; 2] = [Version::GoldSilver, Version::Crystal];

    /// Where this version keeps its fields.
    pub fn layout(self) -> &'static Layout {
        match self {
            Version::GoldSilver => &offsets::GOLD_SILVER,
            Version::Crystal => &offsets::CRYSTAL,
        }
    }
}

/// State of the two copies of the main data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyState {
    /// The first copy has its markers and a right checksum.
    pub main: bool,
    /// So does the backup.
    pub backup: bool,
}

/// A loaded Gen 2 save. All input bytes are kept.
#[derive(Debug, Clone)]
pub struct SaveFile {
    pub(crate) raw: Vec<u8>,
    version: Version,
    edited: bool,
    /// The user wrote the main checksum or a marker by hand.
    main_pinned: bool,
    /// The user wrote in the backup, or it is worth more than the main
    /// data.
    backup_kept: bool,
}

fn sum(bytes: impl Iterator<Item = u8>) -> u16 {
    bytes.fold(0, |sum, b| sum.wrapping_add(u16::from(b)))
}

fn main_sum(raw: &[u8], layout: &Layout) -> u16 {
    sum(raw[offsets::GAME_DATA..layout.game_data_end]
        .iter()
        .copied())
}

fn backup_sum(raw: &[u8], layout: &Layout) -> u16 {
    sum(layout
        .backup
        .iter()
        .flat_map(|p| raw[p.backup..p.backup + p.len].iter().copied()))
}

fn le16(raw: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([raw[at], raw[at + 1]])
}

fn copy_state(raw: &[u8], layout: &Layout) -> CopyState {
    let ok = |check_1: usize, checksum: usize, sum: u16| {
        raw[check_1] == offsets::CHECK_VALUE_1
            && raw[checksum + 2] == offsets::CHECK_VALUE_2
            && le16(raw, checksum) == sum
    };
    CopyState {
        main: ok(offsets::CHECK_1, layout.checksum, main_sum(raw, layout)),
        backup: ok(
            layout.backup_check_1,
            layout.backup_checksum,
            backup_sum(raw, layout),
        ),
    }
}

/// Which Gen 2 game wrote this file, if one did: it has a copy of the
/// main data with the right markers and checksum.
pub fn detect(raw: &[u8]) -> Option<Version> {
    if raw.len() < offsets::SRAM_SIZE {
        return None;
    }
    let state = |v: Version| copy_state(raw, v.layout());
    Version::ALL
        .into_iter()
        .find(|&v| state(v).main)
        .or_else(|| Version::ALL.into_iter().find(|&v| state(v).backup))
}

/// Which Gen 2 game a file with two broken checksums still looks like,
/// from the marker bytes alone.
pub fn detect_damaged(raw: &[u8]) -> Option<Version> {
    if raw.len() < offsets::SRAM_SIZE || raw[offsets::CHECK_1] != offsets::CHECK_VALUE_1 {
        return None;
    }
    Version::ALL
        .into_iter()
        .find(|v| raw[v.layout().checksum + 2] == offsets::CHECK_VALUE_2)
}

impl SaveFile {
    /// Load a file as the given version. Fails only if it is too short.
    pub fn from_bytes(raw: Vec<u8>, version: Version) -> Result<SaveFile, LoadError> {
        if raw.len() < offsets::SRAM_SIZE {
            return Err(LoadError::TooShort { len: raw.len() });
        }
        let state = copy_state(&raw, version.layout());
        Ok(SaveFile {
            raw,
            version,
            edited: false,
            main_pinned: false,
            backup_kept: state.backup && !state.main,
        })
    }

    /// A blank save: in the bedroom right after NEW GAME, with nothing
    /// and nobody. The game's story starts from the beginning.
    pub fn new_empty(version: Version) -> SaveFile {
        let mut raw = vec![0; offsets::SRAM_SIZE];
        let runs = match version {
            Version::GoldSilver => blank::GOLD_SILVER,
            Version::Crystal => blank::CRYSTAL,
        };
        for (at, bytes) in runs {
            raw[*at..at + bytes.len()].copy_from_slice(bytes);
        }
        for n in 0..offsets::NUM_BOXES {
            raw[offsets::box_offset(n) + 1] = 0xFF;
        }
        raw[version.layout().current_box + 1] = 0xFF;
        let mut save = SaveFile {
            raw,
            version,
            edited: true,
            main_pinned: false,
            backup_kept: false,
        };
        let name = match version {
            Version::GoldSilver => "GOLD",
            Version::Crystal => "CHRIS",
        };
        let _ = save.set_player_name(name);
        let _ = save.set_rival_name("SILVER");
        save.raw = save.to_bytes();
        save.edited = false;
        save
    }

    /// Gold/Silver or Crystal.
    pub fn version(&self) -> Version {
        self.version
    }

    /// Where the fields are.
    pub fn layout(&self) -> &'static Layout {
        self.version.layout()
    }

    /// Whether anything was edited since loading.
    pub fn is_edited(&self) -> bool {
        self.edited
    }

    /// Whether each copy of the main data is one the game accepts.
    pub fn copy_state(&self) -> CopyState {
        copy_state(&self.raw, self.layout())
    }

    /// Replace the main data with the backup copy, as the game does when
    /// only the backup is good.
    pub fn restore_backup(&mut self) {
        let layout = self.layout();
        for p in layout.backup {
            self.raw.copy_within(p.backup..p.backup + p.len, p.main);
        }
        let options = layout.backup_options;
        self.raw
            .copy_within(options..options + offsets::OPTIONS_LEN, offsets::OPTIONS);
        self.edited = true;
        self.main_pinned = false;
        self.backup_kept = false;
    }

    // ---- primitives for the field modules ----

    pub(crate) fn u8_at(&self, at: usize) -> u8 {
        self.raw[at]
    }

    pub(crate) fn u16_at(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.raw[at], self.raw[at + 1]])
    }

    pub(crate) fn u24_at(&self, at: usize) -> u32 {
        u32::from_be_bytes([0, self.raw[at], self.raw[at + 1], self.raw[at + 2]])
    }

    pub(crate) fn array_at<const N: usize>(&self, at: usize) -> [u8; N] {
        core::array::from_fn(|i| self.raw[at + i])
    }

    pub(crate) fn text_at(&self, at: usize, len: usize) -> String {
        text::decode(&self.raw[at..at + len])
    }

    pub(crate) fn put(&mut self, at: usize, bytes: &[u8]) {
        self.edited = true;
        self.raw[at..at + bytes.len()].copy_from_slice(bytes);
    }

    pub(crate) fn bit_at(&self, at: usize, bit: usize) -> bool {
        self.raw[at + bit / 8] & (1 << (bit % 8)) != 0
    }

    pub(crate) fn put_bit(&mut self, at: usize, bit: usize, value: bool) {
        let mask = 1 << (bit % 8);
        let old = self.raw[at + bit / 8];
        self.put(
            at + bit / 8,
            &[if value { old | mask } else { old & !mask }],
        );
    }

    fn party(&self) -> impl Iterator<Item = Mon> + '_ {
        (0..self.party_len()).filter_map(|i| self.mon(Slot::Party(i)))
    }
}

/// The three bytes the game checks a copy by.
fn stamp(raw: &mut [u8], check_1: usize, checksum: usize, sum: u16) {
    raw[check_1] = offsets::CHECK_VALUE_1;
    raw[checksum..checksum + 2].copy_from_slice(&sum.to_le_bytes());
    raw[checksum + 2] = offsets::CHECK_VALUE_2;
}

impl SaveGame for SaveFile {
    fn game_label(&self) -> &str {
        match self.version {
            Version::GoldSilver => "Pokémon Gold/Silver (Gen 2)",
            Version::Crystal => "Pokémon Crystal (Gen 2)",
        }
    }

    fn as_bytes(&self) -> &[u8] {
        &self.raw
    }

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = self.raw.clone();
        if !self.edited {
            return out;
        }
        let layout = self.layout();
        if !self.main_pinned {
            let sum = main_sum(&out, layout);
            stamp(&mut out, offsets::CHECK_1, layout.checksum, sum);
        }
        if !self.backup_kept {
            for p in layout.backup {
                out.copy_within(p.main..p.main + p.len, p.backup);
            }
            out.copy_within(
                offsets::OPTIONS..offsets::OPTIONS + offsets::OPTIONS_LEN,
                layout.backup_options,
            );
            let sum = backup_sum(&out, layout);
            stamp(&mut out, layout.backup_check_1, layout.backup_checksum, sum);
        }
        out
    }

    fn set_bytes(&mut self, offset: usize, values: &[u8]) -> Result<(), RawOffsetError> {
        let len = self.raw.len();
        if offset > len || values.len() > len - offset {
            return Err(RawOffsetError {
                offset: offset.max(len),
                len,
            });
        }
        let layout = self.layout();
        let checks = |check_1: usize, checksum: usize, at: usize| {
            at == check_1 || (checksum..checksum + 3).contains(&at)
        };
        for (at, &value) in (offset..).zip(values) {
            let is_check = checks(offsets::CHECK_1, layout.checksum, at);
            let in_backup = checks(layout.backup_check_1, layout.backup_checksum, at)
                || (layout.backup_options..layout.backup_options + offsets::OPTIONS_LEN)
                    .contains(&at)
                || layout
                    .backup
                    .iter()
                    .any(|p| (p.backup..p.backup + p.len).contains(&at));
            // Writing a checksum is a choice even if it changes nothing.
            if self.raw[at] == value && !is_check {
                continue;
            }
            self.raw[at] = value;
            self.main_pinned |= is_check;
            self.backup_kept |= in_backup;
            self.edited |= at < offsets::SRAM_SIZE;
        }
        Ok(())
    }

    fn fix_checksums(&mut self) {
        self.edited = true;
        self.main_pinned = false;
        self.backup_kept = false;
        self.raw = self.to_bytes();
    }

    fn diagnostics(&self) -> Vec<Diagnostic> {
        validate::diagnose(self)
    }

    fn diagnostics_as_saved(&self) -> Vec<Diagnostic> {
        SaveFile {
            raw: self.to_bytes(),
            ..self.clone()
        }
        .diagnostics()
    }

    fn main_checksum_error(&self) -> Option<String> {
        if self.copy_state().main {
            return None;
        }
        let layout = self.layout();
        Some(format!(
            "main checksum invalid (stored 0x{:04X}, computed 0x{:04X}), not a valid Gen 2 save",
            le16(&self.raw, layout.checksum),
            main_sum(&self.raw, layout)
        ))
    }

    fn summary(&self) -> SaveSummary {
        let time = self.play_time();
        SaveSummary {
            player_name: self.player_name(),
            badges: self.badge_count(),
            hours: time.hours,
            minutes: time.minutes,
            party_levels: self.party().map(|mon| mon.level()).collect(),
        }
    }
}
