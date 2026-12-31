// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use office_core::drafts::{Drafts, Kept};
use tempfile::TempDir;

struct Desk {
    folder: TempDir,
    draft: Draft,
    keeper: Keeper,
}

fn typed(input: &str) -> Change {
    Change::Cell {
        page: 0,
        cell: "B3".to_owned(),
        input: input.to_owned(),
    }
}

fn lent(cell: &str) -> Change {
    Change::Lend {
        page: 0,
        cell: cell.to_owned(),
        input: "7".to_owned(),
    }
}

fn area(tool: &str) -> Change {
    Change::Area {
        page: 0,
        area: "A1".to_owned(),
        tool: tool.to_owned(),
        value: String::new(),
    }
}

fn used() -> u64 {
    100
}

fn losses() -> Losses {
    Losses {
        lost: vec![Loss::new("notes", 1)],
        accepted: Vec::new(),
    }
}

impl Desk {
    fn new(steps: &[Change]) -> Desk {
        let folder = tempfile::tempdir().unwrap();
        let draft = Drafts::load(Some(folder.path())).0.place("").unwrap();
        let desk = Desk {
            folder,
            draft,
            keeper: Keeper::default(),
        };
        desk.open(1 << 20, steps);
        desk
    }

    fn open(&self, bytes: u64, steps: &[Change]) {
        let accepted = [Loss::new("macros", 1)];
        let (draft, source) = (self.draft.clone(), self.saves("file"));
        self.keeper
            .open(draft, Heap { bytes, used }, source, &accepted, steps);
    }

    fn saves(&self, content: &str) -> Source {
        let path = self.folder.path().join("a.xlsx");
        fs::write(&path, content).unwrap();
        Source {
            path: path.to_string_lossy().into_owned(),
            print: print(content.as_bytes()),
            ..Source::default()
        }
    }

    fn types(&self, step: u64) {
        self.keeper.hear(step, &typed(&step.to_string()));
    }

    fn keeps(&self) {
        self.keeper.note_steps();
    }

    fn calculated(&self, step: u64, source: &Source) {
        let edited = format!("base {step}");
        let (original, losses) = (b"original", losses());
        assert!(self
            .keeper
            .write(step, source.clone(), original, edited.as_bytes(), &losses));
    }

    fn saved(&self, step: u64, state: Dropped) -> Source {
        let source = self.saves("saved");
        assert!(self.keeper.drop_draft(step, source.clone(), &[], state));
        source
    }

    fn kept(&self) -> (String, Vec<Change>) {
        let Kept { edited, steps, .. } = self.draft.read().unwrap();
        (String::from_utf8(edited).unwrap(), from_values(steps))
    }
}

fn after(base: &str, inputs: &[&str]) -> (String, Vec<Change>) {
    (base.to_owned(), inputs.iter().map(|input| typed(input)).collect())
}

#[test]
fn steps_not_calculated_yet_are_kept_on_top_of_the_newest_calculated_content() {
    let desk = Desk::new(&[]);
    desk.types(1);
    desk.types(2);
    desk.keeps();
    assert_eq!(desk.kept(), after("file", &["1", "2"]));
    let kept = desk.draft.read().unwrap();
    assert_eq!(kept.original, b"file");
    assert_eq!((kept.losses.lost.len(), kept.losses.accepted.len()), (0, 1));

    desk.types(3);
    desk.calculated(1, &kept.source);
    assert_eq!(desk.kept(), after("base 1", &["2", "3"]));
    desk.types(4);
    desk.keeps();
    assert_eq!(desk.kept(), after("base 1", &["2", "3", "4"]));
    assert_eq!(desk.draft.read().unwrap().losses, losses());
    desk.calculated(4, &kept.source);
    assert_eq!(desk.kept(), after("base 4", &[]));
}

#[test]
fn a_step_calculated_before_it_is_heard_of_is_not_kept_twice() {
    let desk = Desk::new(&[]);
    desk.calculated(2, &desk.saves("file"));
    desk.types(1);
    desk.types(2);
    desk.types(3);
    desk.keeps();
    assert_eq!(desk.kept(), after("base 2", &["3"]));
}

#[test]
fn steps_of_an_opened_draft_stay_until_they_are_calculated_again() {
    let desk = Desk::new(&[]);
    desk.types(1);
    desk.types(2);
    desk.keeps();
    desk.open(1 << 20, &[typed("a"), typed("b")]);
    desk.types(1);
    desk.types(2);
    desk.keeps();
    assert_eq!(desk.kept(), after("file", &["1", "2"]));
    desk.types(3);
    desk.keeps();
    assert_eq!(desk.kept(), after("file", &["a", "b", "3"]));
    desk.keeper.settle(3);
    assert_eq!(desk.kept(), after("file", &[]));
}

#[test]
fn a_save_leaves_only_newer_steps_and_on_top_of_the_new_file() {
    let desk = Desk::new(&[]);
    desk.calculated(1, &desk.saves("file"));
    desk.types(2);
    desk.types(3);
    desk.keeps();
    desk.keeper.announce(2, 7);
    assert_eq!(desk.draft.announced(), None);
    let source = desk.saved(2, Dropped::LikeTheFile);
    assert_eq!(desk.kept(), after("saved", &["3"]));
    assert_eq!(desk.draft.read().unwrap().source, source);
    desk.keeper.settle(3);
    assert!(!desk.draft.exists());

    desk.types(4);
    desk.keeps();
    desk.keeper.announce(4, 7);
    assert_eq!(desk.draft.announced(), Some(7));
    desk.types(5);
    desk.keeps();
    assert_eq!(desk.draft.announced(), None);
    desk.saved(5, Dropped::LikeTheFile);
    assert!(!desk.draft.exists());
}

#[test]
fn after_saving_a_copy_steps_wait_for_content_to_stand_on() {
    let desk = Desk::new(&[]);
    desk.types(1);
    desk.types(2);
    desk.keeps();
    let source = desk.saved(1, Dropped::KeptInACopy);
    assert!(!desk.draft.exists());
    desk.keeps();
    assert!(!desk.draft.exists());
    desk.calculated(1, &source);
    assert_eq!(desk.kept(), after("base 1", &["2"]));
}

#[test]
fn a_draft_is_made_only_with_room_and_of_the_file_as_it_was() {
    let desk = Desk::new(&[]);
    let limit = used() + 4 * HEAP_PER_BYTE;
    desk.open(limit, &[]);
    desk.types(1);
    desk.keeps();
    assert!(!desk.draft.exists());
    desk.open(limit + 1, &[]);
    desk.saves("else");
    desk.keeps();
    assert!(!desk.draft.exists());
    desk.saves("file");
    desk.keeps();
    assert!(desk.draft.exists());
    desk.types(2);
    desk.keeps();
    assert_eq!(desk.kept(), after("file", &["1"]));
}

#[test]
fn only_steps_that_need_nothing_from_before_are_repeated() {
    let noted = |steps: &[Change]| -> Vec<u64> {
        let steps: Steps = (1..).zip(steps.iter().cloned()).collect();
        numbers(&repeatable(&steps))
    };
    let one = typed("1");
    let back = Change::TakeBack;
    assert_eq!(
        noted(&[area("copy"), one.clone(), area("clear"), one.clone()]),
        [2, 3, 4]
    );
    assert_eq!(noted(&[one.clone(), area("paste"), one.clone()]), [1]);
    assert_eq!(noted(&[one.clone(), Change::Undo, one.clone()]), [0; 0]);
    assert_eq!(noted(&[one.clone(), area("paste"), Change::Redo]), [0; 0]);
    let taken_back = [
        lent("A1"),
        lent("A2"),
        lent("A2"),
        back.clone(),
        one.clone(),
        back,
    ];
    assert_eq!(noted(&taken_back), [1, 5]);
}

#[test]
fn steps_that_changed_nothing_after_all_leave_the_draft_again() {
    let desk = Desk::new(&[]);
    desk.types(1);
    desk.keeps();
    assert!(desk.draft.exists());
    desk.keeper.settle(1);
    assert!(!desk.draft.exists());

    desk.calculated(2, &desk.saves("file"));
    desk.types(3);
    desk.types(4);
    desk.keeps();
    desk.keeper.settle(3);
    assert_eq!(desk.kept(), after("base 2", &["4"]));
    desk.keeper.hear(5, &Change::Undo);
    desk.keeps();
    assert_eq!(desk.kept(), after("base 2", &[]));
}
