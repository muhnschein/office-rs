// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::SaveProblem;
use crate::saving::{Accepted, Loss, Saver};
use crate::session::{Change, Failure, Refusal, Session};
use crate::text::TextStep;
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
    pub on_start: fn(),
    pub heap_used: fn() -> u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Width(f64),
    Step(u64, Change),
    Save(Accepted),
}

pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Answered(u64, Result<(), Refusal>),
    Saved(Result<Vec<Loss>, SaveProblem>),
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
                    untold.answers.push((number, session.step(number, &change)));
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
    use crate::text::{Spot, TextSpot};
    use wordcraft_engine::doc::{Document, Pos};

    #[test]
    fn a_drag_is_passed_over_only_when_the_same_drag_goes_on() {
        let spot = || {
            Spot::Text(TextSpot {
                at: Pos::default(),
                caret: Pos::default(),
                seen: Arc::new(Document::new()),
            })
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
