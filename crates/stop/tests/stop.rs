// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::unwrap_used, clippy::panic)]
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::thread;
use stop::{point, Wanted};

struct Tells<'a>(&'a Mutex<Vec<&'static str>>, &'static str);

impl Drop for Tells<'_> {
    fn drop(&mut self) {
        point();
        self.0.lock().unwrap().push(self.1);
    }
}

#[test]
fn work_somebody_wants_runs_to_its_end() {
    let wanted = Wanted::default();
    let done = wanted.watch().run(|| {
        point();
        7
    });
    assert_eq!(done, Some(7));
}

#[test]
fn work_ends_at_the_next_point_and_cleans_up() {
    let told = Mutex::new(Vec::new());
    let wanted = Wanted::default();
    let watch = wanted.watch();
    let done = watch.run(|| {
        let _first = Tells(&told, "first freed");
        let _second = Tells(&told, "second freed");
        drop(wanted);
        told.lock().unwrap().push("before the point");
        point();
        told.lock().unwrap().push("after the point");
    });
    assert_eq!(done, None);
    let told = told.into_inner().unwrap();
    assert_eq!(told, ["before the point", "second freed", "first freed"]);
}

#[test]
fn work_nobody_wants_does_not_start() {
    let watch = Wanted::default().watch();
    let mut started = false;
    assert_eq!(watch.run(|| started = true), None);
    assert!(!started);
}

#[test]
fn a_result_that_comes_too_late_is_dropped() {
    let wanted = Wanted::default();
    assert_eq!(wanted.watch().run(|| drop(wanted)), None);
}

#[test]
fn work_goes_on_until_the_last_one_who_wants_it_is_gone() {
    let page = Wanted::default();
    let save = page.clone();
    let reached = Cell::new(0);
    let done = page.watch().run(|| {
        drop(page);
        point();
        reached.set(1);
        drop(save);
        point();
        reached.set(2);
    });
    assert_eq!((done, reached.get()), (None, 1));
}

#[test]
fn another_thread_can_end_the_work() {
    let wanted = Wanted::default();
    let watch = wanted.watch();
    let (tell, told) = channel();
    let (go_on, held) = channel::<()>();
    let work = thread::spawn(move || {
        watch.run(|| {
            point();
            tell.send(()).unwrap();
            held.recv().unwrap();
            point();
        })
    });
    told.recv().unwrap();
    drop(wanted);
    go_on.send(()).unwrap();
    assert!(work.join().unwrap().is_none());
}

#[test]
fn a_crash_stays_a_crash() {
    let wanted = Wanted::default();
    let work = || wanted.watch().run(|| panic!("broken"));
    let reason = catch_unwind(AssertUnwindSafe(work)).unwrap_err();
    assert_eq!(reason.downcast_ref::<&str>(), Some(&"broken"));
}

#[test]
fn points_outside_and_after_unwanted_work_do_nothing() {
    point();
    let outer = Wanted::default();
    let inner = Wanted::default().watch();
    let done = outer.watch().run(|| {
        assert_eq!(inner.run(point), None);
        point();
        true
    });
    assert_eq!(done, Some(true));
    drop(outer);
    point();
}
