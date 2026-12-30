// SPDX-License-Identifier: LGPL-2.1-or-later
use std::path::Path;
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    bytes: u64,
    changed: SystemTime,
}

impl Stamp {
    #[must_use]
    pub fn at(path: &Path) -> Option<Self> {
        let about = std::fs::metadata(path).ok()?;
        Some(Self {
            bytes: about.len(),
            changed: about.modified().ok()?,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use std::fs::File;
    use std::time::Duration;

    #[test]
    fn a_file_keeps_its_stamp_until_its_size_or_time_changes() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("budget.xlsx");
        assert_eq!(Stamp::at(&path), None);
        std::fs::write(&path, "first").unwrap();
        let first = Stamp::at(&path);
        assert!(first.is_some());
        assert_eq!(Stamp::at(&path), first);

        let time = std::fs::metadata(&path).unwrap().modified().unwrap();
        let set_time = |time| {
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(time)
                .unwrap()
        };
        set_time(time + Duration::from_secs(1));
        assert_ne!(Stamp::at(&path), first);

        std::fs::write(&path, "longer").unwrap();
        set_time(time);
        assert_ne!(Stamp::at(&path), first);
    }
}
