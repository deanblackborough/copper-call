// How far the app can be zoomed in: only while the window still has room for the
// layout, so that nothing runs into anything else.

use eframe::egui;
use egui::gui_zoom::kb_shortcuts;

/// The least room the layout needs, in egui's points. The window can't be
/// dragged smaller than this either. Any narrower and the response tabs run into
/// the Raw / Tidy / JSON choice.
pub const SMALLEST_LAYOUT: egui::Vec2 = egui::Vec2::new(940.0, 400.0);

// Zoom factors are tenths, but not exactly so as `f32`s. This is the leeway.
const ROUNDING: f32 = 0.001;

/// Whether there is room to zoom in another step.
pub fn can_zoom_in(context: &egui::Context) -> bool {
    context.zoom_factor() + ROUNDING < limit(context)
}

/// Keeps the zoom within what the window has room for. Call it on each redraw,
/// before anything is drawn.
pub fn keep_within_window(context: &egui::Context) {
    // The window may have been made smaller since it was zoomed.
    let limit: f32 = limit(context);
    if context.zoom_factor() > limit + ROUNDING {
        context.set_zoom_factor(limit);
    }

    // egui zooms from the keyboard once everything is drawn, so with no room
    // left the zoom-in keys are used up first.
    if !can_zoom_in(context) {
        context.input_mut(|input| {
            input.consume_shortcut(&kb_shortcuts::ZOOM_IN);
            // ⌘=, which is ⌘+ without Shift on many keyboards.
            input.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY);
        });
    }
}

/// The furthest the window can be zoomed in at its present size. 1.0 is actual
/// size, which is always allowed.
fn limit(context: &egui::Context) -> f32 {
    // Zooming makes a point bigger, so the window holds fewer of them. This is
    // how many it would hold at actual size.
    let size: egui::Vec2 = context.content_rect().size() * context.zoom_factor();
    let room: f32 = (size.x / SMALLEST_LAYOUT.x).min(size.y / SMALLEST_LAYOUT.y);
    // Down to a whole tenth, the step egui zooms by.
    let tenths: f32 = ((room + ROUNDING) * 10.0).floor();

    (tenths / 10.0).max(1.0)
}
