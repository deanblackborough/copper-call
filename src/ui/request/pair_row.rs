use eframe::egui;

/// What happened to a row in this redraw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowEvent {
    Nothing,
    Edited,
    Removed,
}

/// One row of name, value and a remove button, for headers and params.
pub fn show(
    ui: &mut egui::Ui,
    name: &mut String,
    value: &mut String,
    can_remove: bool,
) -> RowEvent {
    ui.horizontal(|ui| {
        let name_width: f32 = ui.available_width() * 0.35;
        let name_field: egui::TextEdit<'_> = egui::TextEdit::singleline(name)
            .hint_text("Name")
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(name_width);
        let name_changed: bool = ui.add(name_field).changed();

        // Right to left, so the button takes its space first, as in the top bar.
        let layout: egui::Layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(layout, |ui| {
            let button: egui::Button<'_> = egui::Button::new("×");
            let remove_clicked: bool = ui
                .add_enabled(can_remove, button)
                .on_hover_text("Remove this row")
                .clicked();

            let value_field: egui::TextEdit<'_> = egui::TextEdit::singleline(value)
                .hint_text("Value")
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(f32::INFINITY);
            let value_changed: bool = ui.add(value_field).changed();

            if remove_clicked {
                RowEvent::Removed
            } else if name_changed || value_changed {
                RowEvent::Edited
            } else {
                RowEvent::Nothing
            }
        })
        .inner
    })
    .inner
}
