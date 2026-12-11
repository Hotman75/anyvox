//! Port listing the service's prebuilt voices.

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
}
