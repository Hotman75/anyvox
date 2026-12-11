//! Voice selection. The list of voices is fetched at run time or read from
//! dated data, never written in code.

/// Name of a prebuilt voice, as listed by the service.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct VoiceName(String);

impl VoiceName {
    /// Wraps a voice name; returns `None` if it is empty.
    pub fn new(name: impl Into<String>) -> Option<Self> {
        let name = name.into();
        (!name.trim().is_empty()).then_some(Self(name))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Voice used for the translated speech.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum VoiceChoice {
    /// Reproduce the speaker's timbre (no prebuilt voice requested).
    #[default]
    Reproduced,
    /// Use a prebuilt voice, validated against the voice list before opening.
    Prebuilt(VoiceName),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_names() {
        assert!(VoiceName::new("  ").is_none());
        assert_eq!(VoiceName::new("Kore").unwrap().as_str(), "Kore");
    }
}
