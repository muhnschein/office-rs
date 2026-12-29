// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::SaveProblem;
use crate::region::Locale;
use crate::saving::{Accepted, Loss, Saver};
use crate::session::{Change, Failure, Refusal, Session};
use crate::sketching::{draw, Hint};
use crate::text::TextStep;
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
    pub heap_used: fn() -> u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Width(f64),
    Step(u64, Change),
    Save(Accepted),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub page: usize,
    pub cell: String,
    pub input: String,
}

pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Answered(u64, Result<(), Refusal>),
    Told(u64, Option<String>),
    Copied(u64, String),
    Saved(Result<Vec<Loss>, SaveProblem>),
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
            let (limits, heap_used) = (request.limits, request.heap_used);
            start("sketch", request.on_start, move || {
                draw(limits, heap_used, &heard, &tell)
            })?;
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
    let (mut session, mut saver) = Saver::open(request)?;
    session.set_width(request.width);
    tell(News::Shown(Arc::new(session.view()?)));
    while let Ok(job) = waiting.recv() {
        let jobs = newest_width_only(std::iter::once(job).chain(waiting.try_iter()).collect());
        let mut jobs = jobs.into_iter().peekable();
        let mut untold = Untold::default();
        while let Some(job) = jobs.next() {
            match job {
                Job::Width(width) => untold.stale |= session.set_width(width),
                Job::Step(number, change) if is_passed_over(&change, jobs.peek()) => {
                    untold.answers.push((number, Ok(())));
                }
                Job::Step(number, change) => {
                    let answer = session.step(number, &change);
                    if let Some(text) = answer.is_ok().then(|| session.copied(&change)).flatten() {
                        tell(News::Copied(number, text));
                    }
                    untold.answers.push((number, answer));
                    untold.stale = true;
                }
                Job::Save(accepted) => {
                    untold.tell(&mut session, tell)?;
                    let outcome = session.save(&mut saver, accepted);
                    untold.stale = outcome.is_ok();
                    untold.tell(&mut session, tell)?;
                    tell(News::Saved(outcome));
                }
            }
        }
        untold.tell(&mut session, tell)?;
    }
    Ok(())
}

fn is_passed_over(change: &Change, next: Option<&Job>) -> bool {
    matches!(
        (change, next),
        (
            Change::Text(TextStep::Drag(_)),
            Some(Job::Step(_, Change::Text(TextStep::Drag(_))))
        ) | (
            Change::Text(TextStep::Stretch(_)),
            Some(Job::Step(_, Change::Text(TextStep::Stretch(_))))
        )
    )
}

#[derive(Default)]
struct Untold {
    stale: bool,
    answers: Vec<(u64, Result<(), Refusal>)>,
}

impl Untold {
    fn tell(&mut self, session: &mut Session, tell: &impl Fn(News)) -> Result<(), Failure> {
        if std::mem::take(&mut self.stale) {
            tell(News::Shown(Arc::new(session.view()?)));
        }
        for (number, answer) in self.answers.drain(..) {
            tell(News::Answered(number, answer));
        }
        Ok(())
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
    use crate::text::Spot;
    use wordcraft_engine::doc::{Document, Pos};

    #[test]
    fn a_drag_is_passed_over_only_when_the_same_drag_goes_on() {
        let spot = || Spot {
            at: Pos::default(),
            caret: Pos::default(),
            seen: Arc::new(Document::new()),
        };
        let kinds = [TextStep::Drag, TextStep::Stretch, TextStep::Caret, TextStep::Word];
        for (first, kind) in kinds.iter().enumerate() {
            for (then, other) in kinds.iter().enumerate() {
                let next = Job::Step(2, Change::Text(other(spot())));
                let passed = is_passed_over(&Change::Text(kind(spot())), Some(&next));
                assert_eq!(passed, first == then && first < 2);
            }
        }
        let drag = Change::Text(TextStep::Drag(spot()));
        for next in [
            None,
            Some(Job::Save(Accepted::default())),
            Some(Job::Step(2, Change::Text(TextStep::Drop))),
        ] {
            assert!(!is_passed_over(&drag, next.as_ref()));
        }
    }

    #[test]
    fn only_the_newest_width_is_laid_out() {
        let save = || Job::Save(Accepted::default());
        let jobs = vec![Job::Width(1.0), save(), Job::Width(2.0), Job::Width(3.0), save()];
        assert_eq!(newest_width_only(jobs), [save(), Job::Width(3.0), save()]);
        assert_eq!(newest_width_only(vec![save()]), [save()]);
    }
}
