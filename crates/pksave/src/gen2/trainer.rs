//! Trainer fields: names, money, badges, options, play time, Pokédex.

use super::mon::{SPECIES_COUNT, UNOWN};
use super::offsets::{self, NAME_LEN, PLAYER_NAME_MAX};
use super::save::SaveFile;
use super::text::{self, TextError};

/// Most money you or Mom can have.
pub const MAX_MONEY: u32 = 999_999;
/// Most coins the coin case holds.
pub const MAX_COINS: u16 = 9_999;
/// Hours at which the clock stops.
pub const MAX_HOURS: u16 = 999;

/// Badges in the order of their bits, Johto first.
pub const BADGE_NAMES: [&str; 16] = [
    "Zephyr", "Hive", "Plain", "Fog", "Mineral", "Storm", "Glacier", "Rising", "Boulder",
    "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth",
];

/// Time played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayTime {
    /// Whole hours, up to [`MAX_HOURS`].
    pub hours: u16,
    /// 0-59.
    pub minutes: u8,
    /// 0-59.
    pub seconds: u8,
    /// 0-59.
    pub frames: u8,
    /// The clock reached its end and stopped.
    pub maxed: bool,
}

/// Text speed option.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum TextSpeed {
    Fast,
    Medium,
    Slow,
}

/// The Pokégear and its cards, in the order of their bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Pokegear {
    MapCard = 0,
    RadioCard = 1,
    PhoneCard = 2,
    ExpnCard = 3,
    Obtained = 7,
}

impl SaveFile {
    /// Your name.
    pub fn player_name(&self) -> String {
        self.text_at(offsets::PLAYER_NAME, NAME_LEN)
    }

    /// Set your name, up to seven characters.
    pub fn set_player_name(&mut self, name: &str) -> Result<(), TextError> {
        self.set_short_name(offsets::PLAYER_NAME, name)
    }

    /// Your rival's name.
    pub fn rival_name(&self) -> String {
        self.text_at(offsets::RIVAL_NAME, NAME_LEN)
    }

    /// Set your rival's name, up to seven characters.
    pub fn set_rival_name(&mut self, name: &str) -> Result<(), TextError> {
        self.set_short_name(offsets::RIVAL_NAME, name)
    }

    fn set_short_name(&mut self, at: usize, name: &str) -> Result<(), TextError> {
        text::encode(name, PLAYER_NAME_MAX + 1)?;
        let bytes = text::encode(name, NAME_LEN)?;
        self.put(at, &bytes);
        Ok(())
    }

    /// Your trainer ID.
    pub fn player_id(&self) -> u16 {
        self.u16_at(offsets::PLAYER_ID)
    }

    /// Set your trainer ID. Pokémon you caught keep the old one and count
    /// as traded.
    pub fn set_player_id(&mut self, id: u16) {
        self.put(offsets::PLAYER_ID, &id.to_be_bytes());
    }

    /// Whether you play as the girl; `None` in Gold and Silver.
    pub fn player_female(&self) -> Option<bool> {
        self.layout().player_gender.map(|at| self.bit_at(at, 0))
    }

    /// Play as the boy or the girl. Does nothing in Gold and Silver.
    pub fn set_player_female(&mut self, female: bool) {
        if let Some(at) = self.layout().player_gender {
            self.put_bit(at, 0, female);
        }
    }

    /// Money in your wallet.
    pub fn money(&self) -> u32 {
        self.u24_at(self.layout().money)
    }

    /// Set your money, at most [`MAX_MONEY`].
    pub fn set_money(&mut self, value: u32) {
        let bytes = value.min(MAX_MONEY).to_be_bytes();
        self.put(self.layout().money, &bytes[1..]);
    }

    /// Money Mom keeps for you.
    pub fn moms_money(&self) -> u32 {
        self.u24_at(self.layout().moms_money)
    }

    /// Set the money Mom keeps, at most [`MAX_MONEY`].
    pub fn set_moms_money(&mut self, value: u32) {
        let bytes = value.min(MAX_MONEY).to_be_bytes();
        self.put(self.layout().moms_money, &bytes[1..]);
    }

    /// Game Corner coins.
    pub fn coins(&self) -> u16 {
        self.u16_at(self.layout().coins)
    }

    /// Set the coins, at most [`MAX_COINS`].
    pub fn set_coins(&mut self, value: u16) {
        self.put(self.layout().coins, &value.min(MAX_COINS).to_be_bytes());
    }

    /// Whether you have badge `i` of [`BADGE_NAMES`].
    pub fn badge(&self, i: usize) -> bool {
        i < 16 && self.bit_at(self.layout().badges, i)
    }

    /// Give or take badge `i` of [`BADGE_NAMES`].
    pub fn set_badge(&mut self, i: usize, value: bool) {
        if i < 16 {
            self.put_bit(self.layout().badges, i, value);
        }
    }

    /// Number of badges, 0-16.
    pub fn badge_count(&self) -> u32 {
        (0..16).map(|i| u32::from(self.badge(i))).sum()
    }

    /// Whether you have the Pokégear or one of its cards.
    pub fn pokegear(&self, part: Pokegear) -> bool {
        self.bit_at(self.layout().pokegear_flags, part as usize)
    }

    /// Give or take the Pokégear or a card.
    pub fn set_pokegear(&mut self, part: Pokegear, value: bool) {
        self.put_bit(self.layout().pokegear_flags, part as usize, value);
    }

    /// Whether you have the Pokédex.
    pub fn has_pokedex(&self) -> bool {
        self.bit_at(self.layout().status_flags, 0)
    }

    /// Give or take the Pokédex itself.
    pub fn set_has_pokedex(&mut self, value: bool) {
        self.put_bit(self.layout().status_flags, 0, value);
    }

    // ---- options ----

    /// Text speed; `None` if the file has a value the menu does not.
    pub fn text_speed(&self) -> Option<TextSpeed> {
        match self.u8_at(offsets::OPTIONS) & 7 {
            1 => Some(TextSpeed::Fast),
            3 => Some(TextSpeed::Medium),
            5 => Some(TextSpeed::Slow),
            _ => None,
        }
    }

    /// Set the text speed.
    pub fn set_text_speed(&mut self, speed: TextSpeed) {
        let delay = match speed {
            TextSpeed::Fast => 1,
            TextSpeed::Medium => 3,
            TextSpeed::Slow => 5,
        };
        let old = self.u8_at(offsets::OPTIONS);
        self.put(offsets::OPTIONS, &[old & !7 | delay]);
    }

    /// Whether battles show their animations.
    pub fn battle_scene(&self) -> bool {
        !self.bit_at(offsets::OPTIONS, 7)
    }

    /// Turn battle animations on or off.
    pub fn set_battle_scene(&mut self, on: bool) {
        self.put_bit(offsets::OPTIONS, 7, !on);
    }

    /// Whether the battle style is Set instead of Shift.
    pub fn battle_style_set(&self) -> bool {
        self.bit_at(offsets::OPTIONS, 6)
    }

    /// Choose the battle style.
    pub fn set_battle_style_set(&mut self, set: bool) {
        self.put_bit(offsets::OPTIONS, 6, set);
    }

    /// Whether the sound is stereo.
    pub fn stereo(&self) -> bool {
        self.bit_at(offsets::OPTIONS, 5)
    }

    /// Choose stereo or mono.
    pub fn set_stereo(&mut self, on: bool) {
        self.put_bit(offsets::OPTIONS, 5, on);
    }

    /// Text box frame, 0-7 (the game counts from 1).
    pub fn frame(&self) -> u8 {
        self.u8_at(offsets::OPTIONS + 2) & 7
    }

    /// Choose the text box frame, 0-7.
    pub fn set_frame(&mut self, frame: u8) {
        let old = self.u8_at(offsets::OPTIONS + 2);
        self.put(offsets::OPTIONS + 2, &[old & !7 | frame & 7]);
    }

    // ---- play time ----

    /// Time played.
    pub fn play_time(&self) -> PlayTime {
        let at = self.layout().game_time;
        PlayTime {
            maxed: self.bit_at(at, 0),
            hours: self.u16_at(at + 1),
            minutes: self.u8_at(at + 3),
            seconds: self.u8_at(at + 4),
            frames: self.u8_at(at + 5),
        }
    }

    /// Set the time played.
    pub fn set_play_time(&mut self, t: PlayTime) {
        let at = self.layout().game_time;
        let [hi, lo] = t.hours.min(MAX_HOURS).to_be_bytes();
        self.put_bit(at, 0, t.maxed);
        self.put(
            at + 1,
            &[
                hi,
                lo,
                t.minutes.min(59),
                t.seconds.min(59),
                t.frames.min(59),
            ],
        );
    }

    // ---- Pokédex ----

    /// Whether you have had species `dex` (1-251).
    pub fn dex_caught(&self, dex: u8) -> bool {
        (1..=SPECIES_COUNT).contains(&dex)
            && self.bit_at(self.layout().dex_caught, usize::from(dex) - 1)
    }

    /// Mark a species as caught or not. Caught implies seen.
    pub fn set_dex_caught(&mut self, dex: u8, caught: bool) {
        if (1..=SPECIES_COUNT).contains(&dex) {
            self.put_bit(self.layout().dex_caught, usize::from(dex) - 1, caught);
            if caught {
                self.set_dex_seen(dex, true);
            }
        }
    }

    /// Whether you have seen species `dex` (1-251).
    pub fn dex_seen(&self, dex: u8) -> bool {
        (1..=SPECIES_COUNT).contains(&dex)
            && self.bit_at(self.layout().dex_seen, usize::from(dex) - 1)
    }

    /// Mark a species as seen or not. Not seen implies not caught.
    pub fn set_dex_seen(&mut self, dex: u8, seen: bool) {
        if (1..=SPECIES_COUNT).contains(&dex) {
            self.put_bit(self.layout().dex_seen, usize::from(dex) - 1, seen);
            if !seen {
                self.put_bit(self.layout().dex_caught, usize::from(dex) - 1, false);
            }
            // The game draws Unown's picture from the first letter seen.
            let first = self.layout().first_unown_seen;
            if dex == UNOWN && seen && self.u8_at(first) == 0 {
                self.put(first, &[1]);
            }
        }
    }

    /// Species caught and species seen.
    pub fn dex_counts(&self) -> (usize, usize) {
        let count = |f: &dyn Fn(u8) -> bool| (1..=SPECIES_COUNT).filter(|&d| f(d)).count();
        (count(&|d| self.dex_caught(d)), count(&|d| self.dex_seen(d)))
    }

    /// Unown letters in the Unown mode of the Pokédex, 0 = A, in the
    /// order they were caught.
    pub fn unown_dex(&self) -> Vec<u8> {
        let list: [u8; 26] = self.array_at(self.layout().unown_dex);
        list.into_iter()
            .take_while(|&letter| letter != 0)
            .map(|letter| letter - 1)
            .collect()
    }

    /// Add or remove an Unown letter (0 = A) from the Unown Pokédex.
    pub fn set_unown_caught(&mut self, letter: u8, caught: bool) {
        if letter >= 26 {
            return;
        }
        let mut letters = self.unown_dex();
        let had = letters.contains(&letter);
        if caught == had {
            return;
        }
        if caught {
            letters.truncate(25);
            letters.push(letter);
        } else {
            letters.retain(|&l| l != letter);
        }
        let mut list = [0; 26];
        for (to, letter) in list.iter_mut().zip(letters) {
            *to = letter + 1;
        }
        self.put(self.layout().unown_dex, &list);
    }

    /// Whether puzzle `i` (0-3) of the Ruins of Alph is solved, which
    /// lets its group of Unown letters appear.
    pub fn unowns_unlocked(&self, i: usize) -> bool {
        self.bit_at(self.layout().unlocked_unowns, i.min(3))
    }

    /// Unlock a group of Unown letters, or lock it again.
    pub fn set_unowns_unlocked(&mut self, i: usize, value: bool) {
        self.put_bit(self.layout().unlocked_unowns, i.min(3), value);
    }
}
