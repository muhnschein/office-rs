// SPDX-License-Identifier: LGPL-2.1-or-later
use std::path::Path;

const FOLDERS: [&str; 4] = [
    "Documents",
    "Downloads",
    "android_storage/Documents",
    "android_storage/Download",
];

#[must_use]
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
        for path in [
            "Documents/a.docx",
            "Downloads/mail_attachments/a.docx",
            "android_storage/Documents/a.docx",
            "android_storage/Download/a.docx",
        ] {
            assert!(reached(&format!("/home/defaultuser/{path}")), "{path}");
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
        let desktop = include_str!("../../../harbour-alcedo.desktop");
        assert!(desktop.contains("\nPermissions=Documents;Downloads;RemovableMedia\n"));
    }

    #[test]
    fn other_apps_reach_alcedo_under_the_name_the_sandbox_grants() {
        let desktop = include_str!("../../../harbour-alcedo.desktop");
        let value = |key: &str| {
            desktop
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        };
        assert_eq!(value("X-DBusActivatable"), Some("true"));
        assert_eq!(value("Exec"), Some("harbour-alcedo"));
        assert_eq!(value("ExecDBus"), Some("harbour-alcedo -prestart"));
        assert_eq!(value("X-Share-Methods"), Some("files"));
        assert!(desktop.contains("\n[X-Share Method files]\n"));
        let organization = value("OrganizationName").unwrap_or_default();
        let application = value("ApplicationName").unwrap_or_default();
        let name = format!("{organization}.{application}");
        let path = name.replace('.', "/");
        let service = include_str!("../../../qml/AppService.qml");
        assert!(service.contains(&format!("\n    service: \"{name}\"\n")));
        assert!(service.contains(&format!("\n    path: \"/{path}\"\n")));
        assert_eq!(value("X-Maemo-Service"), Some(name.as_str()));
        assert_eq!(value("X-Maemo-Object-Path"), Some(&*format!("/{path}")));
        assert_eq!(value("X-Maemo-Method"), Some(&*format!("{name}.openFiles")));
    }
}
