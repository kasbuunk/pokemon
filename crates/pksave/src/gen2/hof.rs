//! Hall of Fame: the last thirty teams, newest first.

use super::mon::Dvs;
use super::offsets::{HOF_MON_LEN, HOF_TEAMS, HOF_TEAM_LEN, PARTY_CAPACITY};
use super::save::SaveFile;
use super::text::{self, TextError};

/// Nickname length in a record: ten characters, no room for more.
const NICK_LEN: usize = 10;

/// One Pokémon in the Hall of Fame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HofMon {
    /// Species id.
    pub species: u8,
    /// Trainer ID of its original trainer.
    pub ot_id: u16,
    /// Determinant values, for gender and shininess.
    pub dvs: Dvs,
    /// Level.
    pub level: u8,
    /// Nickname, up to ten characters.
    pub nickname: String,
}

/// One entry: a team and which win it was.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HofTeam {
    /// How many times the player had won by then; 0 marks no entry.
    pub win: u8,
    /// Up to six Pokémon.
    pub mons: Vec<HofMon>,
}

impl SaveFile {
    fn hof_at(&self, t: usize) -> usize {
        self.layout().hall_of_fame + t.min(HOF_TEAMS - 1) * HOF_TEAM_LEN
    }

    /// How often you entered the Hall of Fame.
    pub fn hof_count(&self) -> u8 {
        self.u8_at(self.layout().hall_of_fame_count)
    }

    /// Set how often you entered the Hall of Fame.
    pub fn set_hof_count(&mut self, count: u8) {
        self.put(self.layout().hall_of_fame_count, &[count]);
    }

    /// Number of stored teams.
    pub fn hof_len(&self) -> usize {
        (0..HOF_TEAMS)
            .take_while(|&t| self.u8_at(self.hof_at(t)) != 0)
            .count()
    }

    /// Entry `t`, 0 = the newest.
    pub fn hof_team(&self, t: usize) -> HofTeam {
        let at = self.hof_at(t);
        let mons = (0..PARTY_CAPACITY)
            .map(|i| self.array_at::<HOF_MON_LEN>(at + 1 + i * HOF_MON_LEN))
            .take_while(|rec| rec[0] != 0 && rec[0] != 0xFF)
            .map(|rec| HofMon {
                species: rec[0],
                ot_id: u16::from_be_bytes([rec[1], rec[2]]),
                dvs: Dvs::unpack([rec[3], rec[4]]),
                level: rec[5],
                nickname: text::decode(&rec[6..]),
            })
            .collect();
        HofTeam {
            win: self.u8_at(at),
            mons,
        }
    }

    /// Write entry `t`. More than six Pokémon are cut off.
    pub fn set_hof_team(&mut self, t: usize, team: &HofTeam) -> Result<(), TextError> {
        let mut bytes = vec![team.win];
        for mon in team.mons.iter().take(PARTY_CAPACITY) {
            bytes.push(mon.species);
            bytes.extend(mon.ot_id.to_be_bytes());
            bytes.extend(mon.dvs.pack());
            bytes.push(mon.level);
            bytes.extend(&text::encode(&mon.nickname, NICK_LEN + 1)?[..NICK_LEN]);
        }
        bytes.push(0xFF);
        self.put(self.hof_at(t), &bytes);
        Ok(())
    }

    /// Add the current party as the newest entry, as winning does.
    pub fn enter_hall_of_fame(&mut self) {
        let start = self.layout().hall_of_fame;
        let older = self.raw[start..start + (HOF_TEAMS - 1) * HOF_TEAM_LEN].to_vec();
        self.put(start + HOF_TEAM_LEN, &older);
        let win = self.hof_count().saturating_add(1);
        self.set_hof_count(win);
        let mons = self
            .slots()
            .into_iter()
            .filter(|slot| matches!(slot, super::storage::Slot::Party(_)))
            .filter_map(|slot| self.mon(slot))
            .filter(|mon| !mon.is_egg())
            .map(|mon| HofMon {
                species: mon.species(),
                ot_id: mon.ot_id(),
                dvs: mon.dvs(),
                level: mon.level(),
                nickname: mon.nickname(),
            })
            .collect();
        // The nicknames come out of the save, so they fit; one with
        // damaged characters leaves an empty team.
        let team = HofTeam { win, mons };
        if self.set_hof_team(0, &team).is_err() {
            let _ = self.set_hof_team(0, &HofTeam { win, mons: vec![] });
        }
    }

    /// Remove entry `t`; older ones move up.
    pub fn remove_hof_team(&mut self, t: usize) {
        if t >= HOF_TEAMS {
            return;
        }
        let end = self.layout().hall_of_fame + HOF_TEAMS * HOF_TEAM_LEN;
        let mut rest = self.raw[self.hof_at(t) + HOF_TEAM_LEN..end].to_vec();
        rest.extend([0; HOF_TEAM_LEN]);
        self.put(self.hof_at(t), &rest);
    }
}
