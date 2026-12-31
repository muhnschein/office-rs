// SPDX-License-Identifier: LGPL-2.1-or-later
use cpp::cpp;
use office_core::kind::known_extensions;
use office_core::reach::is_within_reach;
use office_core::{DocumentKind, Notices};
use qmetaobject::prelude::*;
use qmetaobject::{QSingletonInit, QStringList, QVariantList, QVariantMap};
use std::path::Path;

cpp! {{
    #include <QtCore/QString>
    #include <QtCore/QSysInfo>
    #include <QtCore/QUrl>
}}

#[derive(QObject, Default)]
pub struct App {
    base: qt_base_class!(trait QObject),
    version: qt_property!(QString; CONST),
    fileFilters: qt_property!(QStringList; CONST),
    kindOf: qt_method!(fn(&self, file_name: QString) -> QString),
    localPath: qt_method!(fn(&self, url: QString) -> QString),
    reaches: qt_method!(fn(&self, path: QString) -> bool),
    osName: qt_method!(fn(&self) -> QString),
    parts: qt_method!(fn(&self, notices: QString) -> QVariantList),
    partText: qt_method!(fn(&self, notices: QString, part: i32) -> QStringList),
}

#[allow(clippy::unused_self)]
impl App {
    fn kindOf(&self, file_name: QString) -> QString {
        DocumentKind::of_file_name(&file_name.to_string())
            .map_or("", DocumentKind::name)
            .into()
    }

    fn localPath(&self, url: QString) -> QString {
        // SAFETY: the call only reads `url` and returns a string of its own.
        cpp!(unsafe [url as "QString"] -> QString as "QString" {
            return url.startsWith('/') ? url : QUrl(url).toLocalFile();
        })
    }

    fn reaches(&self, path: QString) -> bool {
        std::env::var_os("HOME")
            .is_none_or(|home| is_within_reach(Path::new(&path.to_string()), Path::new(&home)))
    }

    fn osName(&self) -> QString {
        // SAFETY: the call takes nothing and returns a string of its own.
        cpp!(unsafe [] -> QString as "QString" { return QSysInfo::prettyProductName(); })
    }

    fn parts(&self, notices: QString) -> QVariantList {
        read_notices(&notices)
            .parts
            .into_iter()
            .map(|part| {
                let mut shown = QVariantMap::default();
                for (key, value) in [
                    ("name", part.name),
                    ("version", part.version),
                    ("licence", part.licence),
                    ("source", part.source),
                ] {
                    shown.insert(key.into(), QString::from(value).into());
                }
                QVariant::from(shown)
            })
            .collect()
    }

    fn partText(&self, notices: QString, part: i32) -> QStringList {
        let part = usize::try_from(part).unwrap_or(usize::MAX);
        read_notices(&notices)
            .paragraphs(part)
            .into_iter()
            .map(QString::from)
            .collect()
    }
}

fn read_notices(file: &QString) -> Notices {
    let file = file.to_string();
    let file = file.strip_prefix("file://").unwrap_or(&file);
    Notices::read(&std::fs::read_to_string(file).unwrap_or_default())
}

impl QSingletonInit for App {
    fn init(&mut self) {
        self.version = env!("CARGO_PKG_VERSION").into();
        self.fileFilters = known_extensions()
            .map(|extension| QString::from(format!("*.{extension}")))
            .collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_the_package_version() {
        let mut app = App::default();
        app.init();
        assert_eq!(app.version.to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn the_system_goes_by_its_full_name_and_version() {
        let release = std::fs::read_to_string("/etc/os-release").unwrap();
        let name = release
            .lines()
            .find_map(|line| line.strip_prefix("PRETTY_NAME="))
            .unwrap()
            .trim_matches('"');
        assert_eq!(App::default().osName().to_string(), name);
    }
}
