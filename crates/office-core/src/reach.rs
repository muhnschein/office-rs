// SPDX-License-Identifier: LGPL-2.1-or-later
use std::path::Path;

const FOLDERS: [&str; 4] = [
    "Documents",
    "Downloads",
    "android_storage/Documents",
    "android_storage/Download",
];

pub fn is_within_reach(path: &Path, home: &Path) -> bool {
    path.strip_prefix(home).map_or(true, |inside| {
        FOLDERS.iter().any(|folder| inside.starts_with(folder))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reached(path: &str) -> bool {
        is_within_reach(Path::new(path), Path::new("/home/defaultuser"))
    }

    #[test]
    fn granted_folders_are_within_reach() {
        for folder in FOLDERS {
            assert!(
                reached(&format!("/home/defaultuser/{folder}/deep/a.docx")),
                "{folder}"
            );
        }
    }

    #[test]
    fn other_folders_at_home_are_not() {
        for path in [
            "a.docx",
            "Music/a.docx",
            "DocumentsOld/a.docx",
            "android_storage/Music/a.docx",
        ] {
            assert!(!reached(&format!("/home/defaultuser/{path}")), "{path}");
        }
    }

    #[test]
    fn a_memory_card_is_within_reach() {
        assert!(reached("/run/media/defaultuser/1234-ABCD/a.docx"));
    }

    #[test]
    fn the_desktop_file_grants_what_is_within_reach() {
        let desktop = include_str!("../../../harbour-kirjo.desktop");
        assert!(desktop.contains("\nPermissions=Documents;Downloads;RemovableMedia\n"));
    }
}
