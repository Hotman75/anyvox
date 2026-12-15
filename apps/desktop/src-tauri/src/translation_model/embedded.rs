//! The model file shipped with the application.

use anyvox_store::model_file::{self, PublishedModel};

/// `data/model.json` at build time.
const EMBEDDED: &[u8] = include_bytes!("../../../../../data/model.json");

/// The shipped model, or `None` if it does not pass the checks (a test
/// guards against that; the client then keeps its own default).
pub fn embedded() -> Option<PublishedModel> {
    match model_file::parse(EMBEDDED) {
        Ok(model) => Some(model),
        Err(error) => {
            log::error!("model: shipped file refused ({error:?})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use anyvox_gemini::ClientConfig;

    use super::*;

    /// The console and the key check use the client's default.
    #[test]
    fn the_shipped_model_is_the_client_default() {
        assert_eq!(embedded().unwrap().name(), ClientConfig::default().model);
    }
}
