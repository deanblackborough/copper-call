use eframe::egui;

// The space around and between things. egui measures in "points", which become
// two pixels each on a Retina screen.
const SPACE: i8 = 12;

/// Sets the spacing for every widget. Called once, at startup.
pub fn apply(context: &egui::Context) {
    // egui keeps a light and a dark style; this changes both.
    context.all_styles_mut(|style| {
        // `f32::from` converts the number type. Rust never does that silently.
        let gap: f32 = f32::from(SPACE);

        // The gap between neighbouring widgets, across and down.
        style.spacing.item_spacing = egui::vec2(gap, gap);
        // The room inside buttons, dropdowns and text fields.
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        // The smallest height of anything you can click.
        style.spacing.interact_size.y = 30.0;
    });
}

/// The background and margin for a panel. A panel's margin is not part of the
/// style above, so each panel is given this.
pub fn panel_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::central_panel(style).inner_margin(SPACE)
}
