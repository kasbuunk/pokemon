//! The rules for moving Pokémon between party, boxes and daycare:
//! [`validate_drop`] classifies a drag between two slots into a
//! [`DropAction`] or a refusal to show the user. Applying the action is
//! up to the generation. Kept free of egui so it can be unit-tested; the
//! truth table is covered by the Gen 1 tests.

use super::slots::SlotId;
use super::{Slots, BOX_CAPACITY, PARTY_CAPACITY};

/// Where a dragged mon was released.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropTarget {
    /// A specific slot cell (occupied or one of the trailing empties).
    Slot(SlotId),
    /// A box tab: append into that box.
    BoxTab(usize),
    /// The party strip background / "to party" actions: append.
    Party,
}

/// A validated transfer, ready to apply.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DropAction {
    /// Nothing to do (dropped on itself or an equivalent no-op).
    NoOp,
    /// Reorder within the party.
    PartyReorder(usize, usize),
    /// Reorder within box `.0`.
    BoxReorder(usize, usize, usize),
    /// Positional swap between a party slot and an occupied box slot.
    SwapPartyBox {
        party: usize,
        box_n: usize,
        box_i: usize,
    },
    /// Append party slot `party` into box `box_n` (the game's deposit).
    Deposit { party: usize, box_n: usize },
    /// Append box slot into the party (the game's withdrawal).
    Withdraw { box_n: usize, box_i: usize },
    /// Move a box mon into another box, verbatim.
    MoveBoxToBox {
        from_box: usize,
        from_i: usize,
        to_box: usize,
    },
    /// Move party slot `.0` into the empty daycare place `.1`.
    DepositDaycare(usize, usize),
    /// Return the mon in this daycare place to the party.
    TakeDaycare(usize),
}

/// Why a drop is refused. `message()` is shown to the user.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DropError {
    PartyFull,
    BoxFull(usize),
    DaycareOccupied,
    OnlyPartyToDaycare,
    DaycareToPartyOnly,
    /// This Pokémon cannot be stored; the game's own reason.
    PartyOnly(&'static str),
}

impl DropError {
    pub fn message(&self) -> String {
        match self {
            DropError::PartyFull => format!("Party is full ({0}/{0})", PARTY_CAPACITY),
            DropError::BoxFull(n) => {
                format!("Box {} is full ({1}/{1})", n + 1, BOX_CAPACITY)
            }
            DropError::DaycareOccupied => "The daycare is already occupied".to_owned(),
            DropError::OnlyPartyToDaycare => {
                "Only a party Pokémon can enter the daycare".to_owned()
            }
            DropError::DaycareToPartyOnly => {
                "The daycare Pokémon can only return to the party".to_owned()
            }
            DropError::PartyOnly(why) => (*why).to_owned(),
        }
    }
}

/// Classify dragging `from` onto `to`. Occupied-on-occupied between
/// party and box swaps in place; anything onto an empty cell, a tab or
/// an area appends (deposit / withdraw / box move), exactly like the
/// game's PC plus a PKHeX-style swap.
pub fn validate_drop(
    save: &dyn Slots,
    from: SlotId,
    to: DropTarget,
) -> Result<DropAction, DropError> {
    if DropTarget::Slot(from) == to {
        return Ok(DropAction::NoOp);
    }
    let party_len = save.party_len();
    let party_full = party_len >= PARTY_CAPACITY;
    let box_full = |n: usize| save.box_len(n) >= BOX_CAPACITY;

    // Whether the mon in party slot `i` may leave the party for storage.
    let can_store = |i: usize, daycare: bool| match save.party_only(i, daycare) {
        Some(why) => Err(DropError::PartyOnly(why)),
        None => Ok(()),
    };

    match (from, to) {
        // ---- from a party slot ----
        (SlotId::Party(i), DropTarget::Slot(SlotId::Party(j))) => {
            if i == j || j >= party_len {
                Ok(DropAction::NoOp) // party is contiguous: no empty targets
            } else {
                Ok(DropAction::PartyReorder(i, j))
            }
        }
        (SlotId::Party(i), DropTarget::Slot(SlotId::Box { box_n, index })) => {
            can_store(i, false)?;
            if index < save.box_len(box_n) {
                Ok(DropAction::SwapPartyBox {
                    party: i,
                    box_n,
                    box_i: index,
                })
            } else if box_full(box_n) {
                Err(DropError::BoxFull(box_n))
            } else {
                Ok(DropAction::Deposit { party: i, box_n })
            }
        }
        (SlotId::Party(i), DropTarget::BoxTab(box_n)) => {
            can_store(i, false)?;
            if box_full(box_n) {
                Err(DropError::BoxFull(box_n))
            } else {
                Ok(DropAction::Deposit { party: i, box_n })
            }
        }
        (SlotId::Party(i), DropTarget::Slot(SlotId::Daycare(k))) => {
            can_store(i, true)?;
            if save.daycare_occupied(k) {
                Err(DropError::DaycareOccupied)
            } else {
                Ok(DropAction::DepositDaycare(i, k))
            }
        }
        (SlotId::Party(_), DropTarget::Party) => Ok(DropAction::NoOp),

        // ---- from a box slot ----
        (SlotId::Box { box_n, index }, DropTarget::Slot(SlotId::Party(j))) => {
            if j < party_len {
                can_store(j, false)?;
                Ok(DropAction::SwapPartyBox {
                    party: j,
                    box_n,
                    box_i: index,
                })
            } else if party_full {
                Err(DropError::PartyFull)
            } else {
                Ok(DropAction::Withdraw {
                    box_n,
                    box_i: index,
                })
            }
        }
        (SlotId::Box { box_n, index }, DropTarget::Party) => {
            if party_full {
                Err(DropError::PartyFull)
            } else {
                Ok(DropAction::Withdraw {
                    box_n,
                    box_i: index,
                })
            }
        }
        (
            SlotId::Box { box_n, index },
            DropTarget::Slot(SlotId::Box {
                box_n: to_box,
                index: to_i,
            }),
        ) => {
            if box_n == to_box {
                if to_i < save.box_len(box_n) && to_i != index {
                    Ok(DropAction::BoxReorder(box_n, index, to_i))
                } else {
                    Ok(DropAction::NoOp)
                }
            } else if box_full(to_box) {
                Err(DropError::BoxFull(to_box))
            } else {
                Ok(DropAction::MoveBoxToBox {
                    from_box: box_n,
                    from_i: index,
                    to_box,
                })
            }
        }
        (SlotId::Box { box_n, index }, DropTarget::BoxTab(to_box)) => {
            if box_n == to_box {
                Ok(DropAction::NoOp)
            } else if box_full(to_box) {
                Err(DropError::BoxFull(to_box))
            } else {
                Ok(DropAction::MoveBoxToBox {
                    from_box: box_n,
                    from_i: index,
                    to_box,
                })
            }
        }
        (SlotId::Box { .. }, DropTarget::Slot(SlotId::Daycare(_))) => {
            Err(DropError::OnlyPartyToDaycare)
        }

        // ---- from the daycare ----
        (SlotId::Daycare(k), DropTarget::Slot(SlotId::Party(_)) | DropTarget::Party) => {
            if party_full {
                Err(DropError::PartyFull)
            } else {
                Ok(DropAction::TakeDaycare(k))
            }
        }
        (SlotId::Daycare(_), _) => Err(DropError::DaycareToPartyOnly),
    }
}

/// The box numbers a [`DropAction`] writes to — the caller flushes the
/// live working copy to its bank slot for each (see the mutation
/// epilogue in `mod.rs`).
pub fn boxes_touched(action: DropAction) -> Vec<usize> {
    match action {
        DropAction::NoOp
        | DropAction::PartyReorder(..)
        | DropAction::DepositDaycare(..)
        | DropAction::TakeDaycare(_) => vec![],
        DropAction::BoxReorder(n, ..)
        | DropAction::SwapPartyBox { box_n: n, .. }
        | DropAction::Deposit { box_n: n, .. }
        | DropAction::Withdraw { box_n: n, .. } => vec![n],
        DropAction::MoveBoxToBox {
            from_box, to_box, ..
        } => vec![from_box, to_box],
    }
}
