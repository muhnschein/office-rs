// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::{name, OnDisk, SaveProblem};
use crate::engine::Request;
use crate::session::{format_of, resave, Edited, Failure, Session};
use keep::{How, Kind};
use office_core::recent;
use office_core::{Format, Parts, Room, LEAST_FOR_COMPARING};
use std::cell::{Cell, RefCell};
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use zip::ZipArchive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    pub kind: &'static str,
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accepted {
    pub changes: bool,
    pub losses: Vec<Loss>,
}

impl Accepted {
    pub fn and(mut self, problem: SaveProblem) -> Accepted {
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
    disk: OnDisk,
    original: Vec<u8>,
    unedited: Option<Vec<u8>>,
    already_lost: Vec<Loss>,
    room: Room,
    heap_used: fn() -> u64,
}

impl Saver {
    pub fn open(request: &Request) -> Result<(Session, Saver), Failure> {
        let name = name(&request.path);
        let kind = format_of(&name)?.kind();
        let (disk, bytes) = OnDisk::read(&request.path, request.limits.file_bytes)?;
        let original = keep::transitional(&bytes).unwrap_or(bytes);
        let before = (request.heap_taken_here)();
        let session =
            Session::from_bytes(&name, &original, request.limits, &request.locale)?.with_stamp(disk.stamp());
        let room = Room {
            kind,
            heap_bytes: request.limits.heap_bytes,
            first: parts_of(&original),
            kept: u64::try_from((request.heap_taken_here)() - before).unwrap_or(0),
        };
        let saver = Saver {
            name,
            disk,
            original,
            unedited: None,
            already_lost: Vec::new(),
            room,
            heap_used: request.heap_used,
        };
        Ok((session, saver))
    }

    pub fn stamp(&self) -> recent::Stamp {
        self.disk.stamp()
    }

    pub fn original(&self) -> &[u8] {
        &self.original
    }

    pub fn can_write(&mut self, format: Format, grown: u64) -> bool {
        let fits = |saver: &Saver| {
            let used = (saver.heap_used)();
            let opens = format != Format::Odt || saver.room.can_open_again(saver.room.first, grown, used);
            opens && saver.room.can_write(grown, used)
        };
        fits(self) || {
            self.unedited = None;
            fits(self)
        }
    }

    pub fn save(&mut self, edited: Edited, grown: u64, accepted: &Accepted) -> Result<(), SaveProblem> {
        self.disk.is_writable()?;
        let (bytes, lost) = match edited.missing {
            Some(missing) => (edited.bytes, parts_lost(missing)),
            None => {
                let kept = quietly(|| self.keep(edited.bytes, grown));
                let (kept, compared) = kept.ok_or(SaveProblem::Refused)?;
                let lost = losses(&kept, compared);
                (kept.bytes, lost)
            }
        };
        let asked = beyond(&self.already_lost, &lost);
        if !beyond(&accepted.losses, &asked).is_empty() {
            return Err(SaveProblem::Lossy(asked));
        }
        let written = self.disk.write(&bytes, accepted.changes);
        match written {
            Ok(()) => self.already_lost = lost,
            Err(SaveProblem::Changed) => self.already_lost.clear(),
            Err(_) => {}
        }
        written
    }

    fn keep(&mut self, edited: Vec<u8>, grown: u64) -> (keep::Saved, bool) {
        let again = |bytes: &[u8]| {
            let fits = self
                .room
                .can_open_again(parts_of(bytes), grown, (self.heap_used)());
            fits.then(|| quietly(|| resave(&self.name, bytes).ok()).flatten())?
        };
        let copy = edited.len() as u64;
        let room = self.room_beside(&edited, grown);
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
            .map(|room| room - copy)
            .or(room)
            .unwrap_or(LEAST_FOR_COMPARING);
        let trees = usize::try_from(trees).unwrap_or(usize::MAX);
        let kept = keep::save(&self.original, edited, trees, &reopen);
        self.unedited = unedited.into_inner();
        (kept, compared.get())
    }

    fn room_beside(&self, edited: &[u8], grown: u64) -> Option<u64> {
        let parts = parts_of(edited).or_larger(self.room.first);
        let result = 2 * edited.len().max(self.original.len());
        let baseline = if self.unedited.is_some() { 0 } else { edited.len() };
        let copies = (result + baseline) as u64;
        self.room.for_comparing(parts, grown, copies, (self.heap_used)())
    }
}

fn parts_lost(count: usize) -> Vec<Loss> {
    let lost = (count > 0).then_some(Loss { kind: "parts", count });
    lost.into_iter().collect()
}

fn losses(kept: &keep::Saved, compared: bool) -> Vec<Loss> {
    let unsure = kept.how == How::EngineOnly || kept.lost.iter().any(|loss| loss.kind == Kind::Unknown);
    let certain = |loss: &&keep::Loss| match loss.kind {
        Kind::Unknown => false,
        Kind::Signatures | Kind::Macros => true,
        _ => compared,
    };
    let named = kept.lost.iter().filter(certain).map(|loss| Loss {
        kind: kind_name(loss.kind),
        count: loss.count,
    });
    let rest = unsure.then_some(Loss {
        kind: kind_name(Kind::Unknown),
        count: 1,
    });
    named.chain(rest).collect()
}

fn beyond(known: &[Loss], lost: &[Loss]) -> Vec<Loss> {
    let count_known = |kind| {
        let counts = known
            .iter()
            .filter(|loss| loss.kind == kind)
            .map(|loss| loss.count);
        counts.max().unwrap_or(0)
    };
    lost.iter()
        .map(|loss| Loss {
            kind: loss.kind,
            count: loss.count.saturating_sub(count_known(loss.kind)),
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

    fn some(list: &[(&'static str, usize)]) -> Vec<Loss> {
        list.iter().map(|&(kind, count)| Loss { kind, count }).collect()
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
    fn a_yes_covers_what_was_asked_about_and_no_more() {
        let known = some(&[("notes", 2), ("links", 1), ("notes", 3)]);
        assert_eq!(beyond(&known, &some(&[("links", 1), ("notes", 3)])), []);
        assert_eq!(
            beyond(&known, &some(&[("notes", 5), ("links", 1), ("charts", 1)])),
            some(&[("notes", 2), ("charts", 1)])
        );
    }
}
