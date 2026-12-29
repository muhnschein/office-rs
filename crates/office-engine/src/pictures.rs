// SPDX-License-Identifier: LGPL-2.1-or-later
use deckcraft_engine::render::{forget_pictures, limit_pictures};
use office_core::Limits;
use wordcraft_render::forget_closed_pictures;

pub enum Pictures {
    InText,
    InSlides,
}

impl Pictures {
    pub fn in_slides(limits: &Limits) -> Pictures {
        limit_pictures(usize::try_from(limits.picture_bytes).unwrap_or(usize::MAX));
        Pictures::InSlides
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        match self {
            Pictures::InText => forget_closed_pictures(),
            Pictures::InSlides => forget_pictures(),
        }
    }
}
