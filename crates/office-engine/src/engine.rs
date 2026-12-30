// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::painter::STACK_BYTES;
use crate::printed::PrintedPages;
use crate::region::Locale;
use crate::session::{Change, Failure, Saved, Session};
use crate::view::View;
use office_core::Limits;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use stop::Wanted;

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
    CountPages,
}

impl Job {
    fn must_finish(&self) -> bool {
        matches!(self, Job::Save)
    }
}

struct Order {
    job: Job,
    owed: Option<Wanted>,
}

pub enum News {
    Shown(Arc<View>),
    Failed(Failure),
    Changed(Change, Result<(), Failure>),
    Saved(Result<Saved, Failure>),
    Counted(Arc<PrintedPages>),
}

pub struct Engine {
    orders: Sender<Order>,
    open: Wanted,
}

impl Engine {
    pub fn open(request: Request, tell: impl Fn(News) + Send + 'static) -> std::io::Result<Engine> {
        let (orders, waiting) = channel();
        let open = Wanted::default();
        let watch = open.watch();
        let work = move || {
            (request.on_start)();
            let work = || watch.run(|| work(&request, &waiting, &tell));
            let outcome = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Some(Err(Failure::Damaged)));
            if let Some(Err(failure)) = outcome {
                tell(News::Failed(failure));
            }
        };
        thread::Builder::new()
            .name("document".to_owned())
            .stack_size(STACK_BYTES)
            .spawn(work)?;
        Ok(Engine { orders, open })
    }

    pub fn send(&self, job: Job) -> bool {
        let owed = job.must_finish().then(|| self.open.clone());
        self.orders.send(Order { job, owed }).is_ok()
    }
}

fn work(request: &Request, waiting: &Receiver<Order>, tell: &impl Fn(News)) -> Result<(), Failure> {
    let mut session = Session::open(&request.path, request.limits, &request.locale)?;
    session.set_width(request.width);
    tell(News::Shown(Arc::new(session.view()?)));
    while let Ok(order) = waiting.recv() {
        let orders = newest_width_only(std::iter::once(order).chain(waiting.try_iter()).collect());
        if run_all(&mut session, orders, tell) {
            tell(News::Shown(Arc::new(session.view()?)));
        }
    }
    Ok(())
}

fn run_all(session: &mut Session, orders: Vec<Order>, tell: &impl Fn(News)) -> bool {
    let mut stale = false;
    for Order { job, owed } in orders {
        stale |= run(session, job, tell);
        drop(owed);
        stop::point();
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
        Job::CountPages => {
            if let Some(pages) = session.printed_pages() {
                tell(News::Counted(pages));
            }
            false
        }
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

    fn orders(jobs: Vec<Job>) -> Vec<Order> {
        jobs.into_iter().map(|job| Order { job, owed: None }).collect()
    }

    fn jobs(orders: Vec<Order>) -> Vec<Job> {
        orders.into_iter().map(|order| order.job).collect()
    }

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
        assert!(run_all(
            &mut session,
            orders(vec![change("B3"), change("B4")]),
            &|_| {}
        ));
        assert!(run_all(
            &mut session,
            orders(vec![change("B3"), Job::Save]),
            &|_| {}
        ));
        assert!(!run_all(
            &mut session,
            orders(vec![Job::Save, Job::Save]),
            &|_| {}
        ));
    }

    #[test]
    fn only_the_newest_width_is_laid_out() {
        let several = vec![
            Job::Width(1.0),
            Job::Save,
            Job::Width(2.0),
            Job::Width(3.0),
            Job::Save,
        ];
        assert_eq!(
            jobs(newest_width_only(orders(several))),
            [Job::Save, Job::Width(3.0), Job::Save]
        );
        assert_eq!(jobs(newest_width_only(orders(vec![Job::Save]))), [Job::Save]);
    }
}
