//! Text properties of an endpoint's device node, read from its property
//! store.
#![allow(unsafe_code)]

use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::IMMDevice;
use windows::Win32::System::Com::STGM_READ;
use windows::Win32::System::Com::StructuredStorage::PropVariantToString;
use windows::core::GUID;

/// `DEVPKEY_Device_MatchingDeviceId`: hardware id the driver was matched on.
pub(crate) const MATCHING_DEVICE_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa8b865dd_2e3d_4094_ad97_e593a70c75d6),
    pid: 8,
};

/// `DEVPKEY_Device_EnumeratorName`: bus that enumerated the device node.
pub(crate) const ENUMERATOR_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 24,
};

/// Longest property text read, in UTF-16 units; longer values are ignored.
const MAX_TEXT: usize = 512;

/// The property as text, or `None` when it is missing, empty or too long.
///
/// `device` must be used on the thread that obtained it (it is not agile).
pub(crate) fn read_text(device: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: `device` is a live COM interface owned by the caller on this
    // thread; the returned store is released when dropped.
    let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
    // SAFETY: `key` points to a valid PROPERTYKEY for the duration of the call.
    // The PROPVARIANT of `windows` calls PropVariantClear when dropped.
    let value = unsafe { store.GetValue(key) }.ok()?;
    let mut text = [0_u16; MAX_TEXT];
    // SAFETY: `value` is an initialised PROPVARIANT, only borrowed here (it is
    // cleared once, by its own Drop), and `text` a writable buffer whose
    // length is passed along.
    unsafe { PropVariantToString(&value, &mut text) }.ok()?;
    let len = text.iter().position(|unit| *unit == 0).unwrap_or(MAX_TEXT);
    let text = String::from_utf16(&text[..len]).ok()?;
    (!text.is_empty()).then_some(text)
}
