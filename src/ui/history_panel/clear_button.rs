// The "Clear history" button beside the History heading, and the window that asks
// before anything is lost.

use eframe::egui;

use crate::ui::style;

const WIDTH: f32 = 300.0;
// Between the edge of the window and what is in it.
const PADDING: i8 = 12;

/// Whether the window is open, kept from one redraw to the next.
#[derive(Default)]
pub struct ClearButton {
    asking: bool,
}

impl ClearButton {
    /// Draws the button. It is greyed out when there is nothing to clear.
    pub fn button(&mut self, ui: &mut egui::Ui, anything_to_clear: bool) {
        // In full, as "Clear" alone could be taken to mean the search box.
        let button: egui::Button<'_> = egui::Button::new("Clear history");
        if ui.add_enabled(anything_to_clear, button).clicked() {
            self.asking = true;
        }
    }

    /// Draws the window, if it is open. `true` once the answer is to go ahead.
    pub fn confirmed(&mut self, context: &egui::Context) -> bool {
        if !self.asking {
            return false;
        }

        let mut confirmed: bool = false;
        // A "modal", as the About window is: nothing else can be used until it
        // is closed.
        let modal: egui::Modal = egui::Modal::new(egui::Id::unique("clear history"));
        let padding: egui::Frame = egui::Frame::new().inner_margin(PADDING);
        let response: egui::ModalResponse<()> = modal.show(context, |ui| {
            padding.show(ui, |ui| {
                ui.set_width(WIDTH);
                ui.heading("Clear the history?");
                ui.label("Every request in it will be removed. This can't be undone.");
                ui.add_space(f32::from(style::SPACE));

                ui.horizontal(|ui| {
                    // The safe answer comes first, as is usual on a Mac.
                    if ui.button("Cancel").clicked() {
                        ui.close();
                    }
                    if ui.button("Clear history").clicked() {
                        confirmed = true;
                        ui.close();
                    }
                });
            });
        });

        // True after either button, Escape, or a click outside the window.
        if response.should_close() {
            self.asking = false;
        }

        confirmed
    }
}
