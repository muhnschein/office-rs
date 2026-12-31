// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use office_core::Limits;
use office_engine::{Change, Engine, Format, Job, Locale, News, Request, TextStep, View};
use office_qt::heap;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::Duration;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const MIB: u64 = 1024 * 1024;
const HANG: Duration = Duration::from_secs(120);
const STEPS: u64 = 40;
const HEAP: u64 = 128 * MIB;

#[global_allocator]
static ALLOCATOR: heap::CountingHeap = heap::CountingHeap;

fn table(rows: usize, columns: usize) -> String {
    let cell = "<a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:t>Boats</a:t></a:r></a:p></a:txBody></a:tc>";
    let row = format!("<a:tr h=\"200000\">{}</a:tr>", cell.repeat(columns));
    format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"99\" name=\"Table\"/><p:cNvGraphicFramePr/><p:nvPr/>\
         </p:nvGraphicFramePr><p:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"9600000\" cy=\"6000000\"/></p:xfrm>\
         <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr/>\
         <a:tblGrid>{}</a:tblGrid>{}</a:tbl></a:graphicData></a:graphic></p:graphicFrame></p:spTree>",
        "<a:gridCol w=\"1200000\"/>".repeat(columns),
        row.repeat(rows)
    )
}

fn deck_with_a_table() -> Vec<u8> {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents/notes.pptx");
    let mut old = ZipArchive::new(Cursor::new(std::fs::read(sample).unwrap())).unwrap();
    let mut new = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..old.len() {
        let mut part = old.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let name = part.name().unwrap().to_string();
        if name == "ppt/slides/slide1.xml" {
            let slide = String::from_utf8(bytes).unwrap();
            bytes = slide.replace("</p:spTree>", &table(30, 8)).into_bytes();
        }
        new.start_file(name, SimpleFileOptions::default()).unwrap();
        new.write_all(&bytes).unwrap();
    }
    new.finish().unwrap().into_inner()
}

fn ask(engine: &Engine, news: &Receiver<News>, step: u64, text: TextStep) -> Arc<View> {
    assert!(engine.send(Job::Step(step, Change::Text(text))));
    let mut shown = None;
    loop {
        match news.recv_timeout(HANG).unwrap() {
            News::Shown(view) => shown = Some(view),
            News::Answered(answered, answer) => {
                assert_eq!((answered, answer), (step, Ok(())));
                return shown.unwrap();
            }
            _ => panic!("a step is answered"),
        }
    }
}

#[test]
fn undo_steps_of_a_large_table_stay_within_their_share_of_the_heap() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("table.pptx");
    std::fs::write(&path, deck_with_a_table()).unwrap();
    let (tell, news) = channel();
    let request = Request {
        path,
        width: 400.0,
        limits: Limits {
            heap_bytes: HEAP,
            ..Limits::for_memory(4096 * MIB)
        },
        on_start: || {},
        heap_used: heap::used_bytes,
        heap_taken_here: heap::taken_here,
        locale: Locale::default(),
        drafting: None,
    };
    let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
    let News::Shown(view) = news.recv_timeout(HANG).unwrap() else {
        panic!("a deck opens");
    };
    let spot = view.spot(0, 20.0, 12.0).unwrap();
    let held = ask(&engine, &news, 1, TextStep::Word(spot));
    assert_eq!(held.selected_text(), "Boats");
    drop((view, held));
    let before = heap::used_bytes();
    let mut undone = false;
    for step in 0..STEPS {
        undone = ask(&engine, &news, 2 + step, TextStep::Format(Format::Bold)).can_undo;
    }
    let kept = heap::used_bytes().saturating_sub(before);
    assert!(undone);
    assert!(kept < HEAP / 8, "{} MiB", kept / MIB);
    assert!(kept > HEAP / 64, "{} MiB", kept / MIB);
}
