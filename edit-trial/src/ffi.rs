use crate::shadow::{ImeEvent, Shadow};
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
    Word(Sender<word::Op>),
    Sheet(Sender<sheet::Op>),
}

pub struct Trial {
    engine: Engine,
    newest: Arc<Mutex<Option<Arc<View>>>>,
    current: Option<Arc<View>>,
    shadow: Shadow,
}

struct Listener {
    ctx: *mut c_void,
    notify: extern "C" fn(*mut c_void),
}

unsafe impl Send for Listener {}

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

#[unsafe(no_mangle)]
pub extern "C" fn trial_open(
    path: *const c_char,
    width: f32,
    notify: extern "C" fn(*mut c_void),
    ctx: *mut c_void,
) -> *mut Trial {
    let path = text(path).to_owned();
    let newest: Arc<Mutex<Option<Arc<View>>>> = Arc::default();
    let slot = newest.clone();
    let listener = Listener { ctx, notify };
    let publish = move |v: View| {
        let listener = &listener;
        if let Ok(mut s) = slot.lock() {
            *s = Some(Arc::new(v));
        }
        (listener.notify)(listener.ctx);
    };
    let engine = if path.ends_with(".xlsx") {
        sheet::Sheet::open(&path).map(|s| Engine::Sheet(sheet::start(s, move |v| publish(View::Sheet(v)))))
    } else {
        word::Word::open(&path, width, true)
            .map(|w| Engine::Word(word::start(w, move |v| publish(View::Word(v)))))
    };
    match engine {
        Ok(engine) => Box::into_raw(Box::new(Trial {
            engine,
            newest,
            current: None,
            shadow: Shadow::default(),
        })),
        Err(e) => {
            eprintln!("edittrial open {path}: {e}");
            std::ptr::null_mut()
        }
    }
}

macro_rules! trial {
    ($t:expr) => {
        unsafe { &mut *$t }
    };
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_adopt(t: *mut Trial) -> *mut c_char {
    let t = trial!(t);
    let Some(v) = t.newest.lock().ok().and_then(|mut s| s.take()) else {
        return give("{}".into());
    };
    let mut json = match &*v {
        View::Word(w) => w.json.clone(),
        View::Sheet(s) => s.json.clone(),
    };
    if let View::Word(w) = &*v {
        json["interrupted"] = json!(t.shadow.adopt(&w.para, w.seq));
        json["settled"] = json!(w.seq == t.shadow.settled());
    }
    t.current = Some(v);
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
    let t = trial!(t);
    let Engine::Word(send) = &t.engine else { return 0 };
    for e in t.shadow.ime(&ImeEvent {
        preedit: text(preedit),
        commit: text(commit),
        from,
        len,
        place,
    }) {
        let _ = send.send(word::Op::Edit(e));
    }
    t.shadow.sent
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_key(t: *mut Trial, enter: bool) -> u64 {
    let t = trial!(t);
    let Engine::Word(send) = &t.engine else { return 0 };
    let e = if enter {
        t.shadow.enter()
    } else {
        t.shadow.backspace()
    };
    let _ = send.send(word::Op::Edit(e));
    t.shadow.sent
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_touch(t: *mut Trial, kind: i32, x: f32, y: f32) {
    let op = match kind {
        0 => word::Touch::Caret { x, y },
        1 => word::Touch::Word { x, y },
        2 => word::Touch::Grab { end: false },
        3 => word::Touch::Grab { end: true },
        4 => word::Touch::Drag { x, y },
        _ => word::Touch::Drop,
    };
    match &trial!(t).engine {
        Engine::Word(send) => drop(send.send(word::Op::Touch(op))),
        Engine::Sheet(send) => drop(send.send(sheet::Op::Tap {
            x,
            y,
            select: kind == 0,
        })),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_run(t: *mut Trial, id: *const c_char, params: *const c_char) {
    let (id, params) = (text(id).to_owned(), text(params).to_owned());
    match (&trial!(t).engine, id.as_str()) {
        (Engine::Word(s), "save") => drop(s.send(word::Op::Save(params))),
        (Engine::Sheet(s), "save") => drop(s.send(sheet::Op::Save(params))),
        (Engine::Sheet(s), "set") => drop(s.send(sheet::Op::Set(params))),
        (Engine::Sheet(s), "try") => drop(s.send(sheet::Op::Try(params))),
        (engine, _) => {
            let v: Value = serde_json::from_str(&params).unwrap_or_else(|_| json!({}));
            match engine {
                Engine::Word(s) => drop(s.send(word::Op::Run(id, v))),
                Engine::Sheet(s) => drop(s.send(sheet::Op::Run(id, v))),
            }
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_surrounding(t: *mut Trial, cursor: *mut i32, anchor: *mut i32) -> *mut c_char {
    let s = &trial!(t).shadow;
    unsafe { (*cursor, *anchor) = (s.cursor(), s.anchor()) };
    give(s.surrounding())
}

#[unsafe(no_mangle)]
pub extern "C" fn trial_composing(t: *mut Trial) -> bool {
    trial!(t).shadow.composing()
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
    match formula::point(
        text(input),
        caret.max(0) as usize,
        usize::try_from(last).ok(),
        text(name),
    ) {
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
pub extern "C" fn trial_view_seq(v: *const View) -> u64 {
    match unsafe { &*v } {
        View::Word(w) => w.seq,
        View::Sheet(s) => s.seq,
    }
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
