// SPDX-License-Identifier: LGPL-2.1-or-later

const MIB: u64 = 1024 * 1024;
const LEAST_HEAP: u64 = 256 * MIB;
const MOST_HEAP: u64 = 1536 * MIB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub heap_bytes: u64,
    pub file_bytes: u64,
    pub picture_bytes: u64,
    pub cell_characters: usize,
}

impl Limits {
    #[must_use]
    pub fn for_memory(total_bytes: u64) -> Self {
        let heap_bytes = (total_bytes / 2).clamp(LEAST_HEAP, MOST_HEAP);
        Self {
            heap_bytes,
            file_bytes: heap_bytes / 4,
            picture_bytes: heap_bytes / 4,
            cell_characters: 1024,
        }
    }

    #[must_use]
    pub fn for_meminfo(meminfo: &str) -> Self {
        Self::for_memory(total_memory(meminfo).unwrap_or(0))
    }
}

fn total_memory(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kib.checked_mul(1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_gets_half_the_phones_memory() {
        let limits = Limits::for_meminfo("MemFree: 12 kB\nMemTotal:        2097152 kB\n");
        assert_eq!(limits.heap_bytes, 1024 * MIB);
        assert_eq!(limits.file_bytes, 256 * MIB);
        assert_eq!(limits.picture_bytes, 256 * MIB);
    }

    #[test]
    fn small_and_large_phones_stay_within_bounds() {
        assert_eq!(Limits::for_memory(300 * MIB).heap_bytes, LEAST_HEAP);
        assert_eq!(Limits::for_memory(16_384 * MIB).heap_bytes, MOST_HEAP);
    }

    #[test]
    fn unreadable_memory_size_gives_the_smallest_limit() {
        for meminfo in [
            "",
            "MemTotal: lots",
            "MemTotal: 12 MB",
            "MemTotal: 99999999999999999999 kB",
        ] {
            assert_eq!(Limits::for_meminfo(meminfo).heap_bytes, LEAST_HEAP, "{meminfo:?}");
        }
    }
}
