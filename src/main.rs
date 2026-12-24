use eframe::egui;

fn main() -> eframe::Result<()> {
    let app_name: &str = "Copper Call";
    let native_options: eframe::NativeOptions = eframe::NativeOptions::default();

    // The function that builds our app. We hand it over without calling it:
    // eframe calls it once, when it is ready.
    // `Box::new` puts it on the heap, which is the form `run_native` asks for.
    let app_creator: eframe::AppCreator = Box::new(create_app);

    eframe::run_native(app_name, native_options, app_creator)
}

/// eframe passes in a `CreationContext` holding setup information. We don't need
/// it yet, so its name starts with `_`.
fn create_app(
    _creation_context: &eframe::CreationContext<'_>,
) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
    let app: CopperCallApp = CopperCallApp {};

    // `Ok` means "this worked". `Box::new` moves the app to the heap, where
    // eframe can hold it as "any type that is an `eframe::App`" (`dyn`).
    Ok(Box::new(app))
}

struct CopperCallApp {}

// `impl Trait for Type` supplies what the `eframe::App` trait requires of us.
impl eframe::App for CopperCallApp {
    /// eframe calls this every time the window needs to be redrawn.
    ///
    /// `&mut self` is short for `self: &mut Self`: a borrowed `CopperCallApp`
    /// that we are allowed to change.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // A panel that fills the window and paints the background.
        let panel: egui::CentralPanel = egui::CentralPanel::default();
        panel.show(ui, draw_contents);
    }
}

fn draw_contents(_ui: &mut egui::Ui) {}
