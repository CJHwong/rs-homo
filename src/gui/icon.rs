//! Dock icon and title-bar file icon.
//!
//! homo ships as a bare binary, not an `.app` bundle, so macOS has no icon
//! to read from disk and shows a generic "exec" tile. The app sets its icon
//! at runtime instead.

#![allow(deprecated)] // Same as delegate.rs: cocoa is deprecated until the objc2 ecosystem is mature

use cacao::appkit::window::Window;
use cocoa::appkit::NSApp;
use cocoa::base::{id, nil};
use cocoa::foundation::NSString;
use log::warn;
use objc::{class, msg_send, sel, sel_impl};
use std::ffi::c_void;
use std::path::Path;

/// The pixel crab from `crab.rs`, rendered at 1024x1024.
const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icon.png");

/// Sets the Dock and Cmd-Tab icon. Must run on the main thread after launch.
pub fn set_app_icon() {
    unsafe {
        let data: id = msg_send![class!(NSData), dataWithBytes: APP_ICON_PNG.as_ptr() as *const c_void length: APP_ICON_PNG.len()];
        let image: id = msg_send![class!(NSImage), alloc];
        let image: id = msg_send![image, initWithData: data];
        if image == nil {
            warn!("Cannot decode the embedded app icon");
            return;
        }
        let _: () = msg_send![NSApp(), setApplicationIconImage: image];
        let _: () = msg_send![image, release];
    }
}

/// Shows the file's icon next to the window title. Cmd-click on it shows the
/// folder path. Piped and remote documents have no local file, so they get none.
pub fn set_represented_file(window: &Window, file_path: &str) {
    let Ok(absolute) = Path::new(file_path).canonicalize() else {
        return;
    };
    if !absolute.is_file() {
        return;
    }
    let Some(absolute) = absolute.to_str() else {
        return;
    };
    unsafe {
        let path = NSString::alloc(nil).init_str(absolute);
        let url: id = msg_send![class!(NSURL), fileURLWithPath: path];
        let _: () = msg_send![&*window.objc, setRepresentedURL: url];
        let _: () = msg_send![path, release];
    }
}
