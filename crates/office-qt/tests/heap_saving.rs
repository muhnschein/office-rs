// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
use office_core::Limits;
use office_engine::{Accepted, Change, Engine, Job, Locale, News, Request, SaveProblem, TextStep, View};
use office_qt::heap::{self, Exhausted};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const MIB: usize = 1024 * 1024;
const HANG: Duration = Duration::from_mins(2);

#[global_allocator]
static HEAP: heap::CountingHeap = heap::CountingHeap;
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

type Outcome = Result<(), SaveProblem>;
type Made<'a> = &'a dyn Fn() -> Vec<u8>;

fn noise(bytes: usize) -> Vec<u8> {
    let mut state = 88_172_645_463_325_252_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    };
    (0..bytes / 8).flat_map(|_| next()).collect()
}

fn remade(name: &str, change: impl Fn(&str, &mut Vec<u8>)) -> Vec<u8> {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents");
    let sample = std::fs::read(sample.join(name)).unwrap();
    let mut old = ZipArchive::new(Cursor::new(sample)).unwrap();
    let mut new = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for index in 0..old.len() {
        let mut part = old.by_index(index).unwrap();
        let mut bytes = Vec::new();
        part.read_to_end(&mut bytes).unwrap();
        let name = part.name().unwrap().to_string();
        change(&name, &mut bytes);
        new.start_file(name, stored).unwrap();
        new.write_all(&bytes).unwrap();
    }
    new.finish().unwrap().into_inner()
}

fn photos(bytes: usize) -> Vec<u8> {
    let photo = noise(bytes);
    remade("pictures.docx", |name, part| {
        if name == "word/media/image1.png" {
            part.extend(&photo);
        }
    })
}

fn paragraphs(count: usize) -> Vec<u8> {
    let paragraph = |number| format!("<w:p><w:r><w:t>{number} beds of leeks</w:t></w:r></w:p>");
    let text = (0..count).map(paragraph).collect::<String>();
    remade("letter.docx", |name, part| {
        if name == "word/document.xml" {
            let whole = String::from_utf8(part.clone()).unwrap();
            let (head, body) = whole.split_once("<w:body>").unwrap();
            let (_, end) = body.split_at(body.rfind("<w:sectPr").unwrap());
            *part = format!("{head}<w:body>{text}{end}").into_bytes();
        }
    })
}

fn odt(text: &str) -> Vec<u8> {
    remade("notes.odt", |name, part| {
        if name == "content.xml" {
            let whole = String::from_utf8(part.clone()).unwrap();
            let (start, end) = whole.split_at(whole.rfind("</office:text>").unwrap());
            *part = format!("{start}{text}{end}").into_bytes();
        }
    })
}

fn odt_paragraphs(count: usize) -> Vec<u8> {
    let paragraph = |number| format!("<text:p>{number} beds of leeks</text:p>");
    odt(&(0..count).map(paragraph).collect::<String>())
}

fn odt_photos(bytes: usize) -> Vec<u8> {
    let mut picture = Vec::new();
    let mut letter = ZipArchive::new(Cursor::new(photos(bytes))).unwrap();
    let mut part = letter.by_name("word/media/image1.png").unwrap();
    part.read_to_end(&mut picture).unwrap();
    let frame = concat!(
        "<text:p><draw:frame text:anchor-type=\"as-char\" svg:width=\"5cm\" svg:height=\"5cm\">",
        "<draw:image xlink:href=\"Pictures/photo.png\" xlink:type=\"simple\"/>",
        "</draw:frame></text:p>"
    );
    let mut file = ZipWriter::new_append(Cursor::new(odt(frame))).unwrap();
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    file.start_file("Pictures/photo.png", stored).unwrap();
    file.write_all(&picture).unwrap();
    file.finish().unwrap().into_inner()
}

enum Heard {
    News(News),
    Stopped(Exhausted),
}

struct Desk {
    engine: Engine,
    heard: Receiver<Heard>,
}

impl Desk {
    fn open(path: PathBuf, heap_bytes: usize, tell: Sender<Heard>, heard: Receiver<Heard>) -> Self {
        heap::set_budget(heap_bytes as u64);
        let request = Request {
            path,
            width: 400.0,
            limits: Limits {
                heap_bytes: heap_bytes as u64,
                file_bytes: heap_bytes as u64,
                picture_bytes: heap_bytes as u64 / 4,
                cell_characters: 1024,
            },
            on_start: heap::limit_document_thread,
            heap_used: heap::used_bytes,
            drafting: None,
            heap_taken_here: heap::taken_here,
            locale: Locale::default(),
        };
        let tell = move |news| tell.send(Heard::News(news)).unwrap_or_default();
        let engine = Engine::open(request, tell).unwrap();
        Self { engine, heard }
    }

    fn hear<T>(&self, wanted: impl Fn(News) -> Option<T>) -> T {
        loop {
            match self.heard.recv_timeout(HANG).unwrap() {
                Heard::News(News::Failed(failure)) => panic!("{failure:?}"),
                Heard::Stopped(exhausted) => panic!("{exhausted:?}"),
                Heard::News(news) => {
                    if let Some(found) = wanted(news) {
                        return found;
                    }
                }
            }
        }
    }

    fn write(&self, text: &str) {
        self.step(TextStep::Paste(text.to_owned()));
    }

    fn step(&self, step: TextStep) {
        assert!(self.engine.send(Job::Step(1, Change::Text(step))));
        self.hear(|news| matches!(news, News::Answered(1, Ok(()))).then_some(()));
    }

    fn copy_and_cut_all(&self, view: &View) {
        let (width, height) = view.page_size(0);
        self.step(TextStep::Word(view.spot(0, 0.0, 0.0).unwrap()));
        self.step(TextStep::Stretch(view.spot(0, width, height).unwrap()));
        for _ in 0..2 {
            self.step(TextStep::Copy(String::new()));
        }
        self.step(TextStep::Cut(String::new()));
        self.step(TextStep::Paste(String::new()));
    }

    fn save(&self, accepted: Accepted) -> Outcome {
        assert!(self.engine.send(Job::Save(accepted)));
        self.hear(|news| match news {
            News::Saved(outcome) => Some(outcome),
            _ => None,
        })
    }
}

type Edits<'a> = &'a dyn Fn(&Desk, &View);

fn saved_within(path: &Path, heap_bytes: usize, edits: Edits) -> Vec<Outcome> {
    let (tell, heard) = channel();
    let alarm = tell.clone();
    thread::spawn(move || {
        let exhausted = heap::wait_until_exhausted(Exhausted::default());
        alarm.send(Heard::Stopped(exhausted)).unwrap_or_default();
    });
    let desk = Desk::open(path.to_owned(), heap_bytes, tell, heard);
    let view = desk.hear(|news| match news {
        News::Shown(view) => Some(view),
        _ => None,
    });
    edits(&desk, &view);
    let mut outcomes = vec![desk.save(Accepted::default())];
    if let Err(lossy @ SaveProblem::Lossy(_)) = outcomes[0].clone() {
        outcomes.push(desk.save(Accepted::default().and(lossy)));
    }
    desk.write("more ");
    outcomes
}

fn strictness(outcomes: &[Outcome]) -> usize {
    match outcomes {
        [Ok(())] => 0,
        [Err(SaveProblem::Lossy(_)), Ok(())] => 1,
        [Err(SaveProblem::Memory)] => 2,
        other => panic!("{other:?}"),
    }
}

fn strictness_with_less_and_less(name: &str, made: Made, edits: Edits, heaps_mib: &[usize]) -> Vec<usize> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(name);
    heap::set_budget(u64::MAX);
    std::fs::write(&path, made()).unwrap();
    let save = |heap_mib: &usize| strictness(&saved_within(&path, heap_mib * MIB, edits));
    heaps_mib.iter().map(save).collect()
}

#[test]
fn no_save_runs_out_of_memory_however_little_is_left() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let photos = || photos(17 * MIB);
    let text = || paragraphs(3000);
    let lines = "Leeks and onions\n".repeat(1500);
    let copy_and_write = |desk: &Desk, view: &View| {
        desk.copy_and_cut_all(view);
        desk.write("leeks ");
    };
    let write_lines = |desk: &Desk, _: &View| desk.write(&lines);
    let of_photos =
        strictness_with_less_and_less("a.docx", &photos, &copy_and_write, &[400, 220, 180, 120, 80]);
    let of_text = strictness_with_less_and_less("a.docx", &text, &write_lines, &[240, 90, 70]);
    for found in [&of_photos, &of_text] {
        assert!(found.is_sorted(), "{found:?}");
        assert_eq!((found.first(), found.last()), (Some(&0), Some(&2)), "{found:?}");
    }
    assert!(of_photos.contains(&1), "{of_photos:?}");
}

#[test]
fn no_save_of_an_odt_runs_out_of_memory_right_after_another_file() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let write = |desk: &Desk, _: &View| desk.write("leeks ");
    let text = || odt_paragraphs(3000);
    let photos = || odt_photos(40 * MIB);
    let of_photos = strictness_with_less_and_less("a.odt", &photos, &write, &[480, 280]);
    assert_eq!(of_photos, [0, 2]);
    let of_text = strictness_with_less_and_less("a.odt", &text, &write, &[130, 66, 58]);
    assert!(of_text.is_sorted() && of_text[0] == 0, "{of_text:?}");
}
