// SPDX-License-Identifier: LGPL-2.1-or-later
use serde_json::Value;
use wordcraft_engine::doc::{Document, PartKind, StoryRef};

const VALUES_ONLY: [&str; 2] = ["ODS data-only import", "XLSB import"];
const OLD_SHEET: [&str; 1] = ["Imported from an Excel 97-2003"];
const SHOWS_LESS: [&str; 6] = [
    "picture",
    "chart",
    "embedded object",
    "grouped shapes",
    "onditional format",
    "sheet \"",
];

const SHOWN: [PartKind; 3] = [PartKind::TextBox, PartKind::Footnote, PartKind::Endnote];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    ValuesOnly,
    OldSheet,
    PartsMissing,
    PartsHidden,
}

impl Note {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::ValuesOnly => "values-only",
            Self::OldSheet => "old-sheet",
            Self::PartsMissing => "parts-missing",
            Self::PartsHidden => "parts-hidden",
        }
    }
}

pub fn on_text(document: &Document) -> Option<Note> {
    let hidden = |(id, part): (&u32, &wordcraft_engine::doc::Part)| {
        !SHOWN.contains(&part.kind) && !document.plain_text(StoryRef::Part(*id)).trim().is_empty()
    };
    if document.missing_pictures.total > 0 {
        Some(Note::PartsMissing)
    } else if !document.comments.is_empty() || document.parts.iter().any(hidden) {
        Some(Note::PartsHidden)
    } else {
        None
    }
}

pub fn on_sheet(told: &Value) -> Option<Note> {
    let warnings: Vec<&str> = told["warnings"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let says = |parts: &[&str]| {
        let mut every = warnings.iter();
        every.any(|warning| parts.iter().any(|part| warning.contains(part)))
    };
    if says(&VALUES_ONLY) {
        Some(Note::ValuesOnly)
    } else if says(&OLD_SHEET) {
        Some(Note::OldSheet)
    } else {
        says(&SHOWS_LESS).then_some(Note::PartsMissing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_note_has_the_name_the_page_asks_for() {
        let page = include_str!("../../../qml/document/FileNote.qml");
        for note in [
            Note::ValuesOnly,
            Note::OldSheet,
            Note::PartsMissing,
            Note::PartsHidden,
        ] {
            assert!(page.contains(&format!("case \"{}\":", note.name())), "{note:?}");
        }
    }

    #[test]
    fn only_a_warning_about_something_not_shown_gives_a_note() {
        let on = |warnings: Value| on_sheet(&json!({ "warnings": warnings }));
        let macros = "macros (VBA project) were kept but not executed";
        assert_eq!(on(json!([])), None);
        assert_eq!(on(json!([macros])), None);
        assert_eq!(on_sheet(&json!({})), None);
        for told in [
            "a linked (not embedded) picture was skipped",
            "chart xl/charts/chart1.xml has no supported plot and was skipped",
            "sheet \"Plan\" could not be read: broken",
        ] {
            assert_eq!(on(json!([macros, told])), Some(Note::PartsMissing), "{told}");
        }
    }
}
