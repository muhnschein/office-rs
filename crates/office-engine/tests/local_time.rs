// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
use office_core::numbers::whole;
use office_core::tiles::Tile;
use office_core::Limits;
use office_engine::{Change, Engine, Job, Locale, News, Request, View};
use std::cell::Cell;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HANG: Duration = Duration::from_mins(1);
const DAYS_TO_1970: f64 = 25_569.0;
const ROUNDING: f64 = 1e-6;
const MARKED: [u8; 4] = [200, 30, 30, 255];

struct Clock {
    engine: Engine,
    news: Receiver<News>,
    steps: Cell<u64>,
}

impl Clock {
    fn open() -> Self {
        let (tell, news) = channel();
        let request = Request {
            path: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/documents/clock.xlsx"),
            width: 400.0,
            limits: Limits::for_memory(0),
            on_start: || {},
            heap_used: || 0,
            drafting: None,
            heap_taken_here: || 0,
            locale: Locale::default(),
        };
        let engine = Engine::open(request, move |event| tell.send(event).unwrap_or_default()).unwrap();
        let steps = Cell::new(0);
        assert!(matches!(news.recv_timeout(HANG).unwrap(), News::Shown(_)));
        Self { engine, news, steps }
    }

    fn view_after(&self, step: u64) -> Arc<View> {
        let mut shown = None;
        loop {
            match self.news.recv_timeout(HANG).unwrap() {
                News::Shown(view) => shown = Some(view),
                News::Answered(answered, outcome) => {
                    outcome.unwrap();
                    if answered == step {
                        return shown.unwrap();
                    }
                }
                News::Told(..) | News::Copied(..) | News::CellsCopied(..) => panic!("nothing was asked"),
                News::Failed(failure) => panic!("{failure:?}"),
                _ => panic!("unexpected news"),
            }
        }
    }

    fn set(&self, cell: &str, input: String) -> Arc<View> {
        let step = self.steps.get() + 1;
        self.steps.set(step);
        assert!(self.engine.send(Job::Step(
            step,
            Change::Cell {
                page: 0,
                cell: cell.to_owned(),
                input,
            }
        )));
        self.view_after(step)
    }

    fn result(&self, formula: &str) -> f64 {
        self.set("A2", String::new());
        let view = self.set("A2", formula.to_owned());
        let (x, y) = (middle(&view, "A", true), middle(&view, "2", false));
        view.place(0, (x, y), (x, y)).unwrap().text.parse().unwrap()
    }
}

fn middle(view: &View, name: &str, across: bool) -> f64 {
    let (width, height) = view.page_size(0);
    let lines = if across {
        view.columns(0, 0.0, width)
    } else {
        view.rows(0, 0.0, height)
    };
    let line = lines.into_iter().find(|line| line.name == name).unwrap();
    line.start + line.size / 2.0
}

fn is_marked(view: &View) -> bool {
    let raster = view.paint(0, 1.0, Tile { column: 0, row: 0 });
    let (x, y) = (whole(middle(view, "B", true)), whole(middle(view, "1", false)));
    raster.rgba[(y * raster.width as usize + x) * 4..][..4] == MARKED
}

fn utc() -> f64 {
    DAYS_TO_1970
        + SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
            / 86_400.0
}

fn eventually(what: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < HANG, "{what}");
    }
}

#[test]
fn an_open_sheet_follows_the_time_zone_of_the_phone() {
    std::env::set_var("TZ", "UTC0");
    let clock = Clock::open();
    for (zone, hours) in [("EAST-14", 14.0), ("WEST+9:30", -9.5), ("UTC0", 0.0)] {
        std::env::set_var("TZ", zone);
        let local = || utc() + hours / 24.0;
        eventually(&format!("NOW() in {zone}"), || {
            let before = local();
            let found = clock.result("=TEXT(NOW(),\"0.0000000\")");
            (before - ROUNDING..=local() + ROUNDING).contains(&found)
        });
        eventually(&format!("TODAY() in {zone}"), || {
            let before = local().floor();
            let found = clock.result("=TEXT(TODAY(),\"0\")");
            (before..=local().floor()).contains(&found)
        });
        let view = clock.set("A1", utc().to_string());
        eventually(&format!("a colour that depends on the time in {zone}"), || {
            is_marked(&view) == (hours != 0.0)
        });
    }
}
