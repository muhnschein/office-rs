// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::heap;
use crate::screen::{parts, Part, Screen, TEXT_ZOOM, WIDTH};
use office_core::drawing::Stamp;
use office_core::{DocumentKind, Limits};
use office_engine::{Drawn, Engine, Failure, Locale, News, Painter, Request, View};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const DRAWING_THREADS: usize = 2;
const INSTALLED_FONTS: &str = "/usr/share/harbour-kirjo/fonts";
const REPOSITORY_FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../third_party/fonts");

pub const SHOWN: &str = "shown";
pub const BLANK: &str = "blank";
pub const HOLES: &str = "holes";
pub const MEMORY: &str = "memory";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub result: String,
    pub pages: usize,
    pub open: Duration,
    pub paint: Duration,
    pub peak_mib: u64,
}

impl Look {
    fn at_nothing(result: &str, open: Duration) -> Look {
        Look {
            result: result.to_owned(),
            pages: 0,
            open,
            paint: Duration::ZERO,
            peak_mib: 0,
        }
    }

    pub fn to_line(&self) -> String {
        let (open, paint) = (self.open.as_millis(), self.paint.as_millis());
        format!(
            "{}\t{open}\t{paint}\t{}\t{}",
            self.result, self.peak_mib, self.pages
        )
    }
}

enum Event {
    Opened(Result<Arc<View>, Failure>),
    Drawn(Drawn),
    Exhausted,
}

pub fn crash_on_panic() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        report(panic);
        std::process::abort();
    }));
}

pub fn use_the_apps_fonts() -> std::io::Result<()> {
    let folder = [INSTALLED_FONTS, REPOSITORY_FONTS]
        .map(Path::new)
        .into_iter()
        .find(|folder| folder.is_dir());
    if folder.is_some_and(office_engine::add_fonts) {
        return Ok(());
    }
    let message = format!("the app's fonts are not in {INSTALLED_FONTS}: install Kirjo first");
    Err(std::io::Error::other(message))
}

pub fn look(path: &Path, picture: Option<&Path>) -> std::io::Result<Look> {
    let limits = Limits::for_meminfo(&std::fs::read_to_string("/proc/meminfo").unwrap_or_default());
    let (tell, events) = channel();
    watch_heap(limits, tell.clone())?;
    let started = Instant::now();
    let engine = open(path, limits, tell.clone())?;
    let news = events.recv();
    let opened = started.elapsed();
    let mut look = match news {
        Ok(Event::Opened(Ok(view))) => show(path, view, &events, tell, picture)?,
        Ok(Event::Opened(Err(failure))) => Look::at_nothing(failure.name(), opened),
        Ok(Event::Exhausted | Event::Drawn(_)) | Err(_) => Look::at_nothing(MEMORY, opened),
    };
    look.open = opened;
    look.peak_mib = peak_mib(&std::fs::read_to_string("/proc/self/status").unwrap_or_default());
    drop(engine);
    Ok(look)
}

fn watch_heap(limits: Limits, tell: Sender<Event>) -> std::io::Result<()> {
    heap::set_budget(limits.heap_bytes);
    let watch = move || {
        heap::wait_until_exhausted(heap::Exhausted::default());
        tell.send(Event::Exhausted).unwrap_or_default();
    };
    thread::Builder::new()
        .name("memory".to_owned())
        .spawn(watch)
        .map(drop)
}

fn open(path: &Path, limits: Limits, tell: Sender<Event>) -> std::io::Result<Engine> {
    let request = Request {
        path: path.to_owned(),
        width: f64::from(WIDTH) / TEXT_ZOOM,
        limits,
        locale: Locale::default(),
        on_start: heap::limit_document_thread,
        heap_used: heap::used_bytes,
        heap_taken_here: heap::taken_here,
    };
    Engine::open(request, move |news| {
        let outcome = match news {
            News::Shown(view) => Ok(view),
            News::Failed(failure) => Err(failure),
            News::Answered(..) | News::Saved(_) | News::Told(..) | News::Copied(..) | News::Counted(_) => {
                return
            }
        };
        tell.send(Event::Opened(outcome)).unwrap_or_default();
    })
}

fn show(
    path: &Path,
    view: Arc<View>,
    events: &Receiver<Event>,
    tell: Sender<Event>,
    picture: Option<&Path>,
) -> std::io::Result<Look> {
    let name = path.to_string_lossy();
    let parts = DocumentKind::of_file_name(&name).map_or_else(Vec::new, |kind| parts(&view, kind));
    let started = Instant::now();
    let painter = Painter::start(DRAWING_THREADS, heap::limit_drawing_thread, move |drawn| {
        tell.send(Event::Drawn(drawn)).unwrap_or_default();
    })?;
    wish(&painter, &view, &parts);
    let drawn = wait_for(parts.len(), &painter, events);
    let paint = started.elapsed();
    let result = match drawn {
        Some(drawn) => judge(&parts, &drawn, picture)?,
        None => MEMORY,
    };
    Ok(Look {
        pages: view.page_count(),
        paint,
        ..Look::at_nothing(result, Duration::ZERO)
    })
}

fn wish(painter: &Painter, view: &Arc<View>, parts: &[Part]) {
    for of_page in parts.chunk_by(|one, next| one.page == next.page) {
        let Some(first) = of_page.first() else {
            continue;
        };
        let stamp = Stamp {
            revision: view.revision,
            page: first.page,
            zoom: first.zoom,
        };
        let tiles = of_page.iter().map(|part| part.tile).collect();
        painter.wish(first.page as u64, stamp, Arc::clone(view), tiles);
    }
}

fn wait_for(count: usize, painter: &Painter, events: &Receiver<Event>) -> Option<Vec<Drawn>> {
    let mut all = Vec::new();
    while all.len() < count {
        let Ok(Event::Drawn(drawn)) = events.recv() else {
            return None;
        };
        painter.delivered(drawn.viewer, drawn.stamp, drawn.tile);
        all.push(drawn);
    }
    Some(all)
}

fn judge(parts: &[Part], drawn: &[Drawn], picture: Option<&Path>) -> std::io::Result<&'static str> {
    let mut screen = Screen::new();
    let mut whole = !parts.is_empty();
    for part in parts {
        let found = drawn
            .iter()
            .find(|drawn| (drawn.stamp.page, drawn.tile) == (part.page, part.tile));
        whole &= found.is_some_and(|drawn| screen.put(part, &drawn.raster));
    }
    if let Some(picture) = picture {
        screen.save(picture)?;
    }
    Ok(match (whole, screen.is_blank()) {
        (false, _) => HOLES,
        (true, true) => BLANK,
        (true, false) => SHOWN,
    })
}

fn peak_mib(status: &str) -> u64 {
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|rest| rest.trim().strip_suffix("kB")?.trim().parse::<u64>().ok())
        .unwrap_or(0)
        / 1024
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_memory_is_read_from_the_kernels_status() {
        assert_eq!(
            peak_mib("VmPeak:\t999999 kB\nVmHWM:\t  204800 kB\nVmRSS:\t1 kB\n"),
            200
        );
        assert_eq!(peak_mib("nothing"), 0);
    }

    #[test]
    fn a_page_without_any_tile_is_a_hole() {
        assert_eq!(judge(&[], &[], None).unwrap(), HOLES);
    }
}
