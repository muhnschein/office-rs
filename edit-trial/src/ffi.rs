use crate::desk::{Desk, Input};
use crate::{formula, sheet, word};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char, c_void};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub enum View {
    Word(word::View),
    Sheet(sheet::View),
}

enum Engine {
    Word(Sender<word::Op>, Desk),
    Sheet(Sender<sheet::Op>, u64),
}

struct Listener {
    ctx: *mut c_void,
    notify: extern "C" fn(*mut c_void),
}

unsafe impl Send for Listener {}

#[derive(Default)]
struct Slot {
    newest: Option<View>,
    listener: Option<Listener>,
}

pub struct Trial {
    engine: Engine,
    slot: Arc<Mutex<Slot>>,
    current: Option<Arc<View>>,
}

fn text<'a>(p: *const c_char) -> &'a str {
    if p.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(p) }.to_str().unwrap_or("")
    }
}

fn give(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).unwrap_or_default().into_raw()
}

fn json_of(v: &mut View) -> &mut Value {
    match v {
        View::Word(w) => &mut w.json,
        View::Sheet(s) => &mut s.json,
    }
}

fn publish(slot: &Mutex<Slot>, mut v: View) {
    let Ok(mut s) = slot.lock() else { return };
    if let Some(mut earlier) = s.newest.take() {
        let old = json_of(&mut earlier)["note"].as_str().unwrap_or("").to_owned();
        let new = json_of(&mut v)["note"].as_str().unwrap_or("").to_owned();
        json_of(&mut v)["note"] = json!([old, new].join(" ").trim());
        if let (View::Sheet(v), View::Sheet(earlier)) = (&mut v, &earlier) {
            v.keep_news_of(earlier);
        }
    }
    s.newest = Some(v);
    if let Some(l) = &s.listener {
        (l.notify)(l.ctx);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_open(
    path: *const c_char,
    width: f32,
    notify: extern "C" fn(*mut c_void),
    ctx: *mut c_void,
) -> *mut Trial {
    let path = text(path).to_owned();
    let slot = Arc::new(Mutex::new(Slot {
        newest: None,
        listener: Some(Listener { ctx, notify }),
    }));
    let to = slot.clone();
    let engine = if path.ends_with(".xlsx") {
        sheet::Sheet::open(&path)
            .map(|s| Engine::Sheet(sheet::start(s, move |v| publish(&to, View::Sheet(v))), 0))
    } else {
        word::Word::open(&path, width, true).map(|w| {
            Engine::Word(
                word::start(w, move |v| publish(&to, View::Word(v))),
                Desk::default(),
            )
        })
    };
    match engine {
        Ok(engine) => Box::into_raw(Box::new(Trial {
            engine,
            slot,
            current: None,
        })),
        Err(e) => {
            eprintln!("edittrial open {path}: {e}");
            std::ptr::null_mut()
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_close(t: *mut Trial) {
    let t = unsafe { Box::from_raw(t) };
    if let Ok(mut s) = t.slot.lock() {
        s.listener = None;
    }
}

macro_rules! trial {
    ($t:expr) => {
        unsafe { &mut *$t }
    };
}

fn to_word(t: &mut Trial, input: Input) -> u64 {
    let Engine::Word(send, desk) = &mut t.engine else {
        return 0;
    };
    desk.give(input, &mut |op| drop(send.send(op)));
    desk.sent
}

fn to_sheet(t: &mut Trial, op: sheet::Op) -> u64 {
    let Engine::Sheet(send, sent) = &mut t.engine else {
        return 0;
    };
    *sent += 1;
    let _ = send.send(op);
    *sent
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_adopt(t: *mut Trial) -> *mut c_char {
    let t = trial!(t);
    let Some(v) = t.slot.lock().ok().and_then(|mut s| s.newest.take()) else {
        return give("{}".into());
    };
    let mut json = match (&v, &mut t.engine) {
        (View::Word(w), Engine::Word(send, desk)) => {
            desk.adopt(w, &mut |op| drop(send.send(op)));
            w.json.clone()
        }
        (View::Sheet(s), _) => s.json.clone(),
        _ => json!({}),
    };
    if let Engine::Word(_, desk) = &mut t.engine {
        json["interrupted"] = json!(std::mem::take(&mut desk.reset));
    }
    t.current = Some(Arc::new(v));
    give(json.to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_ime(
    t: *mut Trial,
    preedit: *const c_char,
    commit: *const c_char,
    from: i32,
    len: i32,
    place: i32,
) -> u64 {
    let input = Input::Ime {
        preedit: text(preedit).into(),
        commit: text(commit).into(),
        from,
        len,
        place,
    };
    to_word(trial!(t), input)
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_typed(t: *mut Trial, typed: *const c_char) -> u64 {
    to_word(trial!(t), Input::Typed(text(typed).into()))
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_key(t: *mut Trial, enter: bool) -> u64 {
    to_word(trial!(t), if enter { Input::Enter } else { Input::Backspace })
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_touch(t: *mut Trial, kind: i32, x: f32, y: f32) -> u64 {
    let touch = match kind {
        0 => word::Touch::Caret { x, y },
        1 => word::Touch::Word { x, y },
        2 => word::Touch::Grab { end: false },
        3 => word::Touch::Grab { end: true },
        4 => word::Touch::Drag { x, y },
        6 => word::Touch::Stretch { x, y },
        _ => word::Touch::Drop,
    };
    let t = trial!(t);
    match t.engine {
        Engine::Word(..) => to_word(t, Input::Touch(touch)),
        Engine::Sheet(..) => to_sheet(
            t,
            sheet::Op::Tap {
                x,
                y,
                select: kind == 0,
            },
        ),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_run(t: *mut Trial, id: *const c_char, params: *const c_char) -> u64 {
    let (id, params) = (text(id).to_owned(), text(params).to_owned());
    let t = trial!(t);
    let v: Value = serde_json::from_str(&params).unwrap_or_else(|_| json!({}));
    match (&t.engine, id.as_str()) {
        (Engine::Word(..), "save") => to_word(t, Input::Save(params)),
        (Engine::Word(..), _) => to_word(t, Input::Run(id, v)),
        (Engine::Sheet(..), "save") => to_sheet(t, sheet::Op::Save(params)),
        (Engine::Sheet(..), "try") => to_sheet(t, sheet::Op::Try(params)),
        (Engine::Sheet(..), "set") => {
            let get = |k: &str| v[k].as_str().unwrap_or("").to_owned();
            to_sheet(
                t,
                sheet::Op::Set {
                    cell: get("cell"),
                    input: get("input"),
                },
            )
        }
        (Engine::Sheet(..), _) => to_sheet(t, sheet::Op::Run(id, v)),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_surrounding(t: *mut Trial, cursor: *mut i32, anchor: *mut i32) -> *mut c_char {
    let Engine::Word(_, desk) = &trial!(t).engine else {
        return give(String::new());
    };
    unsafe { (*cursor, *anchor) = (desk.shadow.cursor(), desk.shadow.anchor()) };
    give(desk.shadow.surrounding())
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_selected(t: *mut Trial) -> *mut c_char {
    match trial!(t).current.as_deref() {
        Some(View::Word(w)) => give(w.selected.clone()),
        _ => give(String::new()),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_point(
    input: *const c_char,
    caret: i32,
    last: i32,
    name: *const c_char,
) -> *mut c_char {
    let last = usize::try_from(last).ok();
    match formula::point(text(input), caret.max(0) as usize, last, text(name)) {
        Some(p) => give(json!({"text": p.text, "caret": p.caret, "start": p.start}).to_string()),
        None => give("{}".into()),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_give_back(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_view(t: *mut Trial) -> *const View {
    trial!(t).current.clone().map_or(std::ptr::null(), Arc::into_raw)
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_view_drop(v: *const View) {
    drop(unsafe { Arc::from_raw(v) });
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_tile(v: *const View, x: f64, y: f64, w: u32, h: u32, scale: f64, out: *mut u8) {
    let px = match unsafe { &*v } {
        View::Word(d) => d.tile(x, y, w, h, scale),
        View::Sheet(d) => d.tile(x, y, w, h, scale),
    };
    if px.len() == w as usize * h as usize * 4 {
        unsafe { std::ptr::copy_nonoverlapping(px.as_ptr(), out, px.len()) };
    }
}
