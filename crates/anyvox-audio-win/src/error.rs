//! Translation of WASAPI failures into core error codes. Raw system details
//! never leave the adapter.

use anyvox_core::error::ErrorCode;
use wasapi::WasapiError;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Media::Audio::{AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_E_DEVICE_INVALIDATED};
use windows::core::HRESULT;

/// Error code for a failed device operation.
pub(crate) fn device_error(err: &WasapiError) -> ErrorCode {
    match err {
        WasapiError::DeviceNotFound(_) => ErrorCode::DeviceNotFound,
        WasapiError::EventTimeout => ErrorCode::DeviceUnavailable,
        _ => match hresult(err) {
            Some(code) => from_hresult(code),
            None => ErrorCode::Internal,
        },
    }
}

/// Whether the endpoint was briefly held by another client, which is worth
/// one more attempt.
pub(crate) fn is_device_in_use(err: &WasapiError) -> bool {
    hresult(err) == Some(AUDCLNT_E_DEVICE_IN_USE)
}

fn hresult(err: &WasapiError) -> Option<HRESULT> {
    match err {
        WasapiError::Windows(inner) | WasapiError::RegisterNotifications(inner) => {
            Some(inner.code())
        }
        _ => None,
    }
}

fn from_hresult(code: HRESULT) -> ErrorCode {
    if code == ERROR_NOT_FOUND.to_hresult() {
        ErrorCode::DeviceNotFound
    } else if code == AUDCLNT_E_DEVICE_INVALIDATED {
        ErrorCode::DeviceLost
    } else {
        ErrorCode::DeviceUnavailable
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::E_ACCESSDENIED;

    fn windows_error(code: HRESULT) -> WasapiError {
        WasapiError::Windows(windows::core::Error::from_hresult(code))
    }

    #[test]
    fn maps_system_failures_to_codes() {
        assert_eq!(
            device_error(&windows_error(ERROR_NOT_FOUND.to_hresult())),
            ErrorCode::DeviceNotFound
        );
        assert_eq!(
            device_error(&windows_error(AUDCLNT_E_DEVICE_INVALIDATED)),
            ErrorCode::DeviceLost
        );
        assert_eq!(
            device_error(&windows_error(E_ACCESSDENIED)),
            ErrorCode::DeviceUnavailable
        );
        assert_eq!(
            device_error(&WasapiError::DeviceNotFound("x".into())),
            ErrorCode::DeviceNotFound
        );
        assert_eq!(
            device_error(&WasapiError::ClientNotInit),
            ErrorCode::Internal
        );
    }

    #[test]
    fn only_a_busy_device_is_retried() {
        assert!(is_device_in_use(&windows_error(AUDCLNT_E_DEVICE_IN_USE)));
        assert!(!is_device_in_use(&windows_error(
            AUDCLNT_E_DEVICE_INVALIDATED
        )));
    }
}
