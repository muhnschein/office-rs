// SPDX-License-Identifier: LGPL-2.1-or-later

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentKind {
    Text,
    Sheet,
    Slides,
}

impl DocumentKind {
    pub const ALL: [DocumentKind; 3] = [DocumentKind::Text, DocumentKind::Sheet, DocumentKind::Slides];

    pub fn name(self) -> &'static str {
        match self {
            DocumentKind::Text => "text",
            DocumentKind::Sheet => "sheet",
            DocumentKind::Slides => "slides",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            DocumentKind::Text => "docx",
            DocumentKind::Sheet => "xlsx",
            DocumentKind::Slides => "pptx",
        }
    }

    pub fn of_file_name(name: &str) -> Option<DocumentKind> {
        let (stem, extension) = name.rsplit_once('.')?;
        if stem.is_empty() {
            return None;
        }
        DocumentKind::ALL
            .into_iter()
            .find(|kind| kind.extension().eq_ignore_ascii_case(extension))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_found_by_its_extension_in_any_case() {
        assert_eq!(
            DocumentKind::of_file_name("letter.docx"),
            Some(DocumentKind::Text)
        );
        assert_eq!(
            DocumentKind::of_file_name("Budget 2026.XLSX"),
            Some(DocumentKind::Sheet)
        );
        assert_eq!(
            DocumentKind::of_file_name("talk.v2.pptx"),
            Some(DocumentKind::Slides)
        );
    }

    #[test]
    fn other_names_have_no_kind() {
        for name in ["", "docx", ".docx", "letter.doc", "letter.docx.zip", "letter."] {
            assert_eq!(DocumentKind::of_file_name(name), None, "{name:?}");
        }
    }

    #[test]
    fn names_shown_to_qml_stay_the_same() {
        assert_eq!(
            DocumentKind::ALL.map(DocumentKind::name),
            ["text", "sheet", "slides"]
        );
    }
}
