//! GUI module: sets up and runs the application window.

use crate::content::ContentUpdate;
use cacao::appkit::App; // AppDelegate is not used directly here.
use std::sync::mpsc;

pub mod crab;
mod delegate;
mod icon;
pub mod types;
mod view;
mod window;

pub use delegate::GuiDelegate;
pub(crate) use delegate::wake_main_thread;

/// Runs the GUI application, optionally with a receiver for streamed ContentUpdate.
pub fn run_app(receiver: Option<mpsc::Receiver<ContentUpdate>>, is_pipe_mode: bool) {
    App::new(
        "com.rust-gui.homo",
        GuiDelegate::new(receiver, is_pipe_mode),
    )
    .run();
}
