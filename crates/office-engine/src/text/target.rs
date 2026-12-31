// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::text::headings::{headings, Heading};
use crate::text::words::Words;
use crate::text::{Mark, TextView};
use office_core::numbers::single;
use office_core::tiles::Area;
use office_core::Link;
use std::collections::HashMap;
use std::ops::Range;
use wordcraft_engine::cmd::references::FieldCode;
use wordcraft_engine::doc::para::{InlineObject, NoteKind, Paragraph, OBJ};
use wordcraft_engine::doc::{Pos, StoryRef};
use wordcraft_layout::{note_info, HideDeleted};

const LONGEST_NOTE: usize = 20_000;
const LONGEST_PLACE_NAME: usize = 80;
const LINKS_IN_NOTE: usize = 500;
const LINK_REACH: f64 = 0.3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    pub words: String,
    pub link: Option<Link>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Link(Link),
    Note {
        label: String,
        paragraphs: Vec<Vec<Piece>>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Title {
    pub text: String,
    pub level: u8,
    pub y: f64,
}

struct Candidate {
    distance: f64,
    at: Pos,
    range: Range<usize>,
    address: Option<String>,
}

struct Room {
    letters: usize,
    links: usize,
}

impl TextView {
    pub fn target(&self, page: usize, at: (f64, f64), reach: f64) -> Option<(Target, Mark)> {
        if let Some(found) = self.linked_object(page, at) {
            return Some(found);
        }
        let near = [0.0, -0.5, 0.5, -1.0, 1.0]
            .into_iter()
            .filter_map(|down| self.hit(page, (at.0, at.1 + down * reach)))
            .flat_map(|after| [self.before(&after), after])
            .filter_map(|line| self.nearest_on_line(page, &line, at, reach));
        let best = near.min_by(|a, b| a.distance.total_cmp(&b.distance))?;
        let paragraph = self.document.para_at(&best.at)?;
        let mark = Mark::exactly(best.at);
        let target = match best.address {
            None => self.note(paragraph, mark.at.off)?,
            Some(address) => {
                let words = Words::of(&self.document, paragraph);
                Target::Link(read(&words, &best.range, &address))
            }
        };
        Some((target, mark))
    }

    fn before(&self, at: &Pos) -> Pos {
        let paragraph = self.document.para_at(at);
        moved(at, paragraph.map_or(at.off, |text| text.prev_boundary(at.off)))
    }

    fn linked_object(&self, page: usize, at: (f64, f64)) -> Option<(Target, Mark)> {
        let object = self.layout.object_at(page, single(at.0), single(at.1), 0.0)?;
        let links = links_in(self.document.para_at(&object.pos())?);
        let (_, address) = links.into_iter().find(|(range, _)| range.contains(&object.off))?;
        Some((
            Target::Link(Link::read(&address, "")),
            Mark::exactly(object.pos()),
        ))
    }

    fn nearest_on_line(&self, page: usize, line: &Pos, at: (f64, f64), reach: f64) -> Option<Candidate> {
        let paragraph = self.document.para_at(line)?;
        let (start, end) = self.layout.line_bounds(line, page)?;
        let shown = start.off..end.off;
        let notes = paragraph
            .objects_with_offsets()
            .skip_while(|(off, _)| *off < shown.start)
            .take_while(|(off, _)| *off < shown.end)
            .filter(|(_, object)| matches!(object, InlineObject::NoteRef { .. }))
            .map(|(off, _)| (off..off.saturating_add(OBJ.len_utf8()), None, reach));
        let links = links_in(paragraph)
            .into_iter()
            .filter(|(range, _)| range.start < shown.end && range.end > shown.start)
            .map(|(range, address)| (range, Some(address), reach * LINK_REACH));
        let candidates = notes.chain(links).filter_map(|(range, address, reach)| {
            let part = range.start.max(shown.start)..range.end.min(shown.end);
            let areas = self.areas(page, &moved(line, part.start), &moved(line, part.end));
            let distances = areas.iter().map(|area| distance(area, at));
            let distance = distances.fold(f64::INFINITY, f64::min);
            (distance <= reach).then(|| Candidate {
                distance,
                at: moved(line, range.start),
                range,
                address,
            })
        });
        candidates.min_by(|a, b| a.distance.total_cmp(&b.distance))
    }

    pub(super) fn note(&self, paragraph: &Paragraph, off: usize) -> Option<Target> {
        let InlineObject::NoteRef { kind, id, custom } = paragraph.object_at(off)? else {
            return None;
        };
        Some(Target::Note {
            label: self.label(*kind, *id, custom),
            paragraphs: self.note_text(*id),
        })
    }

    pub(super) fn note_text(&self, id: u32) -> Vec<Vec<Piece>> {
        let story = StoryRef::Part(id);
        let mut room = Room {
            letters: LONGEST_NOTE,
            links: LINKS_IN_NOTE,
        };
        let mut paragraphs = Vec::new();
        for path in self.document.para_paths(story) {
            if room.letters == 0 {
                break;
            }
            let Some(paragraph) = self.document.para(story, &path) else {
                continue;
            };
            let pieces = pieces(&Words::of(&self.document, paragraph), paragraph, &mut room);
            if !pieces.is_empty() {
                paragraphs.push(pieces);
            }
        }
        paragraphs
    }

    fn label(&self, kind: NoteKind, id: u32, custom: &str) -> String {
        if !custom.trim().is_empty() {
            return custom.trim().to_owned();
        }
        let numbers = note_info(&self.document, HideDeleted::default(), &HashMap::new());
        let settings = &self.document.settings;
        let format = match kind {
            NoteKind::Footnote => settings.footnote_format,
            NoteKind::Endnote => settings.endnote_format,
        };
        let (number, format) = numbers.get(&id).map_or((1, format), |note| (note.n, note.fmt));
        format.format(number)
    }

    pub fn bookmark(&self, name: &str) -> Option<Mark> {
        if name.eq_ignore_ascii_case("_top") {
            return Some(Mark::exactly(self.document.start_of(StoryRef::Body)));
        }
        let places = self.document.bookmarks();
        let same = places.iter().find(|(other, _)| other == name);
        let alike = || places.iter().find(|(other, _)| other.eq_ignore_ascii_case(name));
        let (_, at) = same.or_else(alike)?;
        self.layout.caret(at)?;
        Some(Mark::exactly(at.clone()))
    }

    pub fn shown_at(&self, mark: &Mark) -> Vec<Area> {
        let areas = self.areas_around(mark);
        if areas.is_empty() && self.layout.caret(&mark.at).is_some() {
            return vec![self.bar(&mark.at)];
        }
        areas
    }

    fn areas_around(&self, mark: &Mark) -> Vec<Area> {
        let Some(paragraph) = self.document.para_at(&mark.at) else {
            return Vec::new();
        };
        let off = mark.at.off;
        if matches!(paragraph.object_at(off), Some(InlineObject::NoteRef { .. })) {
            return self.areas(0, &mark.at, &moved(&mark.at, off.saturating_add(OBJ.len_utf8())));
        }
        let level = self.document.styles.resolve_para(&paragraph.props).outline_level;
        if level.is_some() {
            let whole = moved(&mark.at, 0)..moved(&mark.at, paragraph.text.len());
            return self.areas(0, &whole.start, &whole.end);
        }
        match self.layout.line_bounds(&mark.at, 0) {
            Some((start, end)) => self.areas(0, &start, &end),
            None => Vec::new(),
        }
    }

    pub fn titles(&self) -> Vec<Title> {
        let titles = self.headings().iter().filter_map(|heading| {
            let at = Pos::new(StoryRef::Body, heading.path.clone(), 0);
            Some(Title {
                text: heading.text.clone(),
                level: heading.level,
                y: self.layout.caret(&at)?.top.into(),
            })
        });
        titles.collect()
    }

    pub fn title_in_view(&self, y: f64) -> Option<String> {
        let title = self.titles().into_iter().rfind(|title| title.y <= y)?;
        Some(title.text.chars().take(LONGEST_PLACE_NAME).collect())
    }

    pub fn title_above(&self, mark: &Mark) -> &str {
        if mark.at.story != StoryRef::Body {
            return "";
        }
        let headings = self.headings();
        let after = headings.partition_point(|heading| heading.path <= mark.at.path);
        after
            .checked_sub(1)
            .and_then(|last| headings.get(last))
            .map_or("", |heading| &heading.text)
    }

    fn headings(&self) -> &[Heading] {
        self.headings.get_or_init(|| headings(&self.document))
    }
}

fn moved(at: &Pos, off: usize) -> Pos {
    Pos { off, ..at.clone() }
}

fn distance(area: &Area, at: (f64, f64)) -> f64 {
    let beside = (area.x - at.0).max(at.0 - area.right()).max(0.0);
    let above = (area.y - at.1).max(at.1 - area.bottom()).max(0.0);
    beside.hypot(above)
}

fn reference(object: &InlineObject) -> Option<String> {
    let InlineObject::Field { instr, .. } = object else {
        return None;
    };
    let code = FieldCode::parse(instr);
    let leads = matches!(code.name.as_str(), "REF" | "PAGEREF" | "NOTEREF") && code.has('h');
    let name = code.args.first().filter(|name| leads && !name.is_empty())?;
    Some(format!("#{name}"))
}

fn links_in(paragraph: &Paragraph) -> Vec<(Range<usize>, String)> {
    let mut links: Vec<(Range<usize>, String)> = Vec::new();
    let mut from = 0;
    let mut objects = paragraph.objects_with_offsets().peekable();
    for (range, props) in paragraph.run_ranges() {
        let named = props.link.as_ref().filter(|address| !address.trim().is_empty());
        if let Some(address) = named {
            match links.last_mut() {
                Some((last, same)) if last.end == range.start && same == address => last.end = range.end,
                _ => links.push((range.clone(), address.clone())),
            }
        }
        from = range.end.max(from);
        while let Some((off, object)) = objects.next_if(|(off, _)| *off < from) {
            if let (None, Some(address)) = (named, reference(object)) {
                links.push((off..off.saturating_add(OBJ.len_utf8()), address));
            }
        }
    }
    links
}

fn read(words: &Words, range: &Range<usize>, address: &str) -> Link {
    Link::read(address, &words.names(range))
}

fn pieces(words: &Words, paragraph: &Paragraph, room: &mut Room) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let mut links = links_in(paragraph);
    links.truncate(room.links);
    room.links = room.links.saturating_sub(links.len());
    let mut put = |range: Range<usize>, address: Option<String>| {
        let found = words.between(&range, room.letters);
        let text = if pieces.is_empty() {
            found.trim_start()
        } else {
            &found
        };
        room.letters = room.letters.saturating_sub(text.chars().count());
        if !text.is_empty() {
            let link = address.map(|address| read(words, &range, &address));
            pieces.push(Piece {
                words: text.to_owned(),
                link,
            });
        }
    };
    let mut from = 0;
    for (range, address) in links {
        put(from..range.start, None);
        from = range.end;
        put(range, Some(address));
    }
    put(from..paragraph.text.len(), None);
    pieces
}

#[cfg(test)]
pub(super) mod tests;
