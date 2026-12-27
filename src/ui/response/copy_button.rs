// The Copy button in the status bar. Only the response uses it, so it is in
// `src/ui/response/`. It is `pub` because the app keeps its state.

use std::time::Instant;

use eframe::egui;

use crate::ui::style;

/// What the button remembers from one redraw to the next.
#[derive(Default)]
pub struct CopyButton {
    // When it was last clicked.
    copied_at: Option<Instant>,
}

impl CopyButton {
    /// Draws the button, and puts `text` on the clipboard when it is clicked.
    pub fn show(&mut self, ui: &mut egui::Ui, text: &str) {
        let mut label: &str = "Copy";
        // The same way as the Copy curl button says "Copied".
        if let Some(copied_at) = self.copied_at
            && let Some(time_left) = style::COPIED_FOR.checked_sub(copied_at.elapsed())
        {
            ui.ctx().request_repaint_after(time_left);
            label = "Copied";
        }

        // `small` fits it inside the bar. The width holds either label, so it
        // doesn't jump when clicked.
        let button: egui::Button<'_> = egui::Button::new(label)
            .small()
            .min_size(egui::vec2(72.0, 0.0));

        if ui.add(button).clicked() {
            // The clipboard takes a `String` of its own, so this makes a copy.
            ui.ctx().copy_text(text.to_string());
            self.copied_at = Some(Instant::now());
            ui.ctx().request_repaint();
        }
    }
}
