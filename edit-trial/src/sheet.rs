use crate::grid::{Paint, extent};
use gridcraft_engine::Session;
use gridcraft_engine::core::CellRef;
use gridcraft_engine::model::Workbook;
use serde_json::{Value, json};
use std::sync::mpsc::{Sender, channel};
use std::time::Instant;

pub enum Op {
    Tap { x: f32, y: f32, select: bool },
    Set { cell: String, input: String },
    Try(String),
    Run(String, Value),
    Save(String),
}

pub struct View {
    pub seq: u64,
    pub wb: Workbook,
    pub sheet: usize,
    pub json: Value,
}

pub struct Sheet {
    session: Session,
    seq: u64,
    tapped: Value,
    tried: Value,
    set: Value,
    note: String,
}

impl Sheet {
    pub fn open(path: &str) -> Result<Self, String> {
        let mut session = Session::new();
        session
            .execute("file.open", json!({"path": path}))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            session,
            seq: 0,
            tapped: Value::Null,
            tried: Value::Null,
            set: Value::Null,
            note: String::new(),
        })
    }

    fn wb(&self) -> &Workbook {
        &self.session.documents()[self.session.active_index()].wb
    }

    fn cell_at(&self, x: f32, y: f32) -> CellRef {
        let Some(sh) = self.wb().sheet(self.wb().active_sheet()) else {
            return CellRef::new(0, 0);
        };
        let find = |at: f32, last: u32, size: &dyn Fn(u32) -> f32| {
            let (mut i, mut edge) = (0, size(0));
            while edge <= at && i < last {
                i += 1;
                edge += size(i);
            }
            i
        };
        CellRef::new(
            find(y, 1_048_575, &|r| sh.row_height(r)),
            find(x, 16_383, &|c| sh.col_width(c)),
        )
    }

    fn rect(&self, c: CellRef) -> Value {
        let Some(sh) = self.wb().sheet(self.wb().active_sheet()) else {
            return Value::Null;
        };
        let x: f32 = (0..c.col).map(|i| sh.col_width(i)).sum();
        let y: f32 = (0..c.row).map(|i| sh.row_height(i)).sum();
        json!({"x": x, "y": y, "w": sh.col_width(c.col), "h": sh.row_height(c.row)})
    }

    fn active(&self) -> CellRef {
        self.session.documents()[self.session.active_index()]
            .selection
            .active
    }

    fn run(&mut self, id: &str, v: Value) -> Value {
        match self.session.execute(id, v) {
            Ok(v) => v,
            Err(e) => {
                self.note = e.to_string();
                Value::Null
            }
        }
    }

    pub fn apply(&mut self, op: Op) {
        self.seq += 1;
        match op {
            Op::Tap { x, y, select } => {
                let c = self.cell_at(x, y);
                if select {
                    self.run("selection.set", json!({"cell": c.a1()}));
                } else {
                    self.tapped = json!({"name": c.a1(), "rect": self.rect(c)});
                }
            }
            Op::Set { cell, input } => {
                let done = self
                    .session
                    .execute("cell.set", json!({"cell": cell, "input": input}));
                self.set = json!({"cell": cell, "error": done.err().map(|e| e.to_string())});
            }
            Op::Try(input) => {
                let at = self.active().a1();
                let v = self
                    .session
                    .execute("formulas.evaluate", json!({"formula": input, "cell": at}));
                self.tried = shown(v.map_err(|e| e.to_string()));
                self.tried["input"] = json!(input);
            }
            Op::Run(id, v) => {
                self.run(&id, v);
            }
            Op::Save(path) => {
                let saved = gridcraft_engine::io::save_bytes(self.wb(), &path).map_err(|e| e.to_string());
                self.note = match saved.and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
                    Ok(()) => format!("saved {path}"),
                    Err(e) => format!("save: {e}"),
                };
            }
        }
    }

    pub fn view(&mut self) -> View {
        let at = self.active();
        let wb = self.wb().clone();
        let sheet = wb.active_sheet();
        let (w, h, input, shown) = wb
            .sheet(sheet)
            .map_or((1.0, 1.0, String::new(), String::new()), |sh| {
                let (w, h) = extent(sh);
                let style = wb.styles.get(sh.style_id(at));
                let shown =
                    gridcraft_engine::display::format(&sh.value(at), style.num_fmt.as_str(), &wb).text;
                (
                    w + 400.0,
                    h + 600.0,
                    gridcraft_engine::display::edit_text(&wb, sh, at),
                    shown.to_string(),
                )
            });
        let d = &self.session.documents()[self.session.active_index()];
        let json = json!({
            "seq": self.seq, "w": w, "h": h, "cell": at.a1(), "rect": self.rect(at), "input": input, "shown": shown,
            "tapped": self.tapped.take(), "tried": self.tried.take(), "set": self.set.take(), "undo": !d.undo.is_empty(),
            "note": std::mem::take(&mut self.note),
        });
        View {
            seq: self.seq,
            wb,
            sheet,
            json,
        }
    }
}

fn shown(result: Result<Value, String>) -> Value {
    match result {
        Err(e) => json!({"error": e}),
        Ok(Value::Object(o)) if o.contains_key("error") => json!({"error": o["error"]}),
        Ok(Value::Null) => json!({"value": "0"}),
        Ok(Value::String(s)) => json!({"value": s}),
        Ok(v) => {
            let text = v.as_f64().map_or_else(|| v.to_string(), |n| n.to_string());
            json!({"value": text})
        }
    }
}

impl View {
    pub fn keep_news_of(&mut self, earlier: &Self) {
        for key in ["tapped", "tried", "set"] {
            if self.json[key].is_null() {
                self.json[key] = earlier.json[key].clone();
            }
        }
    }

    pub fn tile(&self, x: f64, y: f64, w: u32, h: u32, scale: f64) -> Vec<u8> {
        Paint { wb: &self.wb }.viewport(self.sheet, x / scale, y / scale, w, h, scale)
    }
}

pub fn start(mut sheet: Sheet, publish: impl Fn(View) + Send + 'static) -> Sender<Op> {
    let (send, receive) = channel::<Op>();
    std::thread::spawn(move || {
        publish(sheet.view());
        while let Ok(op) = receive.recv() {
            let begin = Instant::now();
            sheet.apply(op);
            for op in receive.try_iter() {
                sheet.apply(op);
            }
            let edit_ms = begin.elapsed().as_secs_f64() * 1e3;
            let mut view = sheet.view();
            view.json["editMs"] = json!(edit_ms);
            view.json["layoutMs"] = json!(begin.elapsed().as_secs_f64() * 1e3 - edit_ms);
            publish(view);
        }
    });
    send
}
