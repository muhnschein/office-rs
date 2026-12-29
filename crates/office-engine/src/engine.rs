// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::session::{Change, Failure, Saved, Session};
use crate::view::View;
use office_core::Limits;
use rustix::process::{setpriority_process, Pid};
use rustix::thread::gettid;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread;

const LEFT_BEHIND: i32 = 19;
const STACK_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Request {
    pub path: PathBuf,
    pub width: f64,
    pub limits: Limits,
    pub on_start: fn(),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Width(f64),
    Change(Change),
    Save,
}

pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Changed(Change, Result<(), Failure>),
    Saved(Result<Saved, Failure>),
}

pub struct Engine {
    jobs: Sender<Job>,
    thread: Arc<OnceLock<Pid>>,
}

impl Drop for Engine {
    fn drop(&mut self) {
        let still_works = Arc::strong_count(&self.thread) > 1;
        if let Some(id) = self.thread.get().filter(|_| still_works) {
            setpriority_process(Some(*id), LEFT_BEHIND).ok();
        }
    }
}

impl Engine {
    pub fn open(request: Request, tell: impl Fn(News) + Send + 'static) -> std::io::Result<Engine> {
        let (jobs, waiting) = channel();
        let thread = Arc::new(OnceLock::new());
        let own = Arc::clone(&thread);
        let work = move || {
            own.get_or_init(gettid);
            (request.on_start)();
            let outcome = catch_unwind(AssertUnwindSafe(|| work(&request, &waiting, &tell)));
            if let Err(failure) = outcome.unwrap_or(Err(Failure::Damaged)) {
                tell(News::Failed(failure));
            }
        };
        thread::Builder::new()
            .name("document".to_owned())
            .stack_size(STACK_BYTES)
            .spawn(work)?;
        Ok(Engine { jobs, thread })
    }

    pub fn send(&self, job: Job) -> bool {
        self.jobs.send(job).is_ok()
    }
}

fn work(request: &Request, waiting: &Receiver<Job>, tell: &impl Fn(News)) -> Result<(), Failure> {
    let mut session = Session::open(&request.path, request.limits)?;
    session.set_width(request.width);
    tell(News::Shown(Arc::new(session.view()?)));
    while let Ok(job) = waiting.recv() {
        let jobs = newest_width_only(std::iter::once(job).chain(waiting.try_iter()).collect());
        if run_all(&mut session, jobs, tell) {
            tell(News::Shown(Arc::new(session.view()?)));
        }
    }
    Ok(())
}

fn run_all(session: &mut Session, jobs: Vec<Job>, tell: &impl Fn(News)) -> bool {
    let mut stale = false;
    for job in jobs {
        stale |= run(session, job, tell);
    }
    stale
}

fn run(session: &mut Session, job: Job, tell: &impl Fn(News)) -> bool {
    match job {
        Job::Width(width) => session.set_width(width),
        Job::Change(change) => {
            let done = session.change(&change);
            tell(News::Changed(change, done));
            done.is_ok()
        }
        Job::Save => {
            tell(News::Saved(session.save()));
            false
        }
    }
}

fn newest_width_only(mut jobs: Vec<Job>) -> Vec<Job> {
    let newest = jobs.iter().rposition(|job| matches!(job, Job::Width(_)));
    let mut at = 0;
    jobs.retain(|job| {
        let keep = !matches!(job, Job::Width(_)) || Some(at) == newest;
        at += 1;
        keep
    });
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::process::getpriority_process;

    #[test]
    fn two_changes_at_once_are_shown_too() {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let mut session = Session::from_bytes("budget.xlsx", bytes.to_vec(), Limits::for_memory(0)).unwrap();
        let change = |cell: &str| {
            Job::Change(Change::Cell {
                page: 0,
                cell: cell.to_owned(),
                input: "1".to_owned(),
            })
        };
        assert!(run_all(&mut session, vec![change("B3"), change("B4")], &|_| {}));
        assert!(run_all(&mut session, vec![change("B3"), Job::Save], &|_| {}));
        assert!(!run_all(&mut session, vec![Job::Save, Job::Save], &|_| {}));
    }

    #[test]
    fn only_the_newest_width_is_laid_out() {
        let jobs = vec![
            Job::Width(1.0),
            Job::Save,
            Job::Width(2.0),
            Job::Width(3.0),
            Job::Save,
        ];
        assert_eq!(newest_width_only(jobs), [Job::Save, Job::Width(3.0), Job::Save]);
        assert_eq!(newest_width_only(vec![Job::Save]), [Job::Save]);
    }

    #[test]
    fn a_document_left_while_it_works_gives_way_to_the_next() {
        let (tell, news) = channel();
        let (go_on, left) = channel::<()>();
        let left = std::sync::Mutex::new(left);
        let own_priority = || getpriority_process(Some(gettid())).unwrap();
        let request = Request {
            path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents/hives.txt").into(),
            width: 400.0,
            limits: Limits::for_memory(0),
            on_start: || {},
        };
        let engine = Engine::open(request, move |_| {
            tell.send(own_priority()).unwrap();
            assert!(left.lock().unwrap().recv().is_err());
            tell.send(own_priority()).unwrap();
        })
        .unwrap();
        assert_eq!(news.recv(), Ok(own_priority()));
        drop(engine);
        drop(go_on);
        assert_eq!(news.recv(), Ok(LEFT_BEHIND));
    }
}
