// SPDX-License-Identifier: LGPL-2.1-or-later
use office_core::recent::Spot;
use std::collections::HashSet;
use wordcraft_engine::doc::{Document, StoryRef};
use wordcraft_layout::{layout, LayoutCache, LayoutOptions, Page, Placed};

type Start = (Vec<u32>, usize);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrintedPages {
    starts: Vec<Start>,
}

impl PrintedPages {
    pub(crate) fn of(document: &Document) -> Self {
        let printed = layout(document, &mut LayoutCache::new(), &LayoutOptions::default());
        let mut starts = Vec::with_capacity(printed.pages.len());
        let mut seen = HashSet::new();
        for page in &printed.pages {
            let first = texts(page).filter(|text| seen.insert(text.clone())).min();
            starts.push(first.max(starts.last().cloned()).unwrap_or_default());
        }
        Self { starts }
    }

    #[must_use]
    pub fn count(&self) -> usize {
        self.starts.len()
    }

    #[must_use]
    pub fn page_of(&self, spot: &Spot) -> usize {
        let before = |start: &Start| (&start.0, start.1) <= (&spot.paragraph, spot.letter);
        self.starts.partition_point(before).saturating_sub(1)
    }
}

fn texts(page: &Page) -> impl Iterator<Item = Start> + '_ {
    page.items.iter().filter_map(|item| match item {
        Placed::Lines {
            story: StoryRef::Body,
            path,
            para,
            l0,
            ..
        } => para.lines.get(*l0).map(|line| (path.0.clone(), line.start)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wordcraft_engine::doc::{Block, Table};

    fn long_text() -> Document {
        let paragraph = "The outer jetty was built in 1998. ".repeat(40);
        Document::from_text(&vec![paragraph; 30].join("\n"))
    }

    fn at(paragraph: u32, letter: usize) -> Spot {
        Spot {
            paragraph: vec![paragraph],
            letter,
            ..Spot::default()
        }
    }

    #[test]
    fn every_page_is_reached_in_order() {
        let pages = PrintedPages::of(&long_text());
        assert!(pages.count() > 3, "{}", pages.count());
        let found: Vec<usize> = (0..30)
            .flat_map(|paragraph| (0..1400).step_by(100).map(move |letter| at(paragraph, letter)))
            .map(|spot| pages.page_of(&spot))
            .collect();
        assert!(found
            .windows(2)
            .all(|two| two[1] == two[0] || two[1] == two[0] + 1));
        assert_eq!(found.first(), Some(&0));
        assert_eq!(found.last(), Some(&(pages.count() - 1)));
    }

    #[test]
    fn a_page_begins_with_its_first_letter() {
        let pages = PrintedPages::of(&long_text());
        let (paragraph, letter) = pages.starts[1].clone();
        assert!(letter > 0, "{paragraph:?}");
        let near = |letter| Spot {
            paragraph: paragraph.clone(),
            letter,
            ..Spot::default()
        };
        assert_eq!(pages.page_of(&near(letter)), 1);
        assert_eq!(pages.page_of(&near(letter - 1)), 0);
    }

    #[test]
    fn a_table_that_repeats_its_first_row_is_counted_row_by_row() {
        let mut table = Table::new(200, 1, 400.0);
        table.rows[0].props.header = true;
        let mut document = Document::from_text("Before the table");
        document.body.push(Arc::new(Block::Table(table)));
        let pages = PrintedPages::of(&document);
        let last = pages.count() - 1;
        assert!(last > 2, "{last}");
        let page_of_row = |row| {
            pages.page_of(&Spot {
                paragraph: vec![1, row, 0, 0],
                ..Spot::default()
            })
        };
        assert_eq!(page_of_row(0), 0);
        assert_eq!(page_of_row(1), 0);
        assert_eq!(page_of_row(199), last);
        let found: Vec<usize> = (0..200).map(page_of_row).collect();
        assert!((0..=last).all(|page| found.contains(&page)), "{found:?}");
    }

    #[test]
    fn a_place_without_a_paragraph_is_on_the_first_page() {
        let pages = PrintedPages::of(&long_text());
        assert_eq!(pages.page_of(&Spot::default()), 0);
        assert_eq!(PrintedPages::default().page_of(&at(3, 0)), 0);
    }
}
