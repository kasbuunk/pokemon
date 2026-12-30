//! What is where in a Gen 2 save, for people: labels for the list of
//! changes, and the colored regions of the hex view.

use std::sync::OnceLock;

use pksave::gen2::items::{ItemList, NUM_TM_HM};
use pksave::gen2::offsets::{self as o, Layout};
use pksave::gen2::save::{SaveFile, Version};
use pksave::gen2::storage::Slot;

use crate::history::spans::FieldSpan;
use crate::screens::hex::Region;

/// The known fields of a version, in file order.
pub fn table(version: Version) -> &'static [FieldSpan] {
    static TABLES: OnceLock<[Vec<FieldSpan>; 2]> = OnceLock::new();
    let [gold, crystal] = TABLES.get_or_init(|| Version::ALL.map(build));
    match version {
        Version::GoldSilver => gold,
        Version::Crystal => crystal,
    }
}

fn build(version: Version) -> Vec<FieldSpan> {
    let l = version.layout();
    // Only asked where things are, not what is in them.
    let save = SaveFile::new_empty(version);
    let mut spans: Vec<FieldSpan> = Vec::new();
    let mut add = |at: usize, len: usize, label: &str| {
        spans.push((at..at + len, label.to_owned()));
    };

    add(o::OPTIONS, o::OPTIONS_LEN, "Options");
    add(o::PLAYER_ID, 2, "Trainer ID");
    add(o::PLAYER_NAME, o::NAME_LEN, "Player name");
    add(o::RIVAL_NAME, o::NAME_LEN, "Rival name");
    add(l.game_time, 6, "Play time");
    add(l.status_flags, 1, "Pokédex and other flags");
    add(l.money, 3, "Money");
    add(l.moms_money, 3, "Money saved by Mom");
    add(l.coins, 2, "Coins");
    add(l.badges, 2, "Badges");
    add(l.tms_hms, NUM_TM_HM, "TMs and HMs");
    for (list, label) in [
        (ItemList::Items, "Item pocket"),
        (ItemList::KeyItems, "Key items"),
        (ItemList::Balls, "Ball pocket"),
        (ItemList::Pc, "Item PC"),
    ] {
        let width = if list.has_quantity() { 2 } else { 1 };
        let len = 2 + list.capacity() * width;
        add(save.item_list_offset(list), len, label);
    }
    add(l.pokegear_flags, 1, "Pokégear");
    add(l.hall_of_fame_count, 1, "Hall of Fame count");
    add(l.event_flags, 256, "Story events");
    add(l.cur_box, 1, "Current box number");
    add(l.box_names, o::NUM_BOXES * o::BOX_NAME_LEN, "Box names");
    add(l.visited_spawns, 4, "Fly destinations");
    add(l.warp_number, 5, "Map and position");
    add(l.dex_caught, 32, "Pokédex caught");
    add(l.dex_seen, 32, "Pokédex seen");
    add(l.unown_dex, 28, "Unown letters");
    for i in 0..o::PARTY_CAPACITY {
        let label = format!("Party slot {}", i + 1);
        let record = save.slot_span(Slot::Party(i));
        add(record.start, record.len(), &label);
        add(l.party_ots + i * o::NAME_LEN, o::NAME_LEN, &label);
        add(l.party_nicks + i * o::NAME_LEN, o::NAME_LEN, &label);
        add(o::PARTY_MAIL + i * o::MAIL_LEN, o::MAIL_LEN, "Party mail");
        add(
            o::PARTY_MAIL_BACKUP + i * o::MAIL_LEN,
            o::MAIL_LEN,
            "Party mail",
        );
    }
    for (k, label) in ["Day-Care man", "Day-Care lady"].iter().enumerate() {
        add(l.day_care[k], 1, label);
        add(l.breed_mon[k], 2 * o::NAME_LEN + o::BOX_MON_SIZE, label);
    }
    for n in 0..o::NUM_BOXES {
        add(o::box_offset(n), o::BOX_LEN, &format!("Box {}", n + 1));
    }
    add(
        l.hall_of_fame,
        o::HOF_TEAMS * o::HOF_TEAM_LEN,
        "Hall of Fame",
    );
    if let Some(at) = l.player_gender {
        add(at, 1, "Boy or girl");
    }
    for at in l.gs_ball.into_iter().flatten() {
        add(at, 1, "GS Ball event");
    }
    spans.sort_by_key(|(range, _)| range.start);
    spans
}

/// Legend of the hex view's colors.
pub fn region_name(region: Region) -> &'static str {
    match region {
        Region::Bank0 => "bank 0-1 (mail, backup)",
        Region::MainData => "main data (checksummed)",
        Region::Party => "party",
        Region::CurrentBox => "current box (working copy)",
        Region::Checksum => "checksums and markers",
        Region::BoxBank => "boxes 1-14",
        Region::Other => "other",
    }
}

/// The region an offset belongs to.
pub fn region_of(l: &Layout, at: usize) -> Region {
    let within = |start: usize, len: usize| (start..start + len).contains(&at);
    let is_check = at == o::CHECK_1
        || at == l.backup_check_1
        || within(l.checksum, 3)
        || within(l.backup_checksum, 3);
    let party_end = l.party_nicks + o::PARTY_CAPACITY * o::NAME_LEN;
    if is_check {
        Region::Checksum
    } else if within(l.party_count, party_end - l.party_count) {
        Region::Party
    } else if within(l.current_box, o::BOX_LEN) {
        Region::CurrentBox
    } else if (o::GAME_DATA..l.game_data_end).contains(&at) {
        Region::MainData
    } else if (0..o::NUM_BOXES).any(|n| within(o::box_offset(n), o::BOX_LEN)) {
        Region::BoxBank
    } else if at < o::OPTIONS {
        Region::Bank0
    } else {
        Region::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::spans::labels_for;

    #[test]
    fn fields_are_labeled_in_both_layouts() {
        for version in Version::ALL {
            let l = version.layout();
            let label = |at: usize| labels_for(table(version), &(at..at + 1));
            assert_eq!(label(l.money), ["Money"]);
            assert_eq!(label(l.party_mons + o::PARTY_MON_SIZE), ["Party slot 2"]);
            assert_eq!(label(o::box_offset(13)), ["Box 14"]);
            assert_eq!(label(l.breed_mon[1]), ["Day-Care lady"]);
            assert!(label(l.checksum).is_empty());
        }
    }

    #[test]
    fn regions_follow_the_layout() {
        for version in Version::ALL {
            let l = version.layout();
            assert_eq!(region_of(l, l.checksum + 1), Region::Checksum);
            assert_eq!(region_of(l, l.money), Region::MainData);
            assert_eq!(region_of(l, l.party_mons), Region::Party);
            assert_eq!(region_of(l, l.current_box), Region::CurrentBox);
            assert_eq!(region_of(l, 0x4000), Region::BoxBank);
            assert_eq!(region_of(l, 0x10), Region::Bank0);
            assert_eq!(region_of(l, 0x9000), Region::Other);
        }
    }
}
