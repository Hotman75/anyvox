//! Dates of the data files.

/// Whether `text` is `YYYY-MM-DD`, with a month from 1 to 12 and a day from
/// 1 to 31. Such dates sort as text.
pub fn is_iso_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = bytes.get(range)?;
        part.iter().try_fold(0_u32, |value, byte| {
            byte.is_ascii_digit()
                .then(|| value * 10 + u32::from(byte - b'0'))
        })
    };
    matches!(
        (digits(0..4), digits(5..7), digits(8..10)),
        (Some(_), Some(1..=12), Some(1..=31))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_dates() {
        assert!(is_iso_date("2026-12-15"));
        for text in [
            "",
            "2026-13-01",
            "2026-12-32",
            "2026-00-10",
            "15/12/2026",
            "2026-12-1",
            "+026-12-15",
            "2026-12-15T00",
            "20é6-12-15",
            "é026-12-1",
        ] {
            assert!(!is_iso_date(text), "{text}");
        }
    }
}
