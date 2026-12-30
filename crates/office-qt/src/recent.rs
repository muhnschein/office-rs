// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::heap;
use office_core::recent::{data_folder, Difference, Found, Presence, RecentFile, RecentFiles, Spot, Stamp};
use office_core::requests::Requests;
use office_core::DocumentKind;
use office_engine::{Raster, STACK_BYTES};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QByteArray, QModelIndex, QPointer, QSingletonInit, USER_ROLE};
use qttypes::{QVariantList, QVariantMap};
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const ROLES: [&str; 10] = [
    "path", "fileName", "kind", "seen", "place", "page", "pages", "presence", "picture", "selected",
];

const PICTURE_BYTES: i64 = 64 * 1024 * 1024;

type Paint = Box<dyn FnOnce() -> Raster + Send>;

thread_local! {
    static PICTURES: RefCell<Requests<Paint>> = RefCell::default();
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

pub fn remember(path: String, spot: Spot, stamp: Option<Stamp>) {
    let seen = now().as_secs();
    with_files(|files| {
        files.remember(RecentFile {
            path,
            seen,
            spot,
            picture: 0,
            stamp,
        });
    });
    show_soon();
}

pub fn take_picture(path: String, paint: impl FnOnce() -> Raster + Send + 'static) {
    PICTURES.with(|pictures| pictures.borrow_mut().ask(path, Box::new(paint)));
    start_picture();
}

fn start_picture() {
    let Some(paint) = PICTURES.with(|pictures| pictures.borrow_mut().start_next()) else {
        return;
    };
    let tell = queued_callback(keep_picture);
    let work = move || {
        heap::limit_drawing_thread();
        let room = heap::has_drawing_room(PICTURE_BYTES);
        let jpeg = catch_unwind(AssertUnwindSafe(|| room.then(paint)?.jpeg()));
        tell(jpeg.unwrap_or_default());
    };
    let started = std::thread::Builder::new()
        .name("picture".to_owned())
        .stack_size(STACK_BYTES)
        .spawn(work);
    if started.is_err() {
        keep_picture(None);
    }
}

fn keep_picture(jpeg: Option<Vec<u8>>) {
    let path = PICTURES.with(|pictures| pictures.borrow_mut().finished());
    if let (Some(path), Some(jpeg)) = (path, jpeg) {
        let number = u64::try_from(now().as_nanos()).unwrap_or(u64::MAX);
        if with_files(|files| files.put_picture(&path, number, &jpeg)) {
            show_soon();
        }
    }
    start_picture();
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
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
    count: qt_property!(i32; NOTIFY changed),
    latest: qt_property!(QVariantMap; NOTIFY changed),
    selectedCount: qt_property!(i32; NOTIFY changed),
    shareable: qt_property!(bool; NOTIFY changed),
    changed: qt_signal!(),
    checked: qt_signal!(),
    pathAt: qt_method!(fn(&self, place: i32) -> QString),
    selectedPaths: qt_method!(fn(&self) -> QVariantList),
    toggle: qt_method!(fn(&mut self, path: QString)),
    selectAll: qt_method!(fn(&mut self)),
    unselect: qt_method!(fn(&mut self)),
    forget: qt_method!(fn(&self, paths: QVariantList) -> bool),
    clear: qt_method!(fn(&self) -> bool),
    check: qt_method!(fn(&mut self)),
    files: Vec<RecentFile>,
    selected: Vec<String>,
    found: HashMap<String, Found>,
    checking: bool,
}

impl Recent {
    fn model(&mut self) -> &mut dyn QAbstractListModel {
        self
    }

    fn show(&mut self, files: Vec<RecentFile>) {
        match Difference::between(below_latest(&self.files), below_latest(&files)) {
            Difference::Removed(rows) => {
                for row in rows.into_iter().rev() {
                    self.model().begin_remove_rows(whole(row), whole(row));
                    self.files.remove(row + 1);
                    self.model().end_remove_rows();
                }
                self.files = files;
            }
            Difference::Other => {
                self.model().begin_reset_model();
                self.files = files;
                self.model().end_reset_model();
            }
        }
        let files = &self.files;
        self.selected
            .retain(|path| files.iter().any(|file| file.path == *path));
        self.tell_changed();
    }

    fn tell_changed(&mut self) {
        self.count = whole(self.files.len());
        self.latest = self.files.first().map_or_else(QVariantMap::default, |file| {
            ROLES.map(|role| (role, self.value(file, role))).into()
        });
        self.selectedCount = whole(self.selected.len());
        let mut selected = self.files.iter().filter(|file| self.is_selected(file));
        self.shareable =
            !self.selected.is_empty() && selected.all(|file| self.presence(file) == Presence::Here);
        if let Some(last) = below_latest(&self.files).len().checked_sub(1) {
            let ends = (self.model().row_index(0), self.model().row_index(whole(last)));
            self.model().data_changed(ends.0, ends.1);
        }
        self.changed();
    }

    fn presence(&self, file: &RecentFile) -> Presence {
        file.presence(&self.found.get(&file.path).copied().unwrap_or_default())
    }

    fn is_selected(&self, file: &RecentFile) -> bool {
        self.selected.contains(&file.path)
    }

    fn value(&self, file: &RecentFile, role: &str) -> QVariant {
        let text = |text: &str| QString::from(text).into();
        match role {
            "path" => text(&file.path),
            "fileName" => text(file.path.rsplit('/').next().unwrap_or_default()),
            "kind" => text(DocumentKind::of_file_name(&file.path).map_or("", DocumentKind::name)),
            "seen" => (file.seen as f64).into(),
            "place" => text(&file.spot.name),
            "page" => whole(file.spot.page).into(),
            "pages" => whole(file.spot.pages).into(),
            "presence" => text(self.presence(file).name()),
            "picture" => {
                let same = self.presence(file) != Presence::Changed;
                let picture = with_files(|files| files.picture(file)).filter(|_| same);
                text(&picture.map_or_else(String::new, |path| format!("file://{}", path.display())))
            }
            _ => self.is_selected(file).into(),
        }
    }

    fn pathAt(&self, place: i32) -> QString {
        let file = usize::try_from(place).ok().and_then(|at| self.files.get(at));
        file.map_or_else(QString::default, |file| file.path.as_str().into())
    }

    fn selectedPaths(&self) -> QVariantList {
        let paths = self.files.iter().filter(|file| self.is_selected(file));
        paths
            .map(|file| QVariant::from(QString::from(file.path.as_str())))
            .collect()
    }

    fn toggle(&mut self, path: QString) {
        let path = path.to_string();
        if let Some(at) = self.selected.iter().position(|other| *other == path) {
            self.selected.remove(at);
        } else if self.files.iter().any(|file| file.path == path) {
            self.selected.push(path);
        }
        self.tell_changed();
    }

    fn selectAll(&mut self) {
        self.selected = self.files.iter().map(|file| file.path.clone()).collect();
        self.tell_changed();
    }

    fn unselect(&mut self) {
        self.selected.clear();
        self.tell_changed();
    }

    fn forget(&self, paths: QVariantList) -> bool {
        let paths: Vec<String> = paths
            .into_iter()
            .map(|path| path.to_qstring().to_string())
            .collect();
        PICTURES.with(|pictures| {
            pictures
                .borrow_mut()
                .cancel(|path| paths.iter().any(|gone| gone == path))
        });
        let done = with_files(|files| files.forget(&paths));
        show_soon();
        done
    }

    fn clear(&self) -> bool {
        PICTURES.with(|pictures| pictures.borrow_mut().cancel(|_| true));
        let done = with_files(RecentFiles::clear);
        show_soon();
        done
    }

    fn check(&mut self) {
        if self.checking || self.files.is_empty() {
            return;
        }
        let paths: Vec<String> = self.files.iter().map(|file| file.path.clone()).collect();
        let tell = queued_callback(|found| shown(|model| model.mark(found)));
        let look = move || {
            let look = |path: String| (Found::at(Path::new(&path)), path);
            tell(paths.into_iter().map(look).collect());
        };
        let started = std::thread::Builder::new().name("recent".to_owned()).spawn(look);
        self.checking = started.is_ok();
    }

    fn mark(&mut self, found: Vec<(Found, String)>) {
        self.checking = false;
        let found = found.into_iter().map(|(found, path)| (path, found)).collect();
        if found != self.found {
            self.found = found;
            self.tell_changed();
        }
        self.checked();
    }
}

fn below_latest(files: &[RecentFile]) -> &[RecentFile] {
    files.get(1..).unwrap_or_default()
}

fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

impl QSingletonInit for Recent {
    fn init(&mut self) {
        SHOWN.with(|shown| *shown.borrow_mut() = QPointer::from(&*self));
        self.files = with_files(|files| files.files().to_vec());
        self.tell_changed();
    }
}

impl QAbstractListModel for Recent {
    fn row_count(&self) -> i32 {
        whole(below_latest(&self.files).len())
    }

    fn data(&self, index: QModelIndex, role: i32) -> QVariant {
        let row = usize::try_from(index.row()).ok();
        let role = usize::try_from(role - USER_ROLE).ok();
        let file = row.and_then(|row| below_latest(&self.files).get(row));
        match (file, role.and_then(|at| ROLES.get(at))) {
            (Some(file), Some(role)) => self.value(file, role),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> HashMap<i32, QByteArray> {
        (USER_ROLE..).zip(ROLES.map(QByteArray::from)).collect()
    }
}
