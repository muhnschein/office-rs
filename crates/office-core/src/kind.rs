// SPDX-License-Identifier: LGPL-2.1-or-later

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentKind {
    Text,
    Sheet,
    Slides,
}

impl DocumentKind {
    pub const ALL: [Self; 3] = [Self::Text, Self::Sheet, Self::Slides];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Sheet => "sheet",
            Self::Slides => "slides",
        }
    }

    #[must_use]
    pub fn of_new_files(self) -> Format {
        match self {
            Self::Text => Format::Docx,
            Self::Sheet => Format::Xlsx,
            Self::Slides => Format::Pptx,
        }
    }

    pub fn of_file_name(name: &str) -> Option<Self> {
        Format::of_file_name(name).map(Format::kind)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Docx,
    Odt,
    Doc,
    Rtf,
    Txt,
    Xlsx,
    Ods,
    Xls,
    Csv,
    Pptx,
    Ppt,
}

impl Format {
    pub const ALL: [Self; 11] = [
        Self::Docx,
        Self::Odt,
        Self::Doc,
        Self::Rtf,
        Self::Txt,
        Self::Xlsx,
        Self::Ods,
        Self::Xls,
        Self::Csv,
        Self::Pptx,
        Self::Ppt,
    ];

    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Docx => "docx",
            Self::Odt => "odt",
            Self::Doc => "doc",
            Self::Rtf => "rtf",
            Self::Txt => "txt",
            Self::Xlsx => "xlsx",
            Self::Ods => "ods",
            Self::Xls => "xls",
            Self::Csv => "csv",
            Self::Pptx => "pptx",
            Self::Ppt => "ppt",
        }
    }

    #[must_use]
    pub fn kind(self) -> DocumentKind {
        match self {
            Self::Docx | Self::Odt | Self::Doc | Self::Rtf | Self::Txt => DocumentKind::Text,
            Self::Xlsx | Self::Ods | Self::Xls | Self::Csv => DocumentKind::Sheet,
            Self::Pptx | Self::Ppt => DocumentKind::Slides,
        }
    }

    #[must_use]
    pub fn saved_as(self) -> Option<Self> {
        match self {
            Self::Docx | Self::Doc | Self::Rtf | Self::Txt => Some(Self::Docx),
            Self::Odt => Some(Self::Odt),
            Self::Xlsx | Self::Xls | Self::Csv => Some(Self::Xlsx),
            Self::Pptx | Self::Ppt => Some(Self::Pptx),
            Self::Ods => None,
        }
    }

    #[must_use]
    pub fn of_file_name(name: &str) -> Option<Self> {
        let extension = extension_of(name)?;
        Self::ALL
            .into_iter()
            .find(|format| format.extension().eq_ignore_ascii_case(extension))
    }
}

const NOT_YET: [&str; 1] = ["odp"];

pub fn known_extensions() -> impl Iterator<Item = &'static str> {
    Format::ALL.into_iter().map(Format::extension).chain(NOT_YET)
}

#[must_use]
pub fn is_not_yet_readable(name: &str) -> bool {
    extension_of(name).is_some_and(|own| NOT_YET.iter().any(|known| known.eq_ignore_ascii_case(own)))
}

fn extension_of(name: &str) -> Option<&str> {
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty()).then_some(extension)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_format_is_found_by_its_extension_in_any_case() {
        for format in Format::ALL {
            let name = format!("Budget v2.{}", format.extension());
            assert_eq!(Format::of_file_name(&name), Some(format));
            assert_eq!(Format::of_file_name(&name.to_uppercase()), Some(format));
        }
    }

    #[test]
    fn each_kind_opens_these_files() {
        for (kind, extensions) in [
            (DocumentKind::Text, "docx odt doc rtf txt"),
            (DocumentKind::Sheet, "xlsx ods xls csv"),
            (DocumentKind::Slides, "pptx ppt"),
        ] {
            for extension in extensions.split(' ') {
                let name = format!("a.{extension}");
                assert_eq!(DocumentKind::of_file_name(&name), Some(kind), "{name}");
            }
        }
    }

    #[test]
    fn a_new_file_is_of_its_kind_and_can_be_saved_as_itself() {
        for kind in DocumentKind::ALL {
            let format = kind.of_new_files();
            assert_eq!((format.kind(), format.saved_as()), (kind, Some(format)));
        }
    }

    #[test]
    fn other_names_have_no_kind() {
        for name in ["", "docx", ".docx", "letter.pdf", "letter.docx.zip", "letter."] {
            assert_eq!(DocumentKind::of_file_name(name), None, "{name:?}");
        }
    }

    #[test]
    fn only_formats_the_engines_write_well_are_saved_as_themselves() {
        let as_themselves = Format::ALL.into_iter().filter(|f| f.saved_as() == Some(*f));
        assert_eq!(
            as_themselves.collect::<Vec<_>>(),
            [Format::Docx, Format::Odt, Format::Xlsx, Format::Pptx]
        );
    }

    #[test]
    fn a_save_keeps_the_kind_and_never_turns_values_alone_into_a_file() {
        for format in Format::ALL {
            match format.saved_as() {
                Some(saved) => assert_eq!(saved.kind(), format.kind(), "{format:?}"),
                None => assert_eq!(format, Format::Ods),
            }
        }
    }

    #[test]
    fn every_known_extension_opens_or_says_not_yet() {
        let known: Vec<_> = known_extensions().collect();
        assert_eq!(known.len(), Format::ALL.len() + NOT_YET.len());
        for extension in known {
            let name = format!("a.{extension}");
            assert!(
                Format::of_file_name(&name).is_some() != is_not_yet_readable(&name),
                "{name}"
            );
        }
    }

    #[test]
    fn presentations_from_libreoffice_are_known_but_not_yet_readable() {
        assert!(is_not_yet_readable("talk.odp"));
        assert!(is_not_yet_readable("Talk.ODP"));
        for name in ["odp", ".odp", "talk.odt", "talk.key", "talk"] {
            assert!(!is_not_yet_readable(name), "{name}");
        }
    }

    fn mime_type(format: Format) -> &'static str {
        match format {
            Format::Docx => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Format::Odt => "application/vnd.oasis.opendocument.text",
            Format::Doc => "application/msword",
            Format::Rtf => "application/rtf",
            Format::Txt => "text/plain",
            Format::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Format::Ods => "application/vnd.oasis.opendocument.spreadsheet",
            Format::Xls => "application/vnd.ms-excel",
            Format::Csv => "text/csv",
            Format::Pptx => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            Format::Ppt => "application/vnd.ms-powerpoint",
        }
    }

    #[test]
    fn other_apps_offer_alcedo_for_exactly_the_files_it_opens() {
        let types: String = Format::ALL
            .map(|format| format!("{};", mime_type(format)))
            .concat();
        let desktop = include_str!("../../../harbour-alcedo.desktop");
        for key in ["MimeType=", "Capabilities="] {
            let offered = desktop.lines().find_map(|line| line.strip_prefix(key));
            assert_eq!(offered, Some(types.as_str()), "{key}");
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
