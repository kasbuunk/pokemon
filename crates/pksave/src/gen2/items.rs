//! The four bag pockets and the item PC.

use thiserror::Error;

use super::data::{Pocket, ITEM_POCKETS};
use super::save::SaveFile;

/// Most of one item in a slot.
pub const MAX_QTY: u8 = 99;
/// Number of TMs and HMs.
pub const NUM_TM_HM: usize = 57;
/// TMs come first, then the seven HMs.
pub const NUM_TM: usize = 50;

/// End of an item list.
const SENTINEL: u8 = 0xFF;

/// The item lists. TMs and HMs are counts, see [`SaveFile::tm_hm_count`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemList {
    /// Item pocket.
    Items,
    /// Ball pocket.
    Balls,
    /// Key item pocket, without quantities.
    KeyItems,
    /// The PC in your room or a Pokémon Center.
    Pc,
}

impl ItemList {
    /// All of them.
    pub const ALL: [ItemList; 4] = [
        ItemList::Items,
        ItemList::Balls,
        ItemList::KeyItems,
        ItemList::Pc,
    ];

    /// Most entries it holds.
    pub fn capacity(self) -> usize {
        match self {
            ItemList::Items => 20,
            ItemList::Balls => 12,
            ItemList::KeyItems => 25,
            ItemList::Pc => 50,
        }
    }

    /// Whether entries have a quantity.
    pub fn has_quantity(self) -> bool {
        self != ItemList::KeyItems
    }

    /// Whether `item` belongs here. The PC takes everything but TMs,
    /// HMs and key items, which the game keeps in the bag.
    pub fn accepts(self, item: u8) -> bool {
        let pocket = ITEM_POCKETS[usize::from(item)];
        match self {
            ItemList::Items => pocket == Pocket::Items,
            ItemList::Balls => pocket == Pocket::Balls,
            ItemList::KeyItems => pocket == Pocket::KeyItems,
            ItemList::Pc => matches!(pocket, Pocket::Items | Pocket::Balls),
        }
    }
}

/// An entry of an item list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    /// Item id.
    pub id: u8,
    /// How many; always 1 for a key item.
    pub qty: u8,
}

/// The list has no room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("no more than {0} different items fit here")]
pub struct ItemsFull(pub usize);

impl SaveFile {
    /// Offset of a list's count byte.
    pub fn item_list_offset(&self, list: ItemList) -> usize {
        let layout = self.layout();
        match list {
            ItemList::Items => layout.num_items,
            ItemList::Balls => layout.num_balls,
            ItemList::KeyItems => layout.num_key_items,
            ItemList::Pc => layout.num_pc_items,
        }
    }

    /// The entries, as many as the count says but no more than fit.
    pub fn items(&self, list: ItemList) -> Vec<Item> {
        let at = self.item_list_offset(list);
        let count = usize::from(self.u8_at(at)).min(list.capacity());
        (0..count)
            .map(|i| {
                if list.has_quantity() {
                    Item {
                        id: self.u8_at(at + 1 + 2 * i),
                        qty: self.u8_at(at + 2 + 2 * i),
                    }
                } else {
                    Item {
                        id: self.u8_at(at + 1 + i),
                        qty: 1,
                    }
                }
            })
            .collect()
    }

    /// Replace the entries. Bytes past the end of the list stay.
    pub fn set_items(&mut self, list: ItemList, items: &[Item]) -> Result<(), ItemsFull> {
        if items.len() > list.capacity() {
            return Err(ItemsFull(list.capacity()));
        }
        let mut bytes = vec![items.len() as u8];
        for item in items {
            bytes.push(item.id);
            if list.has_quantity() {
                bytes.push(item.qty);
            }
        }
        bytes.push(SENTINEL);
        self.put(self.item_list_offset(list), &bytes);
        Ok(())
    }

    /// Whether the list ends where its count says.
    pub(crate) fn item_list_terminated(&self, list: ItemList) -> bool {
        let at = self.item_list_offset(list);
        let count = usize::from(self.u8_at(at));
        let width = if list.has_quantity() { 2 } else { 1 };
        count <= list.capacity() && self.u8_at(at + 1 + count * width) == SENTINEL
    }

    /// How many of TM `n + 1` (0-49) or HM `n - 49` (50-56) are held.
    pub fn tm_hm_count(&self, n: usize) -> u8 {
        self.u8_at(self.layout().tms_hms + n.min(NUM_TM_HM - 1))
    }

    /// Set how many of a TM or HM are held.
    pub fn set_tm_hm_count(&mut self, n: usize, count: u8) {
        self.put(
            self.layout().tms_hms + n.min(NUM_TM_HM - 1),
            &[count.min(MAX_QTY)],
        );
    }
}
