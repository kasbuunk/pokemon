//! The one-click edits for Gen 1 saves.

use pksave::gen1::data::MOVES;
use pksave::gen1::events::TOWN_NAMES;
use pksave::gen1::pokemon::{MonMut, MonView, PartyMon};
use pksave::gen1::save::SaveFile;
use pksave::gen1::stats::{self, Dvs};
use pksave::gen1::trainer::MAX_MONEY;

use super::Gen1Doc;
use crate::editor::QuickAction;

pub const ACTIONS: [QuickAction; 6] = [
    QuickAction {
        label: "Heal party",
        hint: "Full HP and PP, no status conditions",
        done: "Healed the party",
    },
    QuickAction {
        label: "Perfect party DVs",
        hint: "All DVs 15, with the stats recalculated",
        done: "Party DVs set to 15",
    },
    QuickAction {
        label: "All badges",
        hint: "Sets the 8 badges, not the story events that go with them",
        done: "All 8 badges obtained",
    },
    QuickAction {
        label: "Max money",
        hint: "₽999,999",
        done: "Money set to the maximum",
    },
    QuickAction {
        label: "Fly anywhere",
        hint: "Marks every town as visited",
        done: "All Fly destinations unlocked",
    },
    QuickAction {
        label: "Complete Pokédex",
        hint: "Marks all 151 as seen and owned",
        done: "Pokédex completed",
    },
];

/// Run `ACTIONS[index]`.
pub fn run(doc: &mut Gen1Doc, index: usize) {
    let save = &mut doc.save;
    match index {
        0 => heal_party(save),
        1 => perfect_dvs(save),
        2 => save.set_badges(0xFF),
        3 => {
            // Always in range.
            let _ = save.set_money(MAX_MONEY);
        }
        4 => (0..TOWN_NAMES.len()).for_each(|town| save.set_town_visited(town, true)),
        5 => save.complete_dex(),
        _ => return,
    }
    doc.touch();
}

/// The PP bytes with every move at its maximum, PP Ups kept.
pub fn full_pp(moves: [u8; 4], pp: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|slot| {
        let ups = stats::pp_ups(pp[slot]);
        stats::compose_pp(stats::max_pp(base_pp(moves[slot]), ups), ups)
    })
}

/// PP of a move without PP Ups; 0 for no move and glitch moves.
pub fn base_pp(id: u8) -> u8 {
    MOVES.get(usize::from(id)).map_or(0, |m| m.pp)
}

fn heal_party(save: &mut SaveFile) {
    let mut party = save.party_mut();
    for i in 0..party.len() {
        let mut mon = party.mon_mut(i);
        let view = mon.as_view();
        let (max_hp, pp) = (view.max_hp(), full_pp(view.moves(), view.pp()));
        mon.set_current_hp(max_hp);
        mon.set_status(0);
        mon.set_pp(pp);
    }
}

fn perfect_dvs(save: &mut SaveFile) {
    let mut party = save.party_mut();
    for i in 0..party.len() {
        let mut mon = party.mon_mut(i);
        mon.set_dvs(Dvs {
            attack: 15,
            defense: 15,
            speed: 15,
            special: 15,
        });
        mon.recalculate_stats();
    }
}

#[cfg(test)]
mod tests {
    use pksave::gen1::save::GameVariant;

    use super::super::storage::detail::add_mon_to_party;
    use super::*;

    fn index_of(label: &str) -> usize {
        ACTIONS
            .iter()
            .position(|a| a.label == label)
            .expect("known action")
    }

    #[test]
    fn heal_restores_hp_pp_and_status() {
        let mut doc = Gen1Doc::new_empty(GameVariant::RedBlue);
        assert!(add_mon_to_party(&mut doc, 0x99));
        {
            let mut party = doc.save.party_mut();
            let mut mon = party.mon_mut(0);
            mon.set_moves([1, 2, 0, 0]);
            // One PP left, with 2 PP Ups applied.
            mon.set_pp([stats::compose_pp(1, 2), 0, 0, 0]);
            mon.set_current_hp(1);
            mon.set_status(0x40);
        }
        run(&mut doc, index_of("Heal party"));
        let party = doc.save.party();
        let mon = party.mon(0);
        assert_eq!(mon.current_hp(), mon.max_hp());
        assert_eq!(mon.status(), 0);
        assert_eq!(mon.pp()[0], stats::compose_pp(49, 2), "35 PP + 2 × 7");
        assert_eq!(mon.pp()[1], base_pp(2));
        assert_eq!(mon.pp()[2..], [0, 0]);
    }

    #[test]
    fn the_other_actions_do_what_they_say() {
        let mut doc = Gen1Doc::new_empty(GameVariant::RedBlue);
        assert!(add_mon_to_party(&mut doc, 0x99));
        for label in [
            "Perfect party DVs",
            "All badges",
            "Max money",
            "Fly anywhere",
            "Complete Pokédex",
        ] {
            run(&mut doc, index_of(label));
        }
        assert_eq!(doc.save.party().mon(0).dvs().hp_dv(), 15);
        assert_eq!(doc.save.badges(), 0xFF);
        assert_eq!(doc.save.money(), Ok(MAX_MONEY));
        assert!((0..TOWN_NAMES.len()).all(|t| doc.save.town_visited(t)));
        assert_eq!(doc.save.owned_count(), 151);
        assert!(doc
            .save
            .diagnostics()
            .iter()
            .all(|d| d.span.is_none() || d.code.starts_with("W-CHECKSUM")));
    }
}
