// SPDX-License-Identifier: LGPL-2.1-or-later

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Raster {
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let inside = x < self.width && y < self.height;
        self.rgba.get(at..at + 4).filter(|_| inside)?.try_into().ok()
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
}
