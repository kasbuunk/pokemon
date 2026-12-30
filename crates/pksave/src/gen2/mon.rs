//! One Pokémon, copied out of a save.

use super::data::{self, base_stats, move_info};
use super::offsets::{BOX_MON_SIZE, MAIL_LEN, NAME_LEN, PARTY_MON_SIZE};
use super::text::{self, TextError};
use crate::gen1::stats::{
    calc_stat, compose_pp, current_pp, exp_for_level, level_for_exp, max_pp, pp_ups,
};

pub use crate::gen1::stats::Dvs;

/// Highest species id, Celebi. Ids are National Dex numbers.
pub const SPECIES_COUNT: u8 = 251;
/// Unown's species id.
pub const UNOWN: u8 = 201;
/// What the species lists hold for an egg.
pub const EGG: u8 = 0xFD;
/// Nickname of every egg.
pub const EGG_NAME: &str = "EGG";

// Record layout (`box_struct` and `party_struct` in macros/ram.asm).
const SPECIES: usize = 0x00;
const ITEM: usize = 0x01;
const MOVES: usize = 0x02;
const OT_ID: usize = 0x06;
const EXP: usize = 0x08;
const STAT_EXP: usize = 0x0B;
const DVS: usize = 0x15;
const PP: usize = 0x17;
const HAPPINESS: usize = 0x1B;
const POKERUS: usize = 0x1C;
const CAUGHT: usize = 0x1D;
const LEVEL: usize = 0x1F;
const STATUS: usize = 0x20;
const HP: usize = 0x22;
const STATS: usize = 0x24;

/// Male, female or neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gender {
    /// ♂
    Male,
    /// ♀
    Female,
    /// No gender, such as Magnemite.
    Genderless,
}

/// The values shown on the stats page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Stats {
    pub max_hp: u16,
    pub attack: u16,
    pub defense: u16,
    pub speed: u16,
    pub sp_attack: u16,
    pub sp_defense: u16,
}

/// Whether the Pokémon ever had Pokérus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pokerus {
    /// Never infected.
    None,
    /// Infected and contagious, for this many more days.
    Active(u8),
    /// Had it; keeps the training bonus and cannot catch it again.
    Cured,
}

/// Where and when a Pokémon was caught. Only Crystal records this; in
/// Gold and Silver the bytes are always zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CaughtData {
    /// 0 = unknown, 1 = morning, 2 = day, 3 = night.
    pub time: u8,
    /// Level it was met at, 0-63.
    pub level: u8,
    /// Landmark id (see [`data::LANDMARK_NAMES`]), 0-127.
    pub landmark: u8,
    /// Whether the original trainer is a girl.
    pub trainer_female: bool,
}

/// A Pokémon with its names and held mail, detached from the save.
///
/// Holds the full party record. For one that came out of a box or the
/// Day-Care the party-only part (status, HP, stats) is filled in the way
/// the game does on withdrawal. Setters change only their own bytes and
/// what the game derives from them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mon {
    pub(crate) data: [u8; PARTY_MON_SIZE],
    pub(crate) ot: [u8; NAME_LEN],
    pub(crate) nick: [u8; NAME_LEN],
    pub(crate) mail: [u8; MAIL_LEN],
    egg: bool,
}

/// Whether `item` is a letter. The games do not let a Pokémon take one
/// into the PC or the Day-Care.
pub fn is_mail(item: u8) -> bool {
    item == 0x9E || (0xB5..=0xBD).contains(&item)
}

impl Mon {
    /// A healthy Pokémon of the given species and level, knowing Pound,
    /// owned by the given trainer.
    pub fn new(species: u8, level: u8, ot_name: &str, ot_id: u16) -> Mon {
        let mut mon = Mon {
            data: [0; PARTY_MON_SIZE],
            ot: [text::TERMINATOR; NAME_LEN],
            nick: [text::TERMINATOR; NAME_LEN],
            mail: [0; MAIL_LEN],
            egg: false,
        };
        mon.data[SPECIES] = species;
        mon.data[OT_ID..OT_ID + 2].copy_from_slice(&ot_id.to_be_bytes());
        mon.data[HAPPINESS] = 70;
        mon.set_dvs(Dvs {
            attack: 9,
            defense: 8,
            speed: 8,
            special: 8,
        });
        mon.set_level(level);
        mon.set_move(0, 1);
        let _ = mon.set_ot_name(ot_name);
        mon.reset_nickname();
        mon.heal();
        mon
    }

    pub(crate) fn from_party(
        data: [u8; PARTY_MON_SIZE],
        ot: [u8; NAME_LEN],
        nick: [u8; NAME_LEN],
        mail: [u8; MAIL_LEN],
        egg: bool,
    ) -> Mon {
        Mon {
            data,
            ot,
            nick,
            mail,
            egg,
        }
    }

    pub(crate) fn from_box(
        record: &[u8],
        ot: [u8; NAME_LEN],
        nick: [u8; NAME_LEN],
        egg: bool,
    ) -> Mon {
        let mut data = [0; PARTY_MON_SIZE];
        data[..BOX_MON_SIZE].copy_from_slice(&record[..BOX_MON_SIZE]);
        let mut mon = Mon {
            data,
            ot,
            nick,
            mail: [0; MAIL_LEN],
            egg,
        };
        mon.fill_party_part();
        mon
    }

    /// Stats from scratch, no status, full HP (an egg has none).
    fn fill_party_part(&mut self) {
        self.data[STATUS] = 0;
        self.write_stats();
        let hp = if self.egg { 0 } else { self.stats().max_hp };
        self.put_u16(HP, hp);
    }

    /// Make it what the game makes of a withdrawn Pokémon: the level
    /// follows from experience and everything derived is new.
    pub(crate) fn withdraw(&mut self) {
        self.data[LEVEL] = self.level_from_exp();
        self.fill_party_part();
    }

    /// The party record.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    fn u16_at(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.data[at], self.data[at + 1]])
    }

    fn put_u16(&mut self, at: usize, value: u16) {
        self.data[at..at + 2].copy_from_slice(&value.to_be_bytes());
    }

    // ---- identity ----

    /// Species id, also for an egg.
    pub fn species(&self) -> u8 {
        self.data[SPECIES]
    }

    /// Change the species, keeping the level. A nickname that was just
    /// the species name follows along.
    pub fn set_species(&mut self, species: u8) {
        let level = self.level();
        let default_name = self.has_default_nickname();
        self.data[SPECIES] = species;
        self.set_level(level);
        if default_name {
            self.reset_nickname();
        }
    }

    /// Display name of the species.
    pub fn species_name(&self) -> &'static str {
        data::SPECIES_NAMES
            .get(usize::from(self.species()))
            .copied()
            .unwrap_or("")
    }

    /// The two type ids; equal for a single type.
    pub fn types(&self) -> (u8, u8) {
        let base = base_stats(self.species());
        (base.type1, base.type2)
    }

    /// Whether this is an unhatched egg.
    pub fn is_egg(&self) -> bool {
        self.egg
    }

    /// Turn it into an egg about to hatch, or hatch it.
    ///
    /// An egg keeps its remaining cycles where a hatched Pokémon has its
    /// happiness, so that byte is set to fit.
    pub fn set_egg(&mut self, egg: bool) {
        if self.egg == egg {
            return;
        }
        self.egg = egg;
        if egg {
            self.set_level(5);
            self.data[HAPPINESS] = 1;
            let _ = self.set_nickname(EGG_NAME);
            self.data[STATUS] = 0;
            self.put_u16(HP, 0);
        } else {
            self.data[HAPPINESS] = 120;
            self.reset_nickname();
            self.heal();
        }
    }

    /// Decoded nickname.
    pub fn nickname(&self) -> String {
        text::decode(&self.nick)
    }

    /// Set the nickname, up to ten characters.
    pub fn set_nickname(&mut self, name: &str) -> Result<(), TextError> {
        self.nick = encode_name(name)?;
        Ok(())
    }

    /// Whether the nickname is just the species name.
    pub fn has_default_nickname(&self) -> bool {
        !self.egg && self.nickname() == self.species_name()
    }

    /// Name it after its species.
    pub fn reset_nickname(&mut self) {
        let _ = self.set_nickname(self.species_name());
    }

    /// Decoded name of the original trainer.
    pub fn ot_name(&self) -> String {
        text::decode(&self.ot)
    }

    /// Set the original trainer's name.
    pub fn set_ot_name(&mut self, name: &str) -> Result<(), TextError> {
        self.ot = encode_name(name)?;
        Ok(())
    }

    /// Trainer ID of the original trainer.
    pub fn ot_id(&self) -> u16 {
        self.u16_at(OT_ID)
    }

    /// Set the original trainer's ID.
    pub fn set_ot_id(&mut self, id: u16) {
        self.put_u16(OT_ID, id);
    }

    /// Held item id, 0 for none.
    pub fn item(&self) -> u8 {
        self.data[ITEM]
    }

    /// Give it an item. A letter without a message would be garbage, so
    /// new mail starts out blank.
    pub fn set_item(&mut self, item: u8) {
        if is_mail(item) {
            self.mail = [text::TERMINATOR; MAIL_LEN];
            // wMail: author id, species and type close the record.
            self.mail[0x2B..0x2D].copy_from_slice(&self.data[OT_ID..OT_ID + 2]);
            self.mail[0x2D] = self.species();
            self.mail[0x2E] = item;
        } else if is_mail(self.item()) {
            self.mail = [0; MAIL_LEN];
        }
        self.data[ITEM] = item;
    }

    // ---- growth ----

    /// The stored level.
    pub fn level(&self) -> u8 {
        self.data[LEVEL]
    }

    /// The level its experience is worth.
    pub fn level_from_exp(&self) -> u8 {
        level_for_exp(base_stats(self.species()).growth_rate, self.exp())
    }

    /// Set the level (1-100) with the least experience it takes.
    pub fn set_level(&mut self, level: u8) {
        let level = level.clamp(1, 100);
        let growth = base_stats(self.species()).growth_rate;
        self.data[LEVEL] = level;
        self.put_exp(exp_for_level(growth, level));
        self.recalculate();
    }

    /// Total experience.
    pub fn exp(&self) -> u32 {
        u32::from_be_bytes([0, self.data[EXP], self.data[EXP + 1], self.data[EXP + 2]])
    }

    fn put_exp(&mut self, exp: u32) {
        self.data[EXP..EXP + 3].copy_from_slice(&exp.min(0xFF_FFFF).to_be_bytes()[1..]);
    }

    /// Set the experience; the level follows.
    pub fn set_exp(&mut self, exp: u32) {
        self.put_exp(exp);
        self.data[LEVEL] = self.level_from_exp();
        self.recalculate();
    }

    /// The most experience this species can have, that of level 100.
    pub fn max_exp(&self) -> u32 {
        exp_for_level(base_stats(self.species()).growth_rate, 100)
    }

    /// Determinant values.
    pub fn dvs(&self) -> Dvs {
        Dvs::unpack([self.data[DVS], self.data[DVS + 1]])
    }

    /// Set the determinant values, and with them gender, shininess,
    /// Unown's letter and Hidden Power.
    pub fn set_dvs(&mut self, dvs: Dvs) {
        self.data[DVS..DVS + 2].copy_from_slice(&dvs.pack());
        self.recalculate();
    }

    /// Stat experience: HP, Attack, Defense, Speed, Special.
    pub fn stat_exp(&self) -> [u16; 5] {
        core::array::from_fn(|i| self.u16_at(STAT_EXP + 2 * i))
    }

    /// Set all stat experience.
    pub fn set_stat_exp(&mut self, values: [u16; 5]) {
        for (i, value) in values.into_iter().enumerate() {
            self.put_u16(STAT_EXP + 2 * i, value);
        }
        self.recalculate();
    }

    /// The stats as stored.
    pub fn stats(&self) -> Stats {
        let at = |i: usize| self.u16_at(STATS + 2 * i);
        Stats {
            max_hp: at(0),
            attack: at(1),
            defense: at(2),
            speed: at(3),
            sp_attack: at(4),
            sp_defense: at(5),
        }
    }

    /// The stats the game computes for the stored level.
    pub fn expected_stats(&self) -> Stats {
        let base = base_stats(self.species());
        let dvs = self.dvs();
        let [hp, attack, defense, speed, special] = self.stat_exp();
        let level = self.level();
        Stats {
            max_hp: calc_stat(base.hp, dvs.hp_dv(), hp, level, true),
            attack: calc_stat(base.attack, dvs.attack, attack, level, false),
            defense: calc_stat(base.defense, dvs.defense, defense, level, false),
            speed: calc_stat(base.speed, dvs.speed, speed, level, false),
            sp_attack: calc_stat(base.sp_attack, dvs.special, special, level, false),
            sp_defense: calc_stat(base.sp_defense, dvs.special, special, level, false),
        }
    }

    fn write_stats(&mut self) {
        let s = self.expected_stats();
        let values = [
            s.max_hp,
            s.attack,
            s.defense,
            s.speed,
            s.sp_attack,
            s.sp_defense,
        ];
        for (i, value) in values.into_iter().enumerate() {
            self.put_u16(STATS + 2 * i, value);
        }
    }

    /// Bring the stored stats in line. Damage taken stays the same, and
    /// a fainted Pokémon stays fainted.
    pub fn recalculate(&mut self) {
        let damage = self.stats().max_hp.saturating_sub(self.hp());
        let fainted = self.hp() == 0;
        self.write_stats();
        if !fainted && !self.egg {
            let hp = self.stats().max_hp.saturating_sub(damage).max(1);
            self.put_u16(HP, hp);
        }
    }

    /// Current HP.
    pub fn hp(&self) -> u16 {
        self.u16_at(HP)
    }

    /// Set the current HP, at most the maximum.
    pub fn set_hp(&mut self, hp: u16) {
        self.put_u16(HP, hp.min(self.stats().max_hp));
    }

    /// Status byte: bits 0-2 sleep turns, 3 poison, 4 burn, 5 freeze,
    /// 6 paralysis.
    pub fn status(&self) -> u8 {
        self.data[STATUS]
    }

    /// Set the status byte.
    pub fn set_status(&mut self, status: u8) {
        self.data[STATUS] = status;
    }

    /// What a Pokémon Center does: HP, PP and status.
    pub fn heal(&mut self) {
        self.restore_pp();
        if !self.egg {
            self.data[STATUS] = 0;
            let max = self.stats().max_hp;
            self.put_u16(HP, max);
        }
    }

    // ---- moves ----

    /// The four move ids, 0 for an empty slot.
    pub fn moves(&self) -> [u8; 4] {
        core::array::from_fn(|i| self.data[MOVES + i])
    }

    /// Put a move in slot `i` with full PP. Ignores a slot past the
    /// fourth.
    pub fn set_move(&mut self, i: usize, id: u8) {
        if i < 4 {
            self.data[MOVES + i] = id;
            self.data[PP + i] = move_info(id).pp & 0x3F;
        }
    }

    /// Current PP and PP Ups of slot `i`.
    pub fn pp(&self, i: usize) -> (u8, u8) {
        let byte = self.data[PP + i.min(3)];
        (current_pp(byte), pp_ups(byte))
    }

    /// Most PP slot `i` can have with its PP Ups.
    pub fn max_pp(&self, i: usize) -> u8 {
        max_pp(move_info(self.moves()[i.min(3)]).pp, self.pp(i).1)
    }

    /// Set the current PP of slot `i`.
    pub fn set_pp(&mut self, i: usize, pp: u8) {
        let ups = self.pp(i).1;
        self.data[PP + i.min(3)] = compose_pp(pp, ups);
    }

    /// Set the PP Ups (0-3) of slot `i`. PP rises along with the
    /// maximum, as when using a PP Up.
    pub fn set_pp_ups(&mut self, i: usize, ups: u8) {
        let used = self.max_pp(i).saturating_sub(self.pp(i).0);
        self.data[PP + i.min(3)] = compose_pp(0, ups.min(3));
        self.set_pp(i, self.max_pp(i).saturating_sub(used));
    }

    pub(crate) fn restore_pp(&mut self) {
        for i in 0..4 {
            self.set_pp(i, self.max_pp(i));
        }
    }

    // ---- everything new in Gen 2 ----

    /// Happiness; for an egg the cycles left until it hatches.
    pub fn happiness(&self) -> u8 {
        self.data[HAPPINESS]
    }

    /// Set the happiness, or an egg's remaining cycles.
    pub fn set_happiness(&mut self, value: u8) {
        self.data[HAPPINESS] = value;
    }

    /// Pokérus state.
    pub fn pokerus(&self) -> Pokerus {
        match self.data[POKERUS] {
            0 => Pokerus::None,
            b if b & 0x0F == 0 => Pokerus::Cured,
            b => Pokerus::Active(b & 0x0F),
        }
    }

    /// Set the Pokérus state, keeping the strain if there was one.
    pub fn set_pokerus(&mut self, state: Pokerus) {
        let strain = match self.data[POKERUS] & 0xF0 {
            0 => 0x10,
            strain => strain,
        };
        self.data[POKERUS] = match state {
            Pokerus::None => 0,
            Pokerus::Active(days) => strain | days.clamp(1, 15),
            Pokerus::Cured => strain,
        };
    }

    /// Where it was caught (Crystal).
    pub fn caught(&self) -> CaughtData {
        let [a, b] = [self.data[CAUGHT], self.data[CAUGHT + 1]];
        CaughtData {
            time: a >> 6,
            level: a & 0x3F,
            landmark: b & 0x7F,
            trainer_female: b & 0x80 != 0,
        }
    }

    /// Set where it was caught (Crystal).
    pub fn set_caught(&mut self, caught: CaughtData) {
        self.data[CAUGHT] = caught.time << 6 | (caught.level & 0x3F);
        self.data[CAUGHT + 1] = u8::from(caught.trainer_female) << 7 | (caught.landmark & 0x7F);
    }

    /// Whether the DVs make it shiny.
    pub fn is_shiny(&self) -> bool {
        let dvs = self.dvs();
        dvs.attack & 2 != 0 && dvs.defense == 10 && dvs.speed == 10 && dvs.special == 10
    }

    /// Make it shiny, or not. Stays as close to its gender and Attack as
    /// the rules allow: a species with few females has no shiny ones.
    pub fn set_shiny(&mut self, shiny: bool) {
        if shiny == self.is_shiny() {
            return;
        }
        let gender = self.gender();
        let mut dvs = self.dvs();
        if shiny {
            (dvs.defense, dvs.speed, dvs.special) = (10, 10, 10);
            let species = self.species();
            let candidates = [15, 14, 11, 10, 7, 6, 3, 2];
            dvs.attack = candidates
                .into_iter()
                .find(|&attack| gender_of(species, Dvs { attack, ..dvs }) == gender)
                .unwrap_or(15);
        } else {
            dvs.special = 11;
        }
        self.set_dvs(dvs);
    }

    /// Gender, from the Attack and Speed DVs.
    pub fn gender(&self) -> Gender {
        gender_of(self.species(), self.dvs())
    }

    /// Whether [`Mon::set_gender`] has anything to choose for this
    /// species.
    pub fn can_change_gender(&self) -> bool {
        !matches!(base_stats(self.species()).gender_ratio, 0 | 254 | 255)
    }

    /// Change the gender by moving the Attack DV no further than needed.
    /// Does nothing for a species with only one.
    pub fn set_gender(&mut self, gender: Gender) {
        let dvs = self.dvs();
        let species = self.species();
        let shiny = self.is_shiny();
        let best = (0..16)
            .map(|attack| Dvs { attack, ..dvs })
            .filter(|&d| gender_of(species, d) == gender)
            .min_by_key(|d| {
                let stays_shiny = !shiny || d.attack & 2 != 0;
                (!stays_shiny, d.attack.abs_diff(dvs.attack))
            });
        if let Some(dvs) = best {
            self.set_dvs(dvs);
        }
    }

    /// Which letter an Unown is, 0 = A to 25 = Z.
    pub fn unown_letter(&self) -> u8 {
        letter_of(self.dvs())
    }

    /// Change an Unown's letter, keeping the DV bits that do not matter.
    pub fn set_unown_letter(&mut self, letter: u8) {
        let bits = letter.min(25) * 10;
        let mix = |dv: u8, shift: u8| dv & 0b1001 | (bits >> shift & 3) << 1;
        let dvs = self.dvs();
        self.set_dvs(Dvs {
            attack: mix(dvs.attack, 6),
            defense: mix(dvs.defense, 4),
            speed: mix(dvs.speed, 2),
            special: mix(dvs.special, 0),
        });
    }

    /// Type id and power of its Hidden Power.
    pub fn hidden_power(&self) -> (u8, u8) {
        let d = self.dvs();
        let index = (d.attack & 3) << 2 | (d.defense & 3);
        // engine/battle/hidden_power.asm: skip Normal, Bird and the gap
        // between the physical and special types.
        let mut type_ = index + 1;
        if type_ >= 6 {
            type_ += 1;
        }
        if type_ >= 10 {
            type_ += 10;
        }
        let top = |dv: u8| dv >> 3;
        let bits = top(d.attack) << 3 | top(d.defense) << 2 | top(d.speed) << 1 | top(d.special);
        let power = (bits * 5 + (d.special & 3)) / 2 + 31;
        (type_, power)
    }
}

fn encode_name(name: &str) -> Result<[u8; NAME_LEN], TextError> {
    let mut out = [text::TERMINATOR; NAME_LEN];
    out.copy_from_slice(&text::encode(name, NAME_LEN)?);
    Ok(out)
}

/// `GetGender` in engine/pokemon/mon_stats.asm.
fn gender_of(species: u8, dvs: Dvs) -> Gender {
    match base_stats(species).gender_ratio {
        255 => Gender::Genderless,
        0 => Gender::Male,
        254 => Gender::Female,
        ratio if ratio < (dvs.attack << 4 | dvs.speed) => Gender::Male,
        _ => Gender::Female,
    }
}

/// `GetUnownLetter`: the middle two bits of each DV, divided by ten.
fn letter_of(dvs: Dvs) -> u8 {
    let mid = |dv: u8| dv >> 1 & 3;
    (mid(dvs.attack) << 6 | mid(dvs.defense) << 4 | mid(dvs.speed) << 2 | mid(dvs.special)) / 10
}
