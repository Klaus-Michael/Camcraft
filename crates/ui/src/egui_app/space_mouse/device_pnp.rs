//! #6717: the Plug and Play discovery of `device.rs` - the present
//! HID interfaces whose top-level collection is a multi-axis
//! controller, read from PnP property calls only (no device is
//! ever asked for anything). Split out of `device.rs` to keep that
//! file under the 400-line rule.
//! Provenance: SolidCraft's `windows_hid.rs` helpers, ported nearly
//! unchanged (MIT OR Apache-2.0 at the pinned rev
//! feb7a6ceaafe7c436fd439ac3932cfeb60b3b636).

use std::ptr::{null, null_mut};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_DevNode_PropertyW, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_PropertyW, CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW,
    CONFIGRET, CR_BUFFER_SMALL, CR_SUCCESS,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::GUID_DEVINTERFACE_HID;
use windows_sys::Win32::Devices::Properties::{
    DEVPKEY_Device_HardwareIds, DEVPKEY_Device_InstanceId, DEVPROP_TYPE_STRING, DEVPROP_TYPE_STRING_LIST, DEVPROPTYPE,
};

use super::{LIST_TRIES, MAX_PROPERTY_BYTES, MULTI_AXIS_CONTROLLER};

/// `s` as a nul-terminated wide string.
pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The strings of a nul-separated list (`REG_MULTI_SZ`, or one string),
/// without empty ones (SolidCraft's helper).
pub(super) fn split_multi_sz(buffer: &[u16]) -> Vec<String> {
    buffer.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// The paths of the present HID interfaces whose top-level collection is
/// a multi-axis controller (SolidCraft's `multi_axis_controllers`, with
/// its PnP-only scan: no device on the bus is ever asked for anything).
pub(super) fn multi_axis_controllers() -> Vec<String> {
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
pub(super) fn is_multi_axis(hardware_ids: &[String]) -> bool {
    hardware_ids.iter().any(|id| id.eq_ignore_ascii_case(MULTI_AXIS_CONTROLLER))
}

/// The paths of the present HID interfaces (SolidCraft's helper).
pub(super) fn interfaces() -> Vec<String> {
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
pub(super) fn property_strings(get: impl Fn(*mut DEVPROPTYPE, *mut u8, *mut u32) -> CONFIGRET) -> Option<Vec<String>> {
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
pub(super) fn interface_strings(path: &str, key: &windows_sys::Win32::Foundation::DEVPROPKEY) -> Option<Vec<String>> {
    let path = wide(path);
    property_strings(|kind, buffer, size| {
        // SAFETY: `path` is nul-terminated and outlives the call; `buffer`
        // is null (asking the size) or holds `*size` bytes.
        unsafe { CM_Get_Device_Interface_PropertyW(path.as_ptr(), key, kind, buffer, size, 0) }
    })
}

/// A string property of the device with instance ID `instance`
/// (SolidCraft's helper).
pub(super) fn devnode_strings(instance: &str, key: &windows_sys::Win32::Foundation::DEVPROPKEY) -> Option<Vec<String>> {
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

