// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::{desk, heap};
use office_core::DocumentKind;
use office_engine::{Engine, Job, Line, News, Note, Place, Request, View};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QPointer};
use qttypes::{QVariantList, QVariantMap};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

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
    note: qt_property!(QString; NOTIFY changed),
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
        self.engine = Engine::open(
            request,
            queued_callback(move |news| let_go(deliver(number, news))),
        )
        .ok();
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
        self.status = READY.into();
        self.note = view.note.map_or("", Note::name).into();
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

fn whole<T>(number: T) -> i32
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

fn deliver(number: i32, news: News) -> Option<News> {
    let document = OPEN.with(|open| open.borrow().get(&number).cloned());
    match document.as_ref().and_then(QPointer::as_pinned) {
        Some(document) if document.borrow().status.to_string() != FAILED => {
            document.borrow_mut().hear(news);
            None
        }
        _ => Some(news),
    }
}

fn let_go<T: Send + 'static>(unwanted: Option<T>) {
    if let Some(unwanted) = unwanted {
        let name = "leftover".to_owned();
        thread::Builder::new()
            .name(name)
            .spawn(move || drop(unwanted))
            .ok();
    }
}

pub fn fail_all() {
    let open: Vec<QPointer<Document>> = OPEN.with(|open| open.borrow().values().cloned().collect());
    for document in open.iter().filter_map(QPointer::as_pinned) {
        document.borrow_mut().fail(OUT_OF_MEMORY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_engine::Failure;
    use qmetaobject::QObjectPinned;
    use std::sync::mpsc::{channel, Sender};
    use std::thread::ThreadId;

    struct Heavy(Sender<ThreadId>);

    impl Drop for Heavy {
        fn drop(&mut self) {
            self.0.send(thread::current().id()).unwrap();
        }
    }

    #[test]
    fn what_nobody_wants_is_freed_on_another_thread() {
        let (freed, on) = channel();
        let_go(Some(Heavy(freed)));
        assert_ne!(on.recv().unwrap(), thread::current().id());
    }

    #[test]
    fn news_for_a_document_that_is_gone_or_has_failed_comes_back() {
        assert!(deliver(-1, News::Failed(Failure::Damaged)).is_some());
        let document = RefCell::new(Document::default());
        let pinned = unsafe { QObjectPinned::new(&document) };
        pinned.get_or_create_cpp_object();
        OPEN.with(|open| open.borrow_mut().insert(-2, QPointer::from(&*document.borrow())));
        assert!(deliver(-2, News::Failed(Failure::Damaged)).is_none());
        assert_eq!(document.borrow().problem.to_string(), "damaged");
        assert!(deliver(-2, News::Failed(Failure::Empty)).is_some());
        assert_eq!(document.borrow().problem.to_string(), "damaged");
    }
}
