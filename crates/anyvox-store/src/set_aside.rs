//! Puts a file that makes no sense aside instead of losing it: `x.json`
//! becomes `x.json.bad`, or `x.json.bad.2` and so on when earlier ones are
//! still there.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Files kept aside. Once they are all taken the last one is replaced: the
/// first ones are the likeliest to hold something worth recovering.
const KEPT: u32 = 5;

/// Renames `path` to the first free name.
pub(crate) fn set_aside(path: &Path) -> io::Result<()> {
    let mut target = aside_path(path, KEPT);
    for number in 1..KEPT {
        let candidate = aside_path(path, number);
        if !candidate.try_exists()? {
            target = candidate;
            break;
        }
    }
    fs::rename(path, target)
}

fn aside_path(path: &Path, number: u32) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bad");
    if number > 1 {
        name.push(format!(".{number}"));
    }
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_files_are_kept_and_their_number_is_bounded() {
        let dir = std::env::temp_dir().join(format!("anyvox-store-aside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.json");
        for n in 1..=7 {
            fs::write(&path, n.to_string()).unwrap();
            set_aside(&path).unwrap();
            assert!(!path.exists());
        }
        let kept: Vec<_> = (1..=KEPT)
            .map(|n| fs::read_to_string(aside_path(&path, n)).unwrap())
            .collect();
        assert_eq!(kept, ["1", "2", "3", "4", "7"]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 5);
        fs::remove_dir_all(&dir).unwrap();
    }
}
