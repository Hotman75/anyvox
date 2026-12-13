use std::fs;
use std::path::PathBuf;

use anyvox_recording::{
    OverwritePolicy, RecordingErrorCode, write_wav_chunks, write_wav_f32, write_wav_i16,
};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("anyvox-rec-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn leftovers(dir: &PathBuf) -> usize {
    fs::read_dir(dir)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".tmp")
        })
        .count()
}

#[test]
fn file_reads_back_byte_for_byte_with_exact_duration() {
    let dir = scratch("roundtrip");
    let path = dir.join("a.wav");
    // One second at 24 kHz.
    let samples: Vec<i16> = (0..24_000).map(|i| (i % 2000) as i16 - 1000).collect();
    write_wav_i16(&path, &samples, 24_000, OverwritePolicy::Refuse).unwrap();
    let b = fs::read(&path).unwrap();

    assert_eq!(b.len(), 44 + 48_000);
    assert_eq!(&b[0..4], b"RIFF");
    assert_eq!(u32_at(&b, 4), 36 + 48_000);
    assert_eq!(&b[8..16], b"WAVEfmt ");
    assert_eq!(u32_at(&b, 16), 16);
    assert_eq!(&b[20..24], &[1, 0, 1, 0]);
    assert_eq!(u32_at(&b, 24), 24_000);
    assert_eq!(u32_at(&b, 28), 48_000);
    assert_eq!(&b[32..36], &[2, 0, 16, 0]);
    assert_eq!(&b[36..40], b"data");
    assert_eq!(u32_at(&b, 40), 48_000);
    // Duration = data bytes / byte rate = exactly 1 s.
    assert_eq!(u32_at(&b, 40) / u32_at(&b, 28), 1);
    for (i, s) in samples.iter().enumerate() {
        assert_eq!(&b[44 + 2 * i..46 + 2 * i], &s.to_le_bytes());
    }
    assert_eq!(leftovers(&dir), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn empty_recording_is_a_valid_header() {
    let dir = scratch("empty");
    let path = dir.join("e.wav");
    write_wav_i16(&path, &[], 24_000, OverwritePolicy::Refuse).unwrap();
    let b = fs::read(&path).unwrap();
    assert_eq!(b.len(), 44);
    assert_eq!(u32_at(&b, 40), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn float_samples_are_saturated() {
    let dir = scratch("float");
    let path = dir.join("f.wav");
    write_wav_f32(
        &path,
        &[0.0, 1.0, -1.0, 5.0, -5.0, f32::NAN],
        24_000,
        OverwritePolicy::Refuse,
    )
    .unwrap();
    let b = fs::read(&path).unwrap();
    let read: Vec<i16> = b[44..]
        .chunks(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    assert_eq!(read, [0, 32767, -32767, 32767, -32767, 0]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn existing_file_is_never_overwritten_unless_asked() {
    let dir = scratch("exists");
    let path = dir.join("x.wav");
    fs::write(&path, b"precious").unwrap();
    let err = write_wav_i16(&path, &[1, 2], 24_000, OverwritePolicy::Refuse).unwrap_err();
    assert_eq!(err.code(), RecordingErrorCode::Exists);
    assert_eq!(fs::read(&path).unwrap(), b"precious");
    assert_eq!(leftovers(&dir), 0);

    write_wav_i16(&path, &[1, 2], 24_000, OverwritePolicy::Replace).unwrap();
    assert_eq!(fs::read(&path).unwrap().len(), 48);
    assert_eq!(leftovers(&dir), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn failure_leaves_no_temporary_file() {
    let dir = scratch("failure");
    // The target is a directory: publishing fails after the temporary is written.
    let path = dir.join("target.wav");
    fs::create_dir_all(&path).unwrap();
    let err = write_wav_i16(&path, &[1, 2, 3], 24_000, OverwritePolicy::Replace).unwrap_err();
    assert_ne!(err.code(), RecordingErrorCode::Exists);
    assert_eq!(leftovers(&dir), 0);
    assert!(path.is_dir());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn missing_folder_and_bad_rate_have_codes_without_paths() {
    let dir = scratch("codes");
    let missing = dir.join("nope").join("x.wav");
    let err = write_wav_i16(&missing, &[1], 24_000, OverwritePolicy::Refuse).unwrap_err();
    assert_eq!(err.code(), RecordingErrorCode::NotFound);
    assert_eq!(err.code().as_str(), "not_found");
    assert!(!err.to_string().contains("nope"));
    assert!(!err.to_string().contains(&*dir.to_string_lossy()));

    let err = write_wav_i16(&dir.join("z.wav"), &[1], 0, OverwritePolicy::Refuse).unwrap_err();
    assert_eq!(err.code(), RecordingErrorCode::InvalidSampleRate);
    assert!(!dir.join("z.wav").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn chunks_are_written_as_one_recording() {
    let dir = scratch("chunks");
    let whole: Vec<i16> = (0..100_000).map(|i| (i % 3000) as i16 - 1500).collect();
    let (a, rest) = whole.split_at(70_000);
    let (b, c) = rest.split_at(5);
    let chunked = dir.join("chunked.wav");
    let single = dir.join("single.wav");
    write_wav_chunks(&chunked, &[a, &[], b, c], 24_000, OverwritePolicy::Refuse).unwrap();
    write_wav_i16(&single, &whole, 24_000, OverwritePolicy::Refuse).unwrap();
    assert_eq!(fs::read(&chunked).unwrap(), fs::read(&single).unwrap());
    assert_eq!(leftovers(&dir), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn invalid_names_create_nothing() {
    let dir = scratch("names");
    for name in ["nul.wav", "CON", "talk.wav:stream", "a?.wav", "..."] {
        let err =
            write_wav_i16(&dir.join(name), &[1], 24_000, OverwritePolicy::Replace).unwrap_err();
        assert_eq!(err.code(), RecordingErrorCode::InvalidName, "{name}");
    }
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[cfg(windows)]
#[test]
fn the_published_file_is_not_hidden() {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 2;
    let dir = scratch("visible");
    for (name, policy) in [
        ("refuse.wav", OverwritePolicy::Refuse),
        ("replace.wav", OverwritePolicy::Replace),
    ] {
        let path = dir.join(name);
        write_wav_i16(&path, &[1, 2], 24_000, policy).unwrap();
        let attributes = fs::metadata(&path).unwrap().file_attributes();
        assert_eq!(attributes & HIDDEN, 0, "{name}");
    }
    fs::remove_dir_all(&dir).unwrap();
}
