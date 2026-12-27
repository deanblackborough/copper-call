use eframe::egui::style::WidgetVisuals;
use eframe::egui::{Color32, Stroke, Visuals};

// The Prune colours, each named for the job it does. `from_rgb` is a `const fn`,
// one that can run while the program is compiled. `0x` marks a hexadecimal
// number, so these read like the colours in a stylesheet.
const BACKGROUND: Color32 = Color32::from_rgb(0x12, 0x0E, 0x18);
const SURFACE: Color32 = Color32::from_rgb(0x1C, 0x16, 0x25);
const BUTTON: Color32 = Color32::from_rgb(0x28, 0x1D, 0x34);
const INPUT: Color32 = Color32::from_rgb(0x2E, 0x21, 0x3D);
pub const BORDER: Color32 = Color32::from_rgb(0x4D, 0x36, 0x66);
const HIGHLIGHT: Color32 = Color32::from_rgb(0x40, 0x24, 0x61);
const SELECTED: Color32 = Color32::from_rgb(0x5C, 0x30, 0x8F);
pub const ACCENT: Color32 = Color32::from_rgb(0x85, 0x4A, 0xC2);
const TEXT: Color32 = Color32::from_rgb(0xD3, 0xC9, 0xDE);
const WEAK_TEXT: Color32 = Color32::from_rgb(0x83, 0x78, 0x94);

// For the status badges. Prune has nothing like these, so they are kept soft to
// sit with its purples.
pub const SUCCESS: Color32 = Color32::from_rgb(0x7F, 0xBF, 0x8E);
pub const INFO: Color32 = Color32::from_rgb(0x82, 0xA9, 0xDC);
pub const WARNING: Color32 = Color32::from_rgb(0xD9, 0xA9, 0x62);
pub const FAILURE: Color32 = Color32::from_rgb(0xE0, 0x72, 0x7E);

// For the JSON view. The first three are the same shades as the badges.
pub const JSON_KEY: Color32 = INFO;
pub const JSON_STRING: Color32 = SUCCESS;
pub const JSON_NUMBER: Color32 = WARNING;
// `true`, `false` and `null`.
pub const JSON_WORD: Color32 = Color32::from_rgb(0xD9, 0x8C, 0xC0);
pub const JSON_PUNCTUATION: Color32 = WEAK_TEXT;

/// egui's dark colours, with the Prune ones swapped in.
pub fn visuals() -> Visuals {
    let mut visuals: Visuals = Visuals::dark();

    visuals.panel_fill = BACKGROUND;
    // The dropdown's list.
    visuals.window_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    // The large text areas, then the small text fields.
    visuals.extreme_bg_color = SURFACE;
    visuals.text_edit_bg_color = Some(INPUT);
    // Placeholder text.
    visuals.weak_text_color = Some(WEAK_TEXT);
    // Selected text and list entries. The stroke also outlines a focused field.
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);

    // egui keeps a set of colours for each state a widget can be in.
    paint(&mut visuals.widgets.noninteractive, BACKGROUND, BORDER);
    paint(&mut visuals.widgets.inactive, BUTTON, BORDER);
    paint(&mut visuals.widgets.hovered, HIGHLIGHT, ACCENT);
    paint(&mut visuals.widgets.active, ACCENT, ACCENT);
    paint(&mut visuals.widgets.open, HIGHLIGHT, ACCENT);

    visuals
}

// `&mut` means this changes the caller's value rather than a copy of it.
fn paint(widget: &mut WidgetVisuals, fill: Color32, border: Color32) {
    // Buttons and dropdowns use `weak_bg_fill`, checkboxes and sliders `bg_fill`.
    widget.weak_bg_fill = fill;
    widget.bg_fill = fill;
    widget.bg_stroke = Stroke::new(1.0, border);
    widget.fg_stroke = Stroke::new(1.0, TEXT);
}
