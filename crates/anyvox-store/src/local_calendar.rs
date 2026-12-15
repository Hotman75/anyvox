//! Today's date in the Windows time zone.

#![allow(unsafe_code)]

use anyvox_core::ports::calendar::{Calendar, LocalDate};
use windows::Win32::System::SystemInformation::GetLocalTime;

/// [`Calendar`] reading the Windows clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalCalendar;

impl Calendar for LocalCalendar {
    fn today(&self) -> LocalDate {
        // SAFETY: `GetLocalTime` only fills the structure it returns.
        let time = unsafe { GetLocalTime() };
        u8::try_from(time.wMonth)
            .ok()
            .zip(u8::try_from(time.wDay).ok())
            .and_then(|(month, day)| LocalDate::new(i32::from(time.wYear), month, day))
            .unwrap_or_else(|| unreachable!("Windows reports a valid date"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_plausible_date() {
        assert!(LocalCalendar.today().year() >= 2026);
    }
}
