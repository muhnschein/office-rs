// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::session::Refusal;
use crate::slides::cost::cost;
use crate::slides::frame::{first_text_box, waits_for_words, Place, Stage, TextBox};
use crate::slides::passage::{look, text_box_of, SlidePassage};
use crate::slides::step::SlideStep;
use crate::slides::view::{Edited, SlidesView};
use crate::slides::worn::Worn;
use crate::text::{Align, Format, Look, Spot, TextStep};
use deckcraft_engine::cmd::text::body_of;
use deckcraft_engine::model::edit::word_at;
use deckcraft_engine::model::text::{Paragraph, RunKind, TextBody};
use deckcraft_engine::model::{LayoutId, LayoutType, Presentation};
use deckcraft_engine::{DocState, HistoryEntry, Session, TextSel};
use office_core::typing::Edit;
use office_core::Limits;
use serde_json::{json, Value};
use std::mem::take;
use std::sync::{Arc, LazyLock};

const HISTORY_SHARE: u64 = 16;

#[derive(Clone, Default)]
enum Hold {
    #[default]
    Nothing,
    Caret,
    Word(Place, Place),
    OtherEnd(Place),
}

struct Typed {
    before: HistoryEntry,
    after: Arc<Presentation>,
}

static NO_TEXT: LazyLock<TextBody> = LazyLock::new(TextBody::default);

pub struct Deck {
    session: Session,
    composed: usize,
    hold: Hold,
    copied: Option<String>,
    typed: Option<Typed>,
    worn: Vec<Worn>,
    held: bool,
}

impl Deck {
    pub fn new(slides: Presentation) -> Self {
        let mut session = Session::new();
        session.prefs.autocorrect = false;
        session.prefs.smart_quotes = false;
        session.prefs.ac_lists = false;
        session.add_document(DocState::new(slides, None, String::new()));
        Self {
            session,
            composed: 0,
            hold: Hold::Nothing,
            copied: None,
            typed: None,
            worn: Vec::new(),
            held: false,
        }
    }

    pub fn limit_history(&mut self, limits: &Limits) {
        let bytes = usize::try_from(limits.heap_bytes / HISTORY_SHARE).unwrap_or(usize::MAX);
        if let Some(state) = self.session.active_mut() {
            state.history.byte_limit = bytes;
        }
    }

    pub fn slides(&self) -> Option<&Arc<Presentation>> {
        self.session.active().map(|state| &state.doc)
    }

    pub fn weight(&self) -> u64 {
        let nothing = Presentation {
            slides: Vec::new(),
            masters: Vec::new(),
            media: Vec::new(),
            ..Presentation::default()
        };
        let weight = self.slides().map_or(0, |slides| cost(slides, &nothing));
        weight as u64
    }

    pub fn history(&self) -> (bool, bool) {
        self.session.active().map_or((false, false), |state| {
            (!state.history.undo.is_empty(), !state.history.redo.is_empty())
        })
    }

    pub fn edited(&self) -> Option<Edited> {
        let state = self.session.active().filter(|_| self.held)?;
        Some(Edited {
            page: state.selection.slide,
            shape: state.selection.text.as_ref().map(|selected| selected.shape),
        })
    }

    pub fn passage(&self, view: &SlidesView) -> Option<SlidePassage> {
        let state = self.session.active()?;
        let revision = view.page_revision(state.selection.slide);
        let mut passage = SlidePassage::new(state, self.held, self.composed, revision);
        passage.wear(&self.worn);
        Some(passage)
    }

    fn rest(&mut self) {
        self.composed = 0;
        self.hold = Hold::Nothing;
        self.typed = None;
        self.worn.clear();
    }

    pub fn run(&mut self, command: &str) -> Result<(), Refusal> {
        self.rest();
        self.execute(command, &json!({}))?;
        if !self.held {
            self.select(None);
        }
        Ok(())
    }

    fn execute(&mut self, command: &str, params: &Value) -> Result<(), Refusal> {
        let outcome = self.session.execute(command, params);
        self.session.journal.clear();
        outcome.map_err(Refusal::from_engine)?;
        self.session.active_mut().map(limit_steps);
        Ok(())
    }

    pub fn change(&mut self, step: &SlideStep) -> Result<(), Refusal> {
        if *step == SlideStep::Type {
            let (selected, _) = self.writing()?;
            let (_, end) = selected.ordered();
            self.stretch_to(end, end);
            return Ok(());
        }
        self.rest();
        let state = self.session.active().filter(|_| self.held);
        let state = state.ok_or_else(Refusal::default)?;
        let page = state.selection.slide;
        let hidden = state.current_slide().is_some_and(|slide| slide.hidden);
        match step {
            SlideStep::New => {
                let at = page.saturating_add(1);
                let wanted = match layout_for_words(&state.doc, page) {
                    Some(layout) => json!({"at": at, "layout": layout.0}),
                    None => json!({"at": at}),
                };
                self.execute("slide.new", &wanted)?;
                self.type_into_first_box();
                Ok(())
            }
            SlideStep::Duplicate => self.execute("slide.duplicate", &json!({"index": page})),
            SlideStep::Hide => self.execute("slide.hide", &json!({"index": page, "hidden": !hidden})),
            SlideStep::Delete if state.doc.slides.len() < 2 => Err(Refusal::default()),
            SlideStep::Delete => {
                self.execute("slide.delete", &json!({"index": page}))?;
                self.held = false;
                Ok(())
            }
            SlideStep::Move(to) if *to == page => Ok(()),
            SlideStep::Move(to) => self.execute("slide.move", &json!({"from": page, "to": to})),
            SlideStep::Background(color) if color.is_empty() => {
                self.execute("design.background", &json!({"index": page, "reset": true}))
            }
            SlideStep::Background(color) => {
                self.execute("design.background", &json!({"index": page, "color": color}))
            }
            SlideStep::Type => Ok(()),
            SlideStep::Leave => {
                self.select(None);
                self.held = false;
                Ok(())
            }
        }
    }

    fn type_into_first_box(&mut self) {
        let first = self.session.active().and_then(|state| {
            let page = state.selection.slide;
            Some((page, first_text_box(&state.doc, page)?))
        });
        if let Some((page, text_box)) = first {
            self.select(Some((page, text_box, (0, 0), (0, 0))));
        }
    }

    pub fn step(&mut self, step: &TextStep) -> Result<(), Refusal> {
        let composed = take(&mut self.composed);
        let hold = take(&mut self.hold);
        if !matches!(step, TextStep::Edit(_) | TextStep::Format(_) | TextStep::Drop) {
            self.worn.clear();
        }
        match step {
            TextStep::Edit(edit) => return self.edit(edit, composed),
            TextStep::Caret(spot) => self.put_caret(spot),
            TextStep::Word(spot) => self.hold = self.hold_word(spot),
            TextStep::Grab { end } => self.hold = self.grab(*end),
            TextStep::Stretch(spot) | TextStep::Drag(spot) => {
                self.drag(&hold, spot);
                self.hold = hold;
            }
            TextStep::Drop => {}
            TextStep::Paste(text) => return self.paste(text),
            TextStep::Copy(_) | TextStep::Cut(_) if !self.selecting() => {}
            TextStep::Copy(text) => return self.take("edit.copy", text),
            TextStep::Cut(text) => return self.take("edit.cut", text),
            TextStep::Format(format) => return self.format(format),
        }
        Ok(())
    }

    fn selected(&self) -> Option<&TextSel> {
        self.session.active()?.selection.text.as_ref()
    }

    fn selecting(&self) -> bool {
        self.selected().is_some_and(TextSel::is_range)
    }

    fn writing(&self) -> Result<(TextSel, &TextBody), Refusal> {
        let state = self.session.active();
        let found = state.and_then(|state| {
            let selected = state.selection.text.as_ref()?;
            let empty = || state.shape(selected.shape).map(|_| &*NO_TEXT);
            Some((selected.clone(), body_of(state, selected).or_else(empty)?))
        });
        found.ok_or_else(Refusal::default)
    }

    fn select(&mut self, text: Option<(usize, TextBox, Place, Place)>) {
        let selected = text.map(|(page, text_box, anchor, caret)| {
            let selected = TextSel {
                shape: text_box.shape,
                cell: text_box.cell,
                anchor,
                caret,
                ..TextSel::default()
            };
            (page, selected)
        });
        let state = self.session.active();
        let page = state.map_or(0, |state| state.selection.slide);
        let known = selected.as_ref().map_or(page, |(page, _)| *page) == page
            && self.selected() == selected.as_ref().map(|(_, selected)| selected);
        if known {
            return;
        }
        self.typed = None;
        let outcome = self.session.select(|_, selection| {
            selection.slides.clear();
            selection.shapes.clear();
            if let Some((page, selected)) = selected {
                selection.slide = page;
                selection.shapes.push(selected.shape);
                selection.text = Some(selected);
            } else {
                selection.text = None;
            }
        });
        debug_assert!(outcome.is_ok());
    }

    fn stretch_to(&mut self, anchor: Place, caret: Place) {
        let Ok((_, body)) = self.writing() else {
            return;
        };
        let (anchor, caret) = with_whole_fields(body, anchor, caret);
        let state = self.session.active();
        let found = state.and_then(|state| Some((state.selection.slide, state.selection.text.as_ref()?)));
        if let Some((page, selected)) = found {
            self.select(Some((page, text_box_of(selected), anchor, caret)));
        }
    }

    fn touched(&self, spot: &Spot) -> Option<(usize, Option<(TextBox, Place)>)> {
        let Spot::Slide(spot) = spot else {
            return None;
        };
        let now = self.slides()?;
        Some((spot.page_now(now)?, spot.hit(now)))
    }

    fn put_caret(&mut self, spot: &Spot) {
        if let Some((page, found)) = self.touched(spot) {
            self.select(found.map(|(text_box, at)| (page, text_box, at, at)));
        }
    }

    fn hold_word(&mut self, spot: &Spot) -> Hold {
        let Some((page, found)) = self.touched(spot) else {
            return Hold::Nothing;
        };
        self.held = true;
        let Some((text_box, at)) = found else {
            self.select(None);
            self.go_to(page);
            return Hold::Nothing;
        };
        self.select(Some((page, text_box, at, at)));
        let Ok((_, body)) = self.writing() else {
            return Hold::Nothing;
        };
        let (start, end) = word_at(body, at);
        if start == end {
            return Hold::Nothing;
        }
        self.stretch_to(start, end);
        let selected = self.selected().map_or((start, end), TextSel::ordered);
        Hold::Word(selected.0, selected.1)
    }

    fn go_to(&mut self, page: usize) {
        let outcome = self.session.select(|_, selection| selection.slide = page);
        debug_assert!(outcome.is_ok());
    }

    fn grab(&mut self, end: bool) -> Hold {
        let Some(selected) = self.selected() else {
            return Hold::Nothing;
        };
        let (start, stop) = selected.ordered();
        if start == stop {
            return Hold::Caret;
        }
        let (fixed, held) = if end { (start, stop) } else { (stop, start) };
        self.stretch_to(fixed, held);
        Hold::OtherEnd(fixed)
    }

    fn drag(&mut self, hold: &Hold, spot: &Spot) {
        let Some(at) = self.nearest(spot) else {
            return;
        };
        match hold {
            Hold::Nothing => {}
            Hold::Caret => self.stretch_to(at, at),
            Hold::OtherEnd(fixed) if at == *fixed => {}
            Hold::OtherEnd(fixed) => self.stretch_to(*fixed, at),
            Hold::Word(start, end) if at < *start => self.stretch_to(*end, at),
            Hold::Word(start, end) => self.stretch_to(*start, at.max(*end)),
        }
    }

    fn nearest(&self, spot: &Spot) -> Option<Place> {
        let Spot::Slide(spot) = spot else {
            return None;
        };
        spot.near(self.slides()?, text_box_of(self.selected()?))
    }

    fn paste(&mut self, text: &str) -> Result<(), Refusal> {
        self.writing()?;
        self.typed = None;
        if self.copied.as_deref() == Some(text) {
            return self.execute("edit.paste", &json!({}));
        }
        if text.is_empty() {
            return Ok(());
        }
        self.execute("text.insert", &json!({"text": text}))
    }

    fn take(&mut self, command: &str, text: &str) -> Result<(), Refusal> {
        self.typed = None;
        self.execute(command, &json!({}))?;
        self.copied = Some(text.to_owned());
        Ok(())
    }

    fn edit(&mut self, edit: &Edit, before: usize) -> Result<(), Refusal> {
        match edit {
            Edit::Replace {
                back,
                ahead,
                text,
                composed,
            } => {
                self.replace((*back, *ahead), text, before > 0 || *composed > 0)?;
                self.composed = *composed;
                Ok(())
            }
            Edit::Backspace if self.is_at_the_top() => Ok(()),
            Edit::Backspace => self.end_typing("text.delete", &json!({"dir": "backward"})),
            Edit::Enter => self.end_typing("text.insert", &json!({"text": "\n"})),
            Edit::Place(chars) => {
                self.worn.clear();
                let (selected, _) = self.writing()?;
                let at = (selected.caret.0, *chars);
                self.stretch_to(at, at);
                self.composed = before;
                Ok(())
            }
        }
    }

    fn end_typing(&mut self, command: &str, params: &Value) -> Result<(), Refusal> {
        self.typed = None;
        self.writing()?;
        self.execute(command, params)
    }

    fn replace(&mut self, (back, ahead): (usize, usize), text: &str, composing: bool) -> Result<(), Refusal> {
        let (selected, body) = self.writing()?;
        let (mut start, mut end) = selected.ordered();
        let length = body.paragraphs.get(end.0).map_or(0, Paragraph::char_len);
        start.1 = start.1.saturating_sub(back);
        end.1 = end.1.saturating_add(ahead).min(length);
        if start == end && text.is_empty() {
            return Ok(());
        }
        if start != end {
            start = around_field(body, start).0;
            end = around_field(body, end).1;
        }
        let joined = self.typed.take().filter(|_| composing || !text.is_empty());
        let range = TextSel {
            anchor: start,
            caret: end,
            ..selected
        };
        self.put_selection(range);
        let outcome = if text.is_empty() {
            self.execute("text.delete", &json!({"dir": "backward"}))
        } else {
            self.execute("text.insert", &json!({"text": text}))
        };
        if outcome.is_err() {
            self.put_selection(selected);
            return outcome;
        }
        if !text.is_empty() {
            self.dress(start)?;
        }
        self.remember(selected, joined, composing || !text.is_empty());
        Ok(())
    }

    fn is_at_the_top(&self) -> bool {
        self.writing().is_ok_and(|(selected, body)| {
            let level = body.paragraphs.first().map_or(0, |first| first.level);
            !selected.is_range() && selected.caret == (0, 0) && level == 0
        })
    }

    fn dress(&mut self, from: Place) -> Result<(), Refusal> {
        let newest = self.session.active().and_then(|state| state.history.undo.last());
        let (Some(step), Some(typed)) = (newest.cloned(), self.selected().cloned()) else {
            return Ok(());
        };
        if self.worn.is_empty() {
            return Ok(());
        }
        self.put_selection(TextSel {
            anchor: from,
            ..typed
        });
        let worn = self.worn.clone();
        let mut dressed = worn.iter().map(|worn| self.execute(worn.command, &worn.params));
        let outcome = dressed.find(Result::is_err).unwrap_or(Ok(()));
        self.put_selection(typed);
        if let Some(state) = self.session.active_mut() {
            put_newest(state, step);
        }
        outcome
    }

    fn put_selection(&mut self, selected: TextSel) {
        if let Some(state) = self.session.active_mut() {
            state.selection.text = Some(selected);
        }
    }

    fn remember(&mut self, selected: TextSel, joined: Option<Typed>, goes_on: bool) {
        let Some(state) = self.session.active_mut() else {
            return;
        };
        let Some(newest) = state.history.undo.last_mut() else {
            return;
        };
        newest.selection.text = Some(selected);
        let newest = newest.clone();
        let first = joined.filter(|run| Arc::ptr_eq(&run.after, &newest.doc));
        let before = first.map_or_else(|| newest.clone(), |run| run.before);
        if !Arc::ptr_eq(&before.doc, &newest.doc) {
            state.history.undo.pop();
            put_newest(state, before.clone());
        }
        self.typed = goes_on.then(|| Typed {
            before,
            after: Arc::clone(&state.doc),
        });
    }

    fn format(&mut self, format: &Format) -> Result<(), Refusal> {
        self.typed = None;
        let look = self.look().ok_or_else(Refusal::default)?;
        if let Some(worn) = Worn::by_letters(format, &look) {
            if !self.is_between_letters() {
                return self.execute(worn.command, &worn.params);
            }
            self.worn.retain(|other| other.command != worn.command);
            self.worn.push(worn);
            return Ok(());
        }
        match format {
            Format::Bullets => self.execute("format.bullets", &json!({"on": !look.bullets})),
            Format::Align(align) => self.execute("format.align", &json!({"align": align_name(*align)})),
            Format::Clear if self.is_between_letters() => {
                self.worn.clear();
                Ok(())
            }
            Format::Clear => self.execute("format.clear", &json!({})),
            _ => Err(Refusal::default()),
        }
    }

    fn is_between_letters(&self) -> bool {
        self.writing().is_ok_and(|(selected, body)| {
            let paragraph = body.paragraphs.get(selected.caret.0);
            !selected.is_range() && paragraph.is_some_and(|words| !words.is_empty())
        })
    }

    fn look(&self) -> Option<Look> {
        let state = self.session.active()?;
        let selected = state.selection.text.as_ref()?;
        let drawn = Stage::of(&state.doc, state.selection.slide)?;
        let frame = drawn.frame(text_box_of(selected))?;
        let (start, end) = selected.ordered();
        let mut look = look(&drawn.ctx, &frame, start, end);
        self.worn.iter().for_each(|worn| worn.show_in(&mut look));
        Some(look)
    }
}

fn layout_for_words(deck: &Presentation, page: usize) -> Option<LayoutId> {
    let (master, own) = deck.layout(deck.slides.get(page)?.layout)?;
    if own.shapes.iter().any(waits_for_words) {
        return None;
    }
    let fitting = || {
        master
            .layouts
            .iter()
            .filter(|layout| layout.shapes.iter().any(waits_for_words))
    };
    let usual = fitting().find(|layout| layout.kind == LayoutType::TitleAndContent);
    usual.or_else(|| fitting().next()).map(|layout| layout.id)
}

fn address(slides: &Arc<Presentation>) -> usize {
    Arc::as_ptr(slides) as usize
}

fn put_newest(state: &mut DocState, step: HistoryEntry) {
    let steps = &mut state.history.undo;
    let place = steps.iter().rposition(|other| Arc::ptr_eq(&other.doc, &step.doc));
    steps.truncate(place.unwrap_or(steps.len()));
    steps.push(step);
    limit_steps(state);
}

fn limit_steps(state: &mut DocState) {
    let history = &mut state.history;
    let Some(newest) = history.undo.last() else {
        return;
    };
    history
        .costs
        .insert(address(&newest.doc), cost(&newest.doc, &state.doc));
    let cost_of = |step: &HistoryEntry| history.costs.get(&address(&step.doc)).copied().unwrap_or(0);
    let mut left = history.byte_limit;
    let fitting = history.undo.iter().rev().take_while(|step| {
        let fits = cost_of(step) <= left;
        left = left.saturating_sub(cost_of(step));
        fits
    });
    let gone = history.undo.len().saturating_sub(fitting.count().max(1));
    history.undo.drain(..gone);
}

fn with_whole_fields(body: &TextBody, anchor: Place, caret: Place) -> (Place, Place) {
    let (before, after) = (|at| around_field(body, at).0, |at| around_field(body, at).1);
    if anchor <= caret {
        let start = if anchor == caret {
            after(anchor)
        } else {
            before(anchor)
        };
        return (start, after(caret));
    }
    (after(anchor), before(caret))
}

fn around_field(body: &TextBody, at: Place) -> (Place, Place) {
    let mut start = 0_usize;
    let runs = body.paragraphs.get(at.0).map_or(&[][..], |words| &words.runs);
    for run in runs {
        let end = start.saturating_add(run.char_len());
        let whole = matches!(run.kind, RunKind::Field { .. } | RunKind::Math { .. });
        if whole && start < at.1 && at.1 < end {
            return ((at.0, start), (at.0, end));
        }
        start = end;
    }
    (at, at)
}

fn align_name(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    }
}
