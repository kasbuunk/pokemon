//! Items screen: the four pockets of the bag, and the item PC.

use pksave::gen2::data::{ITEM_NAMES, MOVES, TM_HM_ITEMS};
use pksave::gen2::items::{Item, ItemList, MAX_QTY, NUM_TM, NUM_TM_HM};

use super::{widgets, Gen2Doc};
use crate::theme;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    List(ItemList),
    TmHm,
}

const TABS: [(Tab, &str); 5] = [
    (Tab::List(ItemList::Items), "Items"),
    (Tab::List(ItemList::Balls), "Balls"),
    (Tab::List(ItemList::KeyItems), "Key items"),
    (Tab::TmHm, "TMs and HMs"),
    (Tab::List(ItemList::Pc), "Item PC"),
];

pub struct ItemsState {
    tab: Tab,
    /// The item picked in the add row, per tab.
    add: Option<(Tab, u8)>,
}

impl Default for ItemsState {
    fn default() -> Self {
        ItemsState {
            tab: Tab::List(ItemList::Items),
            add: None,
        }
    }
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut ItemsState) {
    egui::ScrollArea::vertical()
        .id_salt("items_screen")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            theme::limit_width(ui);
            theme::title(
                ui,
                "Items",
                "What you carry in each pocket of the bag, and what is stored in the PC.",
            );
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in TABS {
                    ui.selectable_value(&mut state.tab, tab, label);
                }
            });
            ui.add_space(4.0);
            let touched = match state.tab {
                Tab::List(list) => list_ui(ui, doc, state, list),
                Tab::TmHm => machines(ui, doc),
            };
            if touched {
                doc.touch();
            }
        });
}

/// What to do with a list after drawing it.
enum Change {
    Set(usize, Item),
    Swap(usize, usize),
    Remove(usize),
    Add(u8),
    MaxAll,
}

fn list_ui(ui: &mut egui::Ui, doc: &mut Gen2Doc, state: &mut ItemsState, list: ItemList) -> bool {
    let mut items = doc.save.items(list);
    let capacity = list.capacity();
    let options = widgets::item_options(|id| list.accepts(id));
    let mut change = None;

    theme::card(ui, &format!("{} / {capacity}", items.len()), |ui| {
        for (i, &item) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.monospace(format!("{:2}.", i + 1));
                let label = widgets::item_label(item.id);
                if let Some(id) = widgets::search_combo(ui, (list, i), &label, &options) {
                    change = Some(Change::Set(
                        i,
                        Item {
                            id: id as u8,
                            ..item
                        },
                    ));
                }
                if list.has_quantity() {
                    let mut qty = item.qty;
                    if widgets::byte_stepper(ui, &mut qty, 1..=MAX_QTY) {
                        change = Some(Change::Set(i, Item { qty, ..item }));
                    }
                }
                if ui.small_button("⬆").on_hover_text("Move up").clicked() && i > 0 {
                    change = Some(Change::Swap(i, i - 1));
                }
                if ui.small_button("⬇").on_hover_text("Move down").clicked() && i + 1 < items.len()
                {
                    change = Some(Change::Swap(i, i + 1));
                }
                if ui.small_button("🗑").on_hover_text("Remove").clicked() {
                    change = Some(Change::Remove(i));
                }
            });
        }
        if items.is_empty() {
            ui.weak("Empty. Add an item below.");
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let tab = Tab::List(list);
            let add = match state.add {
                Some((for_tab, id)) if for_tab == tab => id,
                _ => options.first().map_or(0, |(id, _)| *id as u8),
            };
            let label = widgets::item_label(add);
            if let Some(id) = widgets::search_combo(ui, (list, "add"), &label, &options) {
                state.add = Some((tab, id as u8));
            }
            let room = items.len() < capacity;
            if ui.add_enabled(room, egui::Button::new("+ Add")).clicked() {
                change = Some(Change::Add(add));
            }
            if list.has_quantity()
                && ui
                    .add_enabled(!items.is_empty(), egui::Button::new("Max all"))
                    .on_hover_text(format!("Set every quantity to {MAX_QTY}"))
                    .clicked()
            {
                change = Some(Change::MaxAll);
            }
        });
    });

    match change {
        None => return false,
        Some(Change::Set(i, item)) => items[i] = item,
        Some(Change::Swap(i, j)) => items.swap(i, j),
        Some(Change::Remove(i)) => {
            items.remove(i);
        }
        Some(Change::Add(id)) => items.push(Item { id, qty: 1 }),
        Some(Change::MaxAll) => items.iter_mut().for_each(|item| item.qty = MAX_QTY),
    }
    doc.save.set_items(list, &items).is_ok()
}

fn machines(ui: &mut egui::Ui, doc: &mut Gen2Doc) -> bool {
    let mut touched = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button("One of each").clicked() {
            for n in 0..NUM_TM_HM {
                if doc.save.tm_hm_count(n) == 0 {
                    doc.save.set_tm_hm_count(n, 1);
                }
            }
            touched = true;
        }
        if ui.button("Max all TMs").clicked() {
            (0..NUM_TM).for_each(|n| doc.save.set_tm_hm_count(n, MAX_QTY));
            touched = true;
        }
    });
    theme::two_columns(ui, |ui, column| {
        let (title, range) = if column == 0 {
            ("TM01 to TM25", 0..25)
        } else {
            ("TM26 to TM50, and the HMs", 25..NUM_TM_HM)
        };
        theme::card(ui, title, |ui| {
            for n in range {
                ui.horizontal(|ui| {
                    let mut count = doc.save.tm_hm_count(n);
                    let is_hm = n >= NUM_TM;
                    let changed = if is_hm {
                        let mut has = count > 0;
                        let changed = ui.checkbox(&mut has, "").changed();
                        count = u8::from(has);
                        changed
                    } else {
                        widgets::byte_stepper(ui, &mut count, 0..=MAX_QTY)
                    };
                    if changed {
                        doc.save.set_tm_hm_count(n, count);
                        touched = true;
                    }
                    ui.label(machine_label(n));
                });
            }
        });
    });
    touched
}

/// "TM01 DYNAMICPUNCH".
fn machine_label(n: usize) -> String {
    // The item table already names a machine after its move.
    let name = ITEM_NAMES[usize::from(TM_HM_ITEMS[n])];
    debug_assert!(MOVES.iter().any(|m| name.ends_with(m.name)));
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machines_are_labeled() {
        assert_eq!(machine_label(0), "TM01 DYNAMICPUNCH");
        assert_eq!(machine_label(50), "HM01 CUT");
        assert_eq!(machine_label(56), "HM07 WATERFALL");
    }
}
