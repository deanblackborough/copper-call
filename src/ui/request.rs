use eframe::egui;

use crate::ui::{tabs, text_area};

/// The tabs above the request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Body,
    Authentication,
}

pub fn show(ui: &mut egui::Ui, selected_tab: &mut Tab, body: &mut String) {
    // A row as tall as the response tabs, so the two sides start level.
    ui.horizontal(|ui| {
        tabs::show(ui, selected_tab, Tab::Body, "Request");
        tabs::show(ui, selected_tab, Tab::Authentication, "Authentication");
    });

    match selected_tab {
        Tab::Body => text_area::show(ui, "request", "Request body", body),
        // Nothing to show here yet.
        Tab::Authentication => {}
    }
}
