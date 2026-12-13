//! Local date and time that names a recording (`Anyvox 13-12 14h05.wav`).

#![allow(unsafe_code)]

use anyvox_recording::RecordingStamp;
use windows::Win32::System::SystemInformation::GetLocalTime;

/// Now, in the Windows time zone.
pub fn now() -> RecordingStamp {
    // SAFETY: `GetLocalTime` only fills the structure it returns.
    let time = unsafe { GetLocalTime() };
    RecordingStamp {
        day: narrow(time.wDay),
        month: narrow(time.wMonth),
        hour: narrow(time.wHour),
        minute: narrow(time.wMinute),
    }
}

/// A calendar field (at most 31) as a byte.
fn narrow(field: u16) -> u8 {
    u8::try_from(field).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_in_range() {
        let stamp = now();
        assert!((1..=31).contains(&stamp.day));
        assert!((1..=12).contains(&stamp.month));
        assert!(stamp.hour < 24);
        assert!(stamp.minute < 60);
    }
}
