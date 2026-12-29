// SPDX-License-Identifier: LGPL-2.1-or-later
use cpp::cpp;
use office_core::reach::is_within_reach;
use office_core::DocumentKind;
use qmetaobject::prelude::*;
use qmetaobject::{QSingletonInit, QStringList};
use std::path::Path;

cpp! {{
    #include <QtCore/QString>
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
}

impl App {
    fn kindOf(&self, file_name: QString) -> QString {
        DocumentKind::of_file_name(&file_name.to_string())
            .map_or("", DocumentKind::name)
            .into()
    }

    fn localPath(&self, url: QString) -> QString {
        cpp!(unsafe [url as "QString"] -> QString as "QString" {
            return url.startsWith('/') ? url : QUrl(url).toLocalFile();
        })
    }

    fn reaches(&self, path: QString) -> bool {
        std::env::var_os("HOME")
            .is_none_or(|home| is_within_reach(Path::new(&path.to_string()), Path::new(&home)))
    }
}

impl QSingletonInit for App {
    fn init(&mut self) {
        self.version = env!("CARGO_PKG_VERSION").into();
        self.fileFilters = DocumentKind::ALL
            .iter()
            .map(|kind| QString::from(format!("*.{}", kind.extension())))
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
}
