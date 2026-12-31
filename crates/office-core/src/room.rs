// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::DocumentKind;

pub const LEAST_FOR_COMPARING: u64 = 1_048_576;

struct Quarters {
    media: u64,
    model: u64,
    xml: u64,
}

fn to_write(kind: DocumentKind) -> Quarters {
    let (model, xml) = match kind {
        DocumentKind::Text => (8, 20),
        DocumentKind::Sheet => (1, 52),
        DocumentKind::Slides => (4, 32),
    };
    let media = 12;
    Quarters { media, model, xml }
}

fn to_open(kind: DocumentKind) -> Quarters {
    let (media, model, xml) = match kind {
        DocumentKind::Text => (0, 4, 48),
        DocumentKind::Sheet => (18, 4, 48),
        DocumentKind::Slides => (0, 10, 8),
    };
    Quarters { media, model, xml }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    pub xml: u64,
    pub media: u64,
    pub held: u64,
}

impl Parts {
    pub fn add_xml(&mut self, bytes: u64) {
        self.xml = self.xml.saturating_add(bytes);
    }

    pub fn add_media(&mut self, bytes: u64) {
        let held = bytes.checked_next_power_of_two().unwrap_or(bytes);
        self.media = self.media.saturating_add(bytes);
        self.held = self.held.saturating_add(held);
    }

    #[must_use]
    pub fn or_larger(self, other: Self) -> Self {
        Self {
            xml: self.xml.max(other.xml),
            media: self.media.max(other.media),
            held: self.held.max(other.held),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub kind: DocumentKind,
    pub heap_bytes: u64,
    pub first: Parts,
    pub kept: u64,
}

impl Room {
    fn left(self, used: u64) -> u64 {
        let most = self.heap_bytes.saturating_sub(self.heap_bytes / 4);
        most.saturating_sub(used)
    }

    fn model(self, grown: u64) -> u64 {
        self.kept.saturating_sub(self.first.held).saturating_add(grown)
    }

    fn take(self, times: &Quarters, parts: Parts, grown: u64) -> u64 {
        let media = parts.media.saturating_mul(times.media);
        let model = self.model(grown).saturating_mul(times.model);
        let xml = parts.xml.saturating_mul(times.xml);
        media.saturating_add(model).saturating_add(xml) / 4
    }

    fn to_open_again(self, parts: Parts, grown: u64) -> u64 {
        let reading = self.take(&to_open(self.kind), parts, grown);
        let writing = self
            .model(grown)
            .saturating_add(self.take(&to_write(self.kind), parts, grown));
        reading.max(writing).saturating_add(parts.held)
    }

    #[must_use]
    pub fn can_write(self, grown: u64, used: u64) -> bool {
        self.left(used) >= self.take(&to_write(self.kind), self.first, grown)
    }

    #[must_use]
    pub fn can_open_again(self, parts: Parts, grown: u64, used: u64) -> bool {
        self.left(used) >= self.to_open_again(parts, grown)
    }

    #[must_use]
    pub fn for_comparing(self, parts: Parts, grown: u64, copies: u64, used: u64) -> Option<u64> {
        self.left(used)
            .checked_sub(self.to_open_again(parts, grown))?
            .checked_sub(copies)
            .filter(|room| *room >= LEAST_FOR_COMPARING)
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::*;

    const MIB: u64 = LEAST_FOR_COMPARING;

    fn room(kind: DocumentKind, xml: u64, media: u64, model: u64) -> Room {
        Room {
            kind,
            heap_bytes: 1000 * MIB,
            first: Parts {
                xml: xml * MIB,
                media: media * MIB,
                held: 2 * media * MIB,
            },
            kept: (2 * media + model) * MIB,
        }
    }

    fn most_used(fits: impl Fn(u64) -> bool) -> u64 {
        let most = (0..=750).rev().find(|used| fits(used * MIB)).unwrap();
        assert!(!fits(most * MIB + 1) && !fits(u64::MAX));
        750 - most
    }

    #[test]
    fn a_picture_is_held_in_twice_its_bytes_at_most() {
        let mut parts = Parts::default();
        for bytes in [3, 4, 5] {
            parts.add_media(bytes);
        }
        parts.add_xml(7);
        let wanted = Parts {
            xml: 7,
            media: 12,
            held: 16,
        };
        assert_eq!(parts, wanted);
        parts.add_media(u64::MAX);
        parts.add_xml(u64::MAX);
        assert_eq!([parts.xml, parts.media, parts.held], [u64::MAX; 3]);
    }

    #[test]
    fn the_larger_of_two_files_counts_part_by_part() {
        let parts = |xml, media, held| Parts { xml, media, held };
        assert_eq!(parts(1, 5, 3).or_larger(parts(4, 2, 6)), parts(4, 5, 6));
        assert_eq!(parts(4, 2, 6).or_larger(parts(1, 5, 3)), parts(4, 5, 6));
    }

    #[test]
    fn writing_copies_pictures_and_walks_the_model() {
        for (kind, xml, media, model, grown, wanted) in [
            (DocumentKind::Text, 0, 100, 0, 0, 300),
            (DocumentKind::Text, 10, 0, 0, 0, 50),
            (DocumentKind::Text, 0, 0, 10, 0, 20),
            (DocumentKind::Text, 0, 0, 10, 5, 30),
            (DocumentKind::Text, 1, 30, 2, 3, 105),
            (DocumentKind::Sheet, 10, 100, 40, 0, 440),
            (DocumentKind::Slides, 10, 100, 40, 0, 420),
        ] {
            let room = room(kind, xml, media, model);
            let need = most_used(|used| room.can_write(grown * MIB, used));
            assert_eq!(need, wanted, "{kind:?}");
        }
    }

    #[test]
    fn opening_again_takes_the_larger_of_reading_and_writing() {
        for (kind, xml, media, model, wanted) in [
            (DocumentKind::Text, 0, 100, 0, 500),
            (DocumentKind::Slides, 0, 100, 0, 500),
            (DocumentKind::Slides, 0, 0, 100, 250),
            (DocumentKind::Sheet, 0, 100, 0, 650),
            (DocumentKind::Sheet, 10, 0, 8, 140),
            (DocumentKind::Text, 10, 0, 10, 130),
            (DocumentKind::Text, 10, 0, 50, 200),
        ] {
            let room = room(kind, xml, media, model);
            let need = most_used(|used| room.can_open_again(room.first, 0, used));
            assert_eq!(need, wanted, "{kind:?}");
        }
    }

    #[test]
    fn comparing_gets_what_opening_again_and_the_copies_leave() {
        let photos = room(DocumentKind::Text, 0, 50, 0);
        let compare = |used| photos.for_comparing(photos.first, 0, 100 * MIB, used);
        assert_eq!(compare(150 * MIB), Some((750 - 150 - 250 - 100) * MIB));
        assert_eq!(compare(399 * MIB), Some(MIB));
        for used in [399 * MIB + 1, 500 * MIB, 700 * MIB, u64::MAX] {
            assert_eq!(compare(used), None);
        }
    }
}
