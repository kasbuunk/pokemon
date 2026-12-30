//! Party, boxes and Day-Care: where Pokémon live and how they move.
//!
//! The PC's current box exists twice: in its bank, and in a working copy
//! the game uses while playing. On CONTINUE the game overwrites the
//! working copy with the bank, so the bank is what counts here and every
//! change to the current box is written to both.

use thiserror::Error;

use super::mon::{is_mail, Mon, EGG};
use super::offsets::{
    box_offset, BOX_CAPACITY, BOX_LEN, BOX_MON_SIZE, BOX_NAME_LEN, MAIL_LEN, NAME_LEN, NUM_BOXES,
    PARTY_CAPACITY, PARTY_MAIL, PARTY_MAIL_BACKUP, PARTY_MON_SIZE,
};
use super::save::SaveFile;
use super::text::{self, TextError};

/// End of a species list.
const SENTINEL: u8 = 0xFF;

// Box layout: count, species list, records, trainer names, nicknames.
const BOX_MONS: usize = 1 + BOX_CAPACITY + 1;
const BOX_OTS: usize = BOX_MONS + BOX_CAPACITY * BOX_MON_SIZE;
const BOX_NICKS: usize = BOX_OTS + BOX_CAPACITY * NAME_LEN;
const _: () = assert!(BOX_NICKS + BOX_CAPACITY * NAME_LEN == BOX_LEN);

/// `DAYCAREMAN_HAS_MON_F` and `DAYCARELADY_HAS_MON_F`.
const HAS_MON: usize = 0;
/// `DAYCAREMAN_MONS_COMPATIBLE_F`.
const COMPATIBLE: usize = 5;
/// `DAYCAREMAN_HAS_EGG_F`.
const HAS_EGG: usize = 6;

/// A place for one Pokémon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// Party position, 0-5.
    Party(usize),
    /// Position `.1` (0-19) in box `.0` (0-13).
    Box(usize, usize),
    /// The Day-Care man (0) or lady (1).
    DayCare(usize),
}

/// Why a Pokémon cannot go somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StorageError {
    /// Six is the most.
    #[error("the party is full")]
    PartyFull,
    /// Twenty is the most.
    #[error("box {} is full", .0 + 1)]
    BoxFull(usize),
    /// Someone is already there.
    #[error("that Day-Care place is taken")]
    DayCareTaken,
    /// The PC and the Day-Care refuse Pokémon holding mail.
    #[error("take the mail off this Pokémon first")]
    HoldsMail,
    /// The Day-Care does not take eggs.
    #[error("the Day-Care does not take eggs")]
    IsEgg,
    /// Nobody in that slot.
    #[error("there is no Pokémon there")]
    Empty,
}

impl SaveFile {
    // ---- reading ----

    /// Pokémon in the party, at most six whatever the file says.
    pub fn party_len(&self) -> usize {
        usize::from(self.u8_at(self.layout().party_count)).min(PARTY_CAPACITY)
    }

    /// Pokémon in box `n`; zero for a box that does not exist.
    pub fn box_len(&self, n: usize) -> usize {
        if n >= NUM_BOXES {
            return 0;
        }
        usize::from(self.u8_at(box_offset(n))).min(BOX_CAPACITY)
    }

    /// The box the PC is set to, 0-13.
    pub fn current_box(&self) -> usize {
        usize::from(self.u8_at(self.layout().cur_box) & 0x0F).min(NUM_BOXES - 1)
    }

    /// Set the PC to another box, loading it as the game does.
    pub fn set_current_box(&mut self, n: usize) {
        if n >= NUM_BOXES {
            return;
        }
        let bank: Vec<u8> = self.raw[box_offset(n)..box_offset(n) + BOX_LEN].to_vec();
        self.put(self.layout().cur_box, &[n as u8]);
        self.put(self.layout().current_box, &bank);
    }

    /// Whether the working copy matches the bank. The game discards the
    /// working copy when loading, so a difference is harmless.
    pub fn current_box_in_sync(&self) -> bool {
        let bank = box_offset(self.current_box());
        let work = self.layout().current_box;
        self.raw[bank..bank + BOX_LEN] == self.raw[work..work + BOX_LEN]
    }

    /// Name of box `n`.
    pub fn box_name(&self, n: usize) -> String {
        self.text_at(
            self.layout().box_names + n.min(NUM_BOXES - 1) * BOX_NAME_LEN,
            BOX_NAME_LEN,
        )
    }

    /// Rename box `n`, up to eight characters.
    pub fn set_box_name(&mut self, n: usize, name: &str) -> Result<(), TextError> {
        let bytes = text::encode(name, BOX_NAME_LEN)?;
        self.put(
            self.layout().box_names + n.min(NUM_BOXES - 1) * BOX_NAME_LEN,
            &bytes,
        );
        Ok(())
    }

    /// Whether a slot is occupied.
    pub fn has_mon(&self, slot: Slot) -> bool {
        match slot {
            Slot::Party(i) => i < self.party_len(),
            Slot::Box(n, i) => i < self.box_len(n),
            Slot::DayCare(k) => k < 2 && self.bit_at(self.layout().day_care[k], HAS_MON),
        }
    }

    /// Copy out the Pokémon in a slot.
    pub fn mon(&self, slot: Slot) -> Option<Mon> {
        if !self.has_mon(slot) {
            return None;
        }
        let layout = self.layout();
        Some(match slot {
            Slot::Party(i) => Mon::from_party(
                self.array_at(layout.party_mons + i * PARTY_MON_SIZE),
                self.array_at(layout.party_ots + i * NAME_LEN),
                self.array_at(layout.party_nicks + i * NAME_LEN),
                self.array_at(PARTY_MAIL_BACKUP + i * MAIL_LEN),
                self.u8_at(layout.party_count + 1 + i) == EGG,
            ),
            Slot::Box(n, i) => {
                let base = box_offset(n);
                let record: [u8; BOX_MON_SIZE] = self.array_at(base + BOX_MONS + i * BOX_MON_SIZE);
                Mon::from_box(
                    &record,
                    self.array_at(base + BOX_OTS + i * NAME_LEN),
                    self.array_at(base + BOX_NICKS + i * NAME_LEN),
                    self.u8_at(base + 1 + i) == EGG,
                )
            }
            Slot::DayCare(k) => {
                let base = layout.breed_mon[k];
                let record: [u8; BOX_MON_SIZE] = self.array_at(base + 2 * NAME_LEN);
                Mon::from_box(
                    &record,
                    self.array_at(base + NAME_LEN),
                    self.array_at(base),
                    false,
                )
            }
        })
    }

    // ---- writing ----

    fn put_in_box(&mut self, n: usize, at: usize, bytes: &[u8]) {
        self.put(box_offset(n) + at, bytes);
        if n == self.current_box() {
            self.put(self.layout().current_box + at, bytes);
        }
    }

    /// Write a Pokémon into a slot, no matter who was there. Does not
    /// change how many there are.
    fn write(&mut self, slot: Slot, mon: &Mon) {
        let layout = self.layout();
        let list_id = if mon.is_egg() { EGG } else { mon.species() };
        match slot {
            Slot::Party(i) => {
                self.put(layout.party_count + 1 + i, &[list_id]);
                self.put(layout.party_mons + i * PARTY_MON_SIZE, &mon.data);
                self.put(layout.party_ots + i * NAME_LEN, &mon.ot);
                self.put(layout.party_nicks + i * NAME_LEN, &mon.nick);
                self.put(PARTY_MAIL + i * MAIL_LEN, &mon.mail);
                self.put(PARTY_MAIL_BACKUP + i * MAIL_LEN, &mon.mail);
            }
            Slot::Box(n, i) => {
                self.put_in_box(n, 1 + i, &[list_id]);
                self.put_in_box(n, BOX_MONS + i * BOX_MON_SIZE, &mon.data[..BOX_MON_SIZE]);
                self.put_in_box(n, BOX_OTS + i * NAME_LEN, &mon.ot);
                self.put_in_box(n, BOX_NICKS + i * NAME_LEN, &mon.nick);
            }
            Slot::DayCare(k) => {
                let base = layout.breed_mon[k];
                self.put(base, &mon.nick);
                self.put(base + NAME_LEN, &mon.ot);
                self.put(base + 2 * NAME_LEN, &mon.data[..BOX_MON_SIZE]);
            }
        }
    }

    /// Put an edited Pokémon back where it was. Fails if the slot is
    /// empty or cannot hold it (mail in a box, an egg in the Day-Care).
    pub fn set_mon(&mut self, slot: Slot, mon: &Mon) -> Result<(), StorageError> {
        if !self.has_mon(slot) {
            return Err(StorageError::Empty);
        }
        if !matches!(slot, Slot::Party(_)) {
            // One that already held mail there may stay as it is.
            let had_mail = self.mon(slot).is_some_and(|old| is_mail(old.item()));
            if is_mail(mon.item()) && !had_mail {
                return Err(StorageError::HoldsMail);
            }
        }
        if matches!(slot, Slot::DayCare(_)) && mon.is_egg() {
            return Err(StorageError::IsEgg);
        }
        self.write(slot, mon);
        Ok(())
    }

    fn set_party_len(&mut self, len: usize) {
        let at = self.layout().party_count;
        self.put(at, &[len as u8]);
        self.put(at + 1 + len, &[SENTINEL]);
    }

    fn set_box_len(&mut self, n: usize, len: usize) {
        self.put_in_box(n, 0, &[len as u8]);
        self.put_in_box(n, 1 + len, &[SENTINEL]);
    }

    /// Add to the end of the party.
    pub fn add_to_party(&mut self, mon: &Mon) -> Result<Slot, StorageError> {
        let len = self.party_len();
        if len >= PARTY_CAPACITY {
            return Err(StorageError::PartyFull);
        }
        self.write(Slot::Party(len), mon);
        self.set_party_len(len + 1);
        Ok(Slot::Party(len))
    }

    /// Add to the end of box `n`, with full PP as the PC does.
    pub fn add_to_box(&mut self, n: usize, mon: &Mon) -> Result<Slot, StorageError> {
        let len = self.box_len(n);
        if n >= NUM_BOXES || len >= BOX_CAPACITY {
            return Err(StorageError::BoxFull(n));
        }
        if is_mail(mon.item()) {
            return Err(StorageError::HoldsMail);
        }
        let mut mon = mon.clone();
        mon.restore_pp();
        self.write(Slot::Box(n, len), &mon);
        self.set_box_len(n, len + 1);
        Ok(Slot::Box(n, len))
    }

    /// Leave a Pokémon with the Day-Care man or lady.
    ///
    /// Two left here by the editor do not breed until one of them is
    /// taken out and brought back in the game: only that starts an egg.
    pub fn add_to_day_care(&mut self, k: usize, mon: &Mon) -> Result<Slot, StorageError> {
        let slot = Slot::DayCare(k);
        if k >= 2 || self.has_mon(slot) {
            return Err(StorageError::DayCareTaken);
        }
        if is_mail(mon.item()) {
            return Err(StorageError::HoldsMail);
        }
        if mon.is_egg() {
            return Err(StorageError::IsEgg);
        }
        self.write(slot, mon);
        self.put_bit(self.layout().day_care[k], HAS_MON, true);
        self.put_bit(self.layout().day_care[0], COMPATIBLE, false);
        Ok(slot)
    }

    /// Whether the Day-Care man is holding an egg to be picked up.
    pub fn day_care_has_egg(&self) -> bool {
        self.bit_at(self.layout().day_care[0], HAS_EGG)
    }

    /// Take a Pokémon out of its slot; the ones after it move up.
    pub fn remove(&mut self, slot: Slot) -> Option<Mon> {
        let mon = self.mon(slot)?;
        match slot {
            Slot::Party(i) => {
                let len = self.party_len();
                for j in i + 1..len {
                    if let Some(next) = self.mon(Slot::Party(j)) {
                        self.write(Slot::Party(j - 1), &next);
                    }
                }
                self.set_party_len(len - 1);
                for mail in [PARTY_MAIL, PARTY_MAIL_BACKUP] {
                    self.put(mail + (len - 1) * MAIL_LEN, &[0; MAIL_LEN]);
                }
            }
            Slot::Box(n, i) => {
                let len = self.box_len(n);
                for j in i + 1..len {
                    if let Some(next) = self.mon(Slot::Box(n, j)) {
                        self.write(Slot::Box(n, j - 1), &next);
                    }
                }
                self.set_box_len(n, len - 1);
            }
            Slot::DayCare(k) => {
                self.put_bit(self.layout().day_care[k], HAS_MON, false);
                self.put_bit(self.layout().day_care[0], COMPATIBLE, false);
            }
        }
        Some(mon)
    }

    /// Move the Pokémon in `from` to the end of the party.
    pub fn move_to_party(&mut self, from: Slot) -> Result<Slot, StorageError> {
        let mut mon = self.mon(from).ok_or(StorageError::Empty)?;
        if self.party_len() >= PARTY_CAPACITY {
            return Err(StorageError::PartyFull);
        }
        mon.withdraw();
        if matches!(from, Slot::DayCare(_)) {
            mon.heal();
        }
        self.remove(from);
        self.add_to_party(&mon)
    }

    /// Move the Pokémon in `from` to the end of box `n`.
    pub fn move_to_box(&mut self, from: Slot, n: usize) -> Result<Slot, StorageError> {
        let mon = self.mon(from).ok_or(StorageError::Empty)?;
        self.add_to_box(n, &mon)?;
        self.remove(from);
        Ok(Slot::Box(n, self.box_len(n) - 1))
    }

    /// Move the Pokémon in `from` to a Day-Care place.
    pub fn move_to_day_care(&mut self, from: Slot, k: usize) -> Result<Slot, StorageError> {
        let mon = self.mon(from).ok_or(StorageError::Empty)?;
        let to = self.add_to_day_care(k, &mon)?;
        self.remove(from);
        Ok(to)
    }

    /// Exchange two Pokémon, within or between party and boxes.
    pub fn swap(&mut self, a: Slot, b: Slot) -> Result<(), StorageError> {
        let (mut mon_a, mut mon_b) = (
            self.mon(a).ok_or(StorageError::Empty)?,
            self.mon(b).ok_or(StorageError::Empty)?,
        );
        let in_party = |slot: Slot| matches!(slot, Slot::Party(_));
        if in_party(a) != in_party(b) {
            let (deposited, withdrawn) = if in_party(a) {
                (&mut mon_a, &mut mon_b)
            } else {
                (&mut mon_b, &mut mon_a)
            };
            if is_mail(deposited.item()) {
                return Err(StorageError::HoldsMail);
            }
            deposited.restore_pp();
            withdrawn.withdraw();
        }
        self.write(a, &mon_b);
        self.write(b, &mon_a);
        Ok(())
    }

    /// Every occupied slot in the save.
    pub fn slots(&self) -> Vec<Slot> {
        let party = (0..self.party_len()).map(Slot::Party);
        let boxes = (0..NUM_BOXES).flat_map(|n| (0..self.box_len(n)).map(move |i| Slot::Box(n, i)));
        let day_care = (0..2).map(Slot::DayCare).filter(|&s| self.has_mon(s));
        party.chain(boxes).chain(day_care).collect()
    }

    /// Species-list byte of an occupied party or box slot.
    pub(crate) fn list_id(&self, slot: Slot) -> Option<u8> {
        match slot {
            Slot::Party(i) => Some(self.u8_at(self.layout().party_count + 1 + i)),
            Slot::Box(n, i) => Some(self.u8_at(box_offset(n) + 1 + i)),
            Slot::DayCare(_) => None,
        }
    }

    /// The raw counts of the party (`None`) or a box, before clamping.
    pub(crate) fn raw_count(&self, box_n: Option<usize>) -> u8 {
        self.u8_at(box_n.map_or(self.layout().party_count, box_offset))
    }

    /// Byte range a slot's record takes in the file.
    pub fn slot_span(&self, slot: Slot) -> core::ops::Range<usize> {
        let layout = self.layout();
        let (at, len) = match slot {
            Slot::Party(i) => (
                layout.party_mons + i.min(PARTY_CAPACITY - 1) * PARTY_MON_SIZE,
                PARTY_MON_SIZE,
            ),
            Slot::Box(n, i) => (
                box_offset(n.min(NUM_BOXES - 1))
                    + BOX_MONS
                    + i.min(BOX_CAPACITY - 1) * BOX_MON_SIZE,
                BOX_MON_SIZE,
            ),
            Slot::DayCare(k) => (layout.breed_mon[k.min(1)] + 2 * NAME_LEN, BOX_MON_SIZE),
        };
        at..at + len
    }
}
