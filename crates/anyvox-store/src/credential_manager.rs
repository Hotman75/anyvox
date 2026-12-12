//! Thin wrapper over the Windows Credential Manager (generic credentials).
//!
//! With [`crate::wipe`], the only `unsafe` code of the crate. Secrets are
//! written as UTF-16LE blobs, the encoding used by `cmdkey /generic` and the
//! Credential Manager panel, and every intermediate copy made here is
//! overwritten with zeros, on error paths too.
#![allow(unsafe_code)]

use anyvox_core::ports::secrets::ApiKey;

use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

use crate::wipe::{Wiped, wipe_raw, wipe_string};

/// The Credential Manager refused or failed the operation. No detail is kept:
/// the caller only needs to know the store is unusable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CredentialError;

/// Reads the generic credential `target` as text; `Ok(None)` if absent.
pub(crate) fn read(target: &str) -> Result<Option<String>, CredentialError> {
    let target = wide(target);
    let mut credential: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: `target` is a NUL-terminated UTF-16 string alive for the call;
    // on success `credential` receives a block owned by the system.
    let read = unsafe {
        CredReadW(
            PCWSTR(target.as_ptr()),
            CRED_TYPE_GENERIC,
            None,
            &mut credential,
        )
    };
    if let Err(err) = read {
        return if err.code() == ERROR_NOT_FOUND.to_hresult() {
            Ok(None)
        } else {
            Err(CredentialError)
        };
    }
    // SAFETY: CredReadW succeeded, so `credential` points to a valid
    // CREDENTIALW whose blob holds `CredentialBlobSize` writable bytes. They
    // are copied into a buffer of exactly that size (wiped when dropped),
    // zeroed in place, then the block is released with CredFree.
    let blob = unsafe {
        let c = &*credential;
        let len = c.CredentialBlobSize as usize;
        let mut copy = Wiped::with_capacity(len);
        if !c.CredentialBlob.is_null() && len > 0 {
            copy.extend_from_slice(std::slice::from_raw_parts(c.CredentialBlob, len));
            wipe_raw(c.CredentialBlob, len);
        }
        CredFree(credential as *const _);
        copy
    };
    decode(&blob).map(Some).ok_or(CredentialError)
}

/// Creates or replaces the generic credential `target` with `secret`.
pub(crate) fn write(target: &str, user: &str, secret: &str) -> Result<(), CredentialError> {
    let mut target = wide(target);
    let mut user = wide(user);
    // A UTF-16 unit never takes more than twice the bytes of its UTF-8
    // form: sized once, the buffer never reallocates. It is wiped when
    // dropped, whichever way this function returns.
    let mut blob = Wiped::<u8>::with_capacity(secret.len().saturating_mul(2));
    for unit in secret.encode_utf16() {
        blob.extend_from_slice(&unit.to_le_bytes());
    }
    let size = u32::try_from(blob.len()).map_err(|_| CredentialError)?;
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        CredentialBlobSize: size,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(user.as_mut_ptr()),
        ..Default::default()
    };
    // SAFETY: every pointer in `credential` refers to a live, NUL-terminated
    // (strings) or correctly sized (blob) buffer owned by this function.
    unsafe { CredWriteW(&credential, 0) }.map_err(|_| CredentialError)
}

/// Deletes the generic credential `target`; succeeds if it does not exist.
pub(crate) fn delete(target: &str) -> Result<(), CredentialError> {
    let target = wide(target);
    // SAFETY: `target` is a NUL-terminated UTF-16 string alive for the call.
    match unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) } {
        Ok(()) => Ok(()),
        Err(err) if err.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
        Err(_) => Err(CredentialError),
    }
}

/// NUL-terminated UTF-16 copy of `text`.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decodes a blob, trailing NULs dropped; `None` if no decoding is valid.
///
/// UTF-16LE comes first: it is what [`write`] and `cmdkey /generic` store.
/// UTF-8 is the fallback for credentials written by other tools. An even
/// blob can be valid in both, so the decoding that reads as an acceptable
/// key ([`ApiKey::is_acceptable`]) wins; failing that, UTF-16LE if valid.
/// Every candidate not returned is wiped.
fn decode(blob: &[u8]) -> Option<String> {
    let utf16 = decode_utf16le(blob);
    if utf16.as_deref().is_some_and(ApiKey::is_acceptable) {
        return utf16;
    }
    let utf8 = decode_utf8(blob);
    if utf8.as_deref().is_some_and(ApiKey::is_acceptable) {
        if let Some(text) = utf16 {
            wipe_string(text);
        }
        return utf8;
    }
    match utf16 {
        Some(text) => {
            if let Some(other) = utf8 {
                wipe_string(other);
            }
            Some(text)
        }
        None => utf8,
    }
}

/// UTF-16LE text of an even-length blob, built without reallocating.
fn decode_utf16le(blob: &[u8]) -> Option<String> {
    if !blob.len().is_multiple_of(2) {
        return None;
    }
    let (pairs, _) = blob.as_chunks::<2>();
    let mut units = Wiped::<u16>::with_capacity(pairs.len());
    units.extend(pairs.iter().map(|pair| u16::from_le_bytes(*pair)));
    // At most 3 UTF-8 bytes per UTF-16 unit (4 per surrogate pair).
    let mut text = String::with_capacity(units.len().saturating_mul(3));
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok(c) => text.push(c),
            Err(_) => {
                wipe_string(text);
                return None;
            }
        }
    }
    Some(trim_nuls(text))
}

/// UTF-8 text of the blob, copied once into a buffer of the exact size.
fn decode_utf8(blob: &[u8]) -> Option<String> {
    let valid = std::str::from_utf8(blob).ok()?;
    let mut text = String::with_capacity(valid.len());
    text.push_str(valid);
    Some(trim_nuls(text))
}

/// Drops trailing NULs in place, so no extra copy of the secret is made.
fn trim_nuls(mut text: String) -> String {
    while text.ends_with('\0') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf16_and_utf8() {
        let utf16: Vec<u8> = "key-123"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode(&utf16).as_deref(), Some("key-123"));
        assert_eq!(decode(b"key-123").as_deref(), Some("key-123"));
        assert_eq!(decode(b"k\0\0\0").as_deref(), Some("k"));
        assert_eq!(decode(&[0xff, 0xfe, 0xfd]), None);
    }

    fn utf16le(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn non_ascii_utf16_reads_back_as_written() {
        // Not an acceptable key, but still read back faithfully (the caller
        // then rejects it) instead of failing as an unusable store.
        for text in ["cl\u{e9}-\u{4e2d}", "\u{1f600}"] {
            assert_eq!(decode(&utf16le(text)).as_deref(), Some(text));
        }
    }

    #[test]
    fn even_length_utf8_key_is_not_misread_as_utf16() {
        // Valid UTF-16LE too ("key-1234" pairs into CJK units), but only the
        // UTF-8 reading is an acceptable key.
        assert_eq!(decode(b"key-1234").as_deref(), Some("key-1234"));
        assert_eq!(decode(b"AIzaSyKEY0").as_deref(), Some("AIzaSyKEY0"));
    }

    #[test]
    fn unpaired_surrogate_falls_back_to_utf8_or_fails() {
        assert_eq!(decode(&[0x00, 0xd8]), None);
    }
}
