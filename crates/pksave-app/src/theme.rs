//! The look of the app: colors, spacing and the few building blocks every
//! screen is made of (title, card, chip, bar). Screens use these instead
//! of picking their own colors, so dark and light stay consistent and a
//! new generation's screens match without effort.

use egui::{Color32, CornerRadius, Stroke};

/// Below this window width the sidebar turns into a menu and columns
/// stack.
pub const NARROW_WIDTH: f32 = 700.0;

/// Cards and fields don't stretch past this; long rows are hard to read.
const MAX_CONTENT_WIDTH: f32 = 980.0;

struct Palette {
    panel: Color32,
    card: Color32,
    border: Color32,
    field: Color32,
    button: Color32,
    button_hover: Color32,
    button_active: Color32,
    text: Color32,
    strong: Color32,
    weak: Color32,
    accent: Color32,
    selection: Color32,
    on_selection: Color32,
    warn: Color32,
    error: Color32,
}

const DARK: Palette = Palette {
    panel: Color32::from_rgb(20, 22, 28),
    card: Color32::from_rgb(30, 33, 41),
    border: Color32::from_rgb(50, 55, 67),
    field: Color32::from_rgb(14, 16, 21),
    button: Color32::from_rgb(48, 53, 66),
    button_hover: Color32::from_rgb(62, 69, 86),
    button_active: Color32::from_rgb(75, 84, 105),
    text: Color32::from_rgb(214, 218, 227),
    strong: Color32::from_rgb(248, 249, 252),
    weak: Color32::from_rgb(153, 160, 176),
    accent: Color32::from_rgb(122, 162, 255),
    selection: Color32::from_rgb(52, 84, 170),
    on_selection: Color32::from_rgb(255, 255, 255),
    warn: Color32::from_rgb(245, 184, 84),
    error: Color32::from_rgb(255, 122, 122),
};

const LIGHT: Palette = Palette {
    panel: Color32::from_rgb(243, 244, 248),
    card: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(214, 218, 227),
    field: Color32::from_rgb(233, 236, 243),
    button: Color32::from_rgb(229, 232, 240),
    button_hover: Color32::from_rgb(214, 219, 231),
    button_active: Color32::from_rgb(197, 204, 221),
    text: Color32::from_rgb(45, 50, 62),
    strong: Color32::from_rgb(15, 18, 26),
    weak: Color32::from_rgb(92, 99, 115),
    accent: Color32::from_rgb(38, 84, 200),
    selection: Color32::from_rgb(48, 92, 208),
    on_selection: Color32::from_rgb(255, 255, 255),
    warn: Color32::from_rgb(150, 88, 0),
    error: Color32::from_rgb(190, 30, 40),
};

fn palette(dark: bool) -> &'static Palette {
    if dark {
        &DARK
    } else {
        &LIGHT
    }
}

/// Install both themes. Which one shows follows the user's preference
/// (by default the system's).
pub fn apply(ctx: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            restyle(style, palette(theme == egui::Theme::Dark));
        });
    }
}

fn restyle(style: &mut egui::Style, p: &Palette) {
    use egui::{FontId, TextStyle};

    for (text_style, size) in [
        (TextStyle::Small, 11.0),
        (TextStyle::Body, 14.0),
        (TextStyle::Button, 14.0),
        (TextStyle::Monospace, 13.0),
    ] {
        if let Some(font) = style.text_styles.get_mut(&text_style) {
            font.size = size;
        }
    }
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(22.0));

    let spacing = &mut style.spacing;
    spacing.item_spacing = egui::vec2(8.0, 6.0);
    spacing.button_padding = egui::vec2(9.0, 4.0);
    spacing.interact_size.y = 24.0;
    spacing.menu_margin = egui::Margin::same(8);
    spacing.window_margin = egui::Margin::same(14);

    let v = &mut style.visuals;
    v.panel_fill = p.panel;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(8);
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.card;
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.weak_text_color = Some(p.weak);
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0, p.on_selection);
    v.slider_trailing_fill = true;

    let radius = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    for (visuals, fill, text) in [
        (&mut w.inactive, p.button, p.text),
        (&mut w.hovered, p.button_hover, p.strong),
        (&mut w.active, p.button_active, p.strong),
        (&mut w.open, p.button_hover, p.strong),
    ] {
        visuals.bg_fill = fill;
        visuals.weak_bg_fill = fill;
        visuals.fg_stroke = Stroke::new(1.0, text);
        visuals.corner_radius = radius;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.noninteractive.corner_radius = radius;
}

/// Keep the rest of `ui` from getting wider than is comfortable to read.
pub fn limit_width(ui: &mut egui::Ui) {
    ui.set_max_width(ui.available_width().min(MAX_CONTENT_WIDTH));
}

/// Screen heading with a one-line explanation of what the screen is for.
pub fn title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.heading(egui::RichText::new(title).strong());
    if !subtitle.is_empty() {
        ui.weak(subtitle);
    }
    ui.add_space(8.0);
}

/// A titled group of related fields, as wide as the space it is given.
pub fn card<R>(ui: &mut egui::Ui, title: &str, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let p = palette(ui.visuals().dark_mode);
    let result = egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.strong(egui::RichText::new(title).size(15.0));
                ui.add_space(4.0);
            }
            contents(ui)
        })
        .inner;
    ui.add_space(4.0);
    result
}

/// Lay out `ui` as two columns, or one when there is no room for two.
/// `contents` is called for each half with its index.
pub fn two_columns(ui: &mut egui::Ui, mut contents: impl FnMut(&mut egui::Ui, usize)) {
    if ui.available_width() < 620.0 {
        contents(ui, 0);
        contents(ui, 1);
    } else {
        ui.columns(2, |columns| {
            for (i, column) in columns.iter_mut().enumerate() {
                contents(column, i);
            }
        });
    }
}

/// The main thing to do on a screen or in a dialog.
pub fn primary_button(ui: &egui::Ui, text: impl Into<String>) -> egui::Button<'static> {
    let p = palette(ui.visuals().dark_mode);
    egui::Button::new(egui::RichText::new(text).color(p.on_selection).strong()).fill(p.selection)
}

/// A small rounded label.
pub fn chip(ui: &mut egui::Ui, text: impl Into<String>, fill: Color32) -> egui::Response {
    paint_chip(ui, text.into(), text_on(fill), fill, Stroke::NONE)
}

/// A chip for something the player does not have (yet).
pub fn chip_off(ui: &mut egui::Ui, text: impl Into<String>) -> egui::Response {
    let (color, border) = (ui.visuals().weak_text_color(), ui.visuals().window_stroke);
    paint_chip(ui, text.into(), color, Color32::TRANSPARENT, border)
}

/// Allocated in one piece, so that a wrapped row breaks between chips and
/// never inside one.
fn paint_chip(
    ui: &mut egui::Ui,
    text: String,
    color: Color32,
    fill: Color32,
    border: Stroke,
) -> egui::Response {
    let font = egui::FontId::proportional(11.5);
    let galley = ui.painter().layout_no_wrap(text.clone(), font, color);
    let size = galley.size() + egui::vec2(14.0, 5.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(rect, 8.0, fill, border, egui::StrokeKind::Inside);
    painter.galley(rect.center() - galley.size() / 2.0, galley, color);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    response
}

/// The fill of a chip that is on.
pub fn accent_fill(ui: &egui::Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}

/// A thin progress bar; `fraction` is clamped to 0..=1.
pub fn bar(ui: &mut egui::Ui, width: f32, fraction: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), egui::Sense::hover());
    paint_bar(ui, rect, fraction, color);
}

/// [`bar`] at a given place, for hand-painted widgets.
pub fn paint_bar(ui: &egui::Ui, rect: egui::Rect, fraction: f32, color: Color32) {
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, ui.visuals().widgets.inactive.bg_fill);
    let width = rect.width() * fraction.clamp(0.0, 1.0);
    if width > 0.0 {
        let filled = egui::Rect::from_min_size(rect.min, egui::vec2(width, rect.height()));
        painter.rect_filled(filled, 3.0, color);
    }
}

/// Green, yellow or red, as the games color their HP bars.
pub fn hp_color(fraction: f32) -> Color32 {
    if fraction > 0.5 {
        Color32::from_rgb(72, 176, 98)
    } else if fraction > 0.2 {
        Color32::from_rgb(222, 164, 44)
    } else {
        Color32::from_rgb(216, 72, 72)
    }
}

/// The color of an elemental type, by its (upper case) name. Covers the
/// types later generations add; unknown names are gray.
pub fn type_color(name: &str) -> Color32 {
    let (r, g, b) = match name {
        "FIRE" => (214, 92, 38),
        "WATER" => (58, 118, 214),
        "GRASS" => (62, 142, 66),
        "ELECTRIC" => (226, 178, 32),
        "PSYCHIC" => (212, 66, 116),
        "ICE" => (104, 186, 196),
        "DRAGON" => (92, 72, 200),
        "FIGHTING" => (164, 56, 48),
        "POISON" => (142, 68, 150),
        "GROUND" => (184, 144, 74),
        "FLYING" => (124, 128, 206),
        "BUG" => (132, 150, 36),
        "ROCK" => (146, 124, 62),
        "GHOST" => (94, 82, 138),
        "STEEL" => (122, 136, 156),
        "DARK" => (92, 76, 68),
        _ => (120, 122, 128),
    };
    Color32::from_rgb(r, g, b)
}

/// Black or white, whichever reads better on `fill`.
fn text_on(fill: Color32) -> Color32 {
    if contrast(fill, Color32::WHITE) >= contrast(fill, Color32::BLACK) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// WCAG contrast ratio between two opaque colors.
fn contrast(a: Color32, b: Color32) -> f32 {
    let luminance = |c: Color32| {
        let [r, g, b, _] = egui::Rgba::from(c).to_array();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The app's mark: a small Poké Ball, painted so it needs no image.
pub fn logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter();
    let (center, radius) = (rect.center(), size / 2.0 - 1.0);
    let dark = Color32::from_rgb(38, 40, 48);
    let white = Color32::from_rgb(246, 246, 248);
    painter.circle_filled(center, radius, Color32::from_rgb(226, 64, 64));
    let lower = egui::Rect::from_min_max(egui::pos2(rect.left(), center.y), rect.max);
    painter
        .with_clip_rect(lower.intersect(ui.clip_rect()))
        .circle_filled(center, radius, white);
    let line = (size / 11.0).max(1.0);
    painter.hline(
        (center.x - radius)..=(center.x + radius),
        center.y,
        Stroke::new(line, dark),
    );
    painter.circle_stroke(center, radius, Stroke::new(line, dark));
    painter.circle(center, size / 6.5, white, Stroke::new(line, dark));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_colors_meet_wcag_aa() {
        for p in [&DARK, &LIGHT] {
            for background in [p.panel, p.card] {
                for text in [p.text, p.strong, p.weak, p.accent, p.warn, p.error] {
                    let ratio = contrast(text, background);
                    assert!(ratio >= 4.5, "{text:?} on {background:?}: {ratio:.2}");
                }
            }
            for (text, fill) in [
                (p.text, p.button),
                (p.strong, p.button_hover),
                (p.on_selection, p.selection),
            ] {
                let ratio = contrast(text, fill);
                assert!(ratio >= 4.5, "{text:?} on {fill:?}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn chip_text_is_readable_on_every_type_color() {
        let gen1 = pksave::gen1::data::TYPE_NAMES;
        for name in gen1.iter().chain(&pksave::gen2::data::TYPE_NAMES) {
            let fill = type_color(name);
            let ratio = contrast(text_on(fill), fill);
            assert!(ratio >= 4.5, "{name}: {ratio:.2}");
        }
    }
}
