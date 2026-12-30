//! Applying a move between party, boxes and daycare to a Gen 1 save. The
//! rules for what may go where are in [`crate::storage::transfer`].

use pksave::gen1::offsets;
use pksave::gen1::pokemon::{box_to_party, party_to_box, MonView};
use pksave::gen1::save::SaveFile;

use crate::storage::slots::SlotId;
use crate::storage::transfer::DropAction;

/// Apply a validated action. Returns where the dragged mon ended up (so
/// selection can follow it), or a user-facing message if the save
/// refused the edit (stale indexes, undecodable daycare names, …).
pub fn perform_drop(save: &mut SaveFile, action: DropAction) -> Result<Option<SlotId>, String> {
    let bad = |e: &dyn std::fmt::Display| format!("Could not move the Pokémon: {e}");
    match action {
        DropAction::NoOp => Ok(None),
        DropAction::PartyReorder(i, j) => {
            save.party_mut().swap(i, j);
            Ok(Some(SlotId::Party(j)))
        }
        DropAction::BoxReorder(n, i, j) => {
            save.box_mut(n).swap(i, j);
            Ok(Some(SlotId::Box { box_n: n, index: j }))
        }
        DropAction::SwapPartyBox {
            party,
            box_n,
            box_i,
        } => save
            .swap_party_box(party, box_n, box_i)
            .map(|()| Some(SlotId::Party(party)))
            .map_err(|e| bad(&e)),
        DropAction::Deposit { party, box_n } => save
            .deposit(party, box_n)
            .map(|()| {
                Some(SlotId::Box {
                    box_n,
                    index: save.box_(box_n).len().saturating_sub(1),
                })
            })
            .map_err(|e| bad(&e)),
        DropAction::Withdraw { box_n, box_i } => save
            .withdraw(box_n, box_i)
            .map(|()| Some(SlotId::Party(save.party().len().saturating_sub(1))))
            .map_err(|e| bad(&e)),
        DropAction::MoveBoxToBox {
            from_box,
            from_i,
            to_box,
        } => save
            .move_box_to_box(from_box, from_i, to_box)
            .map(|()| {
                Some(SlotId::Box {
                    box_n: to_box,
                    index: save.box_(to_box).len().saturating_sub(1),
                })
            })
            .map_err(|e| bad(&e)),
        DropAction::DepositDaycare(p, _) => {
            if p >= save.party().len() {
                return Err("Could not move the Pokémon: it is no longer there".to_owned());
            }
            let (record, ot, nick) = {
                let party = save.party();
                let mon = party.mon(p);
                let mut rec = [0u8; offsets::PARTY_MON_SIZE];
                rec.copy_from_slice(mon.as_bytes());
                (rec, party.ot_name(p), party.nickname(p))
            };
            let box_record = party_to_box(&record);
            save.set_daycare(Some((&box_record, &ot, &nick)))
                .map_err(|e| bad(&e))?;
            save.party_mut().remove(p);
            Ok(Some(SlotId::Daycare(0)))
        }
        DropAction::TakeDaycare(_) => {
            let Some((record, nick, ot)) = save.daycare().map(|view| {
                let mut rec = [0u8; offsets::BOX_MON_SIZE];
                rec.copy_from_slice(view.mon().as_bytes());
                (rec, view.nickname(), view.ot_name())
            }) else {
                return Err("The daycare is empty".to_owned());
            };
            let party_record = box_to_party(&record);
            save.party_mut()
                .add(&party_record, &ot, &nick)
                .map_err(|e| bad(&e))?;
            let _ = save.set_daycare(None);
            Ok(Some(SlotId::Party(save.party().len().saturating_sub(1))))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::transfer::{validate_drop, DropError, DropTarget};
    use pksave::gen1::data::DEX_TO_INDEX;
    use pksave::gen1::pokemon::{BoxMonMut, MonMut, PartyMonMut};
    use pksave::gen1::save::GameVariant;

    fn party_mon(dex: usize, level: u8) -> [u8; offsets::PARTY_MON_SIZE] {
        let mut bytes = [0u8; offsets::PARTY_MON_SIZE];
        let mut mon = PartyMonMut::new(&mut bytes);
        mon.set_species(DEX_TO_INDEX[dex]);
        mon.set_level_coherent(level);
        bytes
    }

    fn box_mon(dex: usize, level: u8) -> [u8; offsets::BOX_MON_SIZE] {
        let mut bytes = [0u8; offsets::BOX_MON_SIZE];
        let mut mon = BoxMonMut::new(&mut bytes);
        mon.set_species(DEX_TO_INDEX[dex]);
        mon.set_level_coherent(level);
        bytes
    }

    /// party of 2, box 1 with 2 mons, box 2 full, daycare empty.
    fn fixture() -> SaveFile {
        let mut save = SaveFile::new_empty(GameVariant::RedBlue);
        save.party_mut()
            .add(&party_mon(25, 42), "ASH", "SPARKY")
            .unwrap();
        save.party_mut()
            .add(&party_mon(1, 10), "ASH", "BULBA")
            .unwrap();
        for _ in 0..2 {
            save.box_mut(1).add(&box_mon(4, 20), "RED", "CHAR").unwrap();
        }
        for _ in 0..offsets::MONS_PER_BOX {
            save.box_mut(2)
                .add(&box_mon(7, 9), "RED", "SQUIRT")
                .unwrap();
        }
        save
    }

    fn party(i: usize) -> SlotId {
        SlotId::Party(i)
    }
    fn boxed(box_n: usize, index: usize) -> SlotId {
        SlotId::Box { box_n, index }
    }

    #[test]
    fn party_to_party_is_reorder_or_noop() {
        let save = fixture();
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(party(1))),
            Ok(DropAction::PartyReorder(0, 1))
        );
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(party(0))),
            Ok(DropAction::NoOp)
        );
        // Trailing empty party cell: contiguous list, nothing to do.
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(party(4))),
            Ok(DropAction::NoOp)
        );
    }

    #[test]
    fn party_to_box_swaps_on_occupied_appends_on_empty() {
        let save = fixture();
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(boxed(1, 1))),
            Ok(DropAction::SwapPartyBox {
                party: 0,
                box_n: 1,
                box_i: 1
            })
        );
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(boxed(1, 7))),
            Ok(DropAction::Deposit { party: 0, box_n: 1 })
        );
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::BoxTab(1)),
            Ok(DropAction::Deposit { party: 0, box_n: 1 })
        );
    }

    #[test]
    fn full_box_refuses_appends_but_still_swaps() {
        let save = fixture();
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::BoxTab(2)),
            Err(DropError::BoxFull(2))
        );
        // A swap is capacity-neutral: allowed even into a full box.
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(boxed(2, 5))),
            Ok(DropAction::SwapPartyBox {
                party: 0,
                box_n: 2,
                box_i: 5
            })
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::BoxTab(2)),
            Err(DropError::BoxFull(2))
        );
    }

    #[test]
    fn box_to_party_swaps_or_withdraws() {
        let save = fixture();
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(party(1))),
            Ok(DropAction::SwapPartyBox {
                party: 1,
                box_n: 1,
                box_i: 0
            })
        );
        // Empty party cell: append (withdraw).
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(party(3))),
            Ok(DropAction::Withdraw { box_n: 1, box_i: 0 })
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Party),
            Ok(DropAction::Withdraw { box_n: 1, box_i: 0 })
        );
    }

    #[test]
    fn full_party_refuses_withdraw_but_still_swaps() {
        let mut save = fixture();
        for _ in 0..4 {
            save.party_mut()
                .add(&party_mon(1, 5), "ASH", "MON")
                .unwrap();
        }
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Party),
            Err(DropError::PartyFull)
        );
        assert_eq!(
            validate_drop(&save, SlotId::Daycare(0), DropTarget::Party),
            Err(DropError::PartyFull)
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(party(0))),
            Ok(DropAction::SwapPartyBox {
                party: 0,
                box_n: 1,
                box_i: 0
            })
        );
    }

    #[test]
    fn box_to_box_classification() {
        let save = fixture();
        // Same box: reorder on occupied, no-op on empty/self/tab.
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(boxed(1, 1))),
            Ok(DropAction::BoxReorder(1, 0, 1))
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(boxed(1, 0))),
            Ok(DropAction::NoOp)
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(boxed(1, 9))),
            Ok(DropAction::NoOp)
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::BoxTab(1)),
            Ok(DropAction::NoOp)
        );
        // Cross-box: append regardless of the exact cell.
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(boxed(3, 0))),
            Ok(DropAction::MoveBoxToBox {
                from_box: 1,
                from_i: 0,
                to_box: 3
            })
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::BoxTab(3)),
            Ok(DropAction::MoveBoxToBox {
                from_box: 1,
                from_i: 0,
                to_box: 3
            })
        );
    }

    #[test]
    fn daycare_rules() {
        let mut save = fixture();
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(SlotId::Daycare(0))),
            Ok(DropAction::DepositDaycare(0, 0))
        );
        assert_eq!(
            validate_drop(&save, boxed(1, 0), DropTarget::Slot(SlotId::Daycare(0))),
            Err(DropError::OnlyPartyToDaycare)
        );

        perform_drop(&mut save, DropAction::DepositDaycare(0, 0)).unwrap();
        assert_eq!(
            validate_drop(&save, party(0), DropTarget::Slot(SlotId::Daycare(0))),
            Err(DropError::DaycareOccupied)
        );
        assert_eq!(
            validate_drop(&save, SlotId::Daycare(0), DropTarget::Party),
            Ok(DropAction::TakeDaycare(0))
        );
        assert_eq!(
            validate_drop(&save, SlotId::Daycare(0), DropTarget::BoxTab(1)),
            Err(DropError::DaycareToPartyOnly)
        );
    }

    #[test]
    fn perform_drop_returns_the_new_location() {
        let mut save = fixture();
        assert_eq!(
            perform_drop(&mut save, DropAction::Deposit { party: 0, box_n: 1 }),
            Ok(Some(SlotId::Box { box_n: 1, index: 2 }))
        );
        assert_eq!(
            perform_drop(&mut save, DropAction::Withdraw { box_n: 1, box_i: 2 }),
            Ok(Some(SlotId::Party(1)))
        );
        assert_eq!(
            perform_drop(
                &mut save,
                DropAction::MoveBoxToBox {
                    from_box: 1,
                    from_i: 0,
                    to_box: 4
                }
            ),
            Ok(Some(SlotId::Box { box_n: 4, index: 0 }))
        );
    }

    #[test]
    fn daycare_round_trip_via_perform_drop() {
        let mut save = fixture();
        let nick = save.party().nickname(0);
        perform_drop(&mut save, DropAction::DepositDaycare(0, 0)).unwrap();
        assert_eq!(save.party().len(), 1);
        assert_eq!(save.daycare().map(|d| d.nickname()), Some(nick.clone()));

        perform_drop(&mut save, DropAction::TakeDaycare(0)).unwrap();
        assert!(save.daycare().is_none());
        assert_eq!(save.party().len(), 2);
        assert_eq!(save.party().nickname(1), nick);
    }
}
