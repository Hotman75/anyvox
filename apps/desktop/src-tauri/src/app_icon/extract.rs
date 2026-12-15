//! Reads the first icon of an executable through Windows.
#![allow(unsafe_code)]

use std::ffi::c_void;

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, HBITMAP, HDC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW,
};

use super::pixels::{IconPixels, from_windows};

/// Side asked for, pixels: sharp at 28 points on a screen scaled to 225 %.
const SIDE: u32 = 64;

/// Path length Windows accepts here, in UTF-16 units, final zero included.
const PATH_UNITS: usize = 260;

/// The icon of the executable at `path`. Only a drive path is read: a
/// network path would make Windows sign in to that server.
pub fn exe_icon(path: &str) -> Option<IconPixels> {
    let icon = OwnedIcon::of_file(&drive_path(path)?)?;
    let bitmaps = icon.bitmaps()?;
    let screen = MemoryDc::new()?;
    let color = screen.read(bitmaps.color)?;
    let mask = screen.read(bitmaps.mask);
    Some(from_windows(SIDE, color, mask.as_deref()))
}

/// `path` as Windows takes it, if it starts with a drive letter and fits.
fn drive_path(path: &str) -> Option<[u16; PATH_UNITS]> {
    let bytes = path.as_bytes();
    let on_drive = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    if !on_drive || path.contains('\0') {
        return None;
    }
    let path: Vec<u16> = path.encode_utf16().collect();
    let mut units = [0_u16; PATH_UNITS];
    // The last unit stays zero.
    units[..PATH_UNITS - 1]
        .get_mut(..path.len())?
        .copy_from_slice(&path);
    Some(units)
}

/// An icon, destroyed when dropped.
struct OwnedIcon(HICON);

impl OwnedIcon {
    fn of_file(path: &[u16; PATH_UNITS]) -> Option<Self> {
        let mut icons = [HICON::default()];
        // SAFETY: `path` ends with a zero; `icons` is a writable array of
        // the one icon asked for. The icon is owned here.
        let count = unsafe {
            PrivateExtractIconsW(path, 0, SIDE as i32, SIDE as i32, Some(&mut icons), None, 0)
        };
        // Zero: no icon; `u32::MAX`: file not found.
        (count == 1 && !icons[0].is_invalid()).then(|| Self(icons[0]))
    }

    /// The colour and mask images; `None` for a black and white icon.
    fn bitmaps(&self) -> Option<OwnedBitmaps> {
        let mut info = ICONINFO::default();
        // SAFETY: the icon is live and `info` writable; both bitmaps it
        // returns are owned here.
        unsafe { GetIconInfo(self.0, &mut info) }.ok()?;
        let bitmaps = OwnedBitmaps {
            color: info.hbmColor,
            mask: info.hbmMask,
        };
        (!bitmaps.color.is_invalid()).then_some(bitmaps)
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: the icon was created in `of_file` and is destroyed once.
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

/// The two images of an icon, deleted when dropped.
struct OwnedBitmaps {
    color: HBITMAP,
    mask: HBITMAP,
}

impl Drop for OwnedBitmaps {
    fn drop(&mut self) {
        for bitmap in [self.color, self.mask] {
            if !bitmap.is_invalid() {
                // SAFETY: owned since `GetIconInfo`, selected nowhere,
                // deleted once.
                let _ = unsafe { DeleteObject(bitmap.into()) };
            }
        }
    }
}

/// A memory drawing context, needed to convert images; deleted when dropped.
struct MemoryDc(HDC);

impl MemoryDc {
    fn new() -> Option<Self> {
        // SAFETY: no argument; the context is owned here.
        let dc = unsafe { CreateCompatibleDC(None) };
        (!dc.is_invalid()).then_some(Self(dc))
    }

    /// The pixels of `bitmap`, four bytes each, rows from the top.
    fn read(&self, bitmap: HBITMAP) -> Option<Vec<u8>> {
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE as i32,
                // Negative: rows from the top.
                biHeight: -(SIDE as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0_u8; (SIDE * SIDE * 4) as usize];
        // SAFETY: the context and the bitmap are live; `pixels` holds
        // exactly `SIDE` rows of `SIDE` 32-bit pixels, as `info` describes.
        let rows = unsafe {
            GetDIBits(
                self.0,
                bitmap,
                0,
                SIDE,
                Some(pixels.as_mut_ptr().cast::<c_void>()),
                &mut info,
                DIB_RGB_COLORS,
            )
        };
        (rows == SIDE as i32).then_some(pixels)
    }
}

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: the context was created in `new` and is deleted once.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_drive_paths_that_fit_are_read() {
        assert!(drive_path(r"c:\apps\player.exe").is_some());
        assert!(drive_path(r"\\server\share\player.exe").is_none());
        assert!(drive_path(r"\Device\HarddiskVolume3\player.exe").is_none());
        assert!(drive_path("player.exe").is_none());
        assert!(drive_path("c:\\a\0b.exe").is_none());
        assert!(drive_path(&format!(r"c:\{}", "a".repeat(PATH_UNITS))).is_none());
    }

    #[test]
    fn reads_the_icon_of_explorer() {
        let windows = std::env::var("SystemRoot").unwrap();
        let icon = exe_icon(&format!(r"{windows}\explorer.exe")).expect("an icon");
        assert_eq!(icon.rgba.len(), (SIDE * SIDE * 4) as usize);
        let opaque = icon
            .rgba
            .iter()
            .skip(3)
            .step_by(4)
            .filter(|a| **a > 0)
            .count();
        assert!(opaque > 0 && opaque < (SIDE * SIDE) as usize);
    }

    #[test]
    fn a_missing_file_has_no_icon() {
        assert_eq!(exe_icon(r"c:\no-such-folder\no-such.exe"), None);
    }
}
