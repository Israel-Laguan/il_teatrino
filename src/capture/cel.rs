//! Compose the three readbacks from a single still. Keep the CelOutline appearance
//! compatible with existing exports, including the one-sided placement edges.
use super::depth_pass::{Depth16, metres};
use image::{Rgb, RgbImage};
use std::io;

const INK: Rgb<u8> = Rgb([20, 20, 24]);

pub(super) fn compose(color: &RgbImage, depth: &Depth16, ids: &RgbImage) -> io::Result<RgbImage> {
    let (width, height) = color.dimensions();
    if depth.dimensions() != color.dimensions() || ids.dimensions() != color.dimensions() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "mismatched capture dimensions"));
    }

    let mut output = color.clone();
    for pixel in output.pixels_mut() {
        let [r, g, b] = pixel.0.map(f32::from);
        let brightness = (r * 0.2126 + g * 0.7152 + b * 0.0722) / 255.0;
        if brightness < 0.30 {
            pixel.0 = pixel.0.map(|channel| (f32::from(channel) * 0.6).round() as u8);
        }
    }

    // Grow a one-pixel line by one pixel per side at 750, 1750, ... pixels.
    // Paint directly into the shaded image so dense edges need no scratch buffer.
    let radius = (width.max(height) + 250) / 1000;
    for (x, y, id) in ids.enumerate_pixels() {
        let silhouette = ids.get_pixel_checked(x + 1, y).is_some_and(|other| id != other) || ids.get_pixel_checked(x, y + 1).is_some_and(|other| id != other);
        let center = metres(depth[(x, y)][0]);
        // Opposing samples cancel a steady slope. A sharp bend marks a depth edge.
        let bend = |a, b| {
            let sum = metres(depth[a][0]) + metres(depth[b][0]);
            (sum - 2.0 * center).abs() > 0.06 * center
        };
        if silhouette || (x > 0 && x + 1 < width && bend((x - 1, y), (x + 1, y))) || (y > 0 && y + 1 < height && bend((x, y - 1), (x, y + 1))) {
            for row in y.saturating_sub(radius)..=(y + radius).min(height - 1) {
                for col in x.saturating_sub(radius)..=(x + radius).min(width - 1) {
                    output[(col, row)] = INK;
                }
            }
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Luma;

    #[test]
    fn rejects_misaligned_readbacks() {
        let color = RgbImage::new(2, 1);
        assert!(compose(&color, &Depth16::new(1, 2), &color).is_err());
        assert!(compose(&color, &Depth16::new(2, 1), &RgbImage::new(1, 1)).is_err());
    }

    #[test]
    fn shade_uses_luminance_and_preserves_highlights() {
        let color = RgbImage::from_raw(2, 1, vec![60, 30, 15, 90, 200, 255]).unwrap();
        let result = compose(&color, &Depth16::new(2, 1), &RgbImage::new(2, 1)).unwrap();
        assert_eq!(result.as_raw(), &[36, 18, 9, 90, 200, 255]);
    }

    #[test]
    fn depth_edges_ignore_slopes_and_mark_both_sides_of_a_step() {
        let color = RgbImage::new(1, 6);
        let depth = Depth16::from_raw(1, 6, vec![62000, 61000, 60000, 40000, 39000, 38000]).unwrap();
        let result = compose(&color, &depth, &color).unwrap();
        assert_eq!(result.pixels().map(|p| p[0]).collect::<Vec<_>>(), [0, 0, 20, 20, 0, 0]);
    }

    #[test]
    fn silhouette_width_scales_and_clips_at_the_image_border() {
        for (width, radius) in [(749, 0), (750, 1), (1749, 1), (1750, 2)] {
            let ids = RgbImage::from_fn(width, 1, |x, _| Rgb([u8::from((1..=10).contains(&x)); 3]));
            let result = compose(&RgbImage::new(width, 1), &Depth16::from_pixel(width, 1, Luma([32000])), &ids).unwrap();
            for (x, _, pixel) in result.enumerate_pixels() {
                assert_eq!(*pixel == INK, x <= radius || x.abs_diff(10) <= radius);
            }
        }
    }
}
