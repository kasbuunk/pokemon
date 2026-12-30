//! The one-click edits for Gen 2 saves.

use pksave::gen2::mon::{Dvs, Mon, SPECIES_COUNT};
use pksave::gen2::save::SaveFile;
use pksave::gen2::storage::Slot;
use pksave::gen2::trainer::MAX_MONEY;
use pksave::gen2::world::FLY_POINTS;

use super::Gen2Doc;
use crate::editor::QuickAction;

pub const ACTIONS: [QuickAction; 8] = [
    QuickAction {
        label: "Heal party",
        hint: "Full HP and PP, no status conditions",
        done: "Healed the party",
    },
    QuickAction {
        label: "Perfect party DVs",
        hint: "All DVs 15, with the stats recalculated. Changes gender and shininess too",
        done: "Party DVs set to 15",
    },
    QuickAction {
        label: "Make party shiny",
        hint: "Sets the DVs that make a Pokémon shiny, keeping its gender if possible",
        done: "The party is shiny",
    },
    QuickAction {
        label: "Hatch eggs",
        hint: "Every egg in the party hatches after a few more steps",
        done: "The eggs are about to hatch",
    },
    QuickAction {
        label: "All badges",
        hint: "Sets the 16 badges, not the story events that go with them",
        done: "All 16 badges obtained",
    },
    QuickAction {
        label: "Max money",
        hint: "₽999,999",
        done: "Money set to the maximum",
    },
    QuickAction {
        label: "Fly anywhere",
        hint: "Marks every town in Johto and Kanto as visited",
        done: "All Fly destinations unlocked",
    },
    QuickAction {
        label: "Complete Pokédex",
        hint: "Marks all 251 as seen and caught",
        done: "Pokédex completed",
    },
];

pub fn run(doc: &mut Gen2Doc, index: usize) {
    let save = &mut doc.save;
    match index {
        0 => each_in_party(save, Mon::heal),
        1 => each_in_party(save, |mon| {
            mon.set_dvs(Dvs {
                attack: 15,
                defense: 15,
                speed: 15,
                special: 15,
            });
        }),
        2 => each_in_party(save, |mon| mon.set_shiny(true)),
        3 => each_in_party(save, |mon| {
            if mon.is_egg() {
                mon.set_happiness(1);
            }
        }),
        4 => (0..16).for_each(|i| save.set_badge(i, true)),
        5 => save.set_money(MAX_MONEY),
        6 => FLY_POINTS.iter().for_each(|p| save.set_can_fly_to(p, true)),
        7 => (1..=SPECIES_COUNT).for_each(|dex| save.set_dex_caught(dex, true)),
        _ => return,
    }
    doc.touch();
}

fn each_in_party(save: &mut SaveFile, edit: impl Fn(&mut Mon)) {
    for i in 0..save.party_len() {
        let slot = Slot::Party(i);
        if let Some(mut mon) = save.mon(slot) {
            edit(&mut mon);
            // The slot is occupied and in the party, which takes any.
            let _ = save.set_mon(slot, &mon);
        }
    }
}

#[cfg(test)]
mod tests {
    use pksave::gen2::save::Version;

    use super::*;

    #[test]
    fn the_actions_do_what_they_say() {
        let mut doc = Gen2Doc::new(SaveFile::new_empty(Version::Crystal));
        let mut hurt = Mon::new(25, 30, "KAY", 1);
        hurt.set_hp(1);
        hurt.set_status(8);
        hurt.set_pp(0, 0);
        let mut egg = Mon::new(172, 5, "KAY", 1);
        egg.set_egg(true);
        egg.set_happiness(20);
        for mon in [hurt, egg] {
            doc.save.add_to_party(&mon).expect("room");
        }
        for (i, action) in ACTIONS.iter().enumerate() {
            run(&mut doc, i);
            assert!(std::mem::take(&mut doc.touched), "{}", action.label);
        }
        let party = |i| doc.save.mon(Slot::Party(i)).expect("there");
        let healed = party(0);
        assert_eq!((healed.status(), healed.pp(0).0), (0, 35));
        assert!(healed.hp() > 1 && healed.is_shiny());
        assert_eq!(party(1).happiness(), 1);
        assert_eq!(doc.save.badge_count(), 16);
        assert_eq!(doc.save.money(), MAX_MONEY);
        assert!(FLY_POINTS.iter().all(|p| doc.save.can_fly_to(p)));
        assert_eq!(doc.save.dex_counts(), (251, 251));
    }
}
