// SPDX-License-Identifier: LGPL-2.1-or-later
use std::ops::Range;
use wordcraft_engine::doc::para::{InlineObject, Paragraph, OBJ};
use wordcraft_engine::doc::Document;

const ENDS_A_NAME: &str = ",;/|()[]{}<>\"'„“”‚‘’«»";

pub struct Words<'a> {
    paragraph: &'a Paragraph,
    seen: Vec<Range<usize>>,
    objects: Vec<(usize, &'a InlineObject)>,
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
                    room -= text.chars().take(room).count();
                } else {
                    words.push(c);
                    room -= 1;
                }
            }
        }
        words
    }

    pub fn whole_names(&self, range: &Range<usize>) -> Range<usize> {
        let goes_on = |(_, c): &(usize, char)| *c != OBJ && !c.is_whitespace() && !ENDS_A_NAME.contains(*c);
        let before = self.seen.iter().rev().flat_map(|seen| {
            let end = seen.end.min(range.start);
            self.chars(&(seen.start.min(end)..end)).rev()
        });
        let after = self.seen.iter().flat_map(|seen| {
            let start = seen.start.max(range.end);
            self.chars(&(start..seen.end.max(start)))
        });
        let start = before.take_while(goes_on).last();
        let end = after.take_while(goes_on).last();
        start.map_or(range.start, |(off, _)| off)..end.map_or(range.end, |(off, c)| off + c.len_utf8())
    }

    fn chars(&self, part: &Range<usize>) -> impl DoubleEndedIterator<Item = (usize, char)> + 'a {
        let start = part.start;
        let text = self.paragraph.text.get(part.clone()).unwrap_or_default();
        text.char_indices().map(move |(at, c)| (start + at, c))
    }

    fn object(&self, off: usize) -> Option<&'a InlineObject> {
        let at = self.objects.binary_search_by_key(&off, |(at, _)| *at).ok()?;
        self.objects.get(at).map(|(_, object)| *object)
    }
}
