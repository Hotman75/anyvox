//! Port listing the service's prebuilt voices.

use crate::config::voice_info::VoiceInfo;
use crate::config::voices::VoiceName;
use crate::error::ErrorCode;

/// Lists prebuilt voices with the stored API key.
///
/// The call goes over the network and may block: never call it from an audio
/// thread. It also serves as the free check of a newly entered key: a
/// rejected key yields [`ErrorCode::ApiKeyRejected`], a missing one
/// [`ErrorCode::ApiKeyMissing`].
pub trait VoiceCatalog: Send + Sync {
    /// Every prebuilt voice the service offers.
    fn list_prebuilt(&self) -> Result<Vec<VoiceName>, ErrorCode>;

    /// Every prebuilt voice with its description. Same errors as
    /// [`VoiceCatalog::list_prebuilt`], which it defaults to (names only).
    fn list_voices(&self) -> Result<Vec<VoiceInfo>, ErrorCode> {
        let names = self.list_prebuilt()?;
        Ok(names.into_iter().map(VoiceInfo::named).collect())
    }

    /// Checks the stored key with the lightest request the catalog allows
    /// (the first page only, when paginated). Same errors as
    /// [`VoiceCatalog::list_prebuilt`], which it defaults to.
    fn check_key(&self) -> Result<(), ErrorCode> {
        self.list_prebuilt().map(|_| ())
    }
}
