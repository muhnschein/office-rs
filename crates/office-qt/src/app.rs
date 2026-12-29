// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::kind::known_extensions;
use office_core::DocumentKind;
use qmetaobject::prelude::*;
use qmetaobject::{QSingletonInit, QStringList};

#[derive(QObject, Default)]
pub struct App {
    base: qt_base_class!(trait QObject),
    version: qt_property!(QString; CONST),
    fileFilters: qt_property!(QStringList; CONST),
    kindOf: qt_method!(fn(&self, file_name: QString) -> QString),
}

impl App {
    fn kindOf(&self, file_name: QString) -> QString {
        DocumentKind::of_file_name(&file_name.to_string())
            .map_or("", DocumentKind::name)
            .into()
    }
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
}
