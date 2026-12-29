// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::Format;
use serde_json::Value;
use wordcraft_engine::doc::{Document, PartKind, StoryRef};

const HARMLESS: [&str; 5] = [
    "Imported from an Excel",
    "macros (VBA project) were kept",
    "links to external workbooks were kept",
    "the workbook's Data Model is kept",
    "no styles part",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    ValuesOnly,
    PartsMissing,
    PartsHidden,
}

impl Note {
    pub fn name(self) -> &'static str {
        match self {
            Note::ValuesOnly => "values-only",
            Note::PartsMissing => "parts-missing",
            Note::PartsHidden => "parts-hidden",
        }
    }
}

pub fn on_text(document: &Document) -> Option<Note> {
    let hidden = |(id, part): (&u32, &wordcraft_engine::doc::Part)| {
        matches!(part.kind, PartKind::Header | PartKind::Footer | PartKind::Comment)
            && !document.plain_text(StoryRef::Part(*id)).trim().is_empty()
    };
    if document.missing_pictures.total > 0 {
        Some(Note::PartsMissing)
    } else if !document.comments.is_empty() || document.parts.iter().any(hidden) {
        Some(Note::PartsHidden)
    } else {
        None
    }
}

pub fn on_sheet(format: Format, told: &Value) -> Option<Note> {
    if format == Format::Ods {
        return Some(Note::ValuesOnly);
    }
    let matters = |warning: &str| !HARMLESS.iter().any(|known| warning.starts_with(known));
    told["warnings"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .any(matters)
        .then_some(Note::PartsMissing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_note_has_the_name_the_page_asks_for() {
        let page = include_str!("../../../qml/document/FileNote.qml");
        for note in [Note::ValuesOnly, Note::PartsMissing, Note::PartsHidden] {
            assert!(page.contains(&format!("case \"{}\":", note.name())), "{note:?}");
        }
    }

    #[test]
    fn only_a_warning_about_something_missing_gives_a_note() {
        let old = "Imported from an Excel 97-2003 (.xls) workbook: values were read.";
        let charts = "Charts in .xls files are not imported yet.";
        let on = |warnings: Value| on_sheet(Format::Xls, &json!({ "warnings": warnings }));
        assert_eq!(on(json!([])), None);
        assert_eq!(on(json!([old])), None);
        assert_eq!(on(json!([old, charts])), Some(Note::PartsMissing));
        assert_eq!(on_sheet(Format::Xls, &json!({})), None);
        assert_eq!(on_sheet(Format::Ods, &json!({})), Some(Note::ValuesOnly));
    }
}
