use std::time::Duration;

use eframe::egui;

use crate::ui::theme;

// The space around and between things. egui measures in "points", which become
// two pixels each on a Retina screen.
pub const SPACE: i8 = 12;

// How long a button says "Copied".
pub const COPIED_FOR: Duration = Duration::from_secs(2);

// Added to each of egui's text sizes, which makes its usual 13 points 15.
const BIGGER_TEXT: f32 = 2.0;

/// Sets the colours, text sizes and spacing for every widget. Called once, at
/// startup.
pub fn apply(context: &egui::Context) {
    // Prune is a dark theme, so use it even when macOS is set to light.
    context.set_theme(egui::Theme::Dark);
    context.set_visuals_of(egui::Theme::Dark, theme::visuals());

    // egui keeps a light and a dark style; this changes both.
    context.all_styles_mut(|style| {
        // All text takes its size from one of a few named "text styles", such
        // as body or button. `values_mut` lends out each one to be changed.
        for font in style.text_styles.values_mut() {
            font.size += BIGGER_TEXT;
        }

        // `f32::from` converts the number type. Rust never does that silently.
        let gap: f32 = f32::from(SPACE);

        // The gap between neighbouring widgets, across and down.
        style.spacing.item_spacing = egui::vec2(gap, gap);
        // The room inside buttons, dropdowns and text fields.
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        // The smallest height of anything you can click.
        style.spacing.interact_size.y = 30.0;
        // How tall a dropdown's list can grow before it scrolls.
        style.spacing.combo_height = 400.0;
    });
}

/// The box around something to read that isn't a text field, made to look like
/// one. The border is 1 point wide, so what is inside starts 12 in and 6 down,
/// as it does in a text field.
pub fn text_box_frame(visuals: &egui::Visuals) -> egui::Frame {
    egui::Frame::new()
        .fill(visuals.extreme_bg_color)
        .stroke(visuals.widgets.inactive.bg_stroke)
        .corner_radius(visuals.widgets.inactive.corner_radius)
        .inner_margin(egui::Margin::symmetric(11, 5))
}

/// The background and margin for a panel. A panel's margin is not part of the
/// style above, so each panel is given this.
pub fn panel_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::central_panel(style).inner_margin(SPACE)
}
