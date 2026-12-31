// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::{create, name, print, OnDisk, SaveProblem};
use crate::engine::Request;
use crate::keeping::{from_values, Dropped, Heap, Keeper};
use crate::session::{format_of, resave, Change, Edited, Failure, Session};
use keep::{How, Kind};
use office_core::drafts::{Draft, Loss, Losses, Source};
use office_core::recent;
use office_core::{Format, Parts, Room, LEAST_FOR_COMPARING};
use std::cell::{Cell, RefCell};
use std::io::{Cursor, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use zip::ZipArchive;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accepted {
    pub changes: bool,
    pub losses: Vec<Loss>,
}

impl Accepted {
    #[must_use]
    pub fn and(mut self, problem: SaveProblem) -> Self {
        match problem {
            SaveProblem::Changed => self.changes = true,
            SaveProblem::Lossy(lost) => self.losses.extend(lost),
            _ => {}
        }
        self
    }
}

pub(crate) struct Saver {
    name: String,
    path: String,
    disk: OnDisk,
    original: Vec<u8>,
    unedited: Option<Vec<u8>>,
    already_lost: Vec<Loss>,
    room: Room,
    heap_used: fn() -> u64,
    keeper: Keeper,
    from_draft: bool,
    settled: bool,
    base: Option<Vec<u8>>,
    lost_in_draft: Vec<Loss>,
}

impl Saver {
    pub fn open(request: &Request, keeper: Keeper) -> Result<(Session, Self, Vec<Change>), Failure> {
        let name = name(&request.path);
        let format = format_of(&name)?;
        let draft = request.drafting.as_ref().map(|drafting| drafting.draft.clone());
        if let Some(draft) = draft.as_ref().filter(|draft| is_saved(draft, request)) {
            draft.discard().ok().ok_or(Failure::Draft)?;
        }
        let kept = draft.as_ref().filter(|draft| draft.exists()).map(Draft::read);
        let mut kept = kept.transpose().ok().ok_or(Failure::Draft)?;
        let (losses, steps) = kept
            .as_mut()
            .map(|kept| (std::mem::take(&mut kept.losses), std::mem::take(&mut kept.steps)))
            .unwrap_or_default();
        let failed = draft.as_ref().is_some_and(Draft::has_given_up_steps);
        let steps = if failed { Vec::new() } else { from_values(steps) };
        let (disk, original, edited) = if let Some(kept) = kept {
            (OnDisk::of_draft(&kept.source), kept.original, Some(kept.edited))
        } else {
            let (disk, bytes) = OnDisk::read(&request.path, request.limits.file_bytes)?;
            (disk, keep::transitional(&bytes).unwrap_or(bytes), None)
        };
        let before = (request.heap_taken_here)();
        let session = match &edited {
            Some(edited) => Session::from_bytes(&name, edited, request.limits, &request.locale)
                .ok()
                .ok_or(Failure::Draft)?
                .with_changes(&original),
            None => Session::from_bytes(&name, &original, request.limits, &request.locale)?,
        };
        let first = parts_of(&original);
        let room = Room {
            kind: format.kind(),
            heap_bytes: request.limits.heap_bytes,
            first: edited
                .as_ref()
                .map_or(first, |edited| parts_of(edited).or_larger(first)),
            kept: u64::try_from((request.heap_taken_here)().saturating_sub(before)).unwrap_or(0),
        };
        let session = session.with_stamp(disk.stamp());
        let saver = Self {
            name,
            path: request.path.to_string_lossy().into_owned(),
            disk,
            settled: edited.as_ref().is_some_and(|edited| *edited != original),
            original,
            unedited: None,
            already_lost: losses.accepted,
            room,
            heap_used: request.heap_used,
            keeper,
            from_draft: edited.is_some(),
            base: edited.filter(|_| format == Format::Odt),
            lost_in_draft: losses.lost,
        };
        if let Some(draft) = draft {
            let heap = Heap {
                bytes: request.limits.heap_bytes,
                used: request.heap_used,
            };
            saver
                .keeper
                .open(draft, heap, saver.source(), &saver.already_lost, &steps);
        }
        Ok((session, saver, steps))
    }

    fn source(&self) -> Source {
        self.disk.source(self.path.clone())
    }

    pub fn is_outdated(&self) -> bool {
        self.from_draft && self.disk.is_changed()
    }

    pub fn write_draft(&self, step: u64, edited: &Edited) -> bool {
        let losses = Losses {
            lost: added(&self.lost_in_draft, edited.lost.as_deref().unwrap_or_default()),
            accepted: self.already_lost.clone(),
        };
        self.keeper
            .write(step, self.source(), &self.original, &edited.bytes, &losses)
    }

    pub fn settle(&self, step: u64) {
        self.keeper.settle(step);
    }

    pub fn drop_draft(&self, step: u64, state: Dropped) -> bool {
        self.keeper
            .drop_draft(step, self.source(), &self.already_lost, state)
    }

    pub fn stamp(&self) -> recent::Stamp {
        self.disk.stamp()
    }

    pub fn base(&self) -> &[u8] {
        self.base.as_ref().unwrap_or(&self.original)
    }

    pub fn can_write(&mut self, format: Format, grown: u64) -> bool {
        let fits = |saver: &Self| {
            let used = (saver.heap_used)();
            let opens = format != Format::Odt || saver.room.can_open_again(saver.room.first, grown, used);
            opens && saver.room.can_write(grown, used)
        };
        fits(self) || {
            self.unedited = None;
            fits(self)
        }
    }

    pub fn save(
        &mut self,
        step: u64,
        edited: Edited,
        grown: u64,
        accepted: &Accepted,
    ) -> Result<(), SaveProblem> {
        self.disk.is_writable()?;
        let (bytes, lost) = self.joined(edited, grown)?;
        self.ask_about(&lost, accepted)?;
        self.keeper.announce(step, print(&bytes));
        let written = self.disk.write(&bytes, accepted.changes);
        match written {
            Ok(()) => self.already_lost = lost,
            Err(SaveProblem::Changed) => self.already_lost.clear(),
            Err(_) => {}
        }
        written
    }

    pub fn copy_unchanged(&self, path: &Path) -> Option<Result<(), SaveProblem>> {
        if self.disk.is_as_read() {
            return Some(self.disk.copy_to(path));
        }
        let holds = self.disk.has_content(&self.original);
        holds.then(|| create(path, |file| file.write_all(&self.original)))
    }

    pub fn is_as_read(&self) -> bool {
        self.disk.is_as_read_at(Path::new(&self.path))
    }

    pub fn save_copy(
        &mut self,
        edited: Edited,
        grown: u64,
        path: &Path,
        accepted: &Accepted,
    ) -> Result<(), SaveProblem> {
        let (bytes, lost) = self.joined(edited, grown)?;
        self.ask_about(&lost, accepted)?;
        create(path, |file| file.write_all(&bytes))
    }

    fn joined(&mut self, edited: Edited, grown: u64) -> Result<(Vec<u8>, Vec<Loss>), SaveProblem> {
        if let Some(lost) = edited.lost {
            return Ok((edited.bytes, added(&self.lost_in_draft, &lost)));
        }
        let bytes = edited.bytes;
        let kept = quietly(|| self.keep(&bytes, grown));
        drop(bytes);
        let (kept, compared) = kept.ok_or(SaveProblem::Refused)?;
        let lost = losses(&kept, compared);
        Ok((kept.bytes, lost))
    }

    fn ask_about(&self, lost: &[Loss], accepted: &Accepted) -> Result<(), SaveProblem> {
        let asked = beyond(&self.already_lost, lost);
        if beyond(&accepted.losses, &asked).is_empty() {
            Ok(())
        } else {
            Err(SaveProblem::Lossy(asked))
        }
    }

    fn keep(&mut self, edited: &[u8], grown: u64) -> (keep::Saved, bool) {
        let again = |bytes: &[u8]| {
            let fits = self
                .room
                .can_open_again(parts_of(bytes), grown, (self.heap_used)());
            fits.then(|| quietly(|| resave(&self.name, bytes).ok()).flatten())?
        };
        let again = |bytes: &[u8]| {
            let once = again(bytes)?;
            if self.settled {
                again(&once)
            } else {
                Some(once)
            }
        };
        let copy = edited.len() as u64;
        let room = self.room_beside(edited, grown);
        let spare = room.filter(|room| room / 2 >= copy);
        let unedited = RefCell::new(self.unedited.take());
        let compared = Cell::new(false);
        let reopen = |bytes: &[u8]| {
            room?;
            if bytes != self.original {
                return again(bytes);
            }
            let made = unedited.take().or_else(|| again(bytes));
            compared.set(made.is_some());
            if spare.is_some() {
                unedited.replace(made.clone());
            }
            made
        };
        let trees = spare
            .map(|room| room.saturating_sub(copy))
            .or(room)
            .unwrap_or(LEAST_FOR_COMPARING);
        let trees = usize::try_from(trees).unwrap_or(usize::MAX);
        let kept = keep::save(&self.original, edited, trees, &reopen);
        self.unedited = unedited.into_inner();
        (kept, compared.get())
    }

    fn room_beside(&self, edited: &[u8], grown: u64) -> Option<u64> {
        let parts = parts_of(edited).or_larger(self.room.first);
        let result = edited.len().max(self.original.len()).saturating_mul(2);
        let baseline = if self.unedited.is_some() { 0 } else { edited.len() };
        let copies = result.saturating_add(baseline) as u64;
        self.room.for_comparing(parts, grown, copies, (self.heap_used)())
    }
}

fn is_saved(draft: &Draft, request: &Request) -> bool {
    draft.announced().is_some_and(|announced| {
        OnDisk::read(&request.path, request.limits.file_bytes)
            .is_ok_and(|(_, bytes)| print(&bytes) == announced)
    })
}

fn losses(kept: &keep::Saved, compared: bool) -> Vec<Loss> {
    let unsure = kept.how == How::EngineOnly || kept.lost.iter().any(|loss| loss.kind == Kind::Unknown);
    let certain = |loss: &&keep::Loss| match loss.kind {
        Kind::Unknown => false,
        Kind::Signatures | Kind::Macros => true,
        _ => compared,
    };
    let named = kept.lost.iter().filter(certain).map(|loss| Loss {
        kind: kind_name(loss.kind).into(),
        count: loss.count,
    });
    let rest = unsure.then_some(Loss {
        kind: kind_name(Kind::Unknown).into(),
        count: 1,
    });
    named.chain(rest).collect()
}

fn added(before: &[Loss], since: &[Loss]) -> Vec<Loss> {
    let mut all = before.to_vec();
    for loss in since {
        match all.iter_mut().find(|known| known.kind == loss.kind) {
            Some(known) => known.count = known.count.saturating_add(loss.count),
            None => all.push(loss.clone()),
        }
    }
    all
}

fn beyond(known: &[Loss], lost: &[Loss]) -> Vec<Loss> {
    let count_known = |kind: &str| {
        let counts = known
            .iter()
            .filter(|loss| loss.kind == kind)
            .map(|loss| loss.count);
        counts.max().unwrap_or(0)
    };
    lost.iter()
        .map(|loss| Loss {
            kind: loss.kind.clone(),
            count: loss.count.saturating_sub(count_known(&loss.kind)),
        })
        .filter(|loss| loss.count > 0)
        .collect()
}

fn parts_of(bytes: &[u8]) -> Parts {
    let mut parts = Parts::default();
    let Ok(mut file) = ZipArchive::new(Cursor::new(bytes)) else {
        return parts;
    };
    for index in 0..file.len() {
        let Ok(part) = file.by_index_raw(index) else {
            continue;
        };
        let xml = part
            .name()
            .is_ok_and(|name| [".xml", ".rels", ".vml"].iter().any(|end| name.ends_with(end)));
        if xml {
            parts.add_xml(part.size());
        } else {
            parts.add_media(part.size());
        }
    }
    parts
}

pub(crate) fn quietly<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::Cells => "cells",
        Kind::Pictures => "pictures",
        Kind::Drawings => "drawings",
        Kind::Charts => "charts",
        Kind::Diagrams => "diagrams",
        Kind::Embedded => "embedded",
        Kind::Macros => "macros",
        Kind::Controls => "controls",
        Kind::Media => "media",
        Kind::Comments => "comments",
        Kind::TrackedChanges => "tracked-changes",
        Kind::Notes => "notes",
        Kind::Fields => "fields",
        Kind::Equations => "equations",
        Kind::ContentControls => "content-controls",
        Kind::Links => "links",
        Kind::Bookmarks => "bookmarks",
        Kind::Animations => "animations",
        Kind::Transitions => "transitions",
        Kind::FormatRules => "format-rules",
        Kind::Validations => "validations",
        Kind::Names => "names",
        Kind::PivotTables => "pivot-tables",
        Kind::Signatures => "signatures",
        Kind::Properties => "properties",
        Kind::Formatting => "formatting",
        Kind::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drafting::Drafting;
    use crate::Locale;
    use office_core::drafts::{Drafts, Source};
    use office_core::Limits;
    use std::fs::File;
    use std::io::Read;
    use std::time::Duration;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn some(list: &[(&'static str, usize)]) -> Vec<Loss> {
        list.iter().map(|&(kind, count)| Loss::new(kind, count)).collect()
    }

    #[test]
    fn only_what_is_certain_is_named_and_the_rest_once() {
        let named = |how, compared, kinds: &[Kind]| {
            let lost = kinds.iter().map(|&kind| keep::Loss { kind, count: 2 }).collect();
            let kept = keep::Saved {
                bytes: Vec::new(),
                how,
                lost,
            };
            losses(&kept, compared)
        };
        let notes = [Kind::Notes, Kind::Unknown];
        assert_eq!(named(How::Untouched, true, &[]), []);
        assert_eq!(
            named(How::PartsReplaced, true, &notes),
            some(&[("notes", 2), ("unknown", 1)])
        );
        assert_eq!(named(How::EngineOnly, true, &notes[1..]), some(&[("unknown", 1)]));
        assert_eq!(
            named(How::EngineOnly, true, &notes[..1]),
            some(&[("notes", 2), ("unknown", 1)])
        );
        assert_eq!(
            named(
                How::EngineOnly,
                false,
                &[Kind::Text, Kind::Macros, Kind::Signatures, Kind::Formatting]
            ),
            some(&[("macros", 2), ("signatures", 2), ("unknown", 1)])
        );
    }

    #[test]
    fn what_was_lost_twice_is_added_up() {
        let before = some(&[("parts", 2), ("notes", 1)]);
        let since = some(&[("signatures", 1), ("parts", 3)]);
        let all = some(&[("parts", 5), ("notes", 1), ("signatures", 1)]);
        assert_eq!(added(&before, &since), all);
    }

    #[test]
    fn a_yes_covers_what_was_asked_about_and_no_more() {
        let known = some(&[("notes", 2), ("links", 1), ("notes", 3)]);
        assert_eq!(beyond(&known, &some(&[("links", 1), ("notes", 3)])), []);
        assert_eq!(
            beyond(&known, &some(&[("notes", 5), ("links", 1), ("charts", 1)])),
            some(&[("notes", 2), ("charts", 1)])
        );
    }

    #[test]
    fn an_engine_that_settles_a_file_only_in_the_second_round_is_no_change_to_a_draft() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("arabic.docx");
        let sample = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/documents/pictures.docx");
        std::fs::copy(sample, &path).unwrap();
        add_mixed_runs(&path);
        let original = std::fs::read(&path).unwrap();
        let once = resave("arabic.docx", &original).unwrap();
        let settled = resave("arabic.docx", &once).unwrap();
        assert!(once != settled);

        let draft = Drafts::load(Some(folder.path())).0.place("").unwrap();
        draft
            .write(&Source::default(), &original, &settled, &Losses::default())
            .unwrap();
        let request = Request {
            path,
            width: 400.0,
            limits: Limits::for_memory(0),
            on_start: || {},
            heap_used: || 0,
            heap_taken_here: || 0,
            locale: Locale::default(),
            drafting: Some(Drafting {
                draft,
                pause: Duration::ZERO,
            }),
        };
        let (_, mut saver, _) = Saver::open(&request, Keeper::default()).unwrap();
        assert_eq!(saver.keep(&settled, 0).0.how, How::Untouched);
    }

    fn add_mixed_runs(path: &Path) {
        let run = |look: &str, text: &str| {
            format!("<w:r><w:rPr>{look}<w:lang w:val=\"en-ZW\" w:bidi=\"ar-EG\"/></w:rPr><w:t xml:space=\"preserve\">{text}</w:t></w:r>")
        };
        let hint = "<w:rFonts w:hint=\"cs\"/><w:rtl/>";
        let runs = [run(hint, "واحد"), run("", " "), run(hint, "اثنان")].concat();
        let bytes = std::fs::read(path).unwrap();
        let mut from = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut to = ZipWriter::new(File::create(path).unwrap());
        for index in 0..from.len() {
            let mut part = from.by_index(index).unwrap();
            let name = part.name().unwrap().to_string();
            let mut bytes = Vec::new();
            part.read_to_end(&mut bytes).unwrap();
            if name == "word/document.xml" {
                let text = String::from_utf8(bytes).unwrap();
                let (before, after) = text.split_at(text.rfind("<w:sectPr").unwrap());
                bytes = [before, "<w:p>", &runs, "</w:p>", after].concat().into_bytes();
            }
            to.start_file(name, SimpleFileOptions::default()).unwrap();
            to.write_all(&bytes).unwrap();
        }
        to.finish().unwrap();
    }
}
