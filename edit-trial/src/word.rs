use crate::shadow::{Edit, Para};
use kurbo::Affine;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;
use wordcraft_engine::doc::props::TextDirection;
use wordcraft_engine::doc::{Document, Pos, StoryRef};
use wordcraft_engine::layout::para::ParaLayout;
use wordcraft_engine::layout::{DocLayout, Page, Placed, ViewMode};
use wordcraft_engine::{Selection, Session};
use wordcraft_render::{RenderOptions, render_region};

#[derive(Clone, Copy)]
pub enum Touch {
    Caret { x: f32, y: f32 },
    Word { x: f32, y: f32 },
    Grab { end: bool },
    Drag { x: f32, y: f32 },
    Stretch { x: f32, y: f32 },
    Drop,
}

pub enum Op {
    Edit(Edit),
    Touch(Touch),
    Run(String, Value),
    Save(String),
}

#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct View {
    pub seq: u64,
    pub doc: Document,
    pub layout: Arc<DocLayout>,
    pub para: Para,
    pub json: Value,
    pub selected: String,
}

pub struct Word {
    session: Session,
    seq: u64,
    preedit: usize,
    fixed: Option<Pos>,
    held: Option<(Pos, Pos)>,
    note: String,
}

fn rect(r: Rect) -> Value {
    json!({"x": r.x, "y": r.y, "w": r.w, "h": r.h})
}

impl Word {
    pub fn open(path: &str, width: f32, web: bool) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let doc = wordcraft_engine::io::open_bytes(path, &bytes)?;
        let mut session = Session::new(doc);
        session.view.proofing = false;
        if web {
            session.view.mode = ViewMode::Web;
            session.view.web_width = width;
        }
        if std::env::var_os("EDITTRIAL_AUTOCORRECT").is_none() {
            session.prefs.autocorrect.enabled = false;
        }
        Ok(Self {
            session,
            seq: 0,
            preedit: 0,
            fixed: None,
            held: None,
            note: String::new(),
        })
    }

    fn hit(&mut self, x: f32, y: f32) -> Option<Pos> {
        let layout = self.session.layout();
        let story = layout
            .story_at(0, x, y)
            .filter(|s| *s != StoryRef::Body)
            .unwrap_or(StoryRef::Body);
        layout.hit(0, x, y, story)
    }

    fn run(&mut self, id: &str, v: &Value) {
        if let Err(e) = self.session.run_ime(id, v) {
            self.note = format!("{id}: {e}");
        }
    }

    fn step(&self, from: &Pos, chars: isize) -> Pos {
        let Some(para) = self.session.doc.para_at(from) else {
            return from.clone();
        };
        let off = if chars < 0 {
            let before = &para.text[..from.off];
            before
                .char_indices()
                .rev()
                .nth(chars.unsigned_abs() - 1)
                .map_or(0, |(i, _)| i)
        } else {
            let after = &para.text[from.off..];
            after
                .char_indices()
                .nth(chars.unsigned_abs())
                .map_or(para.text.len(), |(i, _)| from.off + i)
        };
        Pos { off, ..from.clone() }
    }

    fn edit(&mut self, e: Edit) {
        match e {
            Edit::Replace {
                back,
                fwd,
                text,
                preedit,
            } => {
                self.preedit = preedit;
                if back > 0 || fwd > 0 {
                    let at = self.session.sel.focus.clone();
                    let from = if back > 0 {
                        self.step(&at, -(back as isize))
                    } else {
                        at.clone()
                    };
                    let to = if fwd > 0 { self.step(&at, fwd as isize) } else { at };
                    self.session.sel = Selection {
                        anchor: from,
                        focus: to,
                    };
                    self.session.continue_typing();
                }
                if !text.is_empty() {
                    self.run("text.insert", &json!({"text": text}));
                } else if back > 0 || fwd > 0 {
                    self.run("text.delete", &json!({}));
                }
            }
            Edit::Backspace => {
                self.preedit = 0;
                self.run("text.backspace", &json!({}));
            }
            Edit::Enter => {
                self.preedit = 0;
                self.run("text.newParagraph", &json!({}));
            }
            Edit::Place(chars) => {
                let start = Pos {
                    off: 0,
                    ..self.session.sel.focus.clone()
                };
                let at = if chars > 0 {
                    self.step(&start, chars as isize)
                } else {
                    start
                };
                self.session.set_selection(Selection::caret(at));
            }
        }
    }

    fn touch(&mut self, t: Touch) {
        self.preedit = 0;
        self.session.close_typing();
        match t {
            Touch::Caret { x, y } => {
                if let Some(p) = self.hit(x, y) {
                    self.session.set_selection(Selection::caret(p));
                }
            }
            Touch::Word { x, y } => {
                if let Some(p) = self.hit(x, y) {
                    self.session.set_selection(Selection::caret(p));
                    self.run("select.word", &json!({}));
                    let (a, mut b) = self.session.sel.ordered();
                    let spaces = self.session.doc.para_at(&b).map_or(0, |p| {
                        let word = &p.text[a.off.min(b.off)..b.off];
                        word.chars().rev().take_while(|c| c.is_whitespace()).count()
                    });
                    if spaces > 0 {
                        b = self.step(&b, -(spaces as isize));
                        self.session.set_selection(Selection {
                            anchor: a.clone(),
                            focus: b.clone(),
                        });
                    }
                    self.held = Some((a, b));
                }
            }
            Touch::Grab { end } => {
                let (a, b) = self.session.sel.ordered();
                let (fixed, held) = if end { (a, b) } else { (b, a) };
                self.fixed = Some(fixed.clone());
                self.session.set_selection(Selection {
                    anchor: fixed,
                    focus: held,
                });
            }
            Touch::Drag { x, y } => {
                if let (Some(p), Some(fixed)) = (self.hit(x, y), self.fixed.clone())
                    && p != fixed
                    && p.story == fixed.story
                {
                    self.session.set_selection(Selection {
                        anchor: fixed,
                        focus: p,
                    });
                }
            }
            Touch::Stretch { x, y } => {
                let (Some(p), Some((a, b))) = (self.hit(x, y), self.held.clone()) else {
                    return;
                };
                let ordered = |x: &Pos, y: &Pos| {
                    Selection {
                        anchor: x.clone(),
                        focus: y.clone(),
                    }
                    .ordered()
                    .0 == *x
                };
                let (anchor, focus) = match (ordered(&p, &a), ordered(&b, &p)) {
                    _ if p.story != a.story => return,
                    (true, _) => (b, p),
                    (_, true) => (a, p),
                    _ => (a, b),
                };
                self.session.set_selection(Selection { anchor, focus });
            }
            Touch::Drop => self.fixed = None,
        }
    }

    pub fn skip(&mut self) {
        self.seq += 1;
    }

    pub fn apply(&mut self, op: Op) {
        self.seq += 1;
        match op {
            Op::Edit(e) => self.edit(e),
            Op::Touch(t) => self.touch(t),
            Op::Run(id, v) => {
                self.preedit = 0;
                self.run(&id, &v);
            }
            Op::Save(path) => {
                let saved = wordcraft_engine::io::save_bytes(&path, &self.session.doc)
                    .and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string()));
                self.note = saved.map_or_else(|e| format!("save: {e}"), |()| format!("saved {path}"));
            }
        }
    }

    fn para(&self) -> Para {
        let (a, b) = self.session.sel.ordered();
        let doc = &self.session.doc;
        let chars = |p: &Pos| doc.para_at(p).map_or(0, |q| q.text[..p.off].chars().count());
        let text = doc.para_at(&a).map_or(String::new(), |p| p.text.clone());
        if a.path == b.path && a.story == b.story {
            return Para {
                text,
                caret: chars(&self.session.sel.focus),
                anchor: chars(&self.session.sel.anchor),
            };
        }
        let text: String = text[..a.off].to_owned() + "\n";
        let n = text.chars().count();
        Para {
            text,
            caret: n,
            anchor: n - 1,
        }
    }

    pub fn view(&mut self) -> View {
        let start = Instant::now();
        let layout = self.session.layout();
        let layout_ms = start.elapsed().as_secs_f64() * 1e3;
        let (a, b) = self.session.sel.ordered();
        let place = |p: &Pos| {
            layout.caret(p).map_or(Rect::default(), |c| Rect {
                x: c.x,
                y: c.top,
                w: c.width,
                h: c.height,
            })
        };
        let bars = |a: &Pos, b: &Pos| -> Vec<Value> {
            layout
                .selection_rects(&self.session.doc, a, b, 0)
                .into_iter()
                .map(|(_, r)| {
                    rect(Rect {
                        x: r.x,
                        y: r.y,
                        w: r.w,
                        h: r.h,
                    })
                })
                .collect()
        };
        let marks = if a == b { vec![] } else { bars(&a, &b) };
        let composed = if self.preedit > 0 && a == b {
            bars(&self.step(&a, -(self.preedit as isize)), &a)
        } else {
            vec![]
        };
        let bold = self.session.typing_props().bold.unwrap_or(false);
        let (w, h) = layout.pages.first().map_or((1.0, 1.0), |p| (p.w, p.h));
        let selected: String = if a == b {
            String::new()
        } else {
            self.session.selected_text()
        };
        let json = json!({
            "seq": self.seq, "pages": layout.pages.len(), "w": w, "h": h, "layoutMs": layout_ms,
            "caret": rect(place(&self.session.sel.focus)), "start": rect(place(&a)), "end": rect(place(&b)),
            "marks": marks, "composed": composed, "selecting": a != b, "bold": bold,
            "undo": self.session.can_undo(), "redo": self.session.can_redo(), "note": std::mem::take(&mut self.note),
        });
        View {
            seq: self.seq,
            doc: self.session.doc.clone(),
            layout,
            para: self.para(),
            json,
            selected,
        }
    }

    #[cfg(test)]
    pub fn text(&self) -> String {
        self.session
            .doc
            .body
            .iter()
            .filter_map(|b| b.as_para())
            .map(|p| p.text.clone())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[cfg(test)]
    pub fn with_text(text: &str) -> Self {
        let mut session = Session::new(Document::from_text(text));
        session.view.mode = ViewMode::Web;
        session.view.web_width = 250.0;
        session.view.proofing = false;
        session.prefs.autocorrect.enabled = false;
        Self {
            session,
            seq: 0,
            preedit: 0,
            fixed: None,
            held: None,
            note: String::new(),
        }
    }

    #[cfg(test)]
    pub fn undo_depth(&self) -> usize {
        self.session.undo_depth()
    }
}

impl View {
    pub fn tile(&self, x: f64, y: f64, w: u32, h: u32, scale: f64) -> Vec<u8> {
        let Some(page) = self.layout.pages.first() else {
            return vec![];
        };
        let page = &band(page, (y / scale) as f32, ((y + f64::from(h)) / scale) as f32);
        let view = Affine::translate((-x, -y)) * Affine::scale(scale);
        render_region(&self.doc, page, w, h, view, &RenderOptions::default()).pixels
    }
}

const BAND_MARGIN: f32 = 60.0;

fn reach(para: &ParaLayout) -> f32 {
    let size = para.styles.iter().map(|s| s.size).fold(0.0, f32::max);
    let drop = para.drop_cap.as_ref().map_or(0.0, |(_, lines, _)| {
        f32::from(*lines) * size.max(para.lines.first().map_or(0.0, |l| l.height))
    });
    2.0 * size + drop
}

pub fn band(page: &Page, top: f32, bottom: f32) -> Page {
    let near = |a: f32, b: f32| b >= top - BAND_MARGIN && a <= bottom + BAND_MARGIN;
    let shown = |p: &&Placed| match p {
        Placed::Lines {
            story: StoryRef::Body,
            para,
            l0,
            l1,
            y,
            turn: TextDirection::Horizontal,
            ..
        } if l1 > l0 => {
            let last = &para.lines[l1 - 1];
            let reach = reach(para);
            near(
                *y - reach,
                y + last.top + last.height - para.lines[*l0].top + reach,
            )
        }
        Placed::Fill { rect, .. } => near(rect.y, rect.y + rect.h),
        Placed::Rule { y0, y1, .. } => near(y0.min(*y1), y0.max(*y1)),
        _ => true,
    };
    Page {
        w: page.w,
        h: page.h,
        section: page.section,
        number: page.number,
        items: page.items.iter().filter(shown).cloned().collect(),
        body: page.body,
        first_block: page.first_block,
        markup: page.markup,
        sect_frames: page.sect_frames.clone(),
        ..Page::default()
    }
}

fn moves(op: &Op) -> bool {
    matches!(op, Op::Touch(Touch::Drag { .. } | Touch::Stretch { .. }))
}

pub fn start(mut word: Word, publish: impl Fn(View) + Send + 'static) -> Sender<Op> {
    let (send, receive): (Sender<Op>, Receiver<Op>) = channel();
    std::thread::spawn(move || {
        publish(word.view());
        while let Ok(first) = receive.recv() {
            let begin = Instant::now();
            let mut waiting = std::iter::once(first)
                .chain(receive.try_iter().collect::<Vec<_>>())
                .peekable();
            let mut ops = 0;
            while let Some(op) = waiting.next() {
                ops += 1;
                if moves(&op) && waiting.peek().is_some_and(moves) {
                    word.skip();
                } else {
                    word.apply(op);
                }
            }
            let edit_ms = begin.elapsed().as_secs_f64() * 1e3;
            let mut view = word.view();
            view.json["editMs"] = json!(edit_ms);
            view.json["ops"] = json!(ops);
            publish(view);
        }
    });
    send
}
