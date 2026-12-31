// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::saving::Saver;
use crate::session::{Mark, Session};
use office_core::drafts::Draft;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const REST_PER_WORK: u32 = 20;
const LONGEST_WITHOUT_PAUSE: Duration = Duration::from_secs(60);

#[derive(Clone, Debug)]
pub struct Drafting {
    pub draft: Draft,
    pub pause: Duration,
}

pub(crate) struct Drafter {
    pause: Option<Duration>,
    work: Duration,
    seen: Option<Mark>,
    due_since: Option<Instant>,
    kept: bool,
}

impl Drafter {
    pub fn new(drafting: Option<&Drafting>, session: &Session) -> Drafter {
        Drafter {
            pause: drafting.map(|drafting| drafting.pause),
            work: Duration::ZERO,
            seen: session.mark(),
            due_since: None,
            kept: true,
        }
    }

    pub fn wait<T>(&mut self, orders: &Receiver<T>, session: &Session) -> Result<T, RecvTimeoutError> {
        let Some(pause) = self.pause.filter(|_| self.is_due(session)) else {
            self.due_since = None;
            return orders.recv().map_err(|_| RecvTimeoutError::Disconnected);
        };
        let due_for = self.due_since.get_or_insert_with(Instant::now).elapsed();
        orders.recv_timeout(time_left(pause, self.work, due_for))
    }

    pub fn is_overdue(&mut self, session: &Session, step_began: Instant) -> bool {
        let Some(pause) = self.pause.filter(|_| self.is_due(session)) else {
            return false;
        };
        let due_for = self.due_since.get_or_insert(step_began).elapsed();
        is_between_slow_steps(pause, self.work, step_began.elapsed(), due_for)
    }

    pub fn keep(&mut self, session: &mut Session, saver: &mut Saver) -> bool {
        if self.is_due(session) || !self.kept {
            let started = Instant::now();
            self.kept = session.keep_draft(saver);
            self.work = started.elapsed();
            self.due_since = None;
            self.seen = session.mark();
        } else {
            saver.settle(session.last_step());
        }
        self.kept
    }

    pub fn saved(&mut self, session: &Session, kept: bool) {
        self.seen = session.mark();
        self.kept = kept;
    }

    fn is_due(&self, session: &Session) -> bool {
        match (&self.seen, session.mark()) {
            (Some(seen), Some(now)) => !seen.same_edit(&now),
            (seen, now) => seen.is_some() != now.is_some(),
        }
    }
}

fn is_between_slow_steps(pause: Duration, work: Duration, step: Duration, due_for: Duration) -> bool {
    step >= pause && due_for >= work.saturating_mul(REST_PER_WORK)
}

fn time_left(pause: Duration, work: Duration, due_for: Duration) -> Duration {
    let rest = work.saturating_mul(REST_PER_WORK);
    let at_the_latest = rest.saturating_add(LONGEST_WITHOUT_PAUSE);
    rest.saturating_sub(due_for)
        .max(pause)
        .min(at_the_latest.saturating_sub(due_for))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_waits_for_a_pause_and_a_rest_but_not_for_ever() {
        let ms = Duration::from_millis;
        let pause = ms(1000);
        assert_eq!(time_left(pause, ms(0), ms(0)), pause);
        assert_eq!(time_left(pause, ms(0), ms(500)), pause);
        assert_eq!(time_left(pause, ms(300), ms(0)), ms(6000));
        assert_eq!(time_left(pause, ms(300), ms(4000)), ms(2000));
        assert_eq!(time_left(pause, ms(300), ms(5500)), pause);
        assert_eq!(time_left(pause, ms(300), ms(65_800)), ms(200));
        assert_eq!(time_left(pause, ms(300), ms(70_000)), ms(0));
        assert_eq!(time_left(pause, Duration::MAX, ms(0)), Duration::MAX);
    }

    #[test]
    fn a_draft_comes_between_two_steps_only_if_they_are_slow_and_it_has_rested() {
        let ms = Duration::from_millis;
        let pause = ms(1000);
        assert!(is_between_slow_steps(pause, ms(0), ms(1000), ms(1000)));
        assert!(!is_between_slow_steps(pause, ms(0), ms(999), ms(90_000)));
        assert!(is_between_slow_steps(pause, ms(300), ms(6000), ms(6000)));
        assert!(!is_between_slow_steps(pause, ms(300), ms(5000), ms(5999)));
    }
}
