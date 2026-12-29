// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::region::Locale;
use crate::session::{Change, Failure, Saved, Session};
use crate::view::View;
use office_core::Limits;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;

const STACK_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Request {
    pub path: PathBuf,
    pub width: f64,
    pub limits: Limits,
    pub locale: Locale,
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
}

impl Engine {
    pub fn open(request: Request, tell: impl Fn(News) + Send + 'static) -> std::io::Result<Engine> {
        let (jobs, waiting) = channel();
        let work = move || {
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
        Ok(Engine { jobs })
    }

    pub fn send(&self, job: Job) -> bool {
        self.jobs.send(job).is_ok()
    }
}

fn work(request: &Request, waiting: &Receiver<Job>, tell: &impl Fn(News)) -> Result<(), Failure> {
    let mut session = Session::open(&request.path, request.limits, &request.locale)?;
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

    #[test]
    fn two_changes_at_once_are_shown_too() {
        let bytes = include_bytes!("../../../tests/documents/budget.xlsx");
        let mut session = Session::from_bytes(
            "budget.xlsx",
            bytes.to_vec(),
            Limits::for_memory(0),
            &Locale::default(),
        )
        .unwrap();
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
}
