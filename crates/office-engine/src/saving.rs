// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::{create, name, print, OnDisk, SaveProblem};
use crate::engine::Request;
use crate::session::{resave, Failure, Session};
use keep::{How, Kind};
use office_core::drafts::Draft;
use office_core::recent;
use office_core::{DocumentKind, Parts, Room, LEAST_FOR_COMPARING};
use std::cell::RefCell;
use std::io::{Cursor, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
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
    path: String,
    disk: OnDisk,
    original: Vec<u8>,
    unedited: Option<Vec<u8>>,
    losses_accepted: bool,
    room: Room,
    heap_used: fn() -> u64,
    draft: Option<Draft>,
    from_draft: bool,
}

impl Saver {
    pub fn open(request: &Request) -> Result<(Session, Saver), Failure> {
        let name = name(&request.path);
        let kind = DocumentKind::of_file_name(&name).ok_or(Failure::Unknown)?;
        let draft = request.drafting.as_ref().map(|drafting| drafting.draft.clone());
        if let Some(draft) = draft.as_ref().filter(|draft| is_saved(draft, request)) {
            draft.discard().map_err(|_| Failure::Draft)?;
        }
        let kept = draft.as_ref().filter(|draft| draft.exists()).map(Draft::read);
        let (disk, original, edited) = match kept.transpose().map_err(|_| Failure::Draft)? {
            Some(kept) => (OnDisk::of_draft(&kept.source), kept.original, Some(kept.edited)),
            None => {
                let (disk, bytes) = OnDisk::read(&request.path, request.limits.file_bytes)?;
                (disk, keep::transitional(&bytes).unwrap_or(bytes), None)
            }
        };
        let before = (request.heap_used)();
        let session = match &edited {
            Some(edited) => Session::from_bytes(&name, edited, request.limits)
                .map_err(|_| Failure::Draft)?
                .with_changes(),
            None => Session::from_bytes(&name, &original, request.limits)?,
        };
        let first = parts_of(&original);
        let room = Room {
            kind,
            heap_bytes: request.limits.heap_bytes,
            first: edited
                .as_ref()
                .map_or(first, |edited| parts_of(edited).or_larger(first)),
            kept: (request.heap_used)().saturating_sub(before),
        };
        let session = session.with_stamp(disk.stamp());
        let saver = Saver {
            name,
            path: request.path.to_string_lossy().into_owned(),
            disk,
            original,
            unedited: None,
            losses_accepted: false,
            room,
            heap_used: request.heap_used,
            draft,
            from_draft: edited.is_some(),
        };
        Ok((session, saver))
    }

    pub fn is_outdated(&self) -> bool {
        self.from_draft && self.disk.is_changed()
    }

    pub fn write_draft(&self, edited: &[u8]) -> bool {
        let source = self.disk.source(self.path.clone());
        let write = |draft: &Draft| draft.write(&source, &self.original, edited).is_ok();
        self.draft.as_ref().is_some_and(write)
    }

    pub fn drop_draft(&self) -> bool {
        self.draft.as_ref().is_none_or(|draft| draft.discard().is_ok())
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
        if let Some(draft) = &self.draft {
            draft.announce(print(&kept.bytes)).unwrap_or_default();
        }
        self.disk.write(&kept.bytes, accepted.changes)?;
        self.losses_accepted |= lossy;
        Ok(losses(&kept))
    }

    pub fn copy_file(&self, path: &Path) -> Option<Result<(), SaveProblem>> {
        (!self.disk.is_changed() && self.disk.exists()).then(|| self.disk.copy_to(path))
    }

    pub fn save_copy(&mut self, edited: Vec<u8>, grown: u64, path: &Path) -> Result<Vec<Loss>, SaveProblem> {
        let kept = quietly(|| self.keep(edited, grown)).ok_or(SaveProblem::Refused)?;
        create(path, |file| file.write_all(&kept.bytes))?;
        Ok(losses_of_copy(&kept))
    }

    fn keep(&mut self, edited: Vec<u8>, grown: u64) -> keep::Saved {
        let again = |bytes: &[u8]| {
            let fits = self
                .room
                .can_open_again(parts_of(bytes), grown, (self.heap_used)());
            fits.then(|| quietly(|| resave(&self.name, bytes).ok()).flatten())?
        };
        let again = |bytes: &[u8]| {
            let once = again(bytes)?;
            if self.from_draft {
                again(&once)
            } else {
                Some(once)
            }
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

fn losses(kept: &keep::Saved) -> Vec<Loss> {
    let loss = |loss: &keep::Loss| Loss {
        kind: kind_name(loss.kind),
        count: loss.count,
    };
    kept.lost.iter().map(loss).collect()
}

fn losses_of_copy(kept: &keep::Saved) -> Vec<Loss> {
    let mut lost = losses(kept);
    let unknown = kind_name(Kind::Unknown);
    if may_lose_more_than_told(kept) && lost.iter().all(|loss| loss.kind != unknown) {
        lost.push(Loss {
            kind: unknown,
            count: 1,
        });
    }
    lost
}

fn is_saved(draft: &Draft, request: &Request) -> bool {
    draft.announced().is_some_and(|announced| {
        OnDisk::read(&request.path, request.limits.file_bytes)
            .is_ok_and(|(_, bytes)| print(&bytes) == announced)
    })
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
    use crate::drafting::Drafting;
    use office_core::drafts::{Drafts, Source};
    use office_core::Limits;
    use std::fs::File;
    use std::io::Read;
    use std::time::Duration;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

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
        draft.write(&Source::default(), &original, &settled).unwrap();
        let request = Request {
            path,
            width: 400.0,
            limits: Limits::for_memory(0),
            on_start: || {},
            heap_used: || 0,
            drafting: Some(Drafting {
                draft,
                pause: Duration::ZERO,
            }),
        };
        let (_, mut saver) = Saver::open(&request).unwrap();
        assert_eq!(saver.keep(settled, 0).how, How::Untouched);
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
                let end = text.rfind("<w:sectPr").unwrap();
                bytes = [&text[..end], "<w:p>", &runs, "</w:p>", &text[end..]]
                    .concat()
                    .into_bytes();
            }
            to.start_file(name, SimpleFileOptions::default()).unwrap();
            to.write_all(&bytes).unwrap();
        }
        to.finish().unwrap();
    }

    #[test]
    fn a_copy_tells_that_more_may_be_lost_than_could_be_named() {
        let told = |how, kinds: &[Kind]| {
            let lost = kinds.iter().map(|&kind| keep::Loss { kind, count: 1 });
            let kept = keep::Saved {
                bytes: Vec::new(),
                how,
                lost: lost.collect(),
            };
            let kinds: Vec<&str> = losses_of_copy(&kept).iter().map(|loss| loss.kind).collect();
            kinds.join(" ")
        };
        let formatting = [Kind::Formatting];
        assert_eq!(told(How::EngineOnly, &formatting), "formatting unknown");
        assert_eq!(told(How::EngineOnly, &[Kind::Unknown]), "unknown");
        assert_eq!(told(How::Coarse, &formatting), "formatting");
        assert_eq!(told(How::Woven, &[]), "");
    }
}
