// SPDX-License-Identifier: LGPL-2.1-or-later
use std::cell::RefCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::{Arc, Weak};
use std::thread;

thread_local! {
    static WORK: RefCell<Watch> = const { RefCell::new(Watch(None)) };
}

#[derive(Clone, Debug, Default)]
pub struct Wanted(Arc<()>);

#[derive(Clone, Debug, Default)]
pub struct Watch(Option<Weak<()>>);

struct Stopped;

struct Before(Option<Watch>);

impl Wanted {
    #[must_use]
    pub fn watch(&self) -> Watch {
        Watch(Some(Arc::downgrade(&self.0)))
    }
}

impl Watch {
    #[must_use]
    pub fn is_wanted(&self) -> bool {
        self.0.as_ref().is_none_or(|wanted| wanted.strong_count() > 0)
    }

    pub fn run<T>(self, work: impl FnOnce() -> T) -> Option<T> {
        let before = Before(Some(WORK.replace(self.clone())));
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            point();
            work()
        }));
        drop(before);
        match outcome {
            Ok(done) => self.is_wanted().then_some(done),
            Err(reason) if reason.is::<Stopped>() => None,
            Err(reason) => resume_unwind(reason),
        }
    }
}

impl Drop for Before {
    fn drop(&mut self) {
        if let Some(watch) = self.0.take() {
            WORK.set(watch);
        }
    }
}

#[cfg(feature = "test-support")]
pub mod testing {
    use std::cell::{Cell, RefCell};

    type Action = (u64, Box<dyn FnOnce()>);

    thread_local! {
        static PASSED: Cell<u64> = const { Cell::new(0) };
        static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
    }

    #[must_use]
    pub fn passed() -> u64 {
        PASSED.get()
    }

    pub fn at_point(point: u64, action: impl FnOnce() + 'static) {
        PASSED.set(0);
        ACTION.set(Some((point, Box::new(action))));
    }

    pub fn points(work: impl FnOnce()) -> u64 {
        PASSED.set(0);
        work();
        passed()
    }

    pub fn points_when_closed_at<T>(point: u64, work: impl FnOnce() -> T) -> u64 {
        let wanted = super::Wanted::default();
        let watch = wanted.watch();
        at_point(point, move || drop(wanted));
        drop(watch.run(work));
        passed()
    }

    pub(crate) fn pass() {
        let now = PASSED.get().saturating_add(1);
        PASSED.set(now);
        let due = ACTION.with_borrow_mut(|action| action.take_if(|(point, _)| *point == now));
        if let Some((_, act)) = due {
            act();
        }
    }
}

pub fn point() {
    #[cfg(feature = "test-support")]
    testing::pass();
    let wanted = WORK.try_with(|work| work.borrow().is_wanted()).unwrap_or(true);
    if !wanted && !thread::panicking() {
        resume_unwind(Box::new(Stopped));
    }
}
