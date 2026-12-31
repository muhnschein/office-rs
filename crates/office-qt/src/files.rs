// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::recent;
use cpp::cpp;
use office_core::names::{self, NameProblem};
use office_core::{DocumentKind, Format};
use office_engine::{create_blank, start_owed_work, SaveProblem};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QPointer, QSingletonInit};
use std::path::{Path, PathBuf};

cpp! {{
    #include <QtCore/QFile>
    #include <QtCore/QFileInfo>
    #include <sys/vfs.h>
}}

#[derive(QObject, Default)]
pub struct Files {
    base: qt_base_class!(trait QObject),
    extensionOf: qt_method!(fn(&self, kind: QString) -> QString),
    folderOf: qt_method!(fn(&self, path: QString) -> QString),
    folderProblem: qt_method!(fn(&self, folder: QString) -> QString),
    freeName: qt_method!(fn(&self, folder: QString, wanted: QString, extension: QString) -> QString),
    problem: qt_method!(fn(&self, folder: QString, name: QString, extension: QString) -> QString),
    pathOf: qt_method!(fn(&self, folder: QString, name: QString, extension: QString) -> QString),
    create: qt_method!(fn(&self, path: QString, locale: QString)),
    created: qt_signal!(path: QString, problem: QString),
}

#[allow(clippy::unused_self)]
impl Files {
    fn extensionOf(&self, kind: QString) -> QString {
        let kind = kind.to_string();
        let known = DocumentKind::ALL.into_iter().find(|known| known.name() == kind);
        known.map_or("", |known| known.of_new_files().extension()).into()
    }

    fn folderOf(&self, path: QString) -> QString {
        let path = path.to_string();
        let folder = Path::new(&path).parent().map(Path::to_string_lossy);
        let folder = QString::from(folder.unwrap_or_default().as_ref());
        if folder_problem(&folder).is_empty() {
            folder
        } else {
            QString::default()
        }
    }

    fn folderProblem(&self, folder: QString) -> QString {
        folder_problem(&folder).into()
    }

    fn freeName(&self, folder: QString, wanted: QString, extension: QString) -> QString {
        let folder = PathBuf::from(folder.to_string());
        names::free_name(&folder, &wanted.to_string(), &extension.to_string(), has_draft).into()
    }

    fn problem(&self, folder: QString, name: QString, extension: QString) -> QString {
        let folder = PathBuf::from(folder.to_string());
        names::new_place(&folder, &name.to_string(), &extension.to_string(), has_draft)
            .err()
            .map_or("", NameProblem::name)
            .into()
    }

    fn pathOf(&self, folder: QString, name: QString, extension: QString) -> QString {
        let name = names::file_name(&name.to_string(), &extension.to_string());
        let path = PathBuf::from(folder.to_string()).join(name);
        path.to_string_lossy().as_ref().into()
    }

    fn create(&self, path: QString, locale: QString) {
        let shown = QPointer::from(self);
        let tell = queued_callback(move |(path, made): (String, Result<(), SaveProblem>)| {
            if let Some(files) = shown.as_pinned() {
                let problem = made.err().map_or("", |problem| problem.name());
                files.borrow().created(path.into(), problem.into());
            }
        });
        let (path, locale) = (path.to_string(), locale.to_string());
        let refused = path.clone();
        let work = {
            let tell = tell.clone();
            move || {
                let format = Format::of_file_name(&path);
                let mut kinds = DocumentKind::ALL.into_iter();
                let kind = kinds.find(|kind| Some(kind.of_new_files()) == format);
                let made = kind
                    .ok_or(SaveProblem::Name)
                    .and_then(|kind| create_blank(Path::new(&path), kind, &locale));
                tell((path, made));
            }
        };
        if start_owed_work("new file", work).is_err() {
            tell((refused, Err(SaveProblem::Memory)));
        }
    }
}

fn has_draft(path: &Path) -> bool {
    recent::is_unsaved(&path.to_string_lossy())
}

fn folder_problem(folder: &QString) -> &'static str {
    // SAFETY: the call only reads the borrowed `folder`.
    let writable = cpp!(unsafe [folder as "const QString *"] -> bool as "bool" {
        return QFileInfo(*folder).isWritable();
    });
    // SAFETY: the call only reads the borrowed `folder` and fills a struct of its own.
    let goes_with_the_app = cpp!(unsafe [folder as "const QString *"] -> bool as "bool" {
        const long tmpfs = 0x01021994;
        struct statfs about;
        return statfs(QFile::encodeName(*folder).constData(), &about) == 0 && about.f_type == tmpfs;
    });
    match (writable, goes_with_the_app) {
        (false, _) => "read-only",
        (true, true) => "passing",
        (true, false) => "",
    }
}

impl QSingletonInit for Files {
    fn init(&mut self) {}
}
