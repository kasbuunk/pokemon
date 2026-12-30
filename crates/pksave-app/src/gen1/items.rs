//! Items screen: the bag (20 slots) and the item PC (50 slots), each an
//! editable list with a searchable add row.

use pksave::gen1::items::MAX_QTY;
use pksave::gen1::offsets;

use crate::gen1::widgets;
use crate::gen1::Gen1Doc;
use crate::theme;

pub struct ItemsState {
    pub bag_add_id: u8,
    pub pc_add_id: u8,
}

impl Default for ItemsState {
    fn default() -> Self {
        // 0x14 = POTION, a sensible default.
        ItemsState {
            bag_add_id: 0x14,
            pc_add_id: 0x14,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Bag,
    Pc,
}

pub fn ui(ui: &mut egui::Ui, doc: &mut Gen1Doc, state: &mut ItemsState) {
    theme::title(
        ui,
        "Items",
        "What you carry in the bag, and what is stored in the PC.",
    );
    let mut touched = false;
    let item_options = widgets::item_options();

    // Rows of an item list don't wrap, so this needs more room than
    // `theme::two_columns` asks for.
    let mut panel = |ui: &mut egui::Ui, which: Which, height: f32| {
        let (title, capacity, add_id) = match which {
            Which::Bag => ("Bag", offsets::BAG_CAPACITY, &mut state.bag_add_id),
            Which::Pc => ("Item PC", offsets::PC_ITEM_CAPACITY, &mut state.pc_add_id),
        };
        touched |= list_panel(
            ui,
            doc,
            which,
            title,
            capacity,
            add_id,
            &item_options,
            height,
        );
    };
    let height = ui.available_height();
    if ui.available_width() < 700.0 {
        egui::ScrollArea::vertical()
            .id_salt("items_screen")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                panel(ui, Which::Bag, height * 0.6);
                panel(ui, Which::Pc, height * 0.6);
            });
    } else {
        ui.columns(2, |columns| {
            panel(&mut columns[0], Which::Bag, height);
            panel(&mut columns[1], Which::Pc, height);
        });
    }

    if touched {
        doc.touch();
    }
}

#[allow(clippy::too_many_arguments)]
fn list_panel(
    ui: &mut egui::Ui,
    doc: &mut Gen1Doc,
    which: Which,
    title: &str,
    capacity: usize,
    add_id: &mut u8,
    item_options: &[(u16, String)],
    height: f32,
) -> bool {
    let mut touched = false;
    let len = view_len(doc, which);

    theme::card(ui, &format!("{title} ({len} / {capacity})"), |ui| {
        // Fill the given height, keeping room for the add row below.
        let list_height = (height - 130.0).max(160.0);
        egui::ScrollArea::vertical()
            .id_salt((title, "list"))
            .max_height(list_height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for index in 0..len {
                    let Some((id, qty)) = get_entry(doc, which, index) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        ui.monospace(format!("{:2}.", index + 1));
                        if let Some(new_id) = widgets::search_combo(
                            ui,
                            (title, "item", index),
                            &widgets::item_label(id),
                            item_options,
                        ) {
                            with_list(doc, which, |list| list.set_id(index, new_id as u8));
                            touched = true;
                        }
                        let mut qty = qty;
                        if ui
                            .add(egui::DragValue::new(&mut qty).range(1..=MAX_QTY))
                            .changed()
                        {
                            with_list(doc, which, |list| list.set_qty(index, qty));
                            touched = true;
                        }
                        if ui.small_button("⬆").on_hover_text("Move up").clicked() && index > 0 {
                            with_list(doc, which, |list| list.swap(index, index - 1));
                            touched = true;
                        }
                        if ui.small_button("⬇").on_hover_text("Move down").clicked()
                            && index + 1 < len
                        {
                            with_list(doc, which, |list| list.swap(index, index + 1));
                            touched = true;
                        }
                        if ui.small_button("🗑").on_hover_text("Remove").clicked() {
                            with_list(doc, which, |list| list.remove(index));
                            touched = true;
                        }
                    });
                }
                if len == 0 {
                    ui.weak("Empty. Add an item below.");
                }
            });

        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if let Some(new_id) = widgets::search_combo(
                ui,
                (title, "add"),
                &widgets::item_label(*add_id),
                item_options,
            ) {
                *add_id = new_id as u8;
            }
            let full = len >= capacity;
            if ui.add_enabled(!full, egui::Button::new("+ Add")).clicked() {
                let id = *add_id;
                let mut ok = false;
                with_list(doc, which, |list| ok = list.add(id, 1).is_ok());
                touched |= ok;
            }
            if ui
                .add_enabled(len > 0, egui::Button::new("Max all"))
                .on_hover_text(format!("Set every quantity to {MAX_QTY}"))
                .clicked()
            {
                with_list(doc, which, |list| {
                    for index in 0..len {
                        list.set_qty(index, MAX_QTY);
                    }
                });
                touched = true;
            }
        });
    });

    touched
}

fn view_len(doc: &Gen1Doc, which: Which) -> usize {
    match which {
        Which::Bag => doc.save.bag_items().len(),
        Which::Pc => doc.save.pc_items().len(),
    }
}

fn get_entry(doc: &Gen1Doc, which: Which, index: usize) -> Option<(u8, u8)> {
    match which {
        Which::Bag => doc.save.bag_items().get(index),
        Which::Pc => doc.save.pc_items().get(index),
    }
}

fn with_list(
    doc: &mut Gen1Doc,
    which: Which,
    f: impl FnOnce(&mut pksave::gen1::items::ItemListMut<'_>),
) {
    match which {
        Which::Bag => f(&mut doc.save.bag_items_mut()),
        Which::Pc => f(&mut doc.save.pc_items_mut()),
    }
}
