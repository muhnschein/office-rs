// SPDX-License-Identifier: LGPL-2.1-or-later
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub const fn single(value: f64) -> f32 {
    value as f32
}

#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub const fn whole(value: f64) -> usize {
    value as usize
}

#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub const fn pixels(value: f64) -> u32 {
    value as u32
}

#[must_use]
#[allow(clippy::cast_precision_loss)]
pub const fn real(value: usize) -> f64 {
    value as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractions_are_cut_and_numbers_out_of_range_stop_at_the_nearest_end() {
        assert_eq!([2.9, -2.9, f64::NAN].map(whole), [2, 0, 0]);
        assert_eq!([2.9, -2.9, 1e12].map(pixels), [2, 0, u32::MAX]);
    }

    #[test]
    fn whole_and_small_numbers_stay_what_they_are() {
        assert_eq!(
            [0.5, -3.25]
                .map(|value| f64::from(single(value)))
                .map(f64::to_bits),
            [0.5, -3.25].map(f64::to_bits)
        );
        assert_eq!([0, 7].map(real).map(f64::to_bits), [0.0, 7.0].map(f64::to_bits));
    }
}
