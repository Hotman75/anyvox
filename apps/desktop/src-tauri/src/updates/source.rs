//! Where updates come from: the updater plugin in the application, fakes in
//! tests.

use std::sync::Arc;

use crate::updates::UpdateError;

/// Looks for updates.
pub trait UpdateSource: Send + Sync {
    /// The update newer than this application, if any. Blocks.
    fn check(&self) -> Result<Option<Arc<dyn Offer>>, UpdateError>;
}

/// An update found.
pub trait Offer: Send + Sync {
    /// Version announced.
    fn version(&self) -> &str;

    /// Downloads the installer and verifies its signature. `progress` gets
    /// the bytes received so far and the total when known. Blocks.
    fn download(&self, progress: &mut dyn FnMut(u64, Option<u64>)) -> Result<Vec<u8>, UpdateError>;

    /// Verifies `installer` again, stops the application and starts it. In
    /// the application, only returns on failure.
    fn install(&self, installer: Vec<u8>) -> Result<(), UpdateError>;
}
