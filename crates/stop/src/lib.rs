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

#[derive(Clone, Debug)]
pub struct Watch(Option<Weak<()>>);

struct Stopped;

struct Before(Option<Watch>);

impl Wanted {
    pub fn watch(&self) -> Watch {
        Watch(Some(Arc::downgrade(&self.0)))
    }
}

impl Watch {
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
    use std::cell::Cell;

    thread_local! {
        pub(crate) static PASSED: Cell<u64> = const { Cell::new(0) };
        pub(crate) static END_AT: Cell<u64> = const { Cell::new(u64::MAX) };
    }

    pub fn points(work: impl FnOnce()) -> u64 {
        PASSED.set(0);
        work();
        PASSED.get()
    }

    pub fn end_at<T>(point: u64, work: impl FnOnce() -> T) -> Option<T> {
        let wanted = super::Wanted::default();
        PASSED.set(0);
        END_AT.set(point);
        let done = wanted.watch().run(work);
        let reached = PASSED.get() >= point;
        END_AT.set(u64::MAX);
        done.filter(|_| !reached)
    }

    pub(crate) fn pass() -> bool {
        PASSED.set(PASSED.get() + 1);
        PASSED.get() < END_AT.get()
    }
}

pub fn point() {
    let wanted = WORK.try_with(|work| work.borrow().is_wanted()).unwrap_or(true);
    #[cfg(feature = "test-support")]
    let wanted = wanted && testing::pass();
    if !wanted && !thread::panicking() {
        resume_unwind(Box::new(Stopped));
    }
}
