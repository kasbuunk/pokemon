//! The Gen 2 save model: round trips, edit isolation, checksums and the
//! backup, moving Pokémon, and the values the games derive from DVs.

use pksave::gen2::data::{SPECIES_NAMES, TYPE_NAMES};
use pksave::gen2::hof::HofTeam;
use pksave::gen2::items::{Item, ItemList};
use pksave::gen2::mon::{Dvs, Gender, Mon, Pokerus, EGG, UNOWN};
use pksave::gen2::offsets::{self, box_offset};
use pksave::gen2::save::{SaveFile, Version};
use pksave::gen2::storage::{Slot, StorageError};
use pksave::gen2::trainer::PlayTime;
use pksave::gen2::world::{Position, FLY_POINTS};
use pksave::{changed_ranges, fuzz_support, SaveGame};

const BULBASAUR: u8 = 1;
const PIKACHU: u8 = 25;
const FLOWER_MAIL: u8 = 0x9E;

fn both() -> [SaveFile; 2] {
    Version::ALL.map(SaveFile::new_empty)
}

fn mon(species: u8, level: u8) -> Mon {
    Mon::new(species, level, "GOLD", 12345)
}

fn codes(save: &SaveFile) -> Vec<&'static str> {
    save.diagnostics_as_saved().iter().map(|d| d.code).collect()
}

/// Reload what `save` writes and require the game to accept it.
fn reload(save: &SaveFile) -> SaveFile {
    let again = SaveFile::from_bytes(save.to_bytes(), save.version()).expect("long enough");
    let state = again.copy_state();
    assert!(state.main && state.backup, "{state:?}");
    again
}

#[test]
fn blank_saves_are_clean_and_round_trip() {
    for save in both() {
        assert_eq!(codes(&save), [""; 0], "{:?}", save.version());
        assert!(!save.is_edited());
        assert_eq!(save.to_bytes(), save.as_bytes());
        assert_eq!(reload(&save).party_len(), 0);
        assert!(save.slots().is_empty());
        assert_eq!(save.rival_name(), "SILVER");
    }
}

#[test]
fn untouched_garbage_round_trips_and_nothing_panics() {
    for fill in [0x00u8, 0x50, 0xFF] {
        fuzz_support::exercise(&vec![fill; 0x8000]);
    }
    let mut seed = 1u32;
    for _ in 0..40 {
        let noise: Vec<u8> = (0..0x8010)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        fuzz_support::exercise(&noise);
    }
}

#[test]
fn an_edit_changes_its_field_the_checksums_and_the_backup_only() {
    for save in both() {
        let before = save.to_bytes();
        let mut edited = save.clone();
        edited.set_money(123_456);
        assert_eq!(
            changed_ranges(&before, edited.as_bytes()).first(),
            Some(&(save.layout().money..save.layout().money + 3))
        );
        let after = reload(&edited);
        assert_eq!(after.money(), 123_456);

        // Restoring the backup of the new file gives the same data.
        let mut restored = after.clone();
        restored.restore_backup();
        assert_eq!(restored.to_bytes(), after.as_bytes());
    }
}

#[test]
fn a_good_backup_survives_edits_to_damaged_main_data() {
    for mut save in both() {
        save.set_money(777);
        let mut bytes = save.to_bytes();
        bytes[save.layout().money] ^= 0x01;
        let mut damaged = SaveFile::from_bytes(bytes, save.version()).expect("long enough");
        assert!(codes(&damaged).contains(&"W-G2-MAIN-DAMAGED"));

        damaged.set_coins(5);
        let written = SaveFile::from_bytes(damaged.to_bytes(), save.version()).expect("fits");
        assert!(written.copy_state().main && written.copy_state().backup);
        assert_eq!(written.coins(), 5);
        let mut old = written;
        old.restore_backup();
        assert_eq!((old.money(), old.coins()), (777, 0));
    }
}

#[test]
fn hand_written_checksums_and_backup_bytes_stay() {
    for mut save in both() {
        let layout = save.layout();
        save.set_bytes(layout.checksum, &[1, 2]).expect("in range");
        save.set_money(9);
        assert_eq!(save.to_bytes()[layout.checksum..][..2], [1, 2]);
        save.fix_checksums();
        reload(&save);

        let backup = layout.backup[0].backup;
        save.set_bytes(backup, &[0xEE]).expect("in range");
        assert_eq!(save.to_bytes()[backup], 0xEE);
        assert!(save.set_bytes(0x7FFF, &[0, 0]).is_err());
    }
}

#[test]
fn trainer_fields_read_back() {
    for mut save in both() {
        save.set_player_name("KAY♀").expect("fits");
        assert!(save.set_player_name("TOOLONGG").is_err());
        save.set_player_id(54321);
        save.set_money(5_000_000);
        save.set_moms_money(42);
        save.set_coins(9_999);
        save.set_badge(0, true);
        save.set_badge(15, true);
        let time = PlayTime {
            hours: 999,
            minutes: 59,
            seconds: 1,
            frames: 2,
            maxed: false,
        };
        save.set_play_time(time);
        save.set_frame(6);
        save.set_player_female(true);
        let save = reload(&save);
        assert_eq!(save.player_name(), "KAY♀");
        assert_eq!(save.player_id(), 54321);
        assert_eq!(save.money(), 999_999);
        assert_eq!((save.moms_money(), save.coins()), (42, 9_999));
        assert_eq!(save.badge_count(), 2);
        assert_eq!(save.play_time(), time);
        assert_eq!(save.frame(), 6);
        let crystal = save.version() == Version::Crystal;
        assert_eq!(save.player_female(), crystal.then_some(true));
    }
}

#[test]
fn items_read_back_and_keep_the_terminator() {
    for mut save in both() {
        let items = [Item { id: 0x12, qty: 99 }, Item { id: 0x09, qty: 1 }];
        save.set_items(ItemList::Items, &items).expect("fits");
        save.set_items(ItemList::KeyItems, &[Item { id: 0x07, qty: 1 }])
            .expect("fits");
        assert!(save.set_items(ItemList::Balls, &[items[0]; 13]).is_err());
        save.set_tm_hm_count(0, 3);
        save.set_tm_hm_count(56, 1);
        assert_eq!(codes(&save), [""; 0]);
        let save = reload(&save);
        assert_eq!(save.items(ItemList::Items), items);
        assert_eq!(save.items(ItemList::KeyItems).len(), 1);
        assert_eq!((save.tm_hm_count(0), save.tm_hm_count(56)), (3, 1));
    }
}

#[test]
fn a_full_list_fits_without_touching_its_neighbour() {
    for save in both() {
        for list in ItemList::ALL {
            let mut full = save.clone();
            full.set_items(list, &vec![Item { id: 1, qty: 1 }; list.capacity()])
                .expect("fits");
            for other in ItemList::ALL.into_iter().filter(|&l| l != list) {
                assert_eq!(full.items(other), [], "{list:?} ran into {other:?}");
            }
        }
    }
}

#[test]
fn pokemon_move_between_party_boxes_and_day_care() {
    for mut save in both() {
        for species in 1..=3 {
            save.add_to_party(&mon(species, 20)).expect("room");
        }
        let current = save.current_box();
        let boxed = save.move_to_box(Slot::Party(1), current).expect("room");
        assert_eq!(boxed, Slot::Box(current, 0));
        assert!(save.current_box_in_sync());
        assert_eq!(save.party_len(), 2);
        assert_eq!(save.mon(Slot::Party(1)).map(|m| m.species()), Some(3));

        save.move_to_box(boxed, 13).expect("room");
        assert_eq!((save.box_len(current), save.box_len(13)), (0, 1));
        assert!(save.current_box_in_sync());

        save.move_to_day_care(Slot::Party(0), 1).expect("free");
        assert_eq!(
            save.move_to_day_care(Slot::Party(0), 1),
            Err(StorageError::DayCareTaken)
        );
        save.swap(Slot::Party(0), Slot::Box(13, 0)).expect("both");
        let save = reload(&save);
        let species = |slot| save.mon(slot).map(|m| m.species());
        assert_eq!(species(Slot::Party(0)), Some(2));
        assert_eq!(species(Slot::Box(13, 0)), Some(3));
        assert_eq!(species(Slot::DayCare(1)), Some(1));
        assert_eq!(codes(&save), [""; 0]);
    }
}

#[test]
fn full_places_refuse_more() {
    let mut save = SaveFile::new_empty(Version::Crystal);
    for _ in 0..6 {
        save.add_to_party(&mon(PIKACHU, 5)).expect("room");
    }
    assert_eq!(
        save.add_to_party(&mon(PIKACHU, 5)),
        Err(StorageError::PartyFull)
    );
    for _ in 0..20 {
        save.add_to_box(6, &mon(PIKACHU, 5)).expect("room");
    }
    let before = save.to_bytes();
    assert_eq!(
        save.move_to_box(Slot::Party(0), 6),
        Err(StorageError::BoxFull(6))
    );
    assert_eq!(save.to_bytes(), before);
    // The twentieth neither spills into box 8 nor out of the bank.
    assert_eq!(save.box_len(7), 0);
    assert_eq!(codes(&save), [""; 0]);
}

#[test]
fn mail_moves_with_its_holder_and_stays_out_of_the_pc() {
    let mut save = SaveFile::new_empty(Version::GoldSilver);
    save.add_to_party(&mon(1, 5)).expect("room");
    let mut holder = mon(2, 5);
    holder.set_item(FLOWER_MAIL);
    save.add_to_party(&holder).expect("room");
    assert_eq!(
        save.move_to_box(Slot::Party(1), 0),
        Err(StorageError::HoldsMail)
    );
    let mail_at = |i: usize| offsets::PARTY_MAIL + i * offsets::MAIL_LEN;
    assert_eq!(save.as_bytes()[mail_at(1) + 0x2E], FLOWER_MAIL);
    save.remove(Slot::Party(0));
    assert_eq!(save.as_bytes()[mail_at(0) + 0x2E], FLOWER_MAIL);
    assert_eq!(save.as_bytes()[mail_at(1) + 0x2E], 0);
    assert_eq!(
        save.as_bytes()[mail_at(0)..mail_at(6)],
        save.as_bytes()[offsets::PARTY_MAIL_BACKUP..][..6 * offsets::MAIL_LEN]
    );
}

#[test]
fn eggs_are_marked_in_the_species_list() {
    for mut save in both() {
        let mut egg = mon(PIKACHU, 5);
        egg.set_egg(true);
        assert_eq!((egg.nickname().as_str(), egg.hp()), ("EGG", 0));
        let slot = save.add_to_box(0, &egg).expect("room");
        assert_eq!(save.as_bytes()[box_offset(0) + 1], EGG);
        assert_eq!(save.move_to_day_care(slot, 0), Err(StorageError::IsEgg));
        let slot = save.move_to_party(slot).expect("room");
        let mut egg = save.mon(slot).expect("there");
        assert!(egg.is_egg() && egg.hp() == 0);
        egg.set_egg(false);
        save.set_mon(slot, &egg).expect("there");
        let hatched = reload(&save).mon(slot).expect("there");
        assert_eq!(hatched.nickname(), "PIKACHU");
        assert_eq!(hatched.hp(), hatched.stats().max_hp);
        assert_eq!(codes(&save), [""; 0]);
    }
}

#[test]
fn stats_match_a_known_pokemon() {
    // Level 100 with perfect DVs and full stat experience.
    let mut mewtwo = mon(150, 100);
    mewtwo.set_dvs(Dvs {
        attack: 15,
        defense: 15,
        speed: 15,
        special: 15,
    });
    mewtwo.set_stat_exp([u16::MAX; 5]);
    mewtwo.heal();
    let s = mewtwo.stats();
    assert_eq!((s.max_hp, s.attack, s.defense), (415, 318, 278));
    assert_eq!((s.speed, s.sp_attack, s.sp_defense), (358, 406, 278));
    assert_eq!(mewtwo.hp(), 415);
}

#[test]
fn changing_stats_keeps_damage_taken() {
    let mut m = mon(PIKACHU, 50);
    m.set_hp(m.stats().max_hp - 7);
    m.set_level(60);
    assert_eq!(m.hp(), m.stats().max_hp - 7);
    m.set_hp(0);
    m.set_level(70);
    assert_eq!(m.hp(), 0);
}

#[test]
fn pp_rises_with_pp_ups() {
    let mut m = mon(PIKACHU, 5);
    m.set_move(0, 1); // POUND, 35 PP
    m.set_pp(0, 30);
    m.set_pp_ups(0, 3);
    assert_eq!((m.pp(0), m.max_pp(0)), ((51, 3), 56));
    m.set_pp_ups(0, 0);
    assert_eq!(m.pp(0), (30, 0));
}

#[test]
fn shininess_and_gender_follow_the_dvs() {
    // The red Gyarados: 14/10/10/10.
    let mut gyarados = mon(130, 30);
    gyarados.set_dvs(Dvs {
        attack: 14,
        defense: 10,
        speed: 10,
        special: 10,
    });
    assert!(gyarados.is_shiny());

    for species in 1..=251u8 {
        let mut m = mon(species, 10);
        let gender = m.gender();
        m.set_shiny(true);
        assert!(m.is_shiny(), "{}", SPECIES_NAMES[usize::from(species)]);
        m.set_shiny(false);
        assert!(!m.is_shiny());
        assert!(m.can_change_gender() || m.gender() == gender);
        if m.can_change_gender() {
            for gender in [Gender::Female, Gender::Male] {
                m.set_gender(gender);
                assert_eq!(
                    m.gender(),
                    gender,
                    "{}",
                    SPECIES_NAMES[usize::from(species)]
                );
            }
        }
    }
    // One in eight starters is female: Attack 0 or 1.
    let mut starter = mon(BULBASAUR, 5);
    starter.set_gender(Gender::Female);
    assert!(starter.dvs().attack <= 1);
}

#[test]
fn unown_letters_cover_the_alphabet() {
    let mut unown = mon(UNOWN, 5);
    for letter in 0..26 {
        unown.set_unown_letter(letter);
        assert_eq!(unown.unown_letter(), letter);
    }
}

#[test]
fn hidden_power_follows_the_dvs() {
    let power = |attack, defense, speed, special| {
        let mut m = mon(PIKACHU, 5);
        m.set_dvs(Dvs {
            attack,
            defense,
            speed,
            special,
        });
        let (type_, power) = m.hidden_power();
        (TYPE_NAMES[usize::from(type_)], power)
    };
    // Perfect DVs give the strongest, Dark.
    assert_eq!(power(15, 15, 15, 15), ("DARK", 70));
    assert_eq!(power(15, 14, 15, 15), ("DRAGON", 70));
    assert_eq!(power(12, 12, 0, 0), ("FIGHTING", 61));
    assert_eq!(power(13, 15, 15, 15), ("STEEL", 70));
    assert_eq!(power(14, 12, 15, 15), ("FIRE", 70));
}

#[test]
fn pokerus_keeps_its_strain() {
    let mut m = mon(PIKACHU, 5);
    assert_eq!(m.pokerus(), Pokerus::None);
    m.set_pokerus(Pokerus::Active(3));
    assert_eq!(m.pokerus(), Pokerus::Active(3));
    m.set_pokerus(Pokerus::Cured);
    assert_eq!(m.pokerus(), Pokerus::Cured);
}

#[test]
fn pokedex_and_unown_dex() {
    for mut save in both() {
        save.set_dex_caught(251, true);
        save.set_dex_caught(UNOWN, true);
        assert!(save.dex_seen(251));
        assert_eq!(save.dex_counts(), (2, 2));
        save.set_dex_seen(251, false);
        assert!(!save.dex_caught(251));
        for letter in (0..26).rev() {
            save.set_unown_caught(letter, true);
        }
        save.set_unown_caught(3, false);
        let letters = reload(&save).unown_dex();
        assert_eq!(letters.len(), 25);
        assert_eq!(letters[0], 25);
    }
}

#[test]
fn hall_of_fame_keeps_thirty_teams() {
    for mut save in both() {
        save.add_to_party(&mon(PIKACHU, 50)).expect("room");
        for _ in 0..31 {
            save.enter_hall_of_fame();
        }
        assert_eq!((save.hof_len(), save.hof_count()), (30, 31));
        let newest = save.hof_team(0);
        assert_eq!((newest.win, newest.mons.len()), (31, 1));
        assert_eq!(newest.mons[0].nickname, "PIKACHU");
        save.remove_hof_team(0);
        assert_eq!((save.hof_len(), save.hof_team(0).win), (29, 30));
        save.set_hof_team(
            0,
            &HofTeam {
                win: 1,
                mons: vec![],
            },
        )
        .expect("fits");
        assert!(save.hof_team(0).mons.is_empty());
        assert_eq!(codes(&save), [""; 0]);
    }
}

#[test]
fn fly_points_exist_and_warping_lands_there() {
    for save in both() {
        for point in &FLY_POINTS {
            let map = save
                .maps()
                .iter()
                .find(|m| m.name == point.map)
                .expect(point.map);
            let mut there = save.clone();
            let to = Position {
                group: map.group,
                number: map.number,
                x: point.x,
                y: point.y,
            };
            there.warp_to(to);
            there.set_can_fly_to(point, true);
            assert_eq!(there.position(), to);
            assert!(there.can_fly_to(point));
            assert_eq!(codes(&there), [""; 0], "{}", point.name);
        }
    }
}

#[test]
fn events_have_names_in_both_versions() {
    for mut save in both() {
        let names = save.event_names();
        let zephyr = names
            .iter()
            .position(|n| *n == "EVENT_BEAT_FALKNER")
            .expect("exists");
        assert!(!save.event(zephyr));
        save.set_event(zephyr, true);
        assert!(reload(&save).event(zephyr));
    }
    let mut crystal = SaveFile::new_empty(Version::Crystal);
    crystal.set_gs_ball_available(true);
    assert_eq!(reload(&crystal).gs_ball_available(), Some(true));
}
