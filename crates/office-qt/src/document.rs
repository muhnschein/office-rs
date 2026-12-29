// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::{desk, heap};
use office_core::DocumentKind;
use office_engine::{Engine, Job, Line, News, Place, Request, Spot, View};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QPointer};
use qttypes::{QVariantList, QVariantMap};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const OPENING: &str = "opening";
const READY: &str = "ready";
const FAILED: &str = "failed";
const OUT_OF_MEMORY: &str = "memory";

thread_local! {
    static OPEN: RefCell<BTreeMap<i32, QPointer<Document>>> = const { RefCell::new(BTreeMap::new()) };
}

#[derive(QObject, Default)]
pub struct Document {
    base: qt_base_class!(trait QObject),
    path: qt_property!(QString; WRITE setPath NOTIFY changed),
    layoutWidth: qt_property!(f64; WRITE setLayoutWidth NOTIFY changed),
    number: qt_property!(i32; NOTIFY changed),
    kind: qt_property!(QString; NOTIFY changed),
    status: qt_property!(QString; NOTIFY changed),
    problem: qt_property!(QString; NOTIFY changed),
    revision: qt_property!(i32; NOTIFY changed),
    pageCount: qt_property!(i32; NOTIFY changed),
    firstPage: qt_property!(i32; NOTIFY changed),
    changed: qt_signal!(),
    pageWidth: qt_method!(fn(&self, page: i32) -> f64),
    pageHeight: qt_method!(fn(&self, page: i32) -> f64),
    pageName: qt_method!(fn(&self, page: i32) -> QString),
    columns: qt_method!(fn(&self, page: i32, from: f64, to: f64) -> QVariantList),
    rows: qt_method!(fn(&self, page: i32, from: f64, to: f64) -> QVariantList),
    place: qt_method!(fn(&self, page: i32, fromX: f64, fromY: f64, toX: f64, toY: f64) -> QVariantMap),
    hasNotes: qt_method!(fn(&self, page: i32) -> bool),
    notes: qt_method!(fn(&self, page: i32) -> QVariantList),
    showFrom: qt_method!(fn(&self, page: i32) -> QVariantList),
    mark: qt_method!(fn(&mut self, name: i32, page: i32, x: f64, y: f64)),
    marked: qt_method!(fn(&self, name: i32) -> QVariantMap),
    marks: BTreeMap<i32, Spot>,
    engine: Option<Engine>,
}

impl Document {
    fn setPath(&mut self, path: QString) {
        if self.engine.is_none() && self.status.to_string().is_empty() {
            self.path = path;
            self.open();
        }
    }

    fn setLayoutWidth(&mut self, width: f64) {
        if width == self.layoutWidth {
            return;
        }
        self.layoutWidth = width;
        match &self.engine {
            Some(engine) => {
                engine.send(Job::Width(width));
                self.changed();
            }
            None => self.open(),
        }
    }

    fn open(&mut self) {
        let path = self.path.to_string();
        let waiting = path.is_empty() || self.layoutWidth <= 0.0 || !self.status.to_string().is_empty();
        if waiting {
            self.changed();
            return;
        }
        let limits = desk::limits();
        self.number = desk::next_number();
        self.kind = DocumentKind::of_file_name(&path)
            .map_or("", DocumentKind::name)
            .into();
        if heap::is_exhausted() {
            self.fail(OUT_OF_MEMORY);
            return;
        }
        let number = self.number;
        OPEN.with(|open| open.borrow_mut().insert(number, QPointer::from(&*self)));
        let request = Request {
            path: PathBuf::from(path),
            width: self.layoutWidth,
            limits,
            on_start: heap::limit_this_thread,
        };
        self.status = OPENING.into();
        self.engine = Engine::open(request, queued_callback(move |news| deliver(number, news))).ok();
        if self.engine.is_none() {
            self.fail(OUT_OF_MEMORY);
        } else {
            self.changed();
        }
    }

    fn hear(&mut self, news: News) {
        match news {
            News::Shown(view) => self.show(view),
            News::Failed(failure) => self.fail(failure.name()),
            News::Changed(..) | News::Saved(_) => {}
        }
    }

    fn show(&mut self, view: Arc<View>) {
        if self.status.to_string() == FAILED {
            return;
        }
        self.status = READY.into();
        self.revision = whole(view.revision);
        self.pageCount = whole(view.page_count());
        self.firstPage = whole(view.first_page());
        desk::publish(self.number, view);
        self.changed();
    }

    fn fail(&mut self, problem: &str) {
        desk::withdraw(self.number);
        self.engine = None;
        self.status = FAILED.into();
        self.problem = problem.into();
        self.pageCount = 0;
        self.changed();
    }

    fn pageWidth(&self, page: i32) -> f64 {
        self.on_page(page, |view, page| view.page_size(page).0)
    }

    fn pageHeight(&self, page: i32) -> f64 {
        self.on_page(page, |view, page| view.page_size(page).1)
    }

    fn pageName(&self, page: i32) -> QString {
        self.on_page(page, |view, page| view.page_name(page).into())
    }

    fn columns(&self, page: i32, from: f64, to: f64) -> QVariantList {
        self.on_page(page, |view, page| lines(view.columns(page, from, to)))
    }

    fn rows(&self, page: i32, from: f64, to: f64) -> QVariantList {
        self.on_page(page, |view, page| lines(view.rows(page, from, to)))
    }

    fn place(&self, page: i32, fromX: f64, fromY: f64, toX: f64, toY: f64) -> QVariantMap {
        self.on_page(page, |view, page| {
            view.place(page, (fromX, fromY), (toX, toY))
                .map_or_else(QVariantMap::default, found)
        })
    }

    fn hasNotes(&self, page: i32) -> bool {
        self.on_page(page, |view, page| view.has_notes(page))
    }

    fn notes(&self, page: i32) -> QVariantList {
        self.on_page(page, |view, page| {
            view.notes(page).into_iter().map(QString::from).collect()
        })
    }

    fn showFrom(&self, page: i32) -> QVariantList {
        self.on_page(page, |view, page| {
            view.show_from(page).into_iter().map(whole).collect()
        })
    }

    fn mark(&mut self, name: i32, page: i32, x: f64, y: f64) {
        match self.on_page(page, |view, page| view.spot(page, x, y)) {
            Some(spot) => self.marks.insert(name, spot),
            None => self.marks.remove(&name),
        };
    }

    fn marked(&self, name: i32) -> QVariantMap {
        let find = |spot: &Spot| desk::view(self.number)?.point(spot);
        match self.marks.get(&name).and_then(find) {
            Some((x, y)) => QVariantMap::from([("x", QVariant::from(x)), ("y", y.into())]),
            None => QVariantMap::default(),
        }
    }

    fn on_page<T: Default>(&self, page: i32, ask: impl FnOnce(&View, usize) -> T) -> T {
        match (desk::view(self.number), usize::try_from(page)) {
            (Some(view), Ok(page)) => ask(&view, page),
            _ => T::default(),
        }
    }
}

impl Drop for Document {
    fn drop(&mut self) {
        desk::withdraw(self.number);
        let gone = OPEN.try_with(|open| open.borrow_mut().remove(&self.number));
        drop(gone);
    }
}

pub fn whole<T>(number: T) -> i32
where
    i32: TryFrom<T>,
{
    i32::try_from(number).unwrap_or(i32::MAX)
}

fn lines(lines: Vec<Line>) -> QVariantList {
    let line = |line: Line| -> QVariant {
        QVariantMap::from([
            ("name", QVariant::from(QString::from(line.name))),
            ("start", line.start.into()),
            ("size", line.size.into()),
        ])
        .into()
    };
    lines.into_iter().map(line).collect()
}

fn found(place: Place) -> QVariantMap {
    let areas: QVariantList = place
        .areas
        .iter()
        .map(|area| {
            QVariant::from(QVariantMap::from([
                ("x", QVariant::from(area.x)),
                ("y", area.y.into()),
                ("width", area.width.into()),
                ("height", area.height.into()),
            ]))
        })
        .collect();
    QVariantMap::from([
        ("name", QVariant::from(QString::from(place.name))),
        ("text", QString::from(place.text).into()),
        ("input", QString::from(place.input).into()),
        ("areas", areas.into()),
        ("turned", place.turned.into()),
    ])
}

fn deliver(number: i32, news: News) {
    let document = OPEN.with(|open| open.borrow().get(&number).cloned());
    if let Some(document) = document.as_ref().and_then(QPointer::as_pinned) {
        document.borrow_mut().hear(news);
    }
}

pub fn fail_all() {
    let open: Vec<QPointer<Document>> = OPEN.with(|open| open.borrow().values().cloned().collect());
    for document in open.iter().filter_map(QPointer::as_pinned) {
        document.borrow_mut().fail(OUT_OF_MEMORY);
    }
}
