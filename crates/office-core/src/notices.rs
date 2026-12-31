// SPDX-License-Identifier: LGPL-2.1-or-later

const WRAPPED_FROM: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub version: String,
    pub licence: String,
    pub source: String,
    texts: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    pub parts: Vec<Part>,
    texts: Vec<String>,
}

impl Notices {
    #[must_use]
    pub fn read(printed: &str) -> Self {
        let (parts, mut rest) = printed.split_once("== Text 1\n").unwrap_or((printed, ""));
        let mut texts = Vec::new();
        while !rest.is_empty() {
            let next = format!("\n== Text {}\n", texts.len().saturating_add(2));
            let (text, after) = rest.split_once(&next).unwrap_or((rest, ""));
            texts.push(text.trim().to_owned());
            rest = after;
        }
        Self {
            parts: parts.split("\n\n").filter_map(part).collect(),
            texts,
        }
    }

    #[must_use]
    pub fn paragraphs(&self, part: usize) -> Vec<String> {
        self.parts
            .get(part)
            .into_iter()
            .flat_map(|part| &part.texts)
            .filter_map(|number| self.texts.get(number.checked_sub(1)?))
            .flat_map(|text| paragraphs(text))
            .collect()
    }
}

fn part(printed: &str) -> Option<Part> {
    let mut lines = printed.trim().lines();
    let (name, version) = lines.next()?.strip_prefix("== ")?.rsplit_once(' ')?;
    let mut part = Part {
        name: name.to_owned(),
        version: version.to_owned(),
        ..Part::default()
    };
    for line in lines {
        match line.split_once(": ") {
            Some(("Licence", licence)) => licence.clone_into(&mut part.licence),
            Some(("Source", source)) if source.starts_with("http") => {
                source.clone_into(&mut part.source);
            }
            Some(("Texts", numbers)) => {
                part.texts = numbers.split(", ").filter_map(|n| n.parse().ok()).collect();
            }
            _ => {}
        }
    }
    Some(part)
}

fn paragraphs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut paragraph = String::new();
    let mut wrapped = false;
    for line in text.lines() {
        let words = unboxed(line.trim());
        if words.is_empty() {
            found.push(std::mem::take(&mut paragraph));
            continue;
        }
        if !paragraph.is_empty() {
            let flows = wrapped && !starts_anew(words);
            paragraph.push(if flows { ' ' } else { '\n' });
        }
        paragraph.push_str(words);
        wrapped = words.chars().count() >= WRAPPED_FROM;
    }
    found.push(paragraph);
    found.retain(|paragraph| !paragraph.is_empty());
    found
}

fn unboxed(line: &str) -> &str {
    if line.starts_with('*') && line.ends_with('*') {
        line.trim_matches('*').trim()
    } else {
        line
    }
}

fn starts_anew(line: &str) -> bool {
    line.starts_with("Copyright") || line.starts_with(['*', '-', '='])
}

#[cfg(test)]
mod tests {
    use super::*;

    const PRINTED: &str = "\
== atom 1.2.0
Licence: MIT OR Apache-2.0
Source: https://example.org/atom
Authors: A. Person
Texts: 2, 1

== Rust standard library 1.95.0
Licence: MIT
Source: None
Authors: The Rust Project Developers
Texts: 2

== Text 1

First text.

== Not a heading

== Text 2

Second text.
";

    #[test]
    fn a_part_has_its_name_version_licence_and_source() {
        let notices = Notices::read(PRINTED);
        assert_eq!(notices.parts.len(), 2);
        let atom = &notices.parts[0];
        assert_eq!(
            [&atom.name, &atom.version, &atom.licence, &atom.source],
            ["atom", "1.2.0", "MIT OR Apache-2.0", "https://example.org/atom"]
        );
        assert_eq!(notices.parts[1].name, "Rust standard library");
        assert_eq!(notices.parts[1].version, "1.95.0");
    }

    #[test]
    fn only_a_web_address_is_a_source() {
        assert_eq!(Notices::read(PRINTED).parts[1].source, "");
        let printed = PRINTED.replace("https://", "http://");
        assert_eq!(Notices::read(&printed).parts[0].source, "http://example.org/atom");
    }

    #[test]
    fn a_part_shows_all_its_texts_in_its_own_order() {
        let notices = Notices::read(PRINTED);
        assert_eq!(
            notices.paragraphs(0),
            ["Second text.", "First text.", "== Not a heading"]
        );
        assert_eq!(notices.paragraphs(1), ["Second text."]);
        assert_eq!(notices.paragraphs(2), [""; 0]);
    }

    #[test]
    fn a_number_without_a_text_is_left_out() {
        let printed = PRINTED.replace("Texts: 2, 1", "Texts: 0, 1, 9");
        assert_eq!(
            Notices::read(&printed).paragraphs(0),
            ["First text.", "== Not a heading"]
        );
    }

    #[test]
    fn nothing_printed_means_no_parts() {
        assert_eq!(Notices::read(""), Notices::default());
        assert_eq!(Notices::read("no heading\n").parts, []);
    }

    #[test]
    fn lines_wrapped_by_the_author_flow_again() {
        let text = "MIT License\nCopyright (c) 2024 Someone\n\n\
                    Permission is hereby granted, free of charge, to any\n   person obtaining a copy.\n\n\n\
                    The end.";
        assert_eq!(
            paragraphs(text),
            [
                "MIT License\nCopyright (c) 2024 Someone",
                "Permission is hereby granted, free of charge, to any person obtaining a copy.",
                "The end."
            ]
        );
    }

    #[test]
    fn a_line_counts_as_wrapped_from_fifty_letters() {
        let long = "ä".repeat(50);
        let short = "ä".repeat(49);
        assert_eq!(paragraphs(&format!("{long}\nb")), [format!("{long} b")]);
        assert_eq!(paragraphs(&format!("{short}\nb")), [format!("{short}\nb")]);
    }

    #[test]
    fn copyright_lines_and_list_items_stay_on_their_own_lines() {
        let long = "word ".repeat(12);
        for start in ["Copyright (c) 2018 Someone", "* item", "- item", "====="] {
            assert_eq!(
                paragraphs(&format!("{long}\n{start}")),
                [format!("{}\n{start}", long.trim())]
            );
        }
    }

    #[test]
    fn a_box_of_stars_is_opened() {
        let text = "\
*******************************************************
*                                                     *
*  6. Disclaimer                                      *
*  -------------                                      *
*                                                     *
*  Covered Software is provided under this License on *
*  an \"as is\" basis.                                  *
*                                                     *
*******************************************************";
        assert_eq!(
            paragraphs(text),
            [
                "6. Disclaimer\n-------------",
                "Covered Software is provided under this License on an \"as is\" basis."
            ]
        );
    }
}
