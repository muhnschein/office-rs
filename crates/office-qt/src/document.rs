// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::useless_transmute)]
mod finding;
pub use finding::styled;
mod saving;

use crate::heap::{self, Exhausted};
use crate::{desk, locale, recent, slide, text};
use office_core::drafts::Draft;
use office_core::recent::{Spot as Reading, Stamp};
use office_core::tiles::Area;
use office_core::typing::{Input, Step, Typing};
use office_core::DocumentKind;
use office_engine::{
    Accepted, Block, Change, Drafting, Engine, Job, Line, Mark, News, Note, Place, PrintedPages, Question,
    Refusal, Request, Spot, TextStep, View, Writing,
};
use qmetaobject::prelude::*;
use qmetaobject::{queued_callback, QPointer};
use qttypes::{QVariantList, QVariantMap};
use std::cell::{Cell, Ref, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const OPENING: &str = "opening";
const READY: &str = "ready";
const FAILED: &str = "failed";
const OUT_OF_MEMORY: &str = "memory";
const CHANGES_LOST: &str = "lost";
const CHANGES_KEPT: &str = "kept";
const DRAFT_PAUSE: Duration = Duration::from_secs(1);

thread_local! {
    static OPEN: RefCell<BTreeMap<i32, QPointer<Document>>> = const { RefCell::new(BTreeMap::new()) };
}

#[derive(QObject, Default)]
pub struct Document {
    base: qt_base_class!(trait QObject),
    path: qt_property!(QString; WRITE setPath NOTIFY changed),
    layoutWidth: qt_property!(f64; WRITE setLayoutWidth NOTIFY changed),
    headroom: qt_property!(f64; NOTIFY headroomChanged),
    headroomChanged: qt_signal!(),
    number: qt_property!(i32; NOTIFY changed),
    kind: qt_property!(QString; NOTIFY changed),
    status: qt_property!(QString; NOTIFY changed),
    problem: qt_property!(QString; NOTIFY changed),
    note: qt_property!(QString; NOTIFY changed),
    revision: qt_property!(i32; NOTIFY changed),
    pageCount: qt_property!(i32; NOTIFY changed),
    firstPage: qt_property!(i32; NOTIFY changed),
    printedPages: qt_property!(i32; NOTIFY counted),
    changed: qt_signal!(),
    counted: qt_signal!(),
    undrawn: qt_signal!(),
    lastStep: qt_property!(i32; NOTIFY stepped),
    canUndo: qt_property!(bool; NOTIFY stepped),
    canRedo: qt_property!(bool; NOTIFY stepped),
    writing: qt_property!(bool; NOTIFY stepped),
    selecting: qt_property!(bool; NOTIFY stepped),
    moving: qt_property!(bool; READ isMoving NOTIFY stepped),
    caret: qt_property!(QVariantMap; NOTIFY stepped),
    start: qt_property!(QVariantMap; NOTIFY stepped),
    end: qt_property!(QVariantMap; NOTIFY stepped),
    composed: qt_property!(QVariantList; NOTIFY stepped),
    look: qt_property!(QVariantMap; NOTIFY stepped),
    slide: qt_property!(QVariantMap; NOTIFY stepped),
    touchedPage: qt_property!(i32),
    stepped: qt_signal!(),
    lostWord: qt_signal!(),
    working: qt_property!(bool; READ isWorking NOTIFY workingChanged),
    workingChanged: qt_signal!(),
    answered: qt_signal!(step: i32, problem: QString),
    undo: qt_method!(fn(&self) -> i32),
    redo: qt_method!(fn(&self) -> i32),
    changeCell: qt_method!(fn(&self, page: i32, cell: QString, input: QString) -> i32),
    lendCell: qt_method!(fn(&self, page: i32, cell: QString, input: QString) -> i32),
    takeBack: qt_method!(fn(&self) -> i32),
    tap: qt_method!(fn(&self, x: f64, y: f64)),
    holdWord: qt_method!(fn(&self, x: f64, y: f64)),
    stretch: qt_method!(fn(&self, x: f64, y: f64)),
    grab: qt_method!(fn(&self, end: bool)),
    drag: qt_method!(fn(&self, x: f64, y: f64)),
    letGo: qt_method!(fn(&self)),
    paste: qt_method!(fn(&self, text: QString)),
    copy: qt_method!(fn(&self) -> QString),
    cut: qt_method!(fn(&self) -> QString),
    format: qt_method!(fn(&self, name: QString, value: QString)),
    changeSlide: qt_method!(fn(&self, name: QString, value: QString)),
    marks: qt_method!(fn(&self, from: f64, to: f64) -> QVariantList),
    selectedText: qt_method!(fn(&self) -> QString),
    styles: qt_method!(fn(&self) -> QVariantList),
    unsaved: qt_property!(bool; READ isUnsaved NOTIFY savingChanged),
    saving: qt_property!(bool; NOTIFY savingChanged),
    savingChanged: qt_signal!(),
    saved: qt_signal!(problem: QString, lost: QVariantList),
    save: qt_method!(fn(&mut self)),
    saveOver: qt_method!(fn(&mut self)),
    changeArea: qt_method!(fn(&self, page: i32, area: QString, tool: QString, value: QString) -> i32),
    changeSheets: qt_method!(fn(&self, page: i32, tool: QString, value: QString) -> i32),
    sheetNameProblem: qt_method!(fn(&self, page: i32, name: QString) -> QString),
    pageId: qt_method!(fn(&self, page: i32) -> QString),
    askResult: qt_method!(fn(&self, page: i32, cell: QString, input: QString) -> i32),
    told: qt_signal!(question: i32, answer: QString),
    cellsCopied: qt_signal!(step: i32, text: QString),
    block: qt_method!(fn(&self, page: i32, from: QString, to: QString) -> QVariantMap),
    sum: qt_method!(fn(&self, page: i32, area: QString) -> QString),
    beside: qt_method!(fn(&self, page: i32, cell: QString, down: i32, right: i32) -> QString),
    keepsText: qt_method!(fn(&self, page: i32, cell: QString) -> bool),
    isFixed: qt_method!(fn(&self) -> bool),
    isLocked: qt_method!(fn(&self, page: i32, cell: QString) -> bool),
    decimalMark: qt_method!(fn(&self) -> QString),
    saveCopy: qt_method!(fn(&mut self, path: QString)),
    saveCopyOver: qt_method!(fn(&mut self, path: QString)),
    copied: qt_signal!(path: QString, problem: QString, lost: QVariantList),
    checkFile: qt_method!(fn(&mut self)),
    checking: qt_property!(bool; NOTIFY savingChanged),
    checked: qt_signal!(asRead: bool),
    rememberIn: qt_method!(fn(&self, path: QString, page: i32, x: f64, y: f64)),
    drafting: qt_property!(bool; NOTIFY savingChanged),
    drafted: qt_property!(bool; NOTIFY savingChanged),
    keepDraft: qt_method!(fn(&mut self)),
    outdated: qt_signal!(),
    undrafted: qt_signal!(),
    pageWidth: qt_method!(fn(&self, page: i32) -> f64),
    pageHeight: qt_method!(fn(&self, page: i32) -> f64),
    pageName: qt_method!(fn(&self, page: i32) -> QString),
    frozen: qt_method!(fn(&self, page: i32) -> QVariantMap),
    columns: qt_method!(fn(&self, page: i32, from: f64, to: f64) -> QVariantList),
    rows: qt_method!(fn(&self, page: i32, from: f64, to: f64) -> QVariantList),
    place: qt_method!(fn(&self, page: i32, fromX: f64, fromY: f64, toX: f64, toY: f64) -> QVariantMap),
    mark: qt_method!(fn(&mut self, name: i32, page: i32, x: f64, y: f64)),
    marked: qt_method!(fn(&self, name: i32) -> QVariantMap),
    target: qt_method!(fn(&mut self, name: i32, x: f64, y: f64, reach: f64) -> QVariantMap),
    bookmark: qt_method!(fn(&mut self, name: i32, bookmark: QString) -> bool),
    shownAt: qt_method!(fn(&self, name: i32) -> QVariantList),
    titles: qt_method!(fn(&self) -> QVariantList),
    titleAbove: qt_method!(fn(&self, name: i32) -> QString),
    replaced: qt_method!(fn(&self) -> bool),
    remember: qt_method!(fn(&self, page: i32, x: f64, y: f64)),
    picture: qt_method!(fn(&mut self, page: i32, x: f64, y: f64, width: f64)),
    recall: qt_method!(fn(&self) -> QVariantMap),
    countPages: qt_method!(fn(&self)),
    whereabouts: qt_method!(fn(&self, page: i32, x: f64, y: f64) -> QVariantMap),
    keep: qt_method!(fn(&mut self, page: i32, x: f64, y: f64)),
    kept: qt_method!(fn(&self) -> QVariantMap),
    hasNotes: qt_method!(fn(&self, page: i32) -> bool),
    isHidden: qt_method!(fn(&self, page: i32) -> bool),
    notes: qt_method!(fn(&self, page: i32) -> QVariantList),
    showFrom: qt_method!(fn(&self, page: i32) -> QVariantList),
    places: BTreeMap<i32, Mark>,
    engine: Option<Engine>,
    sent: Cell<u64>,
    done: Cell<u64>,
    worked: Cell<bool>,
    typing: RefCell<Typing<Change>>,
    edited: bool,
    saved_sheets: Vec<(u64, String)>,
    accepted: Accepted,
    held_save: bool,
    held_copy: Option<PathBuf>,
    held_draft: bool,
    drafts_asked: usize,
    held_picture: Option<(i32, f64, f64, f64)>,
    held_name: Option<String>,
    draft_failed: bool,
    told_undrafted: bool,
    draft: Option<Draft>,
    told_unsaved: Cell<bool>,
    asked: Cell<u64>,
    held: Option<Reading>,
    printed: Option<Arc<PrintedPages>>,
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
        if heap::exhausted() != Exhausted::default() {
            self.fail(OUT_OF_MEMORY);
            return;
        }
        let number = self.number;
        OPEN.with(|open| open.borrow_mut().insert(number, QPointer::from(&*self)));
        self.draft = recent::draft_place(&path);
        let request = Request {
            path: PathBuf::from(path),
            width: self.layoutWidth,
            limits,
            on_start: heap::limit_document_thread,
            heap_used: heap::used_bytes,
            drafting: self.draft.clone().map(|draft| Drafting {
                draft,
                pause: DRAFT_PAUSE,
            }),
            heap_taken_here: heap::taken_here,
            locale: locale::of_the_phone(),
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
            News::Resumed(steps) => self.resume(steps),
            News::Shown(view) => self.show(view),
            News::Failed(failure) => self.fail(failure.name()),
            News::Answered(step, answer) => self.settle(step, answer),
            News::Told(question, answer) => self.told(whole(question), answer.unwrap_or_default().into()),
            News::CellsCopied(step, text) => self.cellsCopied(whole(step), text.into()),
            News::Saved(outcome) => self.end_saving(outcome),
            News::Copied(path, outcome) => self.end_copying(&path, outcome),
            News::Checked { as_read } => self.end_checking(as_read),
            News::Drafted { kept, asked } => self.end_draft(kept, asked),
            News::Outdated => self.outdated(),
            News::Counted(pages) => self.count(Some(pages)),
        }
    }

    fn resume(&self, steps: Vec<Change>) {
        for change in steps {
            self.post(change);
        }
        self.tell_working();
    }

    fn count(&mut self, pages: Option<Arc<PrintedPages>>) {
        self.printedPages = whole(pages.as_ref().map_or(0, |pages| pages.count()));
        self.printed = pages;
        self.counted();
    }

    fn undo(&self) -> i32 {
        self.send(Change::Undo)
    }

    fn redo(&self) -> i32 {
        self.send(Change::Redo)
    }

    fn changeCell(&self, page: i32, cell: QString, input: QString) -> i32 {
        self.send(Change::Cell {
            page: index(page),
            cell: cell.to_string(),
            input: input.to_string(),
        })
    }

    fn lendCell(&self, page: i32, cell: QString, input: QString) -> i32 {
        self.send(Change::Lend {
            page: index(page),
            cell: cell.to_string(),
            input: input.to_string(),
        })
    }

    fn takeBack(&self) -> i32 {
        self.send(Change::TakeBack)
    }

    fn changeArea(&self, page: i32, area: QString, tool: QString, value: QString) -> i32 {
        self.send(Change::Area {
            page: index(page),
            area: area.to_string(),
            tool: tool.to_string(),
            value: value.to_string(),
        })
    }

    fn changeSheets(&self, page: i32, tool: QString, value: QString) -> i32 {
        self.send(Change::Sheets {
            page: index(page),
            tool: tool.to_string(),
            value: value.to_string(),
        })
    }

    fn askResult(&self, page: i32, cell: QString, input: QString) -> i32 {
        self.ask(Question {
            page: index(page),
            cell: cell.to_string(),
            input: input.to_string(),
        })
    }

    fn ask(&self, question: Question) -> i32 {
        let number = self.asked.get() + 1;
        let taken = self
            .engine
            .as_ref()
            .is_some_and(|engine| engine.ask(number, question));
        if !taken {
            return 0;
        }
        self.asked.set(number);
        whole(number)
    }

    fn tap(&self, x: f64, y: f64) {
        self.touch(x, y, TextStep::Caret);
    }

    fn holdWord(&self, x: f64, y: f64) {
        self.touch(x, y, TextStep::Word);
    }

    fn stretch(&self, x: f64, y: f64) {
        self.reach(x, y, TextStep::Stretch);
    }

    fn grab(&self, end: bool) {
        self.send(Change::Text(TextStep::Grab { end }));
    }

    fn drag(&self, x: f64, y: f64) {
        self.reach(x, y, TextStep::Drag);
    }

    fn letGo(&self) {
        self.send(Change::Text(TextStep::Drop));
    }

    fn paste(&self, text: QString) {
        self.send(Change::Text(TextStep::Paste(text.to_string())));
    }

    fn copy(&self) -> QString {
        self.take(TextStep::Copy)
    }

    fn cut(&self) -> QString {
        self.take(TextStep::Cut)
    }

    fn take(&self, step: fn(String) -> TextStep) -> QString {
        let text = self.selectedText();
        self.send(Change::Text(step(text.to_string())));
        text
    }

    fn format(&self, name: QString, value: QString) {
        if let Some(format) = text::format(&name.to_string(), value.to_string()) {
            self.send(Change::Text(TextStep::Format(format)));
        }
    }

    fn changeSlide(&self, name: QString, value: QString) {
        if let Some(step) = slide::step(&name.to_string(), value.to_string()) {
            self.send(Change::Slide(step));
        }
    }

    fn touch(&self, x: f64, y: f64, step: fn(Spot) -> TextStep) {
        let spot = self.on_page(self.touchedPage, |view, page| view.spot(page, x, y));
        self.send_spot(spot, step);
    }

    fn reach(&self, x: f64, y: f64, step: fn(Spot) -> TextStep) {
        let spot = self.on_page(self.touchedPage, |view, page| view.reach(page, x, y));
        self.send_spot(spot, step);
    }

    fn send_spot(&self, spot: Option<Spot>, step: fn(Spot) -> TextStep) {
        if let Some(spot) = spot {
            self.send(Change::Text(step(spot)));
        }
    }

    fn send(&self, change: Change) -> i32 {
        if self.writing {
            return self.give(Input::Command(change));
        }
        let step = self.post(change);
        self.tell_working();
        step
    }

    fn post(&self, change: Change) -> i32 {
        let step = self.sent.get() + 1;
        let taken = self
            .engine
            .as_ref()
            .is_some_and(|engine| engine.send(Job::Step(step, change)));
        if !taken {
            return 0;
        }
        self.sent.set(step);
        whole(step)
    }

    fn post_all(&self, steps: Vec<Step<Change>>) -> i32 {
        steps.into_iter().fold(0, |_, step| {
            self.post(match step {
                Step::Edit(edit) => Change::Text(TextStep::Edit(edit)),
                Step::Command(change) => change,
            })
        })
    }

    fn give(&self, input: Input<Change>) -> i32 {
        let was_moving = self.isMoving();
        let steps = self.typing.borrow_mut().give(input);
        let step = self.post_all(steps);
        if self.isMoving() != was_moving {
            self.stepped();
        }
        self.tell_working();
        self.tell_lost_word();
        step
    }

    pub fn write(&self, input: Input<Change>) -> bool {
        if self.writing {
            self.give(input);
        }
        self.writing
    }

    pub fn typing(&self) -> Ref<'_, Typing<Change>> {
        self.typing.borrow()
    }

    fn isMoving(&self) -> bool {
        self.typing.borrow().is_moving()
    }

    fn isWorking(&self) -> bool {
        self.engine.is_some() && self.done.get() < self.sent.get()
    }

    fn tell_working(&self) {
        let working = self.isWorking();
        if self.worked.replace(working) != working {
            self.workingChanged();
        }
        self.tell_unsaved();
    }

    fn tell_lost_word(&self) {
        let lost = self.typing.borrow_mut().take_lost_word();
        if lost {
            self.lostWord();
        }
    }

    fn settle(&mut self, step: u64, answer: Result<(), Refusal>) {
        self.done.set(step);
        self.tell_working();
        let problem = match answer {
            Ok(()) => String::new(),
            Err(Refusal(reason)) if reason.is_empty() => "refused".to_owned(),
            Err(Refusal(reason)) => reason,
        };
        self.answered(whole(step), problem.into());
    }

    fn show(&mut self, view: Arc<View>) {
        let revision = whole(view.revision);
        let new = revision != self.revision;
        if self.status.to_string() != READY {
            self.note_draft();
        }
        let recount = self.printed.is_some() && !view.counted;
        self.status = READY.into();
        self.note = view.note.map_or("", Note::name).into();
        self.revision = revision;
        self.pageCount = whole(view.page_count());
        self.firstPage = whole(view.first_page());
        self.lastStep = whole(view.last_step);
        self.canUndo = view.can_undo;
        self.canRedo = view.can_redo;
        self.edited = view.unsaved;
        if !view.unsaved {
            self.saved_sheets = sheets_of(&view);
        }
        let steps = match view.writing() {
            Some(writing) => self.follow(writing, view.last_step),
            None => Vec::new(),
        };
        self.slide = view.on_slide().map_or_else(QVariantMap::default, slide::on_slide);
        desk::publish(self.number, view);
        self.post_all(steps);
        self.send_held();
        if new {
            self.changed();
        }
        if recount {
            self.count(None);
        }
        self.stepped();
        self.tell_unsaved();
        self.tell_lost_word();
    }

    fn follow(&mut self, writing: &Writing, last_step: u64) -> Vec<Step<Change>> {
        self.writing = true;
        self.selecting = writing.selecting;
        self.caret = map(&writing.caret);
        self.start = map(&writing.start);
        self.end = map(&writing.end);
        self.composed = maps(&writing.composed);
        self.look = text::look(&writing.look);
        if last_step == self.sent.get() {
            self.typing.borrow_mut().adopt(&writing.paragraph)
        } else {
            Vec::new()
        }
    }

    fn fail(&mut self, problem: &str) {
        if self.status.to_string() == FAILED {
            return;
        }
        let problem = match (self.isUnsaved(), self.has_draft() && !self.draft_failed) {
            (false, _) => problem,
            (true, true) => CHANGES_KEPT,
            (true, false) => CHANGES_LOST,
        };
        if let Some(draft) = self.draft.as_ref().filter(|_| self.isWorking()) {
            draft.give_up_steps().unwrap_or_default();
        }
        desk::withdraw(self.number);
        self.engine = None;
        self.note_draft();
        self.status = FAILED.into();
        self.problem = problem.into();
        self.pageCount = 0;
        self.writing = false;
        self.selecting = false;
        self.composed = QVariantList::default();
        self.slide = QVariantMap::default();
        self.typing.replace(Typing::default());
        self.changed();
        self.stepped();
        self.tell_working();
        self.give_up_saving();
    }

    fn run_short(&mut self, exhausted: Exhausted) {
        if exhausted.documents || !self.isUnsaved() {
            self.fail(OUT_OF_MEMORY);
        } else {
            self.undrawn();
        }
    }

    fn replaced(&self) -> bool {
        let opened = desk::view(self.number).and_then(|view| view.stamp);
        let now = std::fs::metadata(self.path.to_string())
            .ok()
            .as_ref()
            .map(Stamp::of);
        opened.is_some() && now.is_some() && now != opened
    }

    fn pageWidth(&self, page: i32) -> f64 {
        self.on_page(page, |view, page| view.page_size(page).0)
    }

    fn pageHeight(&self, page: i32) -> f64 {
        self.on_page(page, |view, page| view.page_size(page).1)
    }

    fn pageId(&self, page: i32) -> QString {
        let id = self.on_page(page, |view, page| view.page_id(page));
        id.map_or_else(String::new, |id| id.to_string()).into()
    }

    fn sheetNameProblem(&self, page: i32, name: QString) -> QString {
        let name = name.to_string();
        self.on_page(page, |view, page| view.sheet_name_problem(page, &name).into())
    }

    fn pageName(&self, page: i32) -> QString {
        self.on_page(page, |view, page| view.page_name(page).into())
    }

    fn frozen(&self, page: i32) -> QVariantMap {
        self.on_page(page, |view, page| view.frozen(page)).map_or_else(
            QVariantMap::default,
            |(width, height)| {
                QVariantMap::from([("width", QVariant::from(width)), ("height", height.into())])
            },
        )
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

    fn block(&self, page: i32, from: QString, to: QString) -> QVariantMap {
        self.on_page(page, |view, page| {
            view.block(page, &from.to_string(), &to.to_string())
                .map_or_else(QVariantMap::default, block)
        })
    }

    fn sum(&self, page: i32, area: QString) -> QString {
        let sum = self.on_page(page, |view, page| view.sum(page, &area.to_string()));
        sum.unwrap_or_default().into()
    }

    fn beside(&self, page: i32, cell: QString, down: i32, right: i32) -> QString {
        let next = self.on_page(page, |view, page| {
            view.beside(page, &cell.to_string(), down.into(), right.into())
        });
        next.unwrap_or_default().into()
    }

    fn isFixed(&self) -> bool {
        self.on_page(0, |view, _| view.fixed)
    }

    fn isLocked(&self, page: i32, cell: QString) -> bool {
        self.on_page(page, |view, page| view.locked(page, &cell.to_string()))
    }

    fn keepsText(&self, page: i32, cell: QString) -> bool {
        self.on_page(page, |view, page| view.keeps_text(page, &cell.to_string()))
    }

    fn decimalMark(&self) -> QString {
        let mark = self.on_page(0, |view, _| view.decimal().to_string());
        mark.into()
    }

    fn remember(&mut self, page: i32, x: f64, y: f64) {
        if let (Some(view), Ok(page)) = (desk::view(self.number), usize::try_from(page)) {
            let path = self.path.to_string();
            self.held_name = None;
            let mut spot = self.named(&view, page, (x, y));
            if self.isUnsaved() {
                let known = recent::find(&path).map_or_else(String::new, |known| known.name);
                spot.name = match view.page_id(page) {
                    Some(sheet) if spot.name != known && !self.is_saved(sheet, &spot.name) => String::new(),
                    Some(_) => spot.name,
                    None => {
                        self.held_name = self.drafting.then_some(spot.name);
                        known
                    }
                };
            }
            recent::remember(path, spot, view.stamp);
        }
    }

    fn is_saved(&self, sheet: u64, name: &str) -> bool {
        let mut saved = self.saved_sheets.iter();
        saved.any(|(id, saved)| *id == sheet && saved == name)
    }

    fn named(&self, view: &View, page: usize, (x, y): (f64, f64)) -> Reading {
        let mut spot = view.reading(page, x, y);
        if let Some(title) = view.title_in_view(y + self.headroom) {
            spot.name = title;
        }
        spot
    }

    fn rememberIn(&self, path: QString, page: i32, x: f64, y: f64) {
        if let (Some(view), Ok(page)) = (desk::view(self.number), usize::try_from(page)) {
            recent::remember(path.to_string(), self.named(&view, page, (x, y)), None);
        }
    }

    fn picture(&mut self, page: i32, x: f64, y: f64, width: f64) {
        if self.drafting {
            self.held_picture = Some((page, x, y, width));
        } else if let (Some(view), Ok(page)) = (desk::view(self.number), usize::try_from(page)) {
            let paint = Box::new(move || view.picture(page, x, y, width));
            recent::take_picture(self.path.to_string(), paint);
        }
    }

    fn recall(&self) -> QVariantMap {
        recent::find(&self.path.to_string()).map_or_else(QVariantMap::default, |spot| self.find(&spot))
    }

    fn countPages(&self) {
        let room = heap::has_drawing_room(heap::used());
        if let Some(engine) = self.engine.as_ref().filter(|_| room) {
            engine.send(Job::CountPages);
        }
    }

    fn whereabouts(&self, page: i32, x: f64, y: f64) -> QVariantMap {
        self.on_page(page, |view, page| {
            let spot = self.named(view, page, (x, y));
            let printed = self.printed.as_ref().map_or(0, |pages| pages.page_of(&spot));
            QVariantMap::from([
                ("name", QString::from(spot.name).into()),
                ("printed", QVariant::from(whole(printed))),
            ])
        })
    }

    fn keep(&mut self, page: i32, x: f64, y: f64) {
        self.held = self.on_page(page, |view, page| Some(view.reading(page, x, y)));
    }

    fn kept(&self) -> QVariantMap {
        self.held
            .as_ref()
            .map_or_else(QVariantMap::default, |spot| self.find(spot))
    }

    fn find(&self, spot: &Reading) -> QVariantMap {
        desk::view(self.number)
            .and_then(|view| view.find(spot))
            .map_or_else(QVariantMap::default, |(page, x, y)| {
                QVariantMap::from([
                    ("page", QVariant::from(whole(page))),
                    ("x", x.into()),
                    ("y", y.into()),
                ])
            })
    }

    fn hasNotes(&self, page: i32) -> bool {
        self.on_page(page, |view, page| view.has_notes(page))
    }

    fn isHidden(&self, page: i32) -> bool {
        self.on_page(page, |view, page| view.is_hidden(page))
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
        match self.on_page(page, |view, page| view.mark(page, x, y)) {
            Some(mark) => self.places.insert(name, mark),
            None => self.places.remove(&name),
        };
    }

    fn marked(&self, name: i32) -> QVariantMap {
        let find = |mark: &Mark| desk::view(self.number)?.point(mark);
        match self.places.get(&name).and_then(find) {
            Some((x, y)) => QVariantMap::from([("x", QVariant::from(x)), ("y", y.into())]),
            None => QVariantMap::default(),
        }
    }

    fn marks(&self, from: f64, to: f64) -> QVariantList {
        desk::view(self.number).map_or_else(QVariantList::default, |view| maps(&view.marks(from, to)))
    }

    pub fn selectedText(&self) -> QString {
        desk::view(self.number)
            .map_or_else(String::new, |view| view.selected_text())
            .into()
    }

    fn styles(&self) -> QVariantList {
        desk::view(self.number).map_or_else(QVariantList::default, |view| text::styles(view.styles()))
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

fn sheets_of(view: &View) -> Vec<(u64, String)> {
    let sheets = (0..view.page_count()).filter_map(|page| view.page_id(page).map(|id| (page, id)));
    sheets
        .map(|(page, id)| (id, view.page_name(page).to_owned()))
        .collect()
}

pub fn index(page: i32) -> usize {
    usize::try_from(page).unwrap_or(usize::MAX)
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

fn block(block: Block) -> QVariantMap {
    QVariantMap::from([
        ("name", QVariant::from(QString::from(block.name))),
        ("first", QString::from(block.first).into()),
        ("last", QString::from(block.last).into()),
        ("number", QString::from(block.number).into()),
        ("cells", whole(block.cells).into()),
        ("rows", whole(block.rows).into()),
        ("bold", block.bold.into()),
        ("columnWidth", block.column_width.into()),
        ("area", map(&block.area).into()),
    ])
}

pub fn map(area: &Area) -> QVariantMap {
    QVariantMap::from([
        ("x", QVariant::from(area.x)),
        ("y", area.y.into()),
        ("width", area.width.into()),
        ("height", area.height.into()),
    ])
}

pub fn maps(areas: &[Area]) -> QVariantList {
    areas.iter().map(|area| QVariant::from(map(area))).collect()
}

fn found(place: Place) -> QVariantMap {
    QVariantMap::from([
        ("name", QVariant::from(QString::from(place.name))),
        ("text", QString::from(place.text).into()),
        ("input", QString::from(place.input).into()),
        ("areas", maps(&place.areas).into()),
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

pub fn with<T>(number: i32, ask: impl FnOnce(&Document) -> T) -> Option<T> {
    let document = OPEN.with(|open| open.borrow().get(&number).cloned())?;
    document.as_pinned().map(|document| ask(document.borrow()))
}

pub fn run_short(exhausted: Exhausted) {
    let open: Vec<QPointer<Document>> = OPEN.with(|open| open.borrow().values().cloned().collect());
    for document in open.iter().filter_map(QPointer::as_pinned) {
        document.borrow_mut().run_short(exhausted);
    }
}

#[cfg(test)]
mod tests;
