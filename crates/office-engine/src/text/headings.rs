// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::text::words::Words;
use std::collections::HashMap;
use wordcraft_engine::doc::numbering::{Counters, LevelSuffix, NumberingIndex};
use wordcraft_engine::doc::props::NumRef;
use wordcraft_engine::doc::section::NumFormat;
use wordcraft_engine::doc::{Document, ParaProps, Paragraph, Path, StoryRef};

const LONGEST: usize = 200;
const LONGEST_READ: usize = 2000;

pub struct Heading {
    pub path: Path,
    pub level: u8,
    pub text: String,
}

#[derive(Clone, Default)]
struct Styled {
    level: Option<u8>,
    numbering: Option<NumRef>,
    is_contents: bool,
}

pub fn headings(document: &Document) -> Vec<Heading> {
    let mut counters = Counters::default();
    let lists = NumberingIndex::new(&document.numbering);
    let mut styles: HashMap<Option<&str>, Styled> = HashMap::new();
    let mut found = Vec::new();
    let mut section_ended = false;
    for path in document.para_paths(StoryRef::Body) {
        let Some(paragraph) = document.para(StoryRef::Body, &path) else {
            continue;
        };
        if section_ended {
            counters.section_break(&document.numbering);
        }
        section_ended = paragraph.section.is_some();
        let props = &paragraph.props;
        let style = styles
            .entry(props.style.as_deref())
            .or_insert_with(|| styled(document, props));
        let number = props
            .numbering
            .or(style.numbering)
            .filter(|list| list.num != 0)
            .and_then(|list| counters.next_label_indexed(&lists, list.num, list.level))
            .filter(|(_, level)| !matches!(level.format, NumFormat::Bullet | NumFormat::None));
        let level = props
            .outline_level
            .map_or(style.level, |level| (level < 9).then_some(level));
        let (Some(level), false) = (level, style.is_contents) else {
            continue;
        };
        let words = words(document, paragraph);
        if words.is_empty() {
            continue;
        }
        let text = match number {
            Some((label, by)) if by.suffix == LevelSuffix::Nothing => format!("{label}{words}"),
            Some((label, _)) if !label.is_empty() => format!("{label} {words}"),
            _ => words,
        };
        found.push(Heading { path, level, text });
    }
    found
}

fn styled(document: &Document, props: &ParaProps) -> Styled {
    let plain = ParaProps {
        style: props.style.clone(),
        ..ParaProps::default()
    };
    let shown = document.styles.resolve_para(&plain);
    Styled {
        level: shown.outline_level,
        numbering: shown.numbering,
        is_contents: shown.style.starts_with("TOC"),
    }
}

fn words(document: &Document, paragraph: &Paragraph) -> String {
    let text = Words::of(document, paragraph).between(&(0..paragraph.text.len()), LONGEST_READ);
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(LONGEST).collect()
}
