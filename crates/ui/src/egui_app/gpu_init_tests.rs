//! #8320: what the window's wgpu instance is built from.

use egui_wgpu::wgpu;
use winit::raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle};

use super::{instance_descriptor, open_or_without_display};

/// Stands in for the event loop's handle; no window is opened here.
#[derive(Debug)]
struct NoDisplay;

impl HasDisplayHandle for NoDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

/// GLES cannot present on X11 / Wayland without the display; Windows and
/// macOS keep the instance they had.
#[test]
fn the_window_instance_holds_the_display_where_gles_needs_it() {
    let desc = instance_descriptor(wgpu::Backends::GL, NoDisplay);
    assert_eq!(desc.backends, wgpu::Backends::GL);
    let needed = cfg!(all(unix, not(target_vendor = "apple"), not(target_os = "android")));
    assert_eq!(desc.display.is_some(), needed);
}

/// A driver that panics on the display path still gets the instance it had.
#[test]
fn a_panic_with_the_display_retries_without_it() {
    assert!(open_or_without_display("gl", |with| with), "no panic: the display is used");
    assert!(!open_or_without_display("gl", |with| {
        assert!(!with, "driver panic");
        with
    }));
}
