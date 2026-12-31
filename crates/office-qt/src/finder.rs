// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::desk;
use crate::document::{index, maps, styled, whole};
use office_core::search::{beside, Query};
use office_engine::{Found, Hit, STACK_BYTES};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QPointer};
use qttypes::{QVariantList, QVariantMap};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use stop::Wanted;

thread_local! {
    static OPEN: RefCell<BTreeMap<i32, QPointer<Finder>>> = const { RefCell::new(BTreeMap::new()) };
}

#[derive(QObject, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Finder {
    base: qt_base_class!(trait QObject),
    number: qt_property!(i32; NOTIFY changed),
    changes: qt_property!(i32; NOTIFY changed),
    document: qt_property!(i32),
    revision: qt_property!(i32; WRITE setRevision),
    active: qt_property!(bool; NOTIFY changed),
    searching: qt_property!(bool; NOTIFY changed),
    fresh: qt_property!(bool; NOTIFY changed),
    count: qt_property!(i32; NOTIFY changed),
    more: qt_property!(bool; NOTIFY changed),
    at: qt_property!(i32; NOTIFY changed),
    hit: qt_property!(QVariantMap; NOTIFY changed),
    changed: qt_signal!(),
    chosen: qt_signal!(),
    search: qt_method!(fn(&mut self, word: QString, matchCase: bool, whole: bool, page: i32, x: f64, y: f64)),
    step: qt_method!(fn(&mut self, by: i32)),
    goOnFrom: qt_method!(fn(&mut self, page: i32, x: f64, y: f64)),
    end: qt_method!(fn(&mut self)),
    noteTexts: qt_method!(fn(&self) -> QVariantList),
    asked: u64,
    query: Query,
    from: Option<(usize, (f64, f64))>,
    left_at: Option<(usize, (f64, f64))>,
    wanted: Option<Wanted>,
    found: Arc<Found>,
    place: usize,
}

impl Finder {
    fn search(&mut self, word: QString, matchCase: bool, wholeWords: bool, page: i32, x: f64, y: f64) {
        self.query = Query {
            word: word.to_string(),
            match_case: matchCase,
            whole: wholeWords,
        };
        self.from = Some((index(page), (x, y)));
        self.left_at = None;
        self.active = true;
        self.ask();
    }

    fn setRevision(&mut self, revision: i32) {
        if self.revision == revision {
            return;
        }
        self.revision = revision;
        self.fresh = false;
        if self.active {
            self.ask();
        }
    }

    fn end(&mut self) {
        self.active = false;
        self.query = Query::default();
        self.ask();
    }

    fn ask(&mut self) {
        self.asked = self.asked.wrapping_add(1);
        self.wanted = None;
        let view = desk::view(self.document).filter(|_| !self.query.is_empty());
        self.searching = view.is_some();
        let Some(view) = view else {
            self.show(Found::default());
            return;
        };
        let wanted = Wanted::default();
        let watch = wanted.watch();
        self.wanted = Some(wanted);
        let (query, asked) = (self.query.clone(), (self.known(), self.asked));
        let tell = queued_callback(deliver);
        let work = move || {
            let search = AssertUnwindSafe(|| watch.run(|| view.search(&query)));
            if let Some(found) = catch_unwind(search).unwrap_or_else(|_| Some(Found::default())) {
                tell((asked, found));
            }
        };
        let thread = std::thread::Builder::new().name("search".to_owned());
        if thread.stack_size(STACK_BYTES).spawn(work).is_err() {
            self.show(Found::default());
        }
        self.changed();
    }

    fn known(&mut self) -> i32 {
        if self.number == 0 {
            self.number = desk::next_number();
            let me = QPointer::from(&*self);
            OPEN.with(|open| open.borrow_mut().insert(self.number, me));
        }
        self.number
    }

    fn show(&mut self, found: Found) {
        self.searching = false;
        self.fresh = true;
        self.count = whole(found.hits.len());
        self.more = found.more;
        let from = self.from.take();
        let last = found.hits.len().saturating_sub(1);
        self.place = from.map_or_else(|| self.place.min(last), |(page, at)| found.first_from(page, at));
        self.found = Arc::new(found);
        self.tell(from.is_some());
    }

    fn step(&mut self, by: i32) {
        if !self.fresh {
            return;
        }
        let count = self.found.hits.len();
        self.place = match self.left_at.take() {
            Some((page, at)) => {
                let next = self.found.first_from(page, at);
                if by > 0 {
                    next
                } else {
                    beside(next, by, count)
                }
            }
            None => beside(self.place, by, count),
        };
        self.tell(true);
    }

    fn goOnFrom(&mut self, page: i32, x: f64, y: f64) {
        self.left_at = Some((index(page), (x, y)));
    }

    fn tell(&mut self, is_chosen: bool) {
        let hit = self.found.hits.get(self.place);
        self.at = hit.map_or(0, |_| whole(self.place.saturating_add(1)));
        self.hit = hit.map_or_else(QVariantMap::default, |hit| self.shown(hit));
        let number = self.known();
        desk::publish_found(number, (Arc::clone(&self.found), self.place));
        self.changes = self.changes.wrapping_add(1);
        self.changed();
        if is_chosen && self.at > 0 {
            self.chosen();
        }
    }

    fn shown(&self, hit: &Hit) -> QVariantMap {
        let (paragraph, share) = self.found.way_into_note(hit).unwrap_or_default();
        QVariantMap::from([
            ("page", QVariant::from(whole(hit.page))),
            ("inNote", hit.in_note.is_some().into()),
            ("paragraph", whole(paragraph).into()),
            ("share", share.into()),
            ("areas", maps(&hit.areas).into()),
        ])
    }

    fn noteTexts(&self) -> QVariantList {
        let Some((paragraphs, hits)) = self.found.note_of(self.place) else {
            return QVariantList::default();
        };
        let (texts, _) = styled(paragraphs, &hits);
        texts
            .into_iter()
            .map(|text| QVariant::from(QString::from(text)))
            .collect()
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        OPEN.with(|open| open.borrow_mut().remove(&self.number));
        desk::withdraw_found(self.number);
    }
}

fn deliver(((number, asked), found): ((i32, u64), Found)) {
    let finder = OPEN.with(|open| open.borrow().get(&number).cloned());
    if let Some(finder) = finder.as_ref().and_then(QPointer::as_pinned) {
        let mut finder = finder.borrow_mut();
        if finder.asked == asked {
            finder.show(found);
        }
    }
}
