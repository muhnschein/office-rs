// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::region::Locale;
use crate::session::{Change, Failure, Refusal, Saved, Session};
use crate::sketching::{draw, Hint};
use crate::view::View;
use office_core::{DocumentKind, Limits};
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
    Step(u64, Change),
    Save,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Result {
        page: usize,
        cell: String,
        input: String,
    },
    Copied {
        page: usize,
        area: String,
    },
}

pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Answered(u64, Result<(), Refusal>),
    Told(u64, Option<String>),
    Saved(Result<Saved, Failure>),
}

pub struct Engine {
    jobs: Sender<Job>,
    sketch: Option<Sender<Hint>>,
}

impl Engine {
    pub fn open(request: Request, tell: impl Fn(News) + Send + 'static) -> std::io::Result<Engine> {
        let (jobs, waiting) = channel();
        let is_sheet =
            DocumentKind::of_file_name(&request.path.to_string_lossy()) == Some(DocumentKind::Sheet);
        let sketch = if is_sheet {
            let (hints, heard) = channel();
            let news = hints.clone();
            let limits = request.limits;
            start("sketch", request.on_start, move || draw(limits, &heard, &tell))?;
            start("document", request.on_start, move || {
                read(&request, &waiting, &|told| drop(news.send(Hint::News(told))));
            })?;
            Some(hints)
        } else {
            start("document", request.on_start, move || {
                read(&request, &waiting, &tell)
            })?;
            None
        };
        Ok(Engine { jobs, sketch })
    }

    pub fn send(&self, job: Job) -> bool {
        if let (Some(sketch), Job::Step(number, change)) = (&self.sketch, &job) {
            drop(sketch.send(Hint::Step(*number, change.clone())));
        }
        self.jobs.send(job).is_ok()
    }

    pub fn ask(&self, number: u64, question: Question) -> bool {
        let asked = Hint::Ask(number, question);
        self.sketch
            .as_ref()
            .is_some_and(|sketch| sketch.send(asked).is_ok())
    }
}

fn start(name: &str, on_start: fn(), work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    let work = move || {
        on_start();
        work();
    };
    let thread = thread::Builder::new().name(name.to_owned());
    thread.stack_size(STACK_BYTES).spawn(work).map(drop)
}

fn read(request: &Request, waiting: &Receiver<Job>, tell: &impl Fn(News)) {
    let outcome = catch_unwind(AssertUnwindSafe(|| work(request, waiting, tell)));
    if let Err(failure) = outcome.unwrap_or(Err(Failure::Damaged)) {
        tell(News::Failed(failure));
    }
}

fn work(request: &Request, waiting: &Receiver<Job>, tell: &impl Fn(News)) -> Result<(), Failure> {
    let mut session = Session::open(&request.path, request.limits, &request.locale)?;
    session.set_width(request.width);
    tell(News::Shown(Arc::new(session.view()?)));
    while let Ok(job) = waiting.recv() {
        let jobs = newest_width_only(std::iter::once(job).chain(waiting.try_iter()).collect());
        let mut stale = false;
        let mut answers = Vec::new();
        for job in jobs {
            match job {
                Job::Width(width) => stale |= session.set_width(width),
                Job::Step(number, change) => {
                    answers.push((number, session.step(number, &change)));
                    stale = true;
                }
                Job::Save => tell(News::Saved(session.save())),
            }
        }
        if stale {
            tell(News::Shown(Arc::new(session.view()?)));
        }
        for (number, answer) in answers {
            tell(News::Answered(number, answer));
        }
    }
    Ok(())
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
