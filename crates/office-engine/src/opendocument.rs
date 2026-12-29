// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::BTreeMap;
use wordcraft_engine::doc::{Document, StoryRef};
use wordcraft_engine::io::{open_bytes, save_bytes};

const NAME: &str = "document.odt";
const OBJECT: char = '\u{FFFC}';

pub fn save(document: &Document, original: &[u8]) -> Option<Vec<u8>> {
    let wanted = Words::of(document);
    let checked = |bytes: Vec<u8>| {
        let missing = Words::of(&open_bytes(NAME, &bytes).ok()?).missing_from(&wanted)?;
        Some((missing, bytes))
    };
    let kept = with_kept_markup(document, original).and_then(checked);
    match kept {
        Some((0, bytes)) => Some(bytes),
        _ => {
            let plain = save_bytes(NAME, document).ok().and_then(checked);
            let best = kept.into_iter().chain(plain).min_by_key(|(missing, _)| *missing);
            best.map(|(_, bytes)| bytes)
        }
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

struct Words {
    body: String,
    objects: usize,
    parts: BTreeMap<String, usize>,
}

impl Words {
    fn of(document: &Document) -> Words {
        let body = document.plain_text(StoryRef::Body);
        let mut parts = BTreeMap::new();
        for part in document.parts.keys() {
            let text = letters(&document.plain_text(StoryRef::Part(*part)));
            *parts.entry(text).or_default() += 1;
        }
        parts.remove("");
        Words {
            objects: body.matches(OBJECT).count(),
            body: letters(&body),
            parts,
        }
    }

    fn missing_from(&self, wanted: &Words) -> Option<usize> {
        let part = |(text, count): (&String, &usize)| {
            count.saturating_sub(self.parts.get(text).copied().unwrap_or_default())
        };
        let parts: usize = wanted.parts.iter().map(part).sum();
        (self.body == wanted.body).then(|| parts + wanted.objects.saturating_sub(self.objects))
    }
}

fn letters(text: &str) -> String {
    text.chars()
        .filter(|c| *c != OBJECT && !c.is_whitespace())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft_odf::{Limits, Package};
    use serde_json::json;
    use wordcraft_engine::Session;

    const NOTES: &[u8] = include_bytes!("../../../tests/documents/notes.odt");
    const KEPT: [&str; 3] = ["text:section", "text:name=\"Harvest\"", "office:annotation"];

    fn content(odt: &[u8]) -> String {
        let mut package = Package::open(odt, &Limits::default()).unwrap();
        String::from_utf8(package.read("content.xml").unwrap().unwrap()).unwrap()
    }

    #[test]
    fn markup_the_engine_does_not_know_survives_an_edit() {
        let mut session = Session::new(open_bytes(NAME, NOTES).unwrap());
        session.run_ime("text.insert", &json!({"text": "Our "})).unwrap();
        let written = content(&save(&session.doc, NOTES).unwrap());
        assert!(written.contains("Our "), "{written}");
        for part in KEPT {
            assert!(content(NOTES).contains(part) && written.contains(part), "{part}");
        }
    }

    #[test]
    fn a_save_without_a_usable_original_still_holds_the_words() {
        let document = open_bytes(NAME, NOTES).unwrap();
        let written = save(&document, b"no longer there").unwrap();
        let again = open_bytes(NAME, &written).unwrap();
        assert_eq!(Words::of(&again).missing_from(&Words::of(&document)), Some(0));
    }

    #[test]
    fn missing_things_are_counted_and_other_words_never_pass() {
        let words = |body: &str, objects, parts: &[(&str, usize)]| Words {
            body: body.to_owned(),
            objects,
            parts: parts
                .iter()
                .map(|(text, count)| ((*text).to_owned(), *count))
                .collect(),
        };
        let wanted = words("bees", 3, &[("header", 2), ("note", 1)]);
        assert_eq!(wanted.missing_from(&wanted), Some(0));
        assert_eq!(
            words("bees", 9, &[("header", 5), ("note", 1)]).missing_from(&wanted),
            Some(0)
        );
        assert_eq!(words("bees", 1, &[("header", 1)]).missing_from(&wanted), Some(4));
        assert_eq!(
            words("bee", 3, &[("header", 2), ("note", 1)]).missing_from(&wanted),
            None
        );
    }
}
