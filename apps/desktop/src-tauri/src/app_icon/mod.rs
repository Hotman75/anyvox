//! Icon of an application, read from its executable, as an image the
//! interface can show.

mod data_uri;
mod extract;
mod pixels;

/// The icon of the executable at `path` as a PNG data address, or `None`
/// when it has none that can be read. Reads the disk: not for the thread of
/// the window.
pub fn app_icon(path: &str) -> Option<String> {
    data_uri::png_data_uri(&extract::exe_icon(path)?)
}
