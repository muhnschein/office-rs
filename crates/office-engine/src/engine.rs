// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::SaveProblem;
use crate::painter::STACK_BYTES;
use crate::printed::PrintedPages;
use crate::region::Locale;
use crate::saving::{Accepted, Saver};
use crate::session::{Change, Failure, Refusal, Session};
use crate::sketching::{draw, Hint};
use crate::text::TextStep;
use crate::view::View;
use office_core::{DocumentKind, Format, Limits};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use stop::{Wanted, Watch};

#[derive(Clone, Debug)]
pub struct Request {
    pub path: PathBuf,
    pub width: f64,
    pub limits: Limits,
    pub locale: Locale,
    pub on_start: fn(),
    pub heap_used: fn() -> u64,
    pub heap_taken_here: fn() -> i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Width(f64),
    Step(u64, Change),
    Save(Accepted),
    CountPages,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub page: usize,
    pub cell: String,
    pub input: String,
}

impl Job {
    fn must_finish(&self) -> bool {
        matches!(self, Job::Save(_))
    }
}

struct Order {
    job: Job,
    owed: Option<Wanted>,
}

pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Answered(u64, Result<(), Refusal>),
    Told(u64, Option<String>),
    Copied(u64, String),
    Saved(Result<(), SaveProblem>),
    Counted(Arc<PrintedPages>),
}

pub struct Engine {
    orders: Sender<Order>,
    sketch: Option<Sender<Hint>>,
    open: Wanted,
}

impl Engine {
    pub fn open(request: Request, tell: impl Fn(News) + Send + 'static) -> std::io::Result<Engine> {
        let (orders, waiting) = channel();
        let open = Wanted::default();
        let watch = open.watch();
        let sketch = if is_changeable_sheet(&request.path) {
            let (hints, heard) = channel();
            let news = hints.clone();
            let (limits, heap_used) = (request.limits, request.heap_used);
            start("sketch", request.on_start, move || {
                draw(limits, heap_used, &heard, &tell)
            })?;
            start("document", request.on_start, move || {
                read(watch, &request, &waiting, &|told| {
                    drop(news.send(Hint::News(told)))
                });
            })?;
            Some(hints)
        } else {
            start("document", request.on_start, move || {
                read(watch, &request, &waiting, &tell)
            })?;
            None
        };
        Ok(Engine { orders, sketch, open })
    }

    pub fn send(&self, job: Job) -> bool {
        if let (Some(sketch), Job::Step(number, change)) = (&self.sketch, &job) {
            drop(sketch.send(Hint::Step(*number, change.clone())));
        }
        let owed = job.must_finish().then(|| self.open.clone());
        self.orders.send(Order { job, owed }).is_ok()
    }

    pub fn ask(&self, number: u64, question: Question) -> bool {
        let asked = Hint::Ask(number, question);
        self.sketch
            .as_ref()
            .is_some_and(|sketch| sketch.send(asked).is_ok())
    }
}

fn is_changeable_sheet(path: &Path) -> bool {
    Format::of_file_name(&path.to_string_lossy())
        .is_some_and(|format| format.kind() == DocumentKind::Sheet && format.saved_as() == Some(format))
}

fn start(name: &str, on_start: fn(), work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    let work = move || {
        on_start();
        work();
    };
    let thread = thread::Builder::new().name(name.to_owned());
    thread.stack_size(STACK_BYTES).spawn(work).map(drop)
}

fn read(watch: Watch, request: &Request, waiting: &Receiver<Order>, tell: &impl Fn(News)) {
    let work = || watch.run(|| work(request, waiting, tell));
    let outcome = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Some(Err(Failure::Damaged)));
    if let Some(Err(failure)) = outcome {
        tell(News::Failed(failure));
    }
}

fn work(request: &Request, waiting: &Receiver<Order>, tell: &impl Fn(News)) -> Result<(), Failure> {
    let (mut session, mut saver) = Saver::open(request)?;
    session.set_width(request.width);
    tell(News::Shown(Arc::new(session.view()?)));
    while let Ok(order) = waiting.recv() {
        let orders = newest_width_only(std::iter::once(order).chain(waiting.try_iter()).collect());
        let mut orders = orders.into_iter().peekable();
        let mut untold = Untold::default();
        while let Some(Order { job, owed }) = orders.next() {
            match job {
                Job::Width(width) => untold.stale |= session.set_width(width),
                Job::Step(number, change) if is_passed_over(&change, orders.peek()) => {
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
                    let outcome = session.save(&mut saver, &accepted);
                    untold.stale = outcome.is_ok();
                    untold.tell(&mut session, tell)?;
                    tell(News::Saved(outcome));
                }
                Job::CountPages => {
                    untold.tell(&mut session, tell)?;
                    if let Some(pages) = session.printed_pages() {
                        tell(News::Counted(pages));
                    }
                }
            }
            drop(owed);
            stop::point();
        }
        untold.tell(&mut session, tell)?;
    }
    Ok(())
}

fn is_passed_over(change: &Change, next: Option<&Order>) -> bool {
    matches!(
        (change, next.map(|order| &order.job)),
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

fn newest_width_only(mut orders: Vec<Order>) -> Vec<Order> {
    let is_width = |order: &Order| matches!(order.job, Job::Width(_));
    let newest = orders.iter().rposition(is_width);
    let mut at = 0;
    orders.retain(|order| {
        let keep = !is_width(order) || Some(at) == newest;
        at += 1;
        keep
    });
    orders
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Spot, TextSpot};
    use wordcraft_engine::doc::{Document, Pos};

    fn order(job: Job) -> Order {
        Order { job, owed: None }
    }

    fn orders(jobs: Vec<Job>) -> Vec<Order> {
        jobs.into_iter().map(order).collect()
    }

    fn jobs(orders: Vec<Order>) -> Vec<Job> {
        orders.into_iter().map(|order| order.job).collect()
    }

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
                let next = order(Job::Step(2, Change::Text(other(spot()))));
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
            assert!(!is_passed_over(&drag, next.map(order).as_ref()));
        }
    }

    #[test]
    fn only_the_newest_width_is_laid_out() {
        let save = || Job::Save(Accepted::default());
        let several = vec![Job::Width(1.0), save(), Job::Width(2.0), Job::Width(3.0), save()];
        assert_eq!(
            jobs(newest_width_only(orders(several))),
            [save(), Job::Width(3.0), save()]
        );
        assert_eq!(jobs(newest_width_only(orders(vec![save()]))), [save()]);
    }
}
