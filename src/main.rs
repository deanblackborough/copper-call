// `mod` adds a file to the program. Unlike PHP's autoloading, a file is not
// compiled until something declares it. A module can have parts of its own, kept
// in a folder with its name, as `request.rs` and `request/` are.
mod app;
mod history;
// `cfg` leaves code out of the build unless its condition holds. The menu bar
// is the Mac's, so other systems are built without it.
#[cfg(target_os = "macos")]
mod menu_bar;
mod performance;
mod request;
mod sending;
mod text_lines;
mod tidy;
mod ui;

use app::CopperCallApp;
use eframe::egui;

// Every piece of memory the program asks for goes through this one.
#[global_allocator]
static ALLOCATOR: performance::memory::Counting = performance::memory::Counting;

fn main() -> eframe::Result<()> {
    let app_name: &str = "Copper Call";

    // The window can't be dragged smaller than the layout needs.
    // The icon here is one with no picture in it, which tells eframe to leave the
    // Dock alone, so macOS shows the icon packaged with the app. Without this,
    // eframe puts egui's logo there instead.
    let viewport: egui::ViewportBuilder = egui::ViewportBuilder::default()
        .with_inner_size([1200.0, 750.0])
        .with_min_inner_size(ui::zoom::SMALLEST_LAYOUT)
        .with_icon(egui::IconData::default());
    let native_options: eframe::NativeOptions = eframe::NativeOptions {
        viewport,
        // `..` fills every field not named here with its default value.
        ..Default::default()
    };

    // The function that builds our app. We hand it over without calling it:
    // eframe calls it once, when it is ready.
    // `Box::new` puts it on the heap, which is the form `run_native` asks for.
    let app_creator: eframe::AppCreator = Box::new(create_app);

    eframe::run_native(app_name, native_options, app_creator)
}

/// eframe passes in a `CreationContext` holding setup information, including
/// egui's own `Context`, which keeps the style.
fn create_app(
    creation_context: &eframe::CreationContext<'_>,
) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
    ui::style::apply(&creation_context.egui_ctx);

    let app: CopperCallApp = CopperCallApp::new();
    // A second `let` with the same name replaces the first, so on other systems
    // `app` stays as it was.
    #[cfg(target_os = "macos")]
    let app: CopperCallApp = app.with_menu_bar(&creation_context.egui_ctx)?;

    // `Ok` means "this worked". `Box::new` moves the app to the heap, where
    // eframe can hold it as "any type that is an `eframe::App`" (`dyn`).
    Ok(Box::new(app))
}
