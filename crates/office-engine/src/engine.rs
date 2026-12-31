// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::SaveProblem;
use crate::drafting::{Drafter, Drafting};
use crate::painter::STACK_BYTES;
use crate::printed::PrintedPages;
use crate::region::Locale;
use crate::saving::{Accepted, Saver};
use crate::session::{Change, Failure, Refusal, Session};
use crate::sketching::{draw, Hint};
use crate::text::TextStep;
use crate::view::View;
use office_core::{DocumentKind, Format, Limits};
use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use stop::{Wanted, Watch};

#[allow(clippy::mutex_atomic)]
static OWED: Mutex<usize> = Mutex::new(0);
static ALL_DONE: Condvar = Condvar::new();

#[derive(Clone, Debug)]
pub struct Request {
    pub path: PathBuf,
    pub width: f64,
    pub limits: Limits,
    pub locale: Locale,
    pub on_start: fn(),
    pub heap_used: fn() -> u64,
    pub heap_taken_here: fn() -> i64,
    pub drafting: Option<Drafting>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Width(f64),
    Step(u64, Change),
    Save(Accepted),
    SaveCopy(PathBuf, Accepted),
    KeepDraft,
    CheckFile,
    CountPages,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub page: usize,
    pub cell: String,
    pub input: String,
}

impl Job {
    fn must_finish(&self) -> bool {
        matches!(self, Self::Save(_) | Self::SaveCopy(..) | Self::KeepDraft)
    }
}

struct Order {
    job: Job,
    owed: Option<Owed>,
}

struct Owed {
    _open: Option<Wanted>,
}

impl Owed {
    fn new(open: Option<&Wanted>) -> Self {
        let mut count = owed();
        *count = count.saturating_add(1);
        drop(count);
        Self { _open: open.cloned() }
    }
}

impl Drop for Owed {
    fn drop(&mut self) {
        let mut count = owed();
        *count = count.saturating_sub(1);
        drop(count);
        ALL_DONE.notify_all();
    }
}

fn owed() -> MutexGuard<'static, usize> {
    OWED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start_owed_work(name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let owed = Owed::new(None);
    let work = move || {
        let _owed = owed;
        work();
    };
    thread::Builder::new().name(name.to_owned()).spawn(work)?;
    Ok(())
}

pub fn finish_owed_work(within: Duration) -> bool {
    let waited = ALL_DONE.wait_timeout_while(owed(), within, |owed| *owed > 0);
    *waited.unwrap_or_else(PoisonError::into_inner).0 == 0
}

#[derive(Debug)]
pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Answered(u64, Result<(), Refusal>),
    Told(u64, Option<String>),
    CellsCopied(u64, String),
    Saved(Result<(), SaveProblem>),
    Copied(PathBuf, Result<(), SaveProblem>),
    Checked { as_read: bool },
    Drafted { kept: bool, asked: bool },
    Outdated,
    Counted(Arc<PrintedPages>),
}

#[derive(Debug)]
pub struct Engine {
    orders: Sender<Order>,
    sketch: Option<Sender<Hint>>,
    open: Wanted,
}

impl Engine {
    pub fn open(request: Request, tell: impl Fn(News) + Send + 'static) -> io::Result<Self> {
        let (orders, waiting) = channel();
        let open = Wanted::default();
        let watch = open.watch();
        let sketch = if is_changeable_sheet(&request.path) {
            let (hints, heard) = channel();
            let news = hints.clone();
            let (limits, heap_used) = (request.limits, request.heap_used);
            start("sketch", request.on_start, move || {
                draw(limits, heap_used, &heard, &tell);
            })?;
            start("document", request.on_start, move || {
                read(watch, &request, &waiting, &|told| {
                    drop(news.send(Hint::News(told)));
                });
            })?;
            Some(hints)
        } else {
            start("document", request.on_start, move || {
                read(watch, &request, &waiting, &tell);
            })?;
            None
        };
        Ok(Self { orders, sketch, open })
    }

    #[allow(clippy::must_use_candidate)]
    pub fn send(&self, job: Job) -> bool {
        if let (Some(sketch), Job::Step(number, change)) = (&self.sketch, &job) {
            drop(sketch.send(Hint::Step(*number, change.clone())));
        }
        let owed = job.must_finish().then(|| Owed::new(Some(&self.open)));
        self.orders.send(Order { job, owed }).is_ok()
    }

    #[must_use]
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

fn start(name: &str, on_start: fn(), work: impl FnOnce() + Send + 'static) -> io::Result<()> {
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
    if saver.is_outdated() {
        tell(News::Outdated);
    }
    let mut drafter = Drafter::new(request.drafting.as_ref(), &session);
    loop {
        let order = match drafter.wait(waiting, &session) {
            Ok(order) => order,
            Err(RecvTimeoutError::Timeout) => {
                let kept = drafter.keep(&mut session, &mut saver);
                tell(News::Drafted { kept, asked: false });
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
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
                    let began = Instant::now();
                    let answer = session.step(number, &change);
                    if let Some(text) = answer.is_ok().then(|| session.copied(&change)).flatten() {
                        tell(News::CellsCopied(number, text));
                    }
                    untold.answers.push((number, answer));
                    untold.stale = true;
                    if drafter.is_overdue(&session, began) {
                        untold.tell(&mut session, tell)?;
                        let kept = drafter.keep(&mut session, &mut saver);
                        tell(News::Drafted { kept, asked: false });
                    }
                }
                Job::Save(accepted) => {
                    untold.tell(&mut session, tell)?;
                    let outcome = session.save(&mut saver, &accepted);
                    if outcome.is_ok() {
                        drafter.saved(&session, saver.drop_draft());
                    }
                    untold.stale = outcome.is_ok();
                    untold.tell(&mut session, tell)?;
                    tell(News::Saved(outcome));
                }
                Job::SaveCopy(path, accepted) => {
                    untold.tell(&mut session, tell)?;
                    let outcome = session.save_copy(&mut saver, &path, &accepted);
                    if outcome.is_ok() {
                        drafter.saved(&session, saver.drop_draft());
                    }
                    tell(News::Copied(path, outcome));
                }
                Job::KeepDraft => {
                    untold.tell(&mut session, tell)?;
                    let kept = drafter.keep(&mut session, &mut saver);
                    tell(News::Drafted { kept, asked: true });
                }
                Job::CheckFile => {
                    let as_read = saver.is_as_read();
                    tell(News::Checked { as_read });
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

fn newest_width_only(orders: Vec<Order>) -> Vec<Order> {
    let is_width = |order: &Order| matches!(order.job, Job::Width(_));
    let newest = orders.iter().rposition(is_width);
    let orders = orders.into_iter().enumerate();
    orders
        .filter(|(at, order)| !is_width(order) || Some(*at) == newest)
        .map(|(_, order)| order)
        .collect()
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
