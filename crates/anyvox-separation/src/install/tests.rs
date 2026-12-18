use std::cell::RefCell;

use super::*;
use crate::files::Need;

/// SHA-256 of `abc`, from FIPS 180-2.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// Serves the same content at every address, and remembers them.
struct Served {
    content: &'static [u8],
    asked: RefCell<Vec<String>>,
}

impl Served {
    fn new(content: &'static [u8]) -> Self {
        Self {
            content,
            asked: RefCell::default(),
        }
    }
}

impl FileSource for Served {
    fn open(&self, url: &str, _: u64) -> Result<Box<dyn Read + Send>, InstallError> {
        self.asked.borrow_mut().push(url.to_owned());
        Ok(Box::new(self.content))
    }
}

#[derive(Default)]
struct Seen {
    told: Vec<(u64, u64)>,
    cancel_at: Option<u64>,
}

impl Watch for Seen {
    fn progress(&mut self, done: u64, total: u64) {
        self.told.push((done, total));
    }

    fn is_cancelled(&self) -> bool {
        let done = self.told.last().map_or(0, |(done, _)| *done);
        self.cancel_at.is_some_and(|at| done >= at)
    }
}

fn abc(name: &str) -> Pinned {
    Pinned {
        file: name.to_owned(),
        sha256: ABC.to_owned(),
        size: 3,
        url: Some(format!("https://example.com/{name}")),
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn both_files_are_put_in_a_new_folder() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("separation");
    let (one, two) = (abc("one"), abc("two"));
    let mut seen = Seen::default();
    let files = SeparationFiles::new(&folder, Need::Separation);
    install_all(&files, &[&one, &two], &Served::new(b"abc"), &mut seen).unwrap();
    assert_eq!(names(&folder), ["one", "two"]);
    assert_eq!(fs::read(folder.join("two")).unwrap(), b"abc");
    assert_eq!(seen.told.last(), Some(&(6, 6)));
    assert!(seen.told.is_sorted());
}

#[test]
fn only_what_is_missing_or_wrong_is_asked_for() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("good"), "abc").unwrap();
    fs::write(folder.path().join("wrong"), "abd").unwrap();
    let (good, wrong) = (abc("good"), abc("wrong"));
    let served = Served::new(b"abc");
    let files = SeparationFiles::new(folder.path(), Need::Separation);
    install_all(&files, &[&good, &wrong], &served, &mut Seen::default()).unwrap();
    assert_eq!(*served.asked.borrow(), ["https://example.com/wrong"]);
    assert_eq!(fs::read(folder.path().join("wrong")).unwrap(), b"abc");
}

#[test]
fn nothing_is_left_of_a_file_cut_changed_or_too_long() {
    for (content, expected) in [
        (&b"ab"[..], InstallError::Unreachable),
        (b"abd", InstallError::Untrusted),
        (b"abcd", InstallError::Untrusted),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let files = SeparationFiles::new(folder.path(), Need::Separation);
        let result = install_all(
            &files,
            &[&abc("one")],
            &Served::new(content),
            &mut Seen::default(),
        );
        assert_eq!(result, Err(expected));
        assert!(names(folder.path()).is_empty());
    }
}

#[test]
fn giving_up_keeps_the_files_already_complete() {
    let folder = tempfile::tempdir().unwrap();
    let files = SeparationFiles::new(folder.path(), Need::Separation);
    let mut seen = Seen {
        cancel_at: Some(4),
        ..Seen::default()
    };
    let (one, two) = (abc("one"), abc("two"));
    assert_eq!(
        install_all(&files, &[&one, &two], &Served::new(b"abc"), &mut seen),
        Err(InstallError::Cancelled)
    );
    assert_eq!(names(folder.path()), ["one"]);
}

#[test]
fn nothing_is_asked_for_until_every_file_is_published() {
    let folder = tempfile::tempdir().unwrap();
    let unpublished = Pinned {
        url: None,
        ..abc("two")
    };
    let one = abc("one");
    let served = Served::new(b"abc");
    let files = SeparationFiles::new(folder.path(), Need::Separation);
    assert_eq!(published_size(&[&one, &unpublished]), None);
    assert_eq!(published_size(&[&one, &one]), Some(6));
    assert_eq!(
        install_all(&files, &[&one, &unpublished], &served, &mut Seen::default()),
        Err(InstallError::Unreachable)
    );
    assert!(served.asked.borrow().is_empty());
}
