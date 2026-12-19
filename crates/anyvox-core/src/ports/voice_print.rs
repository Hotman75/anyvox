//! Voice print port: what makes a voice recognisable, worked out locally
//! from what is heard, so that each person can be told from the others.

use std::fmt::Debug;

use crate::audio::block::AudioBlock;

/// Blocks between two prints (250 ms).
pub const PRINT_BLOCKS: usize = 25;

/// Pitch between deep and high voices, in hertz.
pub const BETWEEN_VOICES: f32 = 165.0;

/// The voice heard lately, as numbers close to one another for one person.
#[derive(Clone, Debug, PartialEq)]
pub struct VoicePrint {
    /// Direction of the voice: always as many numbers, of norm 1.
    pub values: Vec<f32>,
    /// Level (linear RMS) of the blocks since the previous print.
    pub level: f32,
    /// Pitch of the voice in those blocks, in hertz, when there is one.
    pub pitch: Option<f32>,
}

/// How high rather than deep a voice is: above zero for most women, under
/// for most men, the further from zero the surer. Told from the mean
/// of its prints, of norm 1, and its pitch in octaves above
/// [`BETWEEN_VOICES`].
pub type HowHigh = fn(&[f32], f32) -> f32;

/// Progress of a printer just opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrinterState {
    /// Loading its model: what is pushed waits for it.
    Preparing,
    /// Working out the prints of what is pushed.
    Running,
    /// It stopped for good.
    Failed,
}

/// Prints being worked out, on the adapter's own thread: no call blocks.
pub trait VoicePrinter: Send + Debug {
    /// Current state.
    fn state(&self) -> PrinterState;

    /// What tells a high voice from a deep one by these prints.
    fn how_high(&self) -> HowHigh;

    /// Hands over the next 10 ms block heard.
    fn push(&mut self, block: &AudioBlock);

    /// The next print, if ready: one for each [`PRINT_BLOCKS`] blocks
    /// pushed, in order, about the voice heard up to the last of them.
    fn take(&mut self) -> Option<VoicePrint>;
}

/// Opens printers.
pub trait VoicePrints: Send + Sync {
    /// Whether what prints need is present on this computer. Asked on every
    /// engine tick: it must cost next to nothing.
    fn is_available(&self) -> bool;

    /// Starts a printer, returned at once while it prepares itself; `None`
    /// when prints are not available.
    fn open(&self) -> Option<Box<dyn VoicePrinter>>;
}

/// No voice print on this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoVoicePrints;

impl VoicePrints for NoVoicePrints {
    fn is_available(&self) -> bool {
        false
    }

    fn open(&self) -> Option<Box<dyn VoicePrinter>> {
        None
    }
}
