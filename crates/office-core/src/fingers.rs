// SPDX-License-Identifier: LGPL-2.1-or-later

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Finger {
    pub id: i32,
    pub x: f64,
    pub y: f64,
    pub lifted: bool,
    pub outside: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    NotOurs,
    Nothing,
    Began { x: f64, y: f64 },
    Moved { by: f64, x: f64, y: f64 },
    Ended,
}

#[derive(Clone, Copy, Debug)]
struct Pair {
    first: i32,
    second: i32,
    from: f64,
    stretching: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pinch {
    taken: bool,
    pair: Option<Pair>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Lead {
    start: Option<Finger>,
}

impl Lead {
    pub fn hear(&mut self, fingers: &[Finger]) -> Option<(f64, f64)> {
        let [finger] = fingers else {
            self.start = None;
            return None;
        };
        let start = *self.start.get_or_insert(*finger);
        if finger.lifted {
            self.start = None;
        }
        let is_led = !start.outside && !finger.lifted && start.id == finger.id;
        is_led.then_some((finger.x - start.x, finger.y - start.y))
    }
}

fn apart(a: &Finger, b: &Finger) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn between(a: &Finger, b: &Finger) -> (f64, f64) {
    (f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y))
}

impl Pinch {
    #[must_use]
    pub fn has_taken(&self) -> bool {
        self.taken
    }

    pub fn hear(&mut self, fingers: &[Finger], slack: f64) -> Heard {
        let down: Vec<Finger> = fingers.iter().filter(|finger| !finger.lifted).copied().collect();
        let heard = match self.pair {
            Some(pair) => self.follow(pair, &down, slack),
            None => self.begin(&down),
        };
        self.taken &= !down.is_empty();
        heard
    }

    pub fn cancel(&mut self) -> Heard {
        let held = self.pair.is_some();
        *self = Self::default();
        if held {
            Heard::Ended
        } else {
            Heard::NotOurs
        }
    }

    fn begin(&mut self, down: &[Finger]) -> Heard {
        let idle = if self.taken {
            Heard::Nothing
        } else {
            Heard::NotOurs
        };
        let [a, b, ..] = down else {
            return idle;
        };
        if !self.taken && down.iter().any(|finger| finger.outside) {
            return idle;
        }
        self.taken = true;
        self.pair = Some(Pair {
            first: a.id,
            second: b.id,
            from: apart(a, b),
            stretching: false,
        });
        let (x, y) = between(a, b);
        Heard::Began { x, y }
    }

    fn follow(&mut self, mut pair: Pair, down: &[Finger], slack: f64) -> Heard {
        let find = |id: i32| down.iter().find(|finger| finger.id == id);
        let (Some(a), Some(b)) = (find(pair.first), find(pair.second)) else {
            self.pair = None;
            return Heard::Ended;
        };
        let now = apart(a, b);
        if !pair.stretching && (now - pair.from).abs() >= slack {
            pair.stretching = true;
            pair.from = now.max(1.0);
        }
        self.pair = Some(pair);
        let by = if pair.stretching { now / pair.from } else { 1.0 };
        let (x, y) = between(a, b);
        Heard::Moved { by, x, y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLACK: f64 = 20.0;

    fn at(id: i32, x: f64, y: f64) -> Finger {
        Finger {
            id,
            x,
            y,
            ..Finger::default()
        }
    }

    fn lifted(finger: Finger) -> Finger {
        Finger {
            lifted: true,
            ..finger
        }
    }

    fn outside(finger: Finger) -> Finger {
        Finger {
            outside: true,
            ..finger
        }
    }

    fn pinching() -> Pinch {
        let mut pinch = Pinch::default();
        let began = pinch.hear(&[at(1, 100.0, 100.0), at(2, 200.0, 300.0)], SLACK);
        assert_eq!(began, Heard::Began { x: 150.0, y: 200.0 });
        assert!(pinch.has_taken());
        pinch
    }

    #[test]
    fn one_finger_is_left_to_others() {
        let mut pinch = Pinch::default();
        for finger in [at(1, 0.0, 0.0), at(1, 500.0, 0.0), lifted(at(1, 500.0, 0.0))] {
            assert_eq!(pinch.hear(&[finger], SLACK), Heard::NotOurs);
        }
        let one_left = [lifted(at(1, 0.0, 0.0)), at(2, 0.0, 0.0)];
        assert_eq!(pinch.hear(&one_left, SLACK), Heard::NotOurs);
        assert!(!pinch.has_taken());
    }

    #[test]
    fn a_finger_that_landed_beside_starts_nothing() {
        let mut pinch = Pinch::default();
        let fingers = [at(1, 0.0, 0.0), outside(at(2, 0.0, 200.0))];
        assert_eq!(pinch.hear(&fingers, SLACK), Heard::NotOurs);
        assert!(!pinch.has_taken());
    }

    #[test]
    fn fingers_one_above_the_other_pinch_too() {
        let mut pinch = Pinch::default();
        for y in [300.0, 320.0] {
            pinch.hear(&[at(1, 0.0, 100.0), at(2, 0.0, y)], SLACK);
        }
        let moved = pinch.hear(&[at(1, 0.0, 100.0), at(2, 0.0, 540.0)], SLACK);
        assert_eq!(
            moved,
            Heard::Moved {
                by: 2.0,
                x: 0.0,
                y: 320.0
            }
        );
    }

    #[test]
    fn the_scale_counts_from_where_the_slack_ends() {
        let mut pinch = Pinch::default();
        pinch.hear(&[at(1, 100.0, 0.0), at(2, 200.0, 0.0)], SLACK);
        let mut to = |x: f64| pinch.hear(&[at(1, 100.0, 0.0), at(2, x, 0.0)], SLACK);
        let moved = |by: f64, x: f64| Heard::Moved { by, x, y: 0.0 };
        assert_eq!(to(219.0), moved(1.0, 159.5));
        assert_eq!(to(181.0), moved(1.0, 140.5));
        assert_eq!(to(220.0), moved(1.0, 160.0));
        assert_eq!(to(340.0), moved(2.0, 220.0));
        assert_eq!(to(160.0), moved(0.5, 130.0));
    }

    #[test]
    fn fingers_that_meet_give_a_finite_scale() {
        let mut pinch = Pinch::default();
        pinch.hear(&[at(1, 0.0, 0.0), at(2, 50.0, 0.0)], SLACK);
        pinch.hear(&[at(1, 0.0, 0.0), at(2, 0.0, 0.0)], SLACK);
        let moved = pinch.hear(&[at(1, 0.0, 0.0), at(2, 3.0, 0.0)], SLACK);
        assert_eq!(
            moved,
            Heard::Moved {
                by: 3.0,
                x: 1.5,
                y: 0.0
            }
        );
    }

    #[test]
    fn the_finger_left_over_does_nothing() {
        let mut pinch = pinching();
        let left = [lifted(at(1, 100.0, 100.0)), at(2, 200.0, 300.0)];
        assert_eq!(pinch.hear(&left, SLACK), Heard::Ended);
        assert!(pinch.has_taken());
        assert_eq!(pinch.hear(&[at(2, 200.0, 600.0)], SLACK), Heard::Nothing);
        assert_eq!(pinch.hear(&[lifted(at(2, 200.0, 600.0))], SLACK), Heard::Nothing);
        assert!(!pinch.has_taken());
        assert_eq!(pinch.hear(&[at(3, 0.0, 0.0)], SLACK), Heard::NotOurs);
    }

    #[test]
    fn a_finger_that_lands_again_goes_on_even_from_outside() {
        let mut pinch = pinching();
        pinch.hear(&[at(2, 200.0, 300.0)], SLACK);
        let again = [at(2, 200.0, 300.0), outside(at(5, 400.0, 300.0))];
        assert_eq!(pinch.hear(&again, SLACK), Heard::Began { x: 300.0, y: 300.0 });
    }

    #[test]
    fn a_third_finger_changes_nothing() {
        let mut pinch = pinching();
        let three = [at(7, 900.0, 900.0), at(1, 100.0, 100.0), at(2, 200.0, 300.0)];
        let still = Heard::Moved {
            by: 1.0,
            x: 150.0,
            y: 200.0,
        };
        assert_eq!(pinch.hear(&three, SLACK), still);
    }

    #[test]
    fn both_fingers_may_lift_at_once() {
        let mut pinch = pinching();
        let gone = [lifted(at(1, 100.0, 100.0)), lifted(at(2, 200.0, 300.0))];
        assert_eq!(pinch.hear(&gone, SLACK), Heard::Ended);
        assert!(!pinch.has_taken());
    }

    #[test]
    fn a_cancelled_pinch_ends_and_lets_go() {
        let mut pinch = pinching();
        assert_eq!(pinch.cancel(), Heard::Ended);
        assert!(!pinch.has_taken());
        assert_eq!(pinch.cancel(), Heard::NotOurs);
    }

    #[test]
    fn a_single_finger_leads_from_where_it_went_down() {
        let mut lead = Lead::default();
        assert_eq!(lead.hear(&[at(1, 50.0, 60.0)]), Some((0.0, 0.0)));
        assert_eq!(lead.hear(&[at(1, 52.0, 90.0)]), Some((2.0, 30.0)));
        assert_eq!(lead.hear(&[lifted(at(1, 52.0, 95.0))]), None);
        assert_eq!(lead.hear(&[at(1, 10.0, 10.0)]), Some((0.0, 0.0)));
    }

    #[test]
    fn a_finger_from_outside_or_beside_another_leads_nowhere() {
        let mut lead = Lead::default();
        assert_eq!(lead.hear(&[outside(at(1, 50.0, 60.0))]), None);
        assert_eq!(lead.hear(&[at(1, 50.0, 90.0)]), None);
        assert_eq!(lead.hear(&[]), None);
        assert_eq!(lead.hear(&[at(1, 5.0, 5.0)]), Some((0.0, 0.0)));
        assert_eq!(lead.hear(&[at(1, 5.0, 9.0), at(2, 80.0, 80.0)]), None);
        assert_eq!(lead.hear(&[at(2, 80.0, 90.0)]), Some((0.0, 0.0)));
        assert_eq!(lead.hear(&[at(3, 80.0, 95.0)]), None);
    }
}
