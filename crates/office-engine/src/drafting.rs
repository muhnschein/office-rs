// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::saving::Saver;
use crate::session::{Mark, Session};
use office_core::drafts::Draft;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const REST_PER_WORK: u32 = 20;

#[derive(Clone, Debug)]
pub struct Drafting {
    pub draft: Draft,
    pub pause: Duration,
}

pub(crate) struct Drafter {
    pause: Option<Duration>,
    work: Duration,
    seen: Option<Mark>,
    kept: bool,
}

impl Drafter {
    pub fn new(drafting: Option<&Drafting>, session: &Session) -> Drafter {
        Drafter {
            pause: drafting.map(|drafting| drafting.pause),
            work: Duration::ZERO,
            seen: session.mark(),
            kept: true,
        }
    }

    pub fn wait<T>(&self, orders: &Receiver<T>, session: &Session) -> Result<T, RecvTimeoutError> {
        match self.pause {
            Some(pause) if self.is_due(session) => orders.recv_timeout(rest(pause, self.work)),
            _ => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
        }
    }

    pub fn keep(&mut self, session: &mut Session, saver: &mut Saver) -> bool {
        if self.is_due(session) || !self.kept {
            let started = Instant::now();
            self.kept = session.keep_draft(saver);
            self.work = started.elapsed();
            self.seen = session.mark();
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

fn rest(pause: Duration, work: Duration) -> Duration {
    pause.saturating_add(work.saturating_mul(REST_PER_WORK))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_work_is_followed_by_a_long_rest() {
        let ms = Duration::from_millis;
        assert_eq!(rest(ms(1000), Duration::ZERO), ms(1000));
        assert_eq!(rest(ms(1000), ms(300)), ms(7000));
        assert_eq!(rest(Duration::MAX, Duration::MAX), Duration::MAX);
    }
}
