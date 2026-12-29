// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::{name, OnDisk, SaveProblem};
use crate::engine::Request;
use crate::session::{resave, Failure, Session};
use keep::Kind;
use office_core::{DocumentKind, Room};
use std::panic::{catch_unwind, AssertUnwindSafe};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    pub kind: &'static str,
    pub count: usize,
}

pub(crate) struct Saver {
    name: String,
    disk: OnDisk,
    original: Vec<u8>,
    unedited: Option<Vec<u8>>,
    room: Room,
    heap_used: fn() -> u64,
}

impl Saver {
    pub fn open(request: &Request) -> Result<(Session, Saver), Failure> {
        let name = name(&request.path);
        DocumentKind::of_file_name(&name).ok_or(Failure::Unknown)?;
        let (disk, bytes) = OnDisk::read(&request.path, request.limits.file_bytes)?;
        let original = keep::transitional(&bytes).unwrap_or(bytes);
        let before = (request.heap_used)();
        let session = Session::from_bytes(&name, &original, request.limits, &request.locale)?;
        let room = Room {
            heap_bytes: request.limits.heap_bytes,
            file_bytes: original.len() as u64,
            document_bytes: (request.heap_used)().saturating_sub(before),
        };
        let saver = Saver {
            name,
            disk,
            original,
            unedited: None,
            room,
            heap_used: request.heap_used,
        };
        Ok((session, saver))
    }

    pub fn save(&mut self, edited: Vec<u8>, over_changes: bool) -> Result<Vec<Loss>, SaveProblem> {
        let kept = quietly(|| self.keep(edited)).ok_or(SaveProblem::Refused)?;
        self.disk.write(&kept.bytes, over_changes)?;
        let loss = |loss: &keep::Loss| Loss {
            kind: kind_name(loss.kind),
            count: loss.count,
        };
        Ok(kept.lost.iter().map(loss).collect())
    }

    fn keep(&mut self, edited: Vec<u8>) -> keep::Saved {
        let again = |bytes: &[u8]| {
            let fits = self.room.can_open_again((self.heap_used)());
            fits.then(|| quietly(|| resave(&self.name, bytes).ok()).flatten())?
        };
        if self.unedited.is_none() {
            self.unedited = again(&self.original);
        }
        let reopen = |bytes: &[u8]| {
            if bytes == self.original {
                self.unedited.clone()
            } else {
                again(bytes)
            }
        };
        let room = self.room.for_comparing((self.heap_used)());
        let room = usize::try_from(room).unwrap_or(usize::MAX);
        keep::save(&self.original, edited, room, &reopen)
    }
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
