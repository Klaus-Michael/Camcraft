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
//! reports: 1 carries X Y Z, 2 carries Rx Ry Rz, 16-bit signed, +-350).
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

use solidcraft_space_mouse::Layout;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_DevNode_PropertyW, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_PropertyW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW,
    CONFIGRET, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    GUID_DEVINTERFACE_HID, HidD_GetAttributes, HidD_GetProductString, HIDD_ATTRIBUTES,
};
use windows_sys::Win32::Devices::Properties::{
    DEVPKEY_Device_HardwareIds, DEVPKEY_Device_InstanceId, DEVPROP_TYPE_STRING, DEVPROP_TYPE_STRING_LIST, DEVPROPTYPE,
};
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
        if open.is_none() && last_scan.map_or(true, |t| t.elapsed() >= SCAN_PERIOD) {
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
        if dev.read(&layout).is_err() {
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
        if now_moving {
            if last_wake.map_or(true, |t| t.elapsed() >= WAKE_PERIOD) {
                (wake)();
                last_wake = Some(Instant::now());
            }
        } else if was_moving {
            // The frame that settles the view after the cap came back.
            (wake)();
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
    /// parsed). Anything refused is `Err` and the caller tries the next.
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
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        if event.is_null() || event == INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Self { handle, event, buffer: vec![0; REPORT_BYTES], last: [0; 6], name: product_string(handle) })
    }

    /// One overlapped read: the report in, the axes merged into `last`.
    /// `Err` ends the device (unplugged, cancelled, or a read the buffer
    /// cannot hold); the caller closes and rescans.
    fn read(&mut self, layout: &Layout) -> Result<(), ()> {
        let mut overlapped = OVERLAPPED::default();
        overlapped.hEvent = self.event;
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
                        // Cancel, then wait for the cancellation to
                        // complete: the OVERLAPPED on this stack must
                        // not go out of scope while the read could
                        // still write to it.
                        unsafe { CancelIoEx(self.handle, null()) };
                        loop {
                            if unsafe { WaitForSingleObject(self.event, WAIT_SLICE_MS) } != WAIT_TIMEOUT {
                                break;
                            }
                        }
                        return Err(());
                    }
                    WAIT_TIMEOUT => {}
                    _ => return Err(()),
                }
            }
        }
        if unsafe { GetOverlappedResult(self.handle, &overlapped, &mut got, 0) } == 0 || got == 0 {
            return Err(());
        }
        let Ok(len) = usize::try_from(got) else { return Err(()) };
        if let Some(report) = layout.decode(&self.buffer[..len]) {
            for (slot, value) in self.last.iter_mut().zip(report.axes) {
                if let Some(value) = value {
                    *slot = value;
                }
            }
        }
        Ok(())
    }

    /// Release both handles. No read is in flight when this runs (the
    /// read loop returned `Err` only after its own cancellation, or the
    /// device itself ended the I/O).
    fn close(&mut self) {
        let (handle, event) = (self.handle, self.event);
        unsafe {
            CloseHandle(handle);
            CloseHandle(event);
        }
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

/// `s` as a nul-terminated wide string.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The strings of a nul-separated list (`REG_MULTI_SZ`, or one string),
/// without empty ones (SolidCraft's helper).
fn split_multi_sz(buffer: &[u16]) -> Vec<String> {
    buffer.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// The paths of the present HID interfaces whose top-level collection is
/// a multi-axis controller (SolidCraft's `multi_axis_controllers`, with
/// its PnP-only scan: no device on the bus is ever asked for anything).
fn multi_axis_controllers() -> Vec<String> {
    interfaces()
        .into_iter()
        .filter(|path| {
            let Some(instance) =
                interface_strings(path, &DEVPKEY_Device_InstanceId).and_then(|ids| ids.into_iter().next())
            else {
                return false;
            };
            devnode_strings(&instance, &DEVPKEY_Device_HardwareIds).is_some_and(|ids| is_multi_axis(&ids))
        })
        .collect()
}

/// Whether a device with these hardware IDs is a multi-axis controller.
fn is_multi_axis(hardware_ids: &[String]) -> bool {
    hardware_ids.iter().any(|id| id.eq_ignore_ascii_case(MULTI_AXIS_CONTROLLER))
}

/// The paths of the present HID interfaces (SolidCraft's helper).
fn interfaces() -> Vec<String> {
    for _ in 0..LIST_TRIES {
        let mut len = 0_u32;
        // SAFETY: `len` is a valid place for the size; the class GUID is a
        // static; no device filter.
        let sized = unsafe {
            CM_Get_Device_Interface_List_SizeW(&mut len, &GUID_DEVINTERFACE_HID, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
        };
        if sized != CR_SUCCESS || len == 0 {
            return Vec::new();
        }
        let mut buffer = vec![0_u16; len as usize];
        // SAFETY: `buffer` holds `len` wide characters, the length given.
        let listed = unsafe {
            CM_Get_Device_Interface_ListW(
                &GUID_DEVINTERFACE_HID,
                null(),
                buffer.as_mut_ptr(),
                len,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        match listed {
            CR_SUCCESS => return split_multi_sz(&buffer),
            CR_BUFFER_SMALL => continue,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

/// A string or string-list property, read by `get` (property type,
/// buffer, its size in bytes) in two calls: the size, then the value
/// (SolidCraft's helper).
fn property_strings(get: impl Fn(*mut DEVPROPTYPE, *mut u8, *mut u32) -> CONFIGRET) -> Option<Vec<String>> {
    let mut kind: DEVPROPTYPE = 0;
    let mut size = 0_u32;
    if get(&mut kind, null_mut(), &mut size) != CR_BUFFER_SMALL || size == 0 || size > MAX_PROPERTY_BYTES {
        return None;
    }
    let mut buffer = vec![0_u16; (size as usize).div_ceil(2)];
    let mut size = (buffer.len() * 2) as u32;
    if get(&mut kind, buffer.as_mut_ptr().cast(), &mut size) != CR_SUCCESS
        || (kind != DEVPROP_TYPE_STRING && kind != DEVPROP_TYPE_STRING_LIST)
    {
        return None;
    }
    Some(split_multi_sz(&buffer))
}

/// A string property of the device interface at `path` (SolidCraft's helper).
fn interface_strings(path: &str, key: &windows_sys::Win32::Foundation::DEVPROPKEY) -> Option<Vec<String>> {
    let path = wide(path);
    property_strings(|kind, buffer, size| {
        // SAFETY: `path` is nul-terminated and outlives the call; `buffer`
        // is null (asking the size) or holds `*size` bytes.
        unsafe { CM_Get_Device_Interface_PropertyW(path.as_ptr(), key, kind, buffer, size, 0) }
    })
}

/// A string property of the device with instance ID `instance`
/// (SolidCraft's helper).
fn devnode_strings(instance: &str, key: &windows_sys::Win32::Foundation::DEVPROPKEY) -> Option<Vec<String>> {
    let instance = wide(instance);
    let mut devnode = 0_u32;
    // SAFETY: `instance` is nul-terminated and outlives the call;
    // `devnode` is a valid place for the result.
    if unsafe { CM_Locate_DevNodeW(&mut devnode, instance.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) } != CR_SUCCESS {
        return None;
    }
    property_strings(|kind, buffer, size| {
        // SAFETY: `buffer` is null (asking the size) or holds `*size` bytes.
        unsafe { CM_Get_DevNode_PropertyW(devnode, key, kind, buffer, size, 0) }
    })
}

#[cfg(test)]
#[path = "device_tests.rs"]
mod device_tests;