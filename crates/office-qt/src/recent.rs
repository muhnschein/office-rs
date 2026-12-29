// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::recent::{data_folder, Difference, Presence, RecentFile, RecentFiles, Spot};
use office_core::DocumentKind;
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QByteArray, QModelIndex, QPointer, QSingletonInit, USER_ROLE};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const ROLES: [&str; 8] = [
    "path", "fileName", "kind", "seen", "place", "page", "pages", "presence",
];

thread_local! {
    static FILES: RefCell<Option<RecentFiles>> = const { RefCell::new(None) };
    static SHOWN: RefCell<QPointer<Recent>> = RefCell::default();
}

fn with_files<T>(work: impl FnOnce(&mut RecentFiles) -> T) -> T {
    let folder = || {
        let variable = |name| std::env::var_os(name).map(PathBuf::from);
        data_folder(variable("XDG_DATA_HOME"), variable("HOME"))
    };
    FILES.with(|files| {
        work(
            files
                .borrow_mut()
                .get_or_insert_with(|| RecentFiles::load(folder())),
        )
    })
}

fn shown(work: impl FnOnce(&mut Recent)) {
    let model = SHOWN.with(|shown| shown.borrow().clone());
    if let Some(model) = model.as_pinned() {
        work(&mut model.borrow_mut());
    }
}

pub fn find(path: &str) -> Option<Spot> {
    with_files(|files| files.find(path).map(|file| file.spot.clone()))
}

pub fn remember(path: String, spot: Spot) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let seen = now.map_or(0, |since| since.as_secs());
    with_files(|files| files.remember(RecentFile { path, seen, spot }));
    show_soon();
}

fn show_soon() {
    queued_callback(|()| {
        let files = with_files(|files| files.files().to_vec());
        shown(|model| model.show(files));
    })(());
}

#[derive(QObject, Default)]
pub struct Recent {
    base: qt_base_class!(trait QAbstractListModel),
    forget: qt_method!(fn(&self, path: QString)),
    clear: qt_method!(fn(&self)),
    check: qt_method!(fn(&mut self)),
    files: Vec<RecentFile>,
    presences: HashMap<String, Presence>,
    checking: bool,
}

impl Recent {
    fn model(&mut self) -> &mut dyn QAbstractListModel {
        self
    }

    fn show(&mut self, files: Vec<RecentFile>) {
        match Difference::between(&self.files, &files) {
            Difference::Removed(at) => {
                let row = whole(at);
                self.model().begin_remove_rows(row, row);
                self.files = files;
                self.model().end_remove_rows();
            }
            Difference::Updated => {
                self.files = files;
                self.tell_changed();
            }
            Difference::Other => {
                self.model().begin_reset_model();
                self.files = files;
                self.model().end_reset_model();
            }
        }
    }

    fn tell_changed(&mut self) {
        if let Some(last) = self.files.len().checked_sub(1) {
            let ends = (self.model().row_index(0), self.model().row_index(whole(last)));
            self.model().data_changed(ends.0, ends.1);
        }
    }

    fn forget(&self, path: QString) {
        with_files(|files| files.forget(&path.to_string()));
        show_soon();
    }

    fn clear(&self) {
        with_files(RecentFiles::clear);
        show_soon();
    }

    fn check(&mut self) {
        if self.checking || self.files.is_empty() {
            return;
        }
        let paths: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let tell = queued_callback(|found| shown(|model| model.mark(found)));
        let look = move || {
            let look = |path: String| (Presence::of(Path::new(&path)), path);
            tell(paths.into_iter().map(look).collect());
        };
        let started = std::thread::Builder::new().name("recent".to_owned()).spawn(look);
        self.checking = started.is_ok();
    }

    fn mark(&mut self, found: Vec<(Presence, String)>) {
        self.checking = false;
        let presences = found
            .into_iter()
            .map(|(presence, path)| (path, presence))
            .collect();
        if presences != self.presences {
            self.presences = presences;
            self.tell_changed();
        }
    }
}

fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

impl QSingletonInit for Recent {
    fn init(&mut self) {
        SHOWN.with(|shown| *shown.borrow_mut() = QPointer::from(&*self));
        self.files = with_files(|files| files.files().to_vec());
    }
}

impl QAbstractListModel for Recent {
    fn row_count(&self) -> i32 {
        whole(self.files.len())
    }

    fn data(&self, index: QModelIndex, role: i32) -> QVariant {
        let file = usize::try_from(index.row())
            .ok()
            .and_then(|at| self.files.get(at));
        let role = usize::try_from(role - USER_ROLE)
            .ok()
            .and_then(|at| ROLES.get(at));
        let (Some(file), Some(role)) = (file, role) else {
            return QVariant::default();
        };
        let text = |text: &str| QString::from(text).into();
        match *role {
            "path" => text(&file.path),
            "fileName" => text(file.path.rsplit('/').next().unwrap_or_default()),
            "kind" => text(DocumentKind::of_file_name(&file.path).map_or("", DocumentKind::name)),
            "seen" => (file.seen as f64).into(),
            "place" => text(&file.spot.name),
            "page" => whole(file.spot.page).into(),
            "pages" => whole(file.spot.pages).into(),
            _ => text(self.presences.get(&file.path).copied().unwrap_or_default().name()),
        }
    }

    fn role_names(&self) -> HashMap<i32, QByteArray> {
        (USER_ROLE..).zip(ROLES.map(QByteArray::from)).collect()
    }
}
