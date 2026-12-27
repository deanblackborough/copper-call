// The menu bar at the top of the screen, made with `muda`. `winit` puts up a
// menu of its own holding only the first of these; this one takes its place.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui;
use muda::accelerator::{Key, KeyAccelerator, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use objc2::MainThreadMarker;
use objc2_app_kit::NSWindow;

use crate::ui::zoom;

/// Something picked from the menu bar that the app has to carry out. macOS
/// carries out the other items, such as Quit and Minimise, by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    About,
    // A case can hold a value: here, which item of the Edit menu.
    Edit(Edit),
    Zoom(Zoom),
}

impl Command {
    // Every command, for finding the one that was clicked.
    const ALL: [Command; 10] = [
        Command::About,
        Command::Edit(Edit::Undo),
        Command::Edit(Edit::Redo),
        Command::Edit(Edit::Cut),
        Command::Edit(Edit::Copy),
        Command::Edit(Edit::Paste),
        Command::Edit(Edit::SelectAll),
        Command::Zoom(Zoom::Reset),
        Command::Zoom(Zoom::In),
        Command::Zoom(Zoom::Out),
    ];

    /// What its menu item is known by.
    fn id(self) -> &'static str {
        match self {
            Command::About => "about",
            Command::Edit(Edit::Undo) => "undo",
            Command::Edit(Edit::Redo) => "redo",
            Command::Edit(Edit::Cut) => "cut",
            Command::Edit(Edit::Copy) => "copy",
            Command::Edit(Edit::Paste) => "paste",
            Command::Edit(Edit::SelectAll) => "select-all",
            Command::Zoom(Zoom::Reset) => "actual-size",
            Command::Zoom(Zoom::In) => "zoom-in",
            Command::Zoom(Zoom::Out) => "zoom-out",
        }
    }
}

/// An item of the Edit menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl Edit {
    /// Asks egui to do it, to whatever has the keyboard.
    pub fn carry_out(self, context: &egui::Context) {
        // ⌘, as egui reports it from a Mac's keyboard.
        let command: egui::Modifiers = egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND;

        match self {
            // egui reads and writes the clipboard itself when asked for these.
            Edit::Cut => context.send_viewport_cmd(egui::ViewportCommand::RequestCut),
            Edit::Copy => context.send_viewport_cmd(egui::ViewportCommand::RequestCopy),
            Edit::Paste => context.send_viewport_cmd(egui::ViewportCommand::RequestPaste),
            // It only knows the others as keys, so hand it the key presses.
            Edit::Undo => press(context, egui::Key::Z, command),
            Edit::Redo => press(context, egui::Key::Z, command | egui::Modifiers::SHIFT),
            Edit::SelectAll => press(context, egui::Key::A, command),
        }
    }
}

/// An item of the View menu that makes everything larger or smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zoom {
    Reset,
    In,
    Out,
}

impl Zoom {
    /// Does it with egui's own zoom, in the same steps as its keys.
    pub fn carry_out(self, context: &egui::Context) {
        match self {
            Zoom::Reset => context.set_zoom_factor(1.0),
            // Only while the window has room, so the layout doesn't overlap.
            Zoom::In => {
                if zoom::can_zoom_in(context) {
                    egui::gui_zoom::zoom_in(context);
                }
            }
            Zoom::Out => egui::gui_zoom::zoom_out(context),
        }
    }
}

/// Gives egui a key press, as if it had come from the keyboard. It must be done
/// before the widgets are drawn, for them to see it.
fn press(context: &egui::Context, key: egui::Key, modifiers: egui::Modifiers) {
    let event: egui::Event = egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    context.input_mut(|input| input.events.push(event));
}

pub struct MenuBar {
    // The menus last only as long as this does, so it is kept though nothing
    // reads it. The `_` tells the compiler that is meant.
    _menu: Menu,
    // Kept so that it can be greyed out.
    zoom_in: MenuItem,
    // Our end of the channel that clicks come down.
    chosen: Receiver<Command>,
}

impl MenuBar {
    /// Puts up the menu bar. macOS only allows this on the app's first thread,
    /// once it has started the app, as is so when eframe builds ours.
    pub fn new(context: egui::Context) -> muda::Result<MenuBar> {
        // The app has one window, so macOS is told not to offer tabs. Otherwise
        // it adds "Show Tab Bar" and "Show All Tabs" to the View menu. The
        // marker is proof that this is the first thread, which AppKit needs.
        if let Some(first_thread) = MainThreadMarker::new() {
            NSWindow::setAllowsAutomaticWindowTabbing(false, first_thread);
        }

        let window_menu: Submenu = window_menu()?;
        let zoom_in: MenuItem = own_item(Command::Zoom(Zoom::In), "Zoom In", Modifiers::META, "+")?;
        let menu: Menu = Menu::with_items(&[
            &app_menu()?,
            &edit_menu()?,
            &view_menu(&zoom_in)?,
            &window_menu,
        ])?;
        menu.init_for_nsapp();
        // macOS adds its own items to this one, such as the list of windows.
        window_menu.set_as_windows_menu_for_nsapp();

        let (sender, chosen): (Sender<Command>, Receiver<Command>) = mpsc::channel();
        // `muda` calls this for each of our own items that is clicked. `move`
        // gives the closure `sender` and `context` to keep, and `Arc` is a box
        // that can be shared between threads.
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let picked: Option<Command> = Command::ALL
                .into_iter()
                .find(|command| event.id == command.id());
            if let Some(command) = picked {
                // Sending fails only once the app has gone.
                let _ = sender.send(command);
                // egui only redraws when something happens, so ask it to.
                context.request_repaint();
            }
        })));

        Ok(MenuBar {
            _menu: menu,
            zoom_in,
            chosen,
        })
    }

    /// Greys out "Zoom In", or brings it back.
    pub fn allow_zoom_in(&self, allowed: bool) {
        // Asked on every redraw, and macOS is only told of a change.
        if self.zoom_in.is_enabled() != allowed {
            self.zoom_in.set_enabled(allowed);
        }
    }

    /// The next thing picked and not yet carried out, if there is one.
    pub fn next_command(&self) -> Option<Command> {
        // `try_recv` doesn't wait, and `ok` turns "nothing there" into `None`.
        self.chosen.try_recv().ok()
    }
}

fn app_menu() -> muda::Result<Submenu> {
    // macOS titles the first menu after the app, whatever it is called here.
    Submenu::with_items(
        "Copper Call",
        true,
        &[
            &MenuItem::with_id(Command::About.id(), "About Copper Call", true, None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::services(None),
            &PredefinedMenuItem::separator(),
            // Named here, or a program run by `cargo` shows its file's name.
            &PredefinedMenuItem::hide(Some("Hide Copper Call")),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::quit(Some("Quit Copper Call")),
        ],
    )
}

// These are items of our own. The standard ones send messages that `winit`'s
// window doesn't answer.
fn edit_menu() -> muda::Result<Submenu> {
    // ⌘, as `muda` calls it.
    let command: Modifiers = Modifiers::META;

    Submenu::with_items(
        "Edit",
        true,
        &[
            &own_item(Command::Edit(Edit::Undo), "Undo", command, "z")?,
            &own_item(
                Command::Edit(Edit::Redo),
                "Redo",
                command | Modifiers::SHIFT,
                "z",
            )?,
            &PredefinedMenuItem::separator(),
            &own_item(Command::Edit(Edit::Cut), "Cut", command, "x")?,
            &own_item(Command::Edit(Edit::Copy), "Copy", command, "c")?,
            &own_item(Command::Edit(Edit::Paste), "Paste", command, "v")?,
            &own_item(Command::Edit(Edit::SelectAll), "Select All", command, "a")?,
        ],
    )
}

fn view_menu(zoom_in: &MenuItem) -> muda::Result<Submenu> {
    let command: Modifiers = Modifiers::META;

    // These take the zoom keys before egui sees them. ⌘= is not taken, and egui
    // zooms in for that itself.
    Submenu::with_items(
        "View",
        true,
        &[
            &own_item(Command::Zoom(Zoom::Reset), "Actual Size", command, "0")?,
            zoom_in,
            &own_item(Command::Zoom(Zoom::Out), "Zoom Out", command, "-")?,
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::fullscreen(Some("Enter Full Screen")),
        ],
    )
}

/// A menu item that the app carries out itself, with its keyboard shortcut.
fn own_item(
    command: Command,
    title: &str,
    modifiers: Modifiers,
    letter: &str,
) -> muda::Result<MenuItem> {
    let item: MenuItem = MenuItem::with_id(command.id(), title, true, None);
    // The shortcut goes by the letter the key types, not by where the key is, so
    // it is right on layouts such as the French one.
    let shortcut: KeyAccelerator = KeyAccelerator::new(modifiers, Key::Character(letter.into()));
    item.set_key_accelerator(Some(shortcut))?;

    Ok(item)
}

fn window_menu() -> muda::Result<Submenu> {
    Submenu::with_items(
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(Some("Minimise")),
            &PredefinedMenuItem::maximize(Some("Zoom")),
            &PredefinedMenuItem::close_window(Some("Close Window")),
            &PredefinedMenuItem::separator(),
            &PredefinedMenuItem::bring_all_to_front(None),
        ],
    )
}
