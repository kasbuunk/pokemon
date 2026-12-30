//! Findings about a Gen 2 save. They inform; nothing is ever refused.

use super::data::{move_info, ITEM_NAMES};
use super::items::{ItemList, MAX_QTY};
use super::mon::{is_mail, EGG, SPECIES_COUNT};
use super::offsets::{box_offset, BOX_CAPACITY, NUM_BOXES, PARTY_CAPACITY};
use super::save::SaveFile;
use super::storage::Slot;
use crate::save_game::SaveGame;
use crate::{Diagnostic, Severity};

/// Where a slot is, for messages.
pub fn slot_name(slot: Slot) -> String {
    match slot {
        Slot::Party(i) => format!("party slot {}", i + 1),
        Slot::Box(n, i) => format!("box {} slot {}", n + 1, i + 1),
        Slot::DayCare(0) => "Day-Care man".to_owned(),
        Slot::DayCare(_) => "Day-Care lady".to_owned(),
    }
}

/// Look the whole file over.
pub fn diagnose(save: &SaveFile) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut add = |severity, code, message: String, span| {
        out.push(Diagnostic {
            severity,
            code,
            message,
            span,
        });
    };
    let layout = save.layout();

    let state = save.copy_state();
    let main_span = Some(layout.checksum..layout.checksum + 3);
    if !state.main && state.backup {
        add(
            Severity::Error,
            "W-G2-MAIN-DAMAGED",
            "The main data is damaged, but the backup copy is good. The game loads the \
             backup. What you see here is the damaged data."
                .to_owned(),
            main_span,
        );
    } else if let Some(error) = save.main_checksum_error() {
        add(Severity::Error, "W-CHECKSUM-MAIN", error, main_span);
    } else if !state.backup {
        add(
            Severity::Warning,
            "W-G2-BACKUP",
            "The backup copy of the save is not valid. The game does not need it as long as \
             the main data is good."
                .to_owned(),
            Some(layout.backup_checksum..layout.backup_checksum + 3),
        );
    }

    let count = usize::from(save.raw_count(None));
    if count > PARTY_CAPACITY {
        add(
            Severity::Error,
            "E-PARTY-COUNT",
            format!("The party claims {count} Pokémon; {PARTY_CAPACITY} is the most."),
            Some(layout.party_count..layout.party_count + 1),
        );
    }
    for n in 0..NUM_BOXES {
        let count = usize::from(save.raw_count(Some(n)));
        if count > BOX_CAPACITY {
            add(
                Severity::Error,
                "E-BOX-COUNT",
                format!(
                    "Box {} claims {count} Pokémon; {BOX_CAPACITY} is the most.",
                    n + 1
                ),
                Some(box_offset(n)..box_offset(n) + 1),
            );
        }
    }

    for slot in save.slots() {
        let Some(mon) = save.mon(slot) else { continue };
        let place = slot_name(slot);
        let span = Some(save.slot_span(slot));
        if !(1..=SPECIES_COUNT).contains(&mon.species()) {
            add(
                Severity::Error,
                "E-SPECIES",
                format!("{place}: {} is not a Pokémon.", mon.species()),
                span,
            );
            continue;
        }
        if let Some(id) = save.list_id(slot) {
            if id != EGG && id != mon.species() {
                add(
                    Severity::Warning,
                    "W-SPECIES-LIST",
                    format!("{place}: the species list and the Pokémon itself disagree."),
                    span.clone(),
                );
            }
        }
        if !(1..=100).contains(&mon.level()) {
            add(
                Severity::Warning,
                "W-LEVEL-RANGE",
                format!("{place}: level {} is outside 1-100.", mon.level()),
                span.clone(),
            );
        } else if mon.level() != mon.level_from_exp() {
            // In the Day-Care experience runs ahead of the level byte.
            if !matches!(slot, Slot::DayCare(_)) {
                add(
                    Severity::Warning,
                    "W-LEVEL-EXP-MISMATCH",
                    format!(
                        "{place}: level {} but experience for level {}; the game goes by \
                         experience.",
                        mon.level(),
                        mon.level_from_exp()
                    ),
                    span.clone(),
                );
            }
        }
        if mon
            .moves()
            .into_iter()
            .any(|m| m != 0 && move_info(m).pp == 0)
        {
            add(
                Severity::Warning,
                "W-MOVE",
                format!("{place}: knows a move that does not exist."),
                span.clone(),
            );
        }
        if mon.moves() == [0; 4] {
            add(
                Severity::Warning,
                "W-NO-MOVES",
                format!("{place}: knows no moves."),
                span.clone(),
            );
        }
        if mon.item() != 0 && ITEM_NAMES[usize::from(mon.item())].is_empty() {
            add(
                Severity::Warning,
                "W-HELD-ITEM",
                format!("{place}: holds an item that does not exist."),
                span.clone(),
            );
        }
        if is_mail(mon.item()) && !matches!(slot, Slot::Party(_)) {
            add(
                Severity::Warning,
                "W-BOX-MAIL",
                format!("{place}: holds mail, which only party Pokémon can."),
                span,
            );
        }
    }

    for list in ItemList::ALL {
        let at = save.item_list_offset(list);
        let name = match list {
            ItemList::Items => "Item pocket",
            ItemList::Balls => "Ball pocket",
            ItemList::KeyItems => "Key item pocket",
            ItemList::Pc => "Item PC",
        };
        if !save.item_list_terminated(list) {
            add(
                Severity::Warning,
                "W-ITEM-LIST",
                format!("{name}: the list does not end where its count says."),
                Some(at..at + 1),
            );
        }
        for item in save.items(list) {
            if item.id == 0 || ITEM_NAMES[usize::from(item.id)].is_empty() {
                add(
                    Severity::Warning,
                    "W-ITEM-ID",
                    format!("{name}: item 0x{:02X} does not exist.", item.id),
                    Some(at..at + 1),
                );
            } else if !list.accepts(item.id) {
                add(
                    Severity::Info,
                    "I-ITEM-POCKET",
                    format!(
                        "{name}: {} normally goes elsewhere.",
                        ITEM_NAMES[usize::from(item.id)]
                    ),
                    Some(at..at + 1),
                );
            }
            if item.qty == 0 || item.qty > MAX_QTY {
                add(
                    Severity::Warning,
                    "W-ITEM-QTY",
                    format!("{name}: quantity {} is outside 1-99.", item.qty),
                    Some(at..at + 1),
                );
            }
        }
    }

    let position = save.position();
    match save.map_info(position.group, position.number) {
        None => add(
            Severity::Error,
            "E-MAP",
            format!(
                "The player is on map {}.{}, which does not exist.",
                position.group, position.number
            ),
            Some(layout.map_group..layout.map_group + 4),
        ),
        Some(map) => {
            let outside = u16::from(position.x) >= 2 * u16::from(map.width)
                || u16::from(position.y) >= 2 * u16::from(map.height);
            if outside {
                add(
                    Severity::Warning,
                    "W-POSITION",
                    "The player stands outside the map.".to_owned(),
                    Some(layout.map_group..layout.map_group + 4),
                );
            }
        }
    }
    if save.player_name().is_empty() {
        add(
            Severity::Warning,
            "W-NAME",
            "The player has no name.".to_owned(),
            None,
        );
    }
    out
}
