// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::heap;
use office_core::drafts::{self, Draft};
use office_core::recent::{
    data_folder, Difference, Folders, Found, Presence, RecentFile, RecentFiles, Spot, Stamp,
};
use office_core::requests::Requests;
use office_core::DocumentKind;
use office_engine::{Raster, STACK_BYTES};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QByteArray, QModelIndex, QPointer, QSingletonInit, USER_ROLE};
use qttypes::{QVariantList, QVariantMap};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const ROLES: [&str; 13] = [
    "path", "fileName", "kind", "seen", "place", "page", "pages", "presence", "picture", "selected",
    "unsaved", "folders", "onCard",
];

const PICTURE_BYTES: i64 = 64 * 1024 * 1024;

pub type Paint = Box<dyn FnOnce() -> Raster + Send>;

thread_local! {
    static PICTURES: RefCell<Requests<Paint>> = RefCell::default();
    static FILES: RefCell<Option<RecentFiles>> = const { RefCell::new(None) };
    static SHOWN: RefCell<QPointer<Recent>> = RefCell::default();
}

fn folder() -> Option<PathBuf> {
    let variable = |name| std::env::var_os(name).map(PathBuf::from);
    data_folder(variable("XDG_DATA_HOME"), variable("HOME"))
}

fn folders(path: &str) -> Folders {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    Folders::of(Path::new(path), home.as_deref())
}

pub fn wait_for_the_app_before(within: Duration) -> Option<File> {
    drafts::wait_for_the_app_before(&folder()?, within)
}

fn with_files<T>(work: impl FnOnce(&mut RecentFiles) -> T) -> T {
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

pub fn is_unsaved(path: &str) -> bool {
    with_files(|files| files.is_unsaved(path))
}

pub fn draft_place(path: &str) -> Option<Draft> {
    with_files(|files| files.draft_place(path))
}

pub fn note_draft(path: &str, draft: &Draft) {
    if with_files(|files| files.note_draft(path, draft)) {
        show_soon();
    }
}

pub fn name_place(path: &str, name: String) {
    with_files(|files| files.name_place(path, name));
    show_soon();
}

pub fn renew(path: &str, stamp: Option<Stamp>) {
    with_files(|files| files.renew(path, stamp));
    queued_callback(|path: String| {
        shown(|model| {
            model.found.remove(&path);
        });
    })(path.to_owned());
    show_soon();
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

pub fn take_picture(path: String, paint: Paint) {
    PICTURES.with(|pictures| pictures.borrow_mut().ask(path, paint));
    start_picture();
}

#[cfg(test)]
pub fn picture_under_way() -> Option<String> {
    PICTURES.with(|pictures| pictures.borrow_mut().finished())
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
        let arranged = with_files(|files| Arranged::from(&*files));
        shown(|model| model.show(arranged));
    })(());
}

#[derive(Default)]
struct Arranged {
    files: Vec<RecentFile>,
    unsaved: HashSet<String>,
    above: usize,
}

impl From<&RecentFiles> for Arranged {
    fn from(recent: &RecentFiles) -> Self {
        let is_unsaved = |file: &RecentFile| recent.is_unsaved(&file.path);
        let mut files = recent.files().to_vec();
        if let Some(others) = files.get_mut(1..) {
            others.sort_by_key(|file| !is_unsaved(file));
        }
        let unsaved = files.iter().filter(|file| is_unsaved(file));
        let below = files.iter().skip(1).filter(|file| is_unsaved(file)).count();
        Self {
            above: files.len().min(1).saturating_add(below),
            unsaved: unsaved.map(|file| file.path.clone()).collect(),
            files,
        }
    }
}

impl Arranged {
    fn grid(&self) -> &[RecentFile] {
        self.files.get(self.above..).unwrap_or_default()
    }

    fn difference(&self, new: &Self) -> Difference {
        let is_first = |file: &RecentFile| self.files.first().is_some_and(|top| top.path == file.path);
        if new.files.iter().skip(1).any(is_first) {
            return Difference::Other;
        }
        Difference::between(self.grid(), new.grid())
    }
}

#[derive(QObject, Default)]
pub struct Recent {
    base: qt_base_class!(trait QAbstractListModel),
    count: qt_property!(i32; NOTIFY changed),
    latest: qt_property!(QVariantMap; NOTIFY changed),
    unsaved: qt_property!(QVariantList; NOTIFY changed),
    selectedCount: qt_property!(i32; NOTIFY changed),
    selectedUnsaved: qt_property!(i32; NOTIFY changed),
    shareable: qt_property!(bool; NOTIFY changed),
    changed: qt_signal!(),
    checked: qt_signal!(),
    pathAt: qt_method!(fn(&self, place: i32) -> QString),
    selectedPaths: qt_method!(fn(&self) -> QVariantList),
    selectedUnsavedPaths: qt_method!(fn(&self) -> QVariantList),
    toggle: qt_method!(fn(&mut self, path: QString)),
    selectAll: qt_method!(fn(&mut self)),
    unselect: qt_method!(fn(&mut self)),
    forget: qt_method!(fn(&self, paths: QVariantList) -> bool),
    clear: qt_method!(fn(&self) -> bool),
    discard: qt_method!(fn(&self, paths: QVariantList) -> bool),
    check: qt_method!(fn(&mut self)),
    arranged: Arranged,
    selected: Vec<String>,
    found: HashMap<String, Found>,
    checking: bool,
}

impl Recent {
    fn model(&mut self) -> &mut dyn QAbstractListModel {
        self
    }

    fn show(&mut self, new: Arranged) {
        match self.arranged.difference(&new) {
            Difference::Removed(rows) => {
                for row in rows.into_iter().rev() {
                    self.model().begin_remove_rows(whole(row), whole(row));
                    let place = row.saturating_add(self.arranged.above);
                    self.arranged.files.remove(place);
                    self.model().end_remove_rows();
                }
                self.arranged = new;
            }
            Difference::Other => {
                self.model().begin_reset_model();
                self.arranged = new;
                self.model().end_reset_model();
            }
        }
        let files = &self.arranged.files;
        self.selected
            .retain(|path| files.iter().any(|file| file.path == *path));
        self.tell_changed();
    }

    fn tell_changed(&mut self) {
        let files = &self.arranged.files;
        let map =
            |file: &RecentFile| -> QVariantMap { ROLES.map(|role| (role, self.value(file, role))).into() };
        let latest = files.first().map_or_else(QVariantMap::default, map);
        let below = files.iter().take(self.arranged.above).skip(1);
        let unsaved = below.map(|file| QVariant::from(map(file))).collect();
        let mut selected = files.iter().filter(|file| self.is_selected(file));
        let shareable =
            !self.selected.is_empty() && selected.all(|file| self.presence(file) == Presence::Here);
        let selected_unsaved = self.selected.iter().filter(|path| self.is_unsaved(path)).count();
        self.count = whole(files.len());
        self.latest = latest;
        self.unsaved = unsaved;
        self.selectedCount = whole(self.selected.len());
        self.selectedUnsaved = whole(selected_unsaved);
        self.shareable = shareable;
        if let Some(last) = self.arranged.grid().len().checked_sub(1) {
            let ends = (self.model().row_index(0), self.model().row_index(whole(last)));
            self.model().data_changed(ends.0, ends.1);
        }
        self.changed();
    }

    fn is_unsaved(&self, path: &str) -> bool {
        self.arranged.unsaved.contains(path)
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
            "seen" => Duration::from_secs(file.seen).as_secs_f64().into(),
            "place" => text(&file.spot.name),
            "page" => whole(file.spot.page).into(),
            "pages" => whole(file.spot.pages).into(),
            "presence" => text(self.presence(file).name()),
            "picture" => {
                let same = self.presence(file) != Presence::Changed || self.is_unsaved(&file.path);
                let picture = with_files(|files| files.picture(file)).filter(|_| same);
                text(&picture.map_or_else(String::new, |path| format!("file://{}", path.display())))
            }
            "unsaved" => self.is_unsaved(&file.path).into(),
            "folders" => {
                let names = folders(&file.path).names.into_iter();
                let names: QVariantList = names.map(|name| QVariant::from(QString::from(name))).collect();
                names.into()
            }
            "onCard" => folders(&file.path).on_card.into(),
            _ => self.is_selected(file).into(),
        }
    }

    fn pathAt(&self, place: i32) -> QString {
        let file = usize::try_from(place)
            .ok()
            .and_then(|at| self.arranged.files.get(at));
        file.map_or_else(QString::default, |file| file.path.as_str().into())
    }

    fn selectedPaths(&self) -> QVariantList {
        self.selected_files(|_| true)
    }

    fn selectedUnsavedPaths(&self) -> QVariantList {
        self.selected_files(|path| self.is_unsaved(path))
    }

    fn selected_files(&self, wanted: impl Fn(&str) -> bool) -> QVariantList {
        let files = self.arranged.files.iter();
        files
            .filter(|file| self.is_selected(file) && wanted(&file.path))
            .map(|file| QVariant::from(QString::from(file.path.as_str())))
            .collect()
    }

    fn toggle(&mut self, path: QString) {
        let path = path.to_string();
        if let Some(at) = self.selected.iter().position(|other| *other == path) {
            self.selected.remove(at);
        } else if self.arranged.files.iter().any(|file| file.path == path) {
            self.selected.push(path);
        }
        self.tell_changed();
    }

    fn selectAll(&mut self) {
        self.selected = self.arranged.files.iter().map(|file| file.path.clone()).collect();
        self.tell_changed();
    }

    fn unselect(&mut self) {
        self.selected.clear();
        self.tell_changed();
    }

    #[allow(clippy::unused_self)]
    fn forget(&self, paths: QVariantList) -> bool {
        let paths = texts(paths);
        cancel_pictures(&paths);
        let done = with_files(|files| files.forget(&paths));
        show_soon();
        done
    }

    #[allow(clippy::unused_self)]
    fn discard(&self, paths: QVariantList) -> bool {
        let paths = texts(paths);
        cancel_pictures(&paths);
        let discard =
            |files: &mut RecentFiles| paths.iter().filter(|path| !files.discard_draft(path)).count();
        let left = with_files(discard);
        show_soon();
        left == 0
    }

    fn clear(&self) -> bool {
        PICTURES.with(|pictures| pictures.borrow_mut().cancel(|path| !self.is_unsaved(path)));
        let done = with_files(RecentFiles::clear);
        show_soon();
        done
    }

    fn check(&mut self) {
        if self.checking || self.arranged.files.is_empty() {
            return;
        }
        let paths: Vec<String> = self.arranged.files.iter().map(|file| file.path.clone()).collect();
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

fn texts(list: QVariantList) -> Vec<String> {
    list.into_iter()
        .map(|text| text.to_qstring().to_string())
        .collect()
}

fn cancel_pictures(paths: &[String]) {
    PICTURES.with(|pictures| {
        pictures
            .borrow_mut()
            .cancel(|path| paths.iter().any(|gone| gone == path));
    });
}

fn whole(number: usize) -> i32 {
    i32::try_from(number).unwrap_or(i32::MAX)
}

impl QSingletonInit for Recent {
    fn init(&mut self) {
        SHOWN.with(|shown| *shown.borrow_mut() = QPointer::from(&*self));
        self.arranged = with_files(|files| Arranged::from(&*files));
        self.tell_changed();
    }
}

impl QAbstractListModel for Recent {
    fn row_count(&self) -> i32 {
        whole(self.arranged.grid().len())
    }

    fn data(&self, index: QModelIndex, role: i32) -> QVariant {
        let row = usize::try_from(index.row()).ok();
        let role = role
            .checked_sub(USER_ROLE)
            .and_then(|at| usize::try_from(at).ok());
        let file = row.and_then(|row| self.arranged.grid().get(row));
        match (file, role.and_then(|at| ROLES.get(at))) {
            (Some(file), Some(role)) => self.value(file, role),
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> HashMap<i32, QByteArray> {
        (USER_ROLE..).zip(ROLES.map(QByteArray::from)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Arranged, Difference, RecentFile};

    fn arranged(above: &str, below: &str) -> Arranged {
        let file = |path: char| RecentFile {
            path: path.to_string(),
            ..RecentFile::default()
        };
        Arranged {
            files: above.chars().chain(below.chars()).map(file).collect(),
            above: above.len(),
            ..Arranged::default()
        }
    }

    #[test]
    fn a_file_opened_from_the_list_starts_it_anew() {
        let removed = |rows: &[usize]| Difference::Removed(rows.to_vec());
        for (old, new, wanted) in [
            (("a", "bcd"), ("ca", "bd"), Difference::Other),
            (("ab", "cd"), ("ba", "cd"), Difference::Other),
            (("a", "bcd"), ("c", "abd"), Difference::Other),
            (("a", "bcd"), ("a", "bcd"), removed(&[])),
            (("a", "bcd"), ("a", "bd"), removed(&[1])),
            (("a", "bcd"), ("b", "cd"), removed(&[0])),
        ] {
            let found = arranged(old.0, old.1).difference(&arranged(new.0, new.1));
            assert_eq!(found, wanted, "{old:?} {new:?}");
        }
    }
}
