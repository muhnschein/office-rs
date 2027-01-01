// SPDX-License-Identifier: LGPL-2.1-or-later

use image::codecs::jpeg::JpegEncoder;
use image::ExtendedColorType;
use std::fmt;

const JPEG_QUALITY: u8 = 88;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl fmt::Debug for Raster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Raster")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

impl Raster {
    #[must_use]
    pub fn filled(width: u32, height: u32, colour: [u8; 4]) -> Self {
        Self {
            width,
            height,
            rgba: colour.repeat((width as usize).saturating_mul(height as usize)),
        }
    }

    pub fn put(&mut self, piece: &Self, x: u32, y: u32) {
        let seen = piece.width.min(self.width.saturating_sub(x)) as usize;
        if seen == 0 {
            return;
        }
        let place = x as usize..(x as usize).saturating_add(seen);
        let rows = self.rgba.as_chunks_mut::<4>().0;
        let rows = rows.chunks_exact_mut(self.width as usize).skip(y as usize);
        let pieces = piece.rgba.as_chunks::<4>().0;
        for (row, from) in rows.zip(pieces.chunks_exact(piece.width as usize)) {
            if let (Some(row), Some(from)) = (row.get_mut(place.clone()), from.get(..seen)) {
                row.copy_from_slice(from);
            }
        }
    }

    #[must_use]
    pub fn jpeg(&self) -> Option<Vec<u8>> {
        let rgb: Vec<u8> = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
            .collect();
        let mut bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY)
            .encode(&rgb, self.width, self.height, ExtendedColorType::Rgb8)
            .ok()?;
        Some(bytes)
    }

    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let inside = x < self.width && y < self.height;
        let above = (y as usize).checked_mul(self.width as usize)?;
        let pixels = self.rgba.as_chunks::<4>().0;
        let pixel = pixels.get(above.checked_add(x as usize)?);
        pixel.filter(|_| inside).copied()
    }

    pub fn take_argb(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.rgba)
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_be_bytes([c[3], c[0], c[1], c[2]]))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_comparison_names_the_size_not_every_pixel() {
        let raster = Raster {
            width: 2,
            height: 1,
            rgba: vec![7; 8],
        };
        assert_eq!(format!("{raster:?}"), "Raster { width: 2, height: 1, .. }");
    }

    #[test]
    fn pixels_are_read_by_place_and_handed_over_in_qts_order() {
        let mut raster = Raster {
            width: 2,
            height: 2,
            rgba: vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 0, 0, 0, 255],
        };
        assert_eq!(raster.pixel(1, 0), Some([4, 5, 6, 255]));
        assert_eq!((raster.pixel(2, 0), raster.pixel(0, 2)), (None, None));
        assert_eq!(
            raster.take_argb(),
            [0xFF01_0203, 0xFF04_0506, 0xFF07_0809, 0xFF00_0000]
        );
        assert_eq!((raster.width, raster.height, raster.rgba.len()), (2, 2, 0));
    }

    #[test]
    fn a_piece_is_put_in_its_place_and_cut_at_the_edge() {
        let mut raster = Raster::filled(3, 2, [9; 4]);
        raster.put(&Raster::filled(2, 2, [1; 4]), 2, 1);
        let shown: Vec<u8> = raster.rgba.as_chunks::<4>().0.iter().map(|c| c[0]).collect();
        assert_eq!(shown, [9, 9, 9, 9, 9, 1]);
        let before = raster.clone();
        raster.put(&Raster::filled(2, 2, [1; 4]), 3, 0);
        raster.put(&Raster::filled(2, 2, [1; 4]), 0, 2);
        raster.put(&Raster::default(), 0, 0);
        assert_eq!(raster, before);
    }

    #[test]
    fn a_jpeg_shows_the_same_colours() {
        let mut raster = Raster::filled(32, 16, [255; 4]);
        raster.put(&Raster::filled(16, 16, [200, 40, 40, 255]), 16, 0);
        let jpeg = raster.jpeg().unwrap();
        let shown = image::load_from_memory(&jpeg).unwrap().to_rgb8();
        assert_eq!(shown.dimensions(), (32, 16));
        for (x, wanted) in [(4, [255, 255, 255]), (28, [200, 40, 40])] {
            let found = shown.get_pixel(x, 8).0;
            let close = found.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) < 8);
            assert!(close, "{found:?} is not {wanted:?}");
        }
        assert_eq!(Raster::default().jpeg(), None);
    }
}
