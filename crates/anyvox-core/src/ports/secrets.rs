//! API key and its storage port. The key lives in the system credential
//! store only and never travels back to the interface.

use std::fmt;

use crate::error::ErrorCode;

/// API key for the translation service.
///
/// Neither `Debug` nor any other formatting reveals it; there is no `Display`
/// and no `Clone`, so copies stay deliberate. Its memory is overwritten with
/// zeros when it is dropped (best effort, see [`wipe`]).
pub struct ApiKey(String);

impl ApiKey {
    /// Wraps a key, trimming surrounding whitespace; `None` if it is blank or
    /// not acceptable (see [`ApiKey::parse`]). The given string is wiped if it
    /// is not kept as is.
    pub fn new(key: impl Into<String>) -> Option<Self> {
        Self::parse(key).ok()
    }

    /// Wraps a key, trimming surrounding whitespace.
    ///
    /// Fails with [`ErrorCode::ApiKeyMissing`] when nothing is left, and with
    /// [`ErrorCode::ApiKeyRejected`] when the key holds anything but printable
    /// ASCII (see [`ApiKey::is_acceptable`]): such a key could never be sent
    /// to the service. The given string is wiped if it is not kept as is.
    pub fn parse(key: impl Into<String>) -> Result<Self, ErrorCode> {
        let key = key.into();
        let trimmed = key.trim();
        if trimmed.is_empty() {
            wipe(key);
            Err(ErrorCode::ApiKeyMissing)
        } else if !is_printable_ascii(trimmed) {
            wipe(key);
            Err(ErrorCode::ApiKeyRejected)
        } else if trimmed.len() == key.len() {
            Ok(Self(key))
        } else {
            let kept = trimmed.to_owned();
            wipe(key);
            Ok(Self(kept))
        }
    }

    /// Whether `text`, once trimmed of surrounding whitespace, is a non-empty
    /// run of printable ASCII (space to `~`): what [`ApiKey::parse`] accepts.
    pub fn is_acceptable(text: &str) -> bool {
        let trimmed = text.trim();
        !trimmed.is_empty() && is_printable_ascii(trimmed)
    }

    /// The key itself, for the adapter that authenticates. Never log it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for ApiKey {
    fn drop(&mut self) {
        wipe(std::mem::take(&mut self.0));
    }
}

fn is_printable_ascii(text: &str) -> bool {
    text.bytes().all(|byte| (b' '..=b'~').contains(&byte))
}

/// Overwrites the whole allocation of `text` (spare capacity included) with
/// zeros before freeing it.
///
/// Safe code only: `black_box` and a compiler fence keep the writes from
/// being optimised away in practice, without the guarantee a volatile write
/// would give. Copies made elsewhere (OS, credential store, transport) are
/// out of reach.
fn wipe(text: String) {
    let mut bytes = text.into_bytes();
    let capacity = bytes.capacity();
    bytes.resize(capacity, 0);
    bytes.fill(0);
    std::hint::black_box(&mut bytes);
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// Credential store holding the API key.
pub trait SecretStore: Send + Sync {
    /// Reads the stored key, if any.
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode>;

    /// Stores `key`, replacing any previous one.
    fn save_api_key(&self, key: &ApiKey) -> Result<(), ErrorCode>;

    /// Removes the stored key; succeeds if none is stored.
    fn delete_api_key(&self) -> Result<(), ErrorCode>;

    /// Whether a key is stored.
    fn has_api_key(&self) -> Result<bool, ErrorCode> {
        Ok(self.load_api_key()?.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_is_redacted() {
        let key = ApiKey::new("  secret-value ").unwrap();
        assert_eq!(key.expose(), "secret-value");
        assert!(!format!("{key:?}").contains("secret"));
    }

    #[test]
    fn rejects_blank() {
        assert!(ApiKey::new(" \n").is_none());
        assert_eq!(ApiKey::parse("").err(), Some(ErrorCode::ApiKeyMissing));
        assert_eq!(ApiKey::parse(" \t ").err(), Some(ErrorCode::ApiKeyMissing));
    }

    #[test]
    fn rejects_anything_but_printable_ascii() {
        for bad in ["bad\nkey", "tab\tkey", "cl\u{e9}", "nul\0key", "\u{7f}key"] {
            assert_eq!(
                ApiKey::parse(bad).err(),
                Some(ErrorCode::ApiKeyRejected),
                "{bad:?}"
            );
            assert!(!ApiKey::is_acceptable(bad));
        }
    }

    #[test]
    fn accepts_printable_ascii_with_surrounding_whitespace() {
        let key = ApiKey::parse("\tAIza-key_0~ x\r\n").unwrap();
        assert_eq!(key.expose(), "AIza-key_0~ x");
        assert!(ApiKey::is_acceptable(" AIza "));
        assert!(!ApiKey::is_acceptable("  "));
    }
}
