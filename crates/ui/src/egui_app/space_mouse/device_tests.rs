//! #6717: the Windows reader's pure helpers, tested without a device:
//! the multi-axis test over Plug and Play's hardware IDs, the splitting
//! of a nul-separated property list, and the scan's quiet refusal where
//! no device answers. The IDs are SolidCraft's test's own (a wired
//! 3Dconnexion device and a keyboard).
//! Provenance: our own tests over the ported helpers in `device.rs`.

use super::*;

/// The hardware IDs Windows gives a wired 3Dconnexion device's motion
/// interface, and a keyboard's: only the first is a multi-axis
/// controller (SolidCraft's test, its IDs).
#[test]
fn only_the_multi_axis_usage_is_a_3d_mouse() {
    let owned = |ids: &[&str]| ids.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let mouse = ["HID\\VEN_256F&DEV_C63D&MI_00", "HID_DEVICE_UP:0008_U:0001", "HID_DEVICE_UP:0001_U:0008"];
    assert!(is_multi_axis(&owned(&mouse)));
    let keyboard = ["HID\\VEN_046D&DEV_C31C", "HID_DEVICE_UP:0001_U:0006"];
    assert!(!is_multi_axis(&owned(&keyboard)));
    assert!(!is_multi_axis(&[]));
}

/// A nul-separated list splits into its strings; empty entries drop.
#[test]
fn nul_separated_lists_split_into_their_strings() {
    let mut buffer: Vec<u16> = Vec::new();
    for s in ["HID#VID_256F", "", "HID#VID_046D"] {
        buffer.extend(s.encode_utf16());
        buffer.push(0);
    }
    assert_eq!(split_multi_sz(&buffer), ["HID#VID_256F", "HID#VID_046D"]);
    assert!(split_multi_sz(&[]).is_empty());
}

/// The scan reads only what Plug and Play states; with no PnP answer (a
/// machine without the class, a failure) it is empty, never a panic.
#[test]
fn the_scan_is_quiet_without_a_device() {
    // The real scan runs here (read-only PnP, nothing sent to any
    // device); whatever it finds, the helpers it uses must not throw.
    let _ = multi_axis_controllers();
    assert!(!is_multi_axis(&["".to_owned()]));
}