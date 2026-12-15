//! Pixels of an icon, from the layout Windows gives them in.

/// A square image, 8 bits per channel: red, green, blue, opacity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconPixels {
    /// Pixels on a side.
    pub side: u32,
    /// Four bytes per pixel, rows from the top.
    pub rgba: Vec<u8>,
}

/// Turns Windows' blue-green-red-opacity `color` into [`IconPixels`].
///
/// Old icons carry no opacity (all zero): it then comes from `mask`, of the
/// same layout, where black is opaque.
pub fn from_windows(side: u32, mut color: Vec<u8>, mask: Option<&[u8]>) -> IconPixels {
    let (pixels, _) = color.as_chunks_mut::<4>();
    let has_opacity = pixels.iter().any(|pixel| pixel[3] != 0);
    for pixel in pixels.iter_mut() {
        pixel.swap(0, 2);
        if !has_opacity {
            pixel[3] = 255;
        }
    }
    if let (false, Some(mask)) = (has_opacity, mask) {
        for (pixel, hidden) in pixels.iter_mut().zip(mask.as_chunks::<4>().0) {
            if hidden[0] != 0 {
                pixel[3] = 0;
            }
        }
    }
    IconPixels { side, rgba: color }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_the_channels_and_keeps_the_opacity() {
        let pixels = from_windows(1, vec![1, 2, 3, 128], Some(&[255, 255, 255, 0]));
        assert_eq!(pixels.rgba, [3, 2, 1, 128]);
    }

    #[test]
    fn without_opacity_the_mask_gives_it() {
        let color = vec![1, 2, 3, 0, 4, 5, 6, 0];
        let mask = [0, 0, 0, 0, 255, 255, 255, 0];
        assert_eq!(
            from_windows(1, color.clone(), Some(&mask)).rgba,
            [3, 2, 1, 255, 6, 5, 4, 0]
        );
        assert_eq!(
            from_windows(1, color, None).rgba,
            [3, 2, 1, 255, 6, 5, 4, 255]
        );
    }
}
