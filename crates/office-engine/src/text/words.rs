// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::link::{goes_on_in_a_name, RIGHT_TO_LEFT};
use office_core::search::Letters;
use std::ops::Range;
use wordcraft_engine::doc::para::{InlineObject, Paragraph, OBJ};
use wordcraft_engine::doc::Document;

const LONGEST_REST: usize = 256;

pub struct Words<'a> {
    paragraph: &'a Paragraph,
    seen: Vec<Range<usize>>,
    objects: Vec<(usize, &'a InlineObject)>,
    turned_from: usize,
}

impl<'a> Words<'a> {
    pub fn of(document: &Document, paragraph: &'a Paragraph) -> Self {
        let style = paragraph.props.style.as_deref();
        let seen = paragraph
            .run_ranges()
            .filter(|(_, props)| props.del.is_none() && !document.styles.resolve_char(style, props).hidden);
        Self {
            paragraph,
            seen: seen.map(|(range, _)| range).collect(),
            objects: paragraph.objects_with_offsets().collect(),
            turned_from: paragraph.text.find(RIGHT_TO_LEFT).unwrap_or(paragraph.text.len()),
        }
    }

    pub fn between(&self, range: &Range<usize>, longest: usize) -> String {
        let mut words = String::new();
        let mut room = longest;
        let first = self.seen.partition_point(|seen| seen.end <= range.start);
        let ranges = self.seen.iter().skip(first);
        for seen in ranges.take_while(|seen| seen.start < range.end) {
            let part = seen.start.max(range.start)..seen.end.min(range.end);
            for (off, c) in self.chars(&part) {
                if room == 0 {
                    return words;
                }
                if c == OBJ {
                    let text = self.object(off).map_or("", InlineObject::plain_text);
                    words.extend(text.chars().take(room));
                    room = room.saturating_sub(text.chars().count());
                } else {
                    words.push(c);
                    room = room.saturating_sub(1);
                }
            }
        }
        words
    }

    pub fn letters(&self) -> Letters {
        let mut letters = Letters::default();
        for (off, c) in self.seen.iter().flat_map(|seen| self.chars(seen)) {
            let origin = off..off.saturating_add(c.len_utf8());
            if c == OBJ {
                let text = self.object(off).map_or("", InlineObject::plain_text);
                text.chars().for_each(|c| letters.push(c, origin.clone()));
            } else {
                letters.push(c, origin);
            }
        }
        letters
    }

    pub fn shown_objects(&self) -> impl Iterator<Item = (usize, &'a InlineObject)> + '_ {
        let is_seen = |off: usize| {
            let next = self.seen.partition_point(|seen| seen.end <= off);
            self.seen.get(next).is_some_and(|seen| seen.contains(&off))
        };
        self.objects.iter().copied().filter(move |(off, _)| is_seen(*off))
    }

    pub fn names(&self, range: &Range<usize>) -> String {
        let own = self.between(range, usize::MAX);
        let (before, after) = (self.name_before(range.start), self.name_after(range.end));
        let mut names = String::new();
        if self.turned_from < range.start {
            names.push(RIGHT_TO_LEFT);
        }
        if !before.is_empty() || !after.is_empty() {
            names.extend([&before, &own, &after, "\n"]);
        }
        names.push_str(&own);
        names
    }

    fn name_before(&self, end: usize) -> String {
        let last = self.seen.partition_point(|seen| seen.start < end);
        let ranges = self.seen.iter().take(last).rev();
        let letters = ranges.flat_map(|seen| self.chars(&(seen.start..seen.end.min(end))).rev());
        let mut name = self.rest_of_name(letters);
        name.reverse();
        name.concat()
    }

    fn name_after(&self, start: usize) -> String {
        let first = self.seen.partition_point(|seen| seen.end <= start);
        let ranges = self.seen.iter().skip(first);
        let letters = ranges.flat_map(|seen| self.chars(&(seen.start.max(start)..seen.end)));
        self.rest_of_name(letters).concat()
    }

    fn rest_of_name(&self, letters: impl Iterator<Item = (usize, char)>) -> Vec<String> {
        let texts = letters.take(LONGEST_REST).map(|(off, c)| match self.object(off) {
            Some(object) if c == OBJ => object.plain_text().to_owned(),
            _ => c.to_string(),
        });
        texts
            .take_while(|text| text.chars().all(goes_on_in_a_name))
            .collect()
    }

    fn chars(&self, part: &Range<usize>) -> impl DoubleEndedIterator<Item = (usize, char)> + 'a {
        let start = part.start;
        let text = self.paragraph.text.get(part.clone()).unwrap_or_default();
        text.char_indices()
            .map(move |(at, c)| (start.saturating_add(at), c))
    }

    fn object(&self, off: usize) -> Option<&'a InlineObject> {
        let at = self.objects.binary_search_by_key(&off, |(at, _)| *at).ok()?;
        self.objects.get(at).map(|(_, object)| *object)
    }
}
