// SPDX-License-Identifier: LGPL-2.1-or-later

#[derive(Debug)]
pub struct Requests<T> {
    waiting: Vec<(String, T)>,
    busy: bool,
    wanted: Option<String>,
}

impl<T> Default for Requests<T> {
    fn default() -> Requests<T> {
        Requests {
            waiting: Vec::new(),
            busy: false,
            wanted: None,
        }
    }
}

impl<T> Requests<T> {
    pub fn ask(&mut self, name: String, work: T) {
        self.cancel(|other| other == name);
        self.waiting.push((name, work));
    }

    pub fn start_next(&mut self) -> Option<T> {
        if self.busy || self.waiting.is_empty() {
            return None;
        }
        let (name, work) = self.waiting.remove(0);
        self.busy = true;
        self.wanted = Some(name);
        Some(work)
    }

    pub fn finished(&mut self) -> Option<String> {
        self.busy = false;
        self.wanted.take()
    }

    pub fn cancel(&mut self, unwanted: impl Fn(&str) -> bool) {
        self.waiting.retain(|(name, _)| !unwanted(name));
        self.wanted = self.wanted.take().filter(|name| !unwanted(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(names: &[(&str, u32)]) -> Requests<u32> {
        let mut requests = Requests::default();
        for (name, work) in names {
            requests.ask((*name).to_owned(), *work);
        }
        requests
    }

    #[test]
    fn work_is_done_one_after_the_other() {
        let mut requests = asked(&[("a", 1), ("b", 2)]);
        assert_eq!(requests.start_next(), Some(1));
        assert_eq!(requests.start_next(), None);
        assert_eq!(requests.finished().as_deref(), Some("a"));
        assert_eq!(requests.start_next(), Some(2));
        assert_eq!(requests.finished().as_deref(), Some("b"));
        assert_eq!(requests.start_next(), None);
    }

    #[test]
    fn only_the_newest_request_for_a_name_counts() {
        let mut requests = asked(&[("a", 1), ("b", 2), ("a", 3)]);
        assert_eq!(requests.start_next(), Some(2));
        requests.ask("b".to_owned(), 4);
        assert_eq!(requests.finished(), None);
        assert_eq!(requests.start_next(), Some(3));
        assert_eq!(requests.finished().as_deref(), Some("a"));
        assert_eq!(requests.start_next(), Some(4));
        assert_eq!(requests.finished().as_deref(), Some("b"));
    }

    #[test]
    fn cancelled_work_is_not_started_and_its_result_not_wanted() {
        let mut requests = asked(&[("a", 1), ("b", 2), ("c", 3)]);
        assert_eq!(requests.start_next(), Some(1));
        requests.cancel(|name| name != "c");
        assert_eq!(requests.start_next(), None);
        assert_eq!(requests.finished(), None);
        assert_eq!(requests.start_next(), Some(3));
        assert_eq!(requests.finished().as_deref(), Some("c"));
    }
}
