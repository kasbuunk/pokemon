//! Generation-independent widgets: name editor, searchable selector,
//! money editor and small numeric steppers.

/// What [`name_edit`] should do with the in-progress buffer this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameOutcome {
    /// Apply the buffer to the save: it just changed, encodes, and
    /// differs from the stored name.
    Apply,
    /// Overwrite the buffer with the stored name (external change, e.g.
    /// Revert, while the field is not being edited).
    Resync,
    /// Leave both alone (unchanged, invalid, or mid-edit).
    Keep,
}

/// The pure decision step of [`name_edit`]: `Apply` only on
/// changed + valid + different.
pub fn name_outcome(
    buf: &str,
    current: &str,
    valid: bool,
    changed: bool,
    has_focus: bool,
) -> NameOutcome {
    if changed {
        if valid && buf != current {
            NameOutcome::Apply
        } else {
            NameOutcome::Keep
        }
    } else if !has_focus && buf != current {
        NameOutcome::Resync
    } else {
        NameOutcome::Keep
    }
}

/// A disassembly constant as a title: `ROUTE_12_GATE_2F` becomes
/// "Route 12 Gate 2F". Parts with a digit keep their capitals.
pub fn humanize(constant: &str) -> String {
    let words: Vec<String> = constant
        .split('_')
        .filter(|word| !word.is_empty())
        .map(|word| match word.chars().next() {
            Some(first) if !word.contains(|c: char| c.is_ascii_digit()) => {
                first.to_string() + &word[first.len_utf8()..].to_lowercase()
            }
            _ => word.to_owned(),
        })
        .collect();
    words.join(" ")
}

/// Text editor for a name field. `validate` says why a name cannot be
/// stored; `hint` describes what can. Keeps the in-progress string in
/// egui temp memory; returns `Some(new_name)` only when the content is
/// encodable and differs from `current`. Invalid text gets a red outline
/// and an explanatory hover text and is never applied.
pub fn name_edit<E: std::fmt::Display>(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    current: &str,
    hint: &str,
    validate: impl Fn(&str) -> Result<(), E>,
) -> Option<String> {
    let id = ui.make_persistent_id(id_salt);
    let mut buf: String = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| current.to_owned());

    let error = validate(&buf).err();
    let response = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(120.0));
    // Judge the text as it is after this frame's typing.
    let valid = validate(&buf).is_ok();

    let mut result = None;
    match name_outcome(
        &buf,
        current,
        valid,
        response.changed(),
        response.has_focus(),
    ) {
        NameOutcome::Apply => result = Some(buf.clone()),
        NameOutcome::Resync => buf = current.to_owned(),
        NameOutcome::Keep => {}
    }

    if let Some(error) = error {
        ui.painter().rect_stroke(
            response.rect,
            2.0,
            egui::Stroke::new(1.5, ui.visuals().error_fg_color),
            egui::StrokeKind::Outside,
        );
        response.on_hover_text(format!("Not writable to the save: {error}"));
    } else {
        response.on_hover_text(hint);
    }

    ui.data_mut(|d| d.insert_temp(id, buf));
    result
}

/// Searchable selector over `(id, label)` options: a combo whose popup
/// starts with a filter box. Returns the newly picked id, if any.
pub fn search_combo(
    ui: &mut egui::Ui,
    id_salt: impl egui::AsIdSalt,
    selected_text: &str,
    options: &[(u16, String)],
) -> Option<u16> {
    let combo_id = ui.scope_id().with(id_salt);
    let filter_id = combo_id.with("filter");
    let open_id = combo_id.with("was_open");
    // Whether the popup was already open last frame: on the first open
    // frame the filter starts fresh and grabs keyboard focus.
    let was_open = ui
        .data_mut(|d| d.get_temp::<bool>(open_id))
        .unwrap_or(false);
    let mut is_open = false;
    let mut picked = None;
    egui::ComboBox::from_id_salt(combo_id)
        .selected_text(selected_text)
        // Leaves room on a phone for the controls that follow it.
        .width((ui.available_width() - 190.0).clamp(110.0, 170.0))
        // The default CloseOnClick would close the popup when the filter
        // box itself is clicked; keep it open until a selection (closed
        // manually below) or a click outside.
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            is_open = true;
            let mut filter: String = if was_open {
                ui.data_mut(|d| d.get_temp::<String>(filter_id))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let response = ui.add(egui::TextEdit::singleline(&mut filter).hint_text("filter…"));
            if !was_open {
                // Freshly opened: type into the filter right away.
                response.request_focus();
            }
            let needle = filter.to_lowercase();
            egui::ScrollArea::vertical()
                .max_height(240.0)
                .show(ui, |ui| {
                    for (id, label) in options {
                        if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                            continue;
                        }
                        if ui.selectable_label(false, label.as_str()).clicked() {
                            picked = Some(*id);
                        }
                    }
                });
            ui.data_mut(|d| d.insert_temp(filter_id, filter));
            if picked.is_some() {
                // CloseOnClickOutside keeps the popup open on inside
                // clicks — close it explicitly after a selection.
                ui.close();
            }
        });
    ui.data_mut(|d| d.insert_temp(open_id, is_open));
    if picked.is_some() {
        ui.data_mut(|d| d.remove_temp::<String>(filter_id));
    }
    picked
}

/// Add a `DragValue` that leaves a value outside its range alone until
/// the user changes it: looking at a damaged save must not edit it.
fn stepper(ui: &mut egui::Ui, drag: egui::DragValue<'_>) -> bool {
    ui.add(drag.clamp_existing_to_range(false)).changed()
}

/// A `DragValue` over a `u8` with a closed range. Returns `true` when
/// the value changed.
pub fn byte_stepper(
    ui: &mut egui::Ui,
    value: &mut u8,
    range: std::ops::RangeInclusive<u8>,
) -> bool {
    stepper(ui, egui::DragValue::new(value).range(range))
}

/// A `DragValue` over a `u16`. Returns `true` when the value changed.
pub fn word_stepper(
    ui: &mut egui::Ui,
    value: &mut u16,
    range: std::ops::RangeInclusive<u16>,
) -> bool {
    stepper(ui, egui::DragValue::new(value).range(range))
}

/// BCD money/coins editor: a clamped `DragValue` in decimal. Returns the
/// new value when changed.
pub fn bcd_editor(ui: &mut egui::Ui, current: u32, max: u32) -> Option<u32> {
    let mut value = current.min(max);
    if ui
        .add(egui::DragValue::new(&mut value).range(0..=max).speed(50))
        .changed()
    {
        Some(value)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_outcome_applies_only_changed_valid_different() {
        // Valid, changed, different: apply.
        assert_eq!(
            name_outcome("RED", "BLUE", true, true, true),
            NameOutcome::Apply
        );
        // Invalid text is never applied.
        assert_eq!(
            name_outcome("naïve", "BLUE", false, true, true),
            NameOutcome::Keep
        );
        assert_eq!(
            name_outcome("ABCDEFGHIJK", "BLUE", false, true, true),
            NameOutcome::Keep
        );
        // Changed back to the stored value: nothing to apply.
        assert_eq!(
            name_outcome("BLUE", "BLUE", true, true, true),
            NameOutcome::Keep
        );
    }

    #[test]
    fn name_outcome_resyncs_external_changes_when_unfocused() {
        // Not editing, buffer differs (e.g. after Revert): resync.
        assert_eq!(
            name_outcome("OLD", "REVERTED", true, false, false),
            NameOutcome::Resync
        );
        // Mid-edit (focused): leave the user's buffer alone.
        assert_eq!(
            name_outcome("OL", "OLD", true, false, true),
            NameOutcome::Keep
        );
        // In sync: nothing to do.
        assert_eq!(
            name_outcome("RED", "RED", true, false, false),
            NameOutcome::Keep
        );
    }

    #[test]
    fn humanize_reads_like_a_title() {
        assert_eq!(humanize("ROUTE_12_GATE_2F"), "Route 12 Gate 2F");
        assert_eq!(humanize("GOT_TOWN_MAP"), "Got Town Map");
        assert_eq!(humanize("SILPH_CO_B1F"), "Silph Co B1F");
        assert_eq!(humanize(""), "");
    }

    /// Every non-ASCII symbol the UI renders must have a glyph in egui's
    /// default fonts — anything missing shows up as a tofu box (□).
    #[test]
    fn ui_symbols_have_glyphs_in_default_fonts() {
        use egui::text::{FontDefinitions, Fonts};

        // Symbols used in proportional text (labels, buttons, headings).
        const PROPORTIONAL: &str = "—·…é⚠🗑📂✚⬆⬇■💾★✏ℹ⛔➡•×∑↻≠☰⟲⟳🏠👤🎒📖⚑🗺🏆🔧🕘";
        // Symbols used in monospace text (hex ASCII gutter, diff lines).
        const MONOSPACE: &str = "·é—";

        let mut fonts = Fonts::new(
            egui::epaint::text::TextOptions::default(),
            FontDefinitions::default(),
        );
        for (family, symbols) in [
            (egui::FontFamily::Proportional, PROPORTIONAL),
            (egui::FontFamily::Monospace, MONOSPACE),
        ] {
            let coverage = fonts.with_pixels_per_point(1.0).characters(&family).clone();
            for c in symbols.chars() {
                assert!(
                    coverage.contains_key(&c),
                    "U+{:04X} {c:?} has no glyph in the default {family:?} fonts \
                     and would render as tofu",
                    c as u32
                );
            }
        }
    }
}
