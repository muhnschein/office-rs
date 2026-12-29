// SPDX-License-Identifier: LGPL-2.1-or-later

const OPENING_PER_FILE_BYTE: u64 = 7;
const OPENING_PER_BYTE_KEPT: u64 = 2;
const COPIES_WHILE_SAVING: u64 = 4;
const LEAST_FOR_COMPARING: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub heap_bytes: u64,
    pub file_bytes: u64,
    pub document_bytes: u64,
}

impl Room {
    fn to_open_again(self) -> u64 {
        let for_file = self.file_bytes.saturating_mul(OPENING_PER_FILE_BYTE);
        let for_document = self.document_bytes.saturating_mul(OPENING_PER_BYTE_KEPT);
        for_file.max(for_document)
    }

    pub fn can_open_again(self, used: u64) -> bool {
        self.heap_bytes.saturating_sub(used) >= self.to_open_again()
    }

    pub fn for_comparing(self, used: u64) -> u64 {
        let copies = self.file_bytes.saturating_mul(COPIES_WHILE_SAVING);
        self.heap_bytes
            .saturating_sub(used)
            .saturating_sub(self.to_open_again())
            .saturating_sub(copies)
            .max(LEAST_FOR_COMPARING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = LEAST_FOR_COMPARING;

    fn room(file: u64, document: u64) -> Room {
        Room {
            heap_bytes: 1000 * MIB,
            file_bytes: file * MIB,
            document_bytes: document * MIB,
        }
    }

    #[test]
    fn a_file_of_pictures_needs_room_for_its_bytes() {
        let pictures = room(100, 150);
        assert!(pictures.can_open_again(300 * MIB));
        assert!(!pictures.can_open_again(300 * MIB + 1));
        assert!(!pictures.can_open_again(2000 * MIB));
    }

    #[test]
    fn a_small_file_that_unpacks_to_much_needs_room_for_the_document() {
        let packed = room(1, 300);
        assert!(packed.can_open_again(400 * MIB));
        assert!(!packed.can_open_again(400 * MIB + 1));
    }

    #[test]
    fn comparing_gets_what_opening_again_and_the_copies_leave() {
        let small = room(10, 100);
        assert_eq!(small.for_comparing(300 * MIB), (1000 - 300 - 200 - 40) * MIB);
        for used in [760 * MIB, u64::MAX] {
            assert_eq!(small.for_comparing(used), LEAST_FOR_COMPARING);
        }
    }
}
