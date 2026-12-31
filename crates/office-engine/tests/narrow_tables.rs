// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use office_core::numbers::{real, whole};
use office_core::Limits;
use office_engine::{add_fonts, Engine, Job, Locale, News, Request, View};
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

const HANG: Duration = Duration::from_mins(2);

fn word_height(view: &View, word: &str) -> f64 {
    let (width, height) = view.page_size(0);
    let steps = |to: f64, by: f64| (1..whole(to / by)).map(move |step| real(step) * by);
    let lower = steps(height, 7.0).filter(|y| *y > height / 2.0);
    let mut points = lower.flat_map(|y| steps(width, 7.0).map(move |x| (x, y)));
    let found = points.find_map(|at| view.place(0, at, at).filter(|place| place.text == word));
    let areas = found.unwrap().areas;
    assert_eq!(areas.len(), 1, "{word}");
    areas[0].height
}

#[test]
fn words_in_many_narrow_columns_stay_whole_in_smaller_letters() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(add_fonts(&repository.join("third_party/fonts")));
    let (tell, news) = channel();
    let request = Request {
        path: repository.join("tests/documents/guide.docx"),
        width: 400.0,
        limits: Limits::for_memory(0),
        on_start: || {},
        heap_used: || 0,
        heap_taken_here: || 0,
        drafting: None,
        locale: Locale::default(),
    };
    let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
    let view = || match news.recv_timeout(HANG).unwrap() {
        News::Shown(view) => Some(view),
        _ => None,
    };
    assert!(view().is_some());
    let sizes = [900.0, 300.0, 188.5].map(|width| {
        assert!(engine.send(Job::Width(width)));
        let view = view().unwrap();
        ["January", "1390", "1836", "September"].map(|word| word_height(&view, word))[3]
    });
    assert!(
        sizes[1] < sizes[0] * 0.8 && sizes[1] > sizes[0] * 0.5 && sizes[2] > sizes[0] * 0.35,
        "{sizes:?}"
    );
}
