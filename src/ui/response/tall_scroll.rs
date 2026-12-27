// A scroll area for something far taller than the screen, such as a long reply.
//
// egui holds a scroll position as an `f32`. Past about 16 million points that
// can only hold every other whole number, so near the end of a long reply a slow
// scroll would be lost. We keep the position ourselves as an `f64`, and give
// egui a copy for its scroll bar.

use std::sync::Arc;

use eframe::egui;

/// Shows `scroll_area` over something `height` points tall. `add_contents` draws
/// the part in view: it is told how far down that is, and where the view is on
/// screen.
// `impl FnOnce(..)` takes any closure with those arguments, and calls it once.
pub fn show(
    ui: &mut egui::Ui,
    scroll_area: egui::ScrollArea,
    position_id: egui::Id,
    height: f32,
    add_contents: impl FnOnce(&mut egui::Ui, f64, egui::Rangef),
) {
    // `get_temp` and `insert_temp` keep any value of ours in egui's memory,
    // under an id.
    let position: f64 = ui
        .data(|data| data.get_temp(position_id))
        .unwrap_or_default();

    // Where the top of the view is on screen.
    let view_top: f32 = ui.available_rect_before_wrap().top();
    // How far the wheel or trackpad has moved, read before the scroll area takes
    // it and sets it to zero.
    let wheel: f32 = ui.input(|input| input.smooth_scroll_delta().y);

    let output: egui::scroll_area::ScrollAreaOutput<()> = scroll_area
        .vertical_scroll_offset(position as f32)
        .show_viewport(ui, |ui, viewport| {
            ui.set_height(height);
            let view: egui::Rangef = egui::Rangef::new(view_top, view_top + viewport.height());
            add_contents(ui, position, view);
        });

    let taken: bool = wheel != 0.0 && ui.input(|input| input.smooth_scroll_delta().y) == 0.0;
    let end: f32 = output.content_size.y - output.inner_rect.height();
    let moved_to: f64 = next_position(
        position,
        output.state.unclamped_offset().y,
        end,
        taken.then_some(wheel),
    );

    if moved_to != position {
        ui.data_mut(|data| data.insert_temp(position_id, moved_to));
        // This redraw showed the old position.
        ui.ctx().request_repaint();
    }
}

/// How tall egui draws a line of the monospace font. It rounds that to whole
/// pixels, so it can differ from the font's own figure, `text_style_height`, by
/// enough to make scrolling stutter.
pub fn line_height(ui: &egui::Ui) -> f32 {
    let font: egui::FontId = egui::TextStyle::Monospace.resolve(ui.style());
    // A "galley" is text laid out and ready to draw. The colour makes no
    // difference to its size.
    let galley: Arc<egui::Galley> =
        ui.painter()
            .layout_no_wrap(String::from(" "), font, egui::Color32::WHITE);

    galley.size().y
}

/// Where our scroll position goes after a redraw. `egui_position` is where egui
/// now has it, and `wheel` is how far the wheel moved it, if it did.
fn next_position(position: f64, egui_position: f32, end: f32, wheel: Option<f32>) -> f64 {
    match wheel {
        // egui lets a trackpad pull a little past an end. While it is pulling
        // further, egui's figure is the one to follow. A wheel above zero moves
        // towards the top.
        Some(wheel)
            if !(egui_position < 0.0 && wheel > 0.0 || egui_position > end && wheel < 0.0) =>
        {
            // Our own sum, as egui's loses small steps.
            (position - f64::from(wheel)).clamp(0.0, f64::from(end.max(0.0)))
        }
        // Moved some other way, such as by the scroll bar or springing back.
        _ if egui_position != position as f32 => f64::from(egui_position),
        _ => position,
    }
}
