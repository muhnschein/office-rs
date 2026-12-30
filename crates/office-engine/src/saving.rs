// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::{name, OnDisk, SaveProblem};
use crate::engine::Request;
use crate::session::{resave, Failure, Session};
use keep::{How, Kind};
use office_core::recent;
use office_core::{DocumentKind, Parts, Room, LEAST_FOR_COMPARING};
use std::cell::RefCell;
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};
use zip::ZipArchive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    pub kind: &'static str,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accepted {
    pub changes: bool,
    pub losses: bool,
}

impl Accepted {
    pub fn and(mut self, problem: SaveProblem) -> Accepted {
        self.changes |= problem == SaveProblem::Changed;
        self.losses |= problem == SaveProblem::Lossy;
        self
    }
}

pub(crate) struct Saver {
    name: String,
    disk: OnDisk,
    original: Vec<u8>,
    unedited: Option<Vec<u8>>,
    losses_accepted: bool,
    room: Room,
    heap_used: fn() -> u64,
}

impl Saver {
    pub fn open(request: &Request) -> Result<(Session, Saver), Failure> {
        let name = name(&request.path);
        let kind = DocumentKind::of_file_name(&name).ok_or(Failure::Unknown)?;
        let (disk, bytes) = OnDisk::read(&request.path, request.limits.file_bytes)?;
        let original = keep::transitional(&bytes).unwrap_or(bytes);
        let before = (request.heap_used)();
        let session = Session::from_bytes(&name, &original, request.limits, &request.locale)?;
        let session = session.with_stamp(disk.stamp());
        let room = Room {
            kind,
            heap_bytes: request.limits.heap_bytes,
            first: parts_of(&original),
            kept: (request.heap_used)().saturating_sub(before),
        };
        let saver = Saver {
            name,
            disk,
            original,
            unedited: None,
            losses_accepted: false,
            room,
            heap_used: request.heap_used,
        };
        Ok((session, saver))
    }

    pub fn stamp(&self) -> recent::Stamp {
        self.disk.stamp()
    }

    pub fn can_write(&mut self, grown: u64) -> bool {
        let fits = |saver: &Saver| saver.room.can_write(grown, (saver.heap_used)());
        fits(self) || {
            self.unedited = None;
            fits(self)
        }
    }

    pub fn save(
        &mut self,
        edited: Vec<u8>,
        grown: u64,
        accepted: Accepted,
    ) -> Result<Vec<Loss>, SaveProblem> {
        let kept = quietly(|| self.keep(edited, grown)).ok_or(SaveProblem::Refused)?;
        let lossy = may_lose_more_than_told(&kept);
        if lossy && !accepted.losses && !self.losses_accepted {
            return Err(SaveProblem::Lossy);
        }
        self.disk.write(&kept.bytes, accepted.changes)?;
        self.losses_accepted |= lossy;
        let loss = |loss: &keep::Loss| Loss {
            kind: kind_name(loss.kind),
            count: loss.count,
        };
        Ok(kept.lost.iter().map(loss).collect())
    }

    fn keep(&mut self, edited: Vec<u8>, grown: u64) -> keep::Saved {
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
        let reopen = |bytes: &[u8]| {
            room?;
            if bytes != self.original {
                return again(bytes);
            }
            let made = unedited.take().or_else(|| again(bytes));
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
        kept
    }

    fn room_beside(&self, edited: &[u8], grown: u64) -> Option<u64> {
        let parts = parts_of(edited).or_larger(self.room.first);
        let result = 2 * edited.len().max(self.original.len());
        let baseline = if self.unedited.is_some() { 0 } else { edited.len() };
        let copies = (result + baseline) as u64;
        self.room.for_comparing(parts, grown, copies, (self.heap_used)())
    }
}

fn may_lose_more_than_told(kept: &keep::Saved) -> bool {
    kept.how == How::EngineOnly || kept.lost.iter().any(|loss| loss.kind == Kind::Unknown)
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

    #[test]
    fn known_losses_are_told_and_others_are_asked_about() {
        let kept = |how, kinds: &[Kind]| keep::Saved {
            bytes: Vec::new(),
            how,
            lost: kinds
                .iter()
                .map(|kind| keep::Loss {
                    kind: *kind,
                    count: 1,
                })
                .collect(),
        };
        for (how, kinds, asked) in [
            (How::Untouched, &[][..], false),
            (How::Woven, &[Kind::Signatures], false),
            (How::PartsReplaced, &[Kind::Notes, Kind::Formatting], false),
            (How::PartsReplaced, &[Kind::Notes, Kind::Unknown], true),
            (How::EngineOnly, &[], true),
        ] {
            assert_eq!(may_lose_more_than_told(&kept(how, kinds)), asked, "{how:?}");
        }
    }
}
