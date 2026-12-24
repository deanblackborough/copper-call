use eframe::egui;

/// Draws one tab. Clicking it stores `tab` in `selected_tab`.
// `T` stands for "some type, decided by whoever calls this", as long as it can
// be copied and compared. So each side can pass in its own `Tab` enum.
pub fn show<T: Copy + PartialEq>(ui: &mut egui::Ui, selected_tab: &mut T, tab: T, label: &str) {
    // `*` follows the reference to the value it points at, to compare it.
    let is_selected: bool = *selected_tab == tab;

    // Filled even when not selected, and without a border, like Prune's tabs.
    let button: egui::Button<'_> = egui::Button::selectable(is_selected, label)
        .frame_when_inactive(true)
        .stroke(egui::Stroke::NONE);

    if ui.add(button).clicked() {
        *selected_tab = tab;
    }
}
