//! PNG data address of an icon (the only image source the content policy of
//! the windows accepts besides the application's own files).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::pixels::IconPixels;

/// `data:image/png;base64,…` of `icon`.
pub fn png_data_uri(icon: &IconPixels) -> Option<String> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, icon.side, icon.side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&icon.rgba).ok()?;
    writer.finish().ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_a_png() {
        let icon = IconPixels {
            side: 1,
            rgba: vec![1, 2, 3, 4],
        };
        // "iVBORw0KGgo" is the PNG signature.
        assert!(
            png_data_uri(&icon)
                .unwrap()
                .starts_with("data:image/png;base64,iVBORw0KGgo")
        );
    }

    #[test]
    fn pixels_of_the_wrong_size_give_nothing() {
        let icon = IconPixels {
            side: 2,
            rgba: vec![0; 4],
        };
        assert_eq!(png_data_uri(&icon), None);
    }
}
