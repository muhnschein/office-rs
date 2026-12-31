// SPDX-License-Identifier: LGPL-2.1-or-later
use craft_odf::{Limits, Package, NAMESPACES};
use craft_xml::{Canonical, Event};
use office_core::drafts::Loss;
use std::collections::{BTreeMap, BTreeSet};
use wordcraft_engine::doc::{Block, Blocks, Document, InlineObject, Paragraph, SectionProps};
use wordcraft_engine::io::{open_bytes, save_bytes};

const NAME: &str = "document.odt";
const OBJECT: char = '\u{FFFC}';
const PARTS: [&str; 2] = ["content.xml", "styles.xml"];
const ELEMENTS: [&str; 6] = [
    "office:annotation",
    "text:note",
    "text:changed-region",
    "table:table",
    "draw:frame",
    "draw:object",
];
const ENGINE_READS_ANY_SIZE: craft_xml::Limits = craft_xml::Limits {
    max_input: usize::MAX,
    max_depth: usize::MAX,
    max_nodes: usize::MAX,
    max_elements: usize::MAX,
    max_attrs: usize::MAX,
    max_attrs_total: usize::MAX,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Written {
    pub bytes: Vec<u8>,
    pub missing: usize,
    pub signatures: usize,
}

impl Written {
    pub fn losses(&self) -> Vec<Loss> {
        [("parts", self.missing), ("signatures", self.signatures)]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(kind, count)| Loss::new(kind, count))
            .collect()
    }
}

pub fn save(document: &Document, original: &[u8]) -> Option<Written> {
    let wanted = Contents::of(document);
    let checked = |bytes: Vec<u8>| {
        let missing = Contents::of(&open_bytes(NAME, &bytes).ok()?).missing_from(&wanted)?;
        Some(Written {
            bytes,
            missing,
            signatures: 0,
        })
    };
    let kept = with_kept_markup(document, original).and_then(checked);
    let without_kept_markup = || {
        let plain = save_bytes(NAME, document).ok().and_then(checked)?;
        let missing = plain.missing.max(1);
        Some(Written { missing, ..plain })
    };
    let mut best = least_missing(kept, without_kept_markup)?;
    let lost = lost_on_reading(original).unwrap_or_default();
    best.missing = best.missing.saturating_add(lost);
    best.signatures = signatures_in(original).saturating_sub(signatures_in(&best.bytes));
    Some(best)
}

fn least_missing(kept: Option<Written>, plain: impl FnOnce() -> Option<Written>) -> Option<Written> {
    match kept {
        Some(whole) if whole.missing == 0 => Some(whole),
        _ => kept
            .into_iter()
            .chain(plain())
            .min_by_key(|written| written.missing),
    }
}

fn with_kept_markup(document: &Document, original: &[u8]) -> Option<Vec<u8>> {
    let mut shared = wordcraft_docx::to_shared_model(document).ok()?;
    shared.kept = craft_odf::text::import(original).ok()?.kept;
    for revision in &mut shared.revisions {
        if let Some(utc) = &revision.date_utc {
            revision.date.clone_from(utc);
        }
    }
    craft_odf::text::export(&shared).ok()
}

fn lost_on_reading(original: &[u8]) -> Option<usize> {
    let untouched = with_kept_markup(&open_bytes(NAME, original).ok()?, original)?;
    let (before, after) = (Markup::of(original)?, Markup::of(&untouched)?);
    Some(after.missing_from(&before))
}

fn signatures_in(odt: &[u8]) -> usize {
    let Ok(mut package) = Package::open(odt, &Limits::default()) else {
        return 0;
    };
    let is_signed = |name: &&str| name.starts_with("META-INF/") && name.contains("signatures");
    let parts: Vec<String> = package.names().filter(is_signed).map(str::to_owned).collect();
    let mut count = |part: &String| {
        let mut signatures = 0_usize;
        let Some(bytes) = package.read(part).ok().flatten() else {
            return 1;
        };
        let whole = each_element(&bytes, |name| {
            if name.rsplit(':').next() == Some("Signature") {
                signatures = signatures.saturating_add(1);
            }
        });
        if whole {
            signatures
        } else {
            signatures.max(1)
        }
    };
    parts.iter().map(&mut count).sum()
}

fn each_element(part: &[u8], mut found: impl FnMut(&str)) -> bool {
    let names = Canonical::new(NAMESPACES);
    let options = craft_xml::Options::canonical(&names).with_limits(ENGINE_READS_ANY_SIZE);
    let utf8 = craft_xml::to_utf8(part);
    let mut events = options.events(&utf8);
    loop {
        match events.next() {
            Ok(Some(Event::Start { name, .. })) => found(&name),
            Ok(Some(_)) => {}
            Ok(None) => return true,
            Err(_) => return false,
        }
    }
}

#[derive(Default)]
struct Markup {
    elements: [usize; ELEMENTS.len()],
    broken_parts: usize,
}

impl Markup {
    fn of(odt: &[u8]) -> Option<Self> {
        let mut package = Package::open(odt, &Limits::default()).ok()?;
        let mut markup = Self::default();
        for part in PARTS {
            markup.add(&package.read(part).ok()?.unwrap_or_default());
        }
        Some(markup)
    }

    fn add(&mut self, part: &[u8]) {
        let whole = each_element(part, |name| {
            let mut counts = ELEMENTS.iter().zip(&mut self.elements);
            if let Some((_, count)) = counts.find(|(element, _)| **element == name) {
                *count = count.saturating_add(1);
            }
        });
        self.broken_parts = self.broken_parts.saturating_add(usize::from(!whole));
    }

    fn missing_from(&self, wanted: &Self) -> usize {
        let elements = wanted.elements.iter().zip(self.elements);
        let missing: usize = elements.map(|(had, has)| had.saturating_sub(has)).sum();
        missing.saturating_add(wanted.broken_parts)
    }
}

#[derive(Default)]
struct Contents {
    words: String,
    things: BTreeMap<String, usize>,
    parts: BTreeSet<u32>,
}

impl Contents {
    fn of(document: &Document) -> Self {
        let mut contents = Self::default();
        contents.add_blocks(document, &document.body);
        let sections = paragraphs(&document.body).filter_map(|paragraph| paragraph.section.as_deref());
        let bands: BTreeSet<u32> = sections
            .chain([&document.last_section])
            .flat_map(bands_of)
            .collect();
        for band in bands {
            contents.add_part(document, band);
        }
        contents
    }

    fn add_blocks(&mut self, document: &Document, blocks: &Blocks) {
        for paragraph in paragraphs(blocks) {
            self.words
                .extend(paragraph.text.chars().filter(|c| is_letter(*c)));
            for object in &paragraph.objects {
                self.add_object(document, object);
            }
        }
    }

    fn add_object(&mut self, document: &Document, object: &InlineObject) {
        if object.is_drawing() {
            self.add("drawing".to_owned());
        }
        match object {
            InlineObject::Equation { .. } => self.add("equation".to_owned()),
            InlineObject::Shape { story: Some(id), .. } | InlineObject::NoteRef { id, .. } => {
                self.add_part(document, *id);
            }
            InlineObject::CommentStart { id } => {
                if let Some(comment) = document.comments.get(id) {
                    self.add_part(document, comment.part);
                }
            }
            InlineObject::Group { children, .. } => {
                for child in children {
                    self.add_object(document, &child.obj);
                }
            }
            _ => {}
        }
    }

    fn add_part(&mut self, document: &Document, id: u32) {
        let Some(part) = document.parts.get(&id) else {
            return;
        };
        if self.parts.insert(id) {
            let outside = std::mem::take(&mut self.words);
            self.add_blocks(document, &part.blocks);
            let inside = std::mem::replace(&mut self.words, outside);
            if !inside.is_empty() {
                self.add(format!("text {inside}"));
            }
        }
    }

    fn add(&mut self, thing: String) {
        let count = self.things.entry(thing).or_default();
        *count = count.saturating_add(1);
    }

    fn missing_from(&self, wanted: &Self) -> Option<usize> {
        let missing = |(thing, count): (&String, &usize)| {
            count.saturating_sub(self.things.get(thing).copied().unwrap_or_default())
        };
        (self.words == wanted.words).then(|| wanted.things.iter().map(missing).sum())
    }
}

fn paragraphs(blocks: &Blocks) -> impl Iterator<Item = &Paragraph> {
    blocks.iter().flat_map(|block| paragraphs_in(block))
}

fn paragraphs_in(block: &Block) -> Box<dyn Iterator<Item = &Paragraph> + '_> {
    match block {
        Block::Para(paragraph) => Box::new(std::iter::once(paragraph)),
        Block::Table(table) => {
            let cells = table.rows.iter().flat_map(|row| &row.cells);
            Box::new(cells.flat_map(|cell| paragraphs(&cell.blocks)))
        }
    }
}

fn bands_of(section: &SectionProps) -> impl Iterator<Item = u32> {
    [section.headers, section.footers]
        .into_iter()
        .flat_map(|set| [set.default, set.first, set.even])
        .flatten()
}

fn is_letter(c: char) -> bool {
    c != OBJECT && !c.is_whitespace()
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_odf::PackageWriter;
    use serde_json::{json, Value};
    use wordcraft_engine::Session;

    const NOTES: &[u8] = include_bytes!("../../../tests/documents/notes.odt");
    const FIGURES: &[u8] = include_bytes!("../../../tests/documents/figures.odt");
    const CHANGES: &[u8] = include_bytes!("../../../tests/documents/changes.odt");
    const KEPT: [&str; 3] = [
        "text:section ",
        "text:name=\"Harvest\"",
        "text-underline-color=\"#c00000\"",
    ];

    fn edited(original: &[u8], steps: &[(&str, Value)]) -> Session {
        let mut session = Session::new(open_bytes(NAME, original).unwrap());
        for (command, input) in steps {
            session.run_ime(command, input).unwrap();
        }
        session
    }

    fn content(odt: &[u8]) -> String {
        let mut package = Package::open(odt, &Limits::default()).unwrap();
        String::from_utf8(package.read("content.xml").unwrap().unwrap()).unwrap()
    }

    #[test]
    fn markup_the_engine_does_not_know_survives_an_edit() {
        let session = edited(NOTES, &[("text.insert", json!({"text": "Our "}))]);
        let written = save(&session.doc, NOTES).unwrap();
        assert_eq!(written.missing, 0);
        let written = content(&written.bytes);
        assert!(written.contains("Our "), "{written}");
        for part in KEPT {
            assert!(content(NOTES).contains(part) && written.contains(part), "{part}");
        }
    }

    #[test]
    fn a_save_without_a_usable_original_still_holds_the_words() {
        let document = open_bytes(NAME, NOTES).unwrap();
        let written = save(&document, b"no longer there").unwrap();
        assert_eq!(written.missing, 1);
        let again = open_bytes(NAME, &written.bytes).unwrap();
        assert_eq!(
            Contents::of(&again).missing_from(&Contents::of(&document)),
            Some(0)
        );
    }

    #[test]
    fn everything_in_the_text_is_counted() {
        let contents = Contents::of(&open_bytes(NAME, FIGURES).unwrap());
        let count = |thing: &str| contents.things.get(thing).copied().unwrap_or_default();
        assert_eq!(count("drawing"), 2, "{:?}", contents.things);
        for text in ["Weighedindry", "Oldhive", "Orchardhives", "Askfor"] {
            assert_eq!(count(&format!("text {text}")), 1, "{:?}", contents.things);
        }
    }

    #[test]
    fn a_time_that_moves_on_does_not_stop_the_save() {
        let mut later = open_bytes(NAME, FIGURES).unwrap();
        let changed = later.body.iter_mut().any(|block| {
            let Block::Para(paragraph) = std::sync::Arc::make_mut(block) else {
                return false;
            };
            paragraph.objects.iter_mut().any(|object| match object {
                InlineObject::Field { result, .. } => {
                    *result = "00:00:01".to_owned();
                    true
                }
                _ => false,
            })
        });
        assert!(changed);
        assert_eq!(save(&later, FIGURES).unwrap().missing, 0);
    }

    #[test]
    fn a_picture_or_note_lost_with_a_tracked_deletion_is_reported() {
        let steps = [
            ("select.all", json!({})),
            ("review.trackChanges", json!({"value": true})),
            ("text.delete", json!({})),
        ];
        let written = save(&edited(FIGURES, &steps).doc, FIGURES).unwrap();
        assert!(written.missing > 0);
    }

    #[test]
    fn the_original_markup_wins_unless_the_plain_save_loses_less() {
        let written = |missing| {
            Some(Written {
                bytes: Vec::new(),
                missing,
                signatures: 0,
            })
        };
        assert_eq!(least_missing(written(0), || panic!("not needed")), written(0));
        assert_eq!(least_missing(written(6), || written(1)), written(1));
        assert_eq!(least_missing(written(1), || written(6)), written(1));
        assert_eq!(least_missing(written(6), || None), written(6));
        assert_eq!(least_missing(None, || written(6)), written(6));
        assert_eq!(least_missing(None, || None), None);
    }

    fn signed(part: &str) -> Vec<u8> {
        let mut original = Package::open(NOTES, &Limits::default()).unwrap();
        let mut package = PackageWriter::new("application/vnd.oasis.opendocument.text");
        for name in ["content.xml", "styles.xml", "meta.xml"] {
            package.file(name, "text/xml", &original.read(name).unwrap().unwrap());
        }
        package.file("META-INF/documentsignatures.xml", "text/xml", part.as_bytes());
        package.finish().unwrap()
    }

    #[test]
    fn lost_signatures_are_counted_one_by_one() {
        let sign = "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><SignedInfo/></Signature>";
        let part = |signs: &str| {
            let space = "urn:oasis:names:tc:opendocument:xmlns:digitalsignature:1.0";
            format!("<document-signatures xmlns=\"{space}\">{signs}</document-signatures>")
        };
        for (part, count) in [
            (part(""), 0),
            (part(sign), 1),
            (part(&sign.repeat(2)), 2),
            ("no signature to be read <".to_owned(), 1),
        ] {
            let original = signed(&part);
            let session = edited(&original, &[("text.insert", json!({"text": "Our "}))]);
            let written = save(&session.doc, &original).unwrap();
            assert_eq!((written.missing, written.signatures), (0, count), "{part}");
        }
    }

    #[test]
    fn a_signature_that_can_not_be_unpacked_counts_as_one() {
        let mut original = signed(&"no signature ".repeat(20));
        assert_eq!(signatures_in(&original), 0);
        let name = b"META-INF/documentsignatures.xml";
        let entry = original.windows(name.len()).position(|part| part == name);
        original[entry.unwrap() + name.len()] = 0xff;
        assert_eq!(signatures_in(&original), 1);
    }

    #[test]
    fn losses_are_named_only_where_there_are_any() {
        let losses = |missing, signatures| {
            let bytes = Vec::new();
            let written = Written {
                bytes,
                missing,
                signatures,
            };
            written.losses()
        };
        assert_eq!(losses(0, 0), []);
        assert_eq!(losses(0, 2), [Loss::new("signatures", 2)]);
        assert_eq!(losses(3, 1), [Loss::new("parts", 3), Loss::new("signatures", 1)]);
    }

    fn rewritten(odt: &[u8], from: &str, to: &str) -> Vec<u8> {
        let content = content(odt);
        assert!(content.contains(from), "{from}");
        let mut original = Package::open(odt, &Limits::default()).unwrap();
        let mut package = PackageWriter::new("application/vnd.oasis.opendocument.text");
        package.file("content.xml", "text/xml", content.replace(from, to).as_bytes());
        for part in ["styles.xml", "meta.xml"] {
            package.file(part, "text/xml", &original.read(part).unwrap().unwrap());
        }
        package.finish().unwrap()
    }

    #[test]
    fn a_lost_comment_is_reported_however_its_tag_is_written() {
        let tag = "<office:annotation loext:resolved=\"false\">";
        for written_as in [
            tag,
            "<office:annotation>",
            "<office:annotation\nloext:resolved=\"false\">",
        ] {
            let original = rewritten(CHANGES, tag, written_as);
            let written = save(&open_bytes(NAME, &original).unwrap(), &original).unwrap();
            assert!(!content(&written.bytes).contains("Sell it"), "{written_as}");
            assert_eq!(written.missing, 1, "{written_as}");
        }
    }

    #[test]
    fn elements_are_counted_by_namespace() {
        let tag = "<office:annotation loext:resolved=\"false\">";
        let markup = |odt: &[u8]| Markup::of(odt).unwrap().elements[0];
        let space = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
        let renamed = rewritten(CHANGES, tag, &format!("<o:annotation xmlns:o=\"{space}\">"));
        let stranger = rewritten(CHANGES, tag, "<o:annotation xmlns:o=\"urn:other\">");
        assert_eq!((markup(CHANGES), markup(&renamed), markup(&stranger)), (1, 1, 0));
    }

    #[test]
    fn the_rest_of_a_broken_part_is_reported() {
        let end = "</office:text>";
        let original = rewritten(NOTES, end, &format!("<text:p>Lost</text:p><!-- {end}"));
        let whole = save(&open_bytes(NAME, NOTES).unwrap(), NOTES).unwrap();
        let broken = save(&open_bytes(NAME, &original).unwrap(), &original).unwrap();
        assert_eq!((whole.missing, broken.missing), (0, 1));
    }

    #[test]
    fn a_tracked_change_keeps_its_date() {
        let session = edited(CHANGES, &[("text.insert", json!({"text": "Our "}))]);
        let changed = "<dc:date>2026-05-01T10:00:00</dc:date></office:change-info>";
        let written = content(&save(&session.doc, CHANGES).unwrap().bytes);
        assert!(content(CHANGES).contains(changed));
        assert!(written.contains(changed), "{written}");
    }

    #[test]
    fn a_change_made_here_is_dated_as_the_engine_dates_it() {
        let steps = [
            ("review.trackChanges", json!({"value": true})),
            ("text.insert", json!({"text": "Our "})),
        ];
        let mut document = edited(NOTES, &steps).doc;
        document.revisions[0].date_utc = Some("2026-05-01T08:00:00Z".to_owned());
        let dated = "<dc:date>2026-05-01T08:00:00Z</dc:date></office:change-info>";
        assert!(content(&save_bytes(NAME, &document).unwrap()).contains(dated));
        assert!(content(&save(&document, NOTES).unwrap().bytes).contains(dated));
    }

    #[test]
    fn missing_things_are_counted_and_other_words_never_pass() {
        let contents = |words: &str, things: &[(&str, usize)]| Contents {
            words: words.to_owned(),
            things: things
                .iter()
                .map(|(thing, count)| ((*thing).to_owned(), *count))
                .collect(),
            parts: BTreeSet::new(),
        };
        let wanted = contents("bees", &[("drawing", 3), ("text note", 1)]);
        let missing = |words, things: &[(&str, usize)]| contents(words, things).missing_from(&wanted);
        assert_eq!(missing("bees", &[("drawing", 3), ("text note", 1)]), Some(0));
        assert_eq!(missing("bees", &[("drawing", 5), ("text note", 1)]), Some(0));
        assert_eq!(missing("bees", &[("drawing", 1)]), Some(3));
        assert_eq!(missing("bee", &[("drawing", 3), ("text note", 1)]), None);
    }
}
