//! #6717: the Windows half of the 3D mouse reader - finding the device
//! and reading its input reports, without hidapi (this crate adds no new
//! dependency: hand-written Win32 FFI over the `windows-sys` it already
//! names, with the overlapped-read shape hidapi's own `hid.c` uses).
//!
//! Discovery asks Plug and Play, never the devices: a HID interface whose
//! hardware IDs carry the Generic Desktop page's Multi-Axis Controller
//! usage (`HID_DEVICE_UP:0001_U:0008`) is a 3D mouse, and the scan sends
//! nothing to any keyboard or mouse on the bus. A report descriptor is
//! not read (v1): a device of a vendor whose wire format is known
//! (3Dconnexion `0x256f`, Logitech `0x046d` - the same two the kit's own
//! fallback names) is read with the kit's `Layout::default()` (numbered
//! reports: 1 carries X Y Z, 2 carries Rx Ry Rz, 16-bit signed, +-350),
//! or, for a report 1 that carries all six axes in one go (the wireless
//! form), the same axes all in report 1 (`combined_layout`).
//!
//! Provenance: the discovery is SolidCraft's
//! `apps/solidcraft/src/space_mouse/windows_hid.rs` ported nearly
//! unchanged (MIT OR Apache-2.0 at the pinned rev
//! feb7a6ceaafe7c436fd439ac3932cfeb60b3b636); the read loop follows
//! hidapi's `hid.c` overlapped pattern, re-implemented here because
//! hidapi is not a dependency of this crate.

#![allow(unsafe_code)]

use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use camcraft_app::clock::Instant;

use solidcraft_ui_kit::space_mouse::{Field, Layout, MAX_BUTTONS, Report};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{HidD_GetAttributes, HidD_GetProductString, HIDD_ATTRIBUTES};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT, ERROR_IO_PENDING, GENERIC_READ,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

/// The hardware ID Windows gives a top-level collection with the Generic
/// Desktop page's Multi-Axis Controller usage (SolidCraft's constant).
const MULTI_AXIS_CONTROLLER: &str = "HID_DEVICE_UP:0001_U:0008";
/// Largest property read, in bytes: hardware IDs are a few hundred.
const MAX_PROPERTY_BYTES: u32 = 64 * 1024;
/// Tries at reading the interface list, which can grow between asking
/// its size and reading it (SolidCraft's constant).
const LIST_TRIES: usize = 4;
/// The vendors whose wire format `Layout::default()` reads: 3Dconnexion
/// and Logitech (the kit's own fallback pairs these two).
const KNOWN_VENDORS: [u16; 2] = [0x046d, 0x256f];
/// One read report's buffer, in bytes: a 3D mouse's reports are a few
/// bytes; the buffer only has to be never-too-small.
const REPORT_BYTES: usize = 1024;
/// How long one wait for a report lasts before the stop flag is checked
/// again (milliseconds): an idle device costs one wakeup a quarter
/// second, a stop lands within it.
const WAIT_SLICE_MS: u32 = 250;
/// The gap between device scans while none is open.
const SCAN_PERIOD: Duration = Duration::from_secs(2);
/// The smallest gap between two wakes while the cap is held over: about
/// 125 Hz, past what a frame can show.
const WAKE_PERIOD: Duration = Duration::from_millis(8);

/// Spawn the reader thread: it scans for a device, reads its reports and
/// publishes the latest six axes (and wakes the event loop while the cap
/// moves) until [`super::shutdown`] sets the stop flag.
pub(super) fn start(wake: Arc<dyn Fn() + Send + Sync>) {
    if let Err(why) = std::thread::Builder::new().name("camcraft-space-mouse".to_owned()).spawn(move || run(wake)) {
        diag_warn!("3D mouse reader not started: {why}");
    }
}

/// The thread's whole life: scan, open, read, publish; a device that
/// closes (unplugged, refused) is rescanned after [`SCAN_PERIOD`].
fn run(wake: Arc<dyn Fn() + Send + Sync>) {
    let layout = Layout::default();
    let combined = combined_layout();
    let mut open: Option<OpenDevice> = None;
    // `None` scans (and wakes) on the first turn; the clock itself is
    // never wound back (an `Instant` may sit closer to the boot than
    // the period).
    let mut last_scan: Option<Instant> = None;
    let mut was_moving = false;
    let mut last_wake: Option<Instant> = None;
    loop {
        if super::STOP.load(Ordering::Relaxed) {
            break;
        }
        if open.is_none() && last_scan.is_none_or(|t| t.elapsed() >= SCAN_PERIOD) {
            last_scan = Some(Instant::now());
            open = multi_axis_controllers().into_iter().find_map(|path| OpenDevice::open(&path));
            if open.is_some() {
                was_moving = false;
            }
        }
        let Some(dev) = open.as_mut() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        if dev.read(&layout, &combined).is_err() {
            dev.close();
            open = None;
            // The view must not keep moving on the last reading of a
            // device that is gone: the slot clears, once.
            super::clear_frame();
            (wake)();
            was_moving = false;
            continue;
        }
        // Published on every report, changed or not: the frame's clock
        // means "the last time the device spoke", so a cap held at one
        // deflection stays fresh (the stale guard in `update` is for a
        // device that went silent, not one that stopped changing).
        super::publish_frame(dev.last, dev.name.clone());
        let now_moving = super::mapping::moving(&dev.last);
        // Wakes only while the shell wants them: the switch on and the
        // window focused (see `super::want`). A held cap with the 3D
        // mouse off, or in another window, wakes nothing.
        if super::want() {
            if now_moving {
                if last_wake.is_none_or(|t| t.elapsed() >= WAKE_PERIOD) {
                    (wake)();
                    last_wake = Some(Instant::now());
                }
            } else if was_moving {
                // The frame that settles the view after the cap came back.
                (wake)();
            }
        }
        was_moving = now_moving;
    }
    if let Some(mut dev) = open {
        dev.close();
    }
}

/// One open device: its two handles, the report buffer and the six axes
/// it has last seen (an axis a report does not carry keeps its last
/// value - a device that spreads the groups over two reports must not
/// zero the axes it sent a moment ago, as the kit's `Report` says).
struct OpenDevice {
    handle: windows_sys::Win32::Foundation::HANDLE,
    event: windows_sys::Win32::Foundation::HANDLE,
    buffer: Vec<u8>,
    last: [i16; 6],
    name: String,
}

impl OpenDevice {
    /// Open the interface at `path` for reading: it must be a known
    /// vendor's multi-axis controller (the wire format is assumed, not
    /// parsed). Anything refused returns `None` and the caller tries
    /// the next.
    fn open(path: &str) -> Option<Self> {
        let path = wide(path);
        let handle = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut attrs = HIDD_ATTRIBUTES {
            Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
            VendorID: 0,
            ProductID: 0,
            VersionNumber: 0,
        };
        if !unsafe { HidD_GetAttributes(handle, &mut attrs) } || !KNOWN_VENDORS.contains(&attrs.VendorID) {
            unsafe { CloseHandle(handle) };
            return None;
        }
        // Manual-reset: `GetOverlappedResult` with `bWait = 1` in
        // `cancel_wait` relies on the event staying signalled until
        // the overlapped read is done (an auto-reset event could
        // clear between the wait and the result read).
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() || event == INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self { handle, event, buffer: vec![0; REPORT_BYTES], last: [0; 6], name: product_string(handle) })
    }

    /// One overlapped read: the report in, the axes merged into `last`.
    /// `Err` ends the device (unplugged, cancelled, or a read the buffer
    /// cannot hold); the caller closes and rescans. Every exit after a
    /// pending `ReadFile` cancels and waits first, so the stack
    /// `OVERLAPPED` never goes out of scope while the read could still
    /// write to it.
    fn read(&mut self, layout: &Layout, combined: &Layout) -> Result<(), ()> {
        let mut overlapped = OVERLAPPED { hEvent: self.event, ..Default::default() };
        let mut got = 0_u32;
        let started = unsafe {
            ReadFile(self.handle, self.buffer.as_mut_ptr(), self.buffer.len() as u32, &mut got, &mut overlapped)
        };
        if started == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_IO_PENDING {
                return Err(());
            }
            loop {
                match unsafe { WaitForSingleObject(self.event, WAIT_SLICE_MS) } {
                    WAIT_OBJECT_0 => break,
                    WAIT_TIMEOUT if super::STOP.load(Ordering::Relaxed) => {
                        self.cancel_wait(&mut overlapped, &mut got);
                        return Err(());
                    }
                    WAIT_TIMEOUT => {}
                    _ => {
                        self.cancel_wait(&mut overlapped, &mut got);
                        return Err(());
                    }
                }
            }
        }
        // The wait loop only breaks once the read has completed (or
        // the synchronous call returned at once), so no cancel is
        // needed here: the stack `OVERLAPPED` is safe to drop.
        if unsafe { GetOverlappedResult(self.handle, &overlapped, &mut got, 0) } == 0 {
            return Err(());
        }
        if got == 0 {
            return Err(());
        }
        let Ok(len) = usize::try_from(got) else { return Err(()) };
        if let Some(report) = decode_report(layout, combined, &self.buffer[..len]) {
            for (slot, value) in self.last.iter_mut().zip(report.axes) {
                if let Some(value) = value {
                    *slot = value;
                }
            }
        }
        Ok(())
    }

    /// Cancel the pending overlapped read and wait until it completes:
    /// the `OVERLAPPED` on the caller's stack must not go out of scope
    /// while the read could still write to it. `GetOverlappedResult`
    /// with `bWait = 1` waits for the cancellation itself to finish;
    /// waiting on the event alone would return at once on
    /// `WAIT_FAILED`, before the kernel stops writing.
    fn cancel_wait(&self, overlapped: &mut OVERLAPPED, got: &mut u32) {
        unsafe { CancelIoEx(self.handle, overlapped) };
        unsafe { GetOverlappedResult(self.handle, overlapped, got, 1) };
    }

    /// Release both handles (each once). No read is in flight when this
    /// runs on the normal path (the read loop returned `Err` only after
    /// its own cancellation, or the device itself ended the I/O); the
    /// `Drop` below covers an unwind.
    fn close(&mut self) {
        if self.handle != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.handle) };
            self.handle = INVALID_HANDLE_VALUE;
        }
        if self.event != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.event) };
            self.event = INVALID_HANDLE_VALUE;
        }
    }
}

impl Drop for OpenDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// The wireless form of the assumed wire format: all six axes in report
/// 1, six signed 16-bit values scaled to +-350, in the device's order.
/// A report 1 with 12 or more bytes after its id shows this form; a
/// split device's report 1 carries only six bytes.
fn combined_layout() -> Layout {
    Layout {
        axes: std::array::from_fn(|index| {
            Some(Field {
                report_id: 1,
                bit_offset: u32::try_from(index).unwrap_or(0) * 16,
                bits: 16,
                logical_min: -350,
                logical_max: 350,
                relative: true,
            })
        }),
        buttons: [None; MAX_BUTTONS],
        numbered: true,
    }
}

/// Decode one input report: a report 1 with 12 or more bytes after its
/// id carries all six axes (the wireless form); every other report uses
/// the split layout (report 1: X Y Z, report 2: Rx Ry Rz).
fn decode_report(layout: &Layout, combined: &Layout, buffer: &[u8]) -> Option<Report> {
    if buffer.first() == Some(&1) && buffer.len() >= 13 {
        combined.decode(buffer)
    } else {
        layout.decode(buffer)
    }
}

/// The product string of an open device, for the status line's word;
/// empty when the device will not say (best effort, never fatal).
fn product_string(handle: windows_sys::Win32::Foundation::HANDLE) -> String {
    let mut wide = [0_u16; 128];
    let ok = unsafe { HidD_GetProductString(handle, wide.as_mut_ptr().cast(), (wide.len() * 2) as u32) };
    if !ok {
        return String::new();
    }
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// The Plug and Play discovery (present interfaces, hardware IDs),
/// split out to keep this file under the 400-line rule.
#[path = "device_pnp.rs"]
mod pnp;
use pnp::{multi_axis_controllers, wide};
#[cfg(test)]
use pnp::{is_multi_axis, split_multi_sz};

#[cfg(test)]
#[path = "device_tests.rs"]
mod device_tests;
