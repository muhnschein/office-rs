// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::HashMap;

use crate::book::{main_part, Looks};
use crate::package::Package;
use crate::parts::RELATIONSHIPS;
use crate::xml::{hash_of, Id, Tree, ROOT};

struct Tab {
    link: usize,
    part: String,
    name: String,
    number: String,
}

pub struct Tabs {
    pub ours: Vec<usize>,
    pub theirs: Vec<usize>,
    pub pairs: Vec<(usize, usize)>,
}

fn listed(package: &Package, book: &str) -> Vec<Tab> {
    let (Ok(tree), rels) = (package.tree(book), package.rels(book)) else {
        return Vec::new();
    };
    let read = |id: Id| {
        let link = |a: &&_| tree.attr_key(a).0 == hash_of(RELATIONSHIPS);
        let wanted = tree.attr_value(tree.attrs(id).iter().find(link)?);
        let (link, rel) = rels.iter().enumerate().find(|(_, r)| r.id == wanted)?;
        Some(Tab {
            link,
            part: rel.part.clone()?,
            name: tree.get(id, "name")?.into_owned(),
            number: tree.get(id, "sheetId")?.into_owned(),
        })
    };
    let list = tree.kid(ROOT, "sheets").into_iter();
    list.flat_map(|list| tree.kids(list)).filter_map(read).collect()
}

pub fn highest_number(package: &Package) -> u32 {
    let tabs = main_part(package).map_or_else(Vec::new, |book| listed(package, &book));
    let numbers = tabs.iter().filter_map(|tab| tab.number.parse().ok());
    numbers.max().unwrap_or_default()
}

fn contents(tree: &Tree, looks: &Looks) -> HashMap<u64, usize> {
    let mut out = HashMap::new();
    for value in (0..tree.len()).filter_map(|id| looks.value(tree, id)) {
        let count: &mut usize = out.entry(value).or_default();
        *count = count.saturating_add(1);
    }
    out
}

fn alike(old: &HashMap<u64, usize>, new: &HashMap<u64, usize>) -> bool {
    let left = |(key, count): (&u64, &usize)| new.get(key).map_or(0, |other| *count.min(other));
    let shared: usize = old.iter().map(left).sum();
    shared.saturating_mul(2) >= old.values().sum()
}

fn matched(ours: &[Tab], theirs: &[Tab], alike: impl Fn(&Tab, &Tab) -> bool) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for wanted in [(true, true), (true, false), (false, true)] {
        let agree = |a: &Tab, b: &Tab| (a.name == b.name, a.number == b.number) == wanted;
        for new in theirs {
            let free = |old: &&Tab| !out.iter().any(|(i, j)| *i == old.link || *j == new.link);
            let fits = |old: &&Tab| agree(old, new) && (wanted == (true, true) || alike(old, new));
            let old = ours.iter().filter(free).find(fits);
            out.extend(old.map(|old| (old.link, new.link)));
        }
    }
    out
}

pub fn tabs(ours: (&Package, &str), theirs: (&Package, &str)) -> Option<Tabs> {
    if !ours.0.rels(ours.1).iter().any(|r| r.is("worksheet")) {
        return None;
    }
    let (old, new) = (listed(ours.0, ours.1), listed(theirs.0, theirs.1));
    let read = |package: &Package, tab: &Tab| {
        let (tree, looks) = (package.tree(&tab.part).ok()?, Looks::of(package).ok()?);
        Some(contents(&tree, &looks))
    };
    let alike = |a: &Tab, b: &Tab| {
        let both = read(ours.0, a).zip(read(theirs.0, b));
        both.is_some_and(|(a, b)| alike(&a, &b))
    };
    Some(Tabs {
        pairs: matched(&old, &new, alike),
        ours: old.into_iter().map(|t| t.link).collect(),
        theirs: new.into_iter().map(|t| t.link).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::{opened, zipped};
    use crate::parts::Parts;

    fn links(all: &[(&str, &str)]) -> String {
        let link = |(at, (kind, target)): (usize, &(&str, &str))| {
            format!("<Relationship Id=\"r{at}\" Type=\"x/{kind}\" Target=\"/{target}\"/>")
        };
        let all: String = all.iter().enumerate().map(link).collect();
        format!("<Relationships>{all}</Relationships>")
    }

    fn book(sheets: &[(&str, &str)]) -> Vec<u8> {
        let main = [("officeDocument", "book.xml")];
        let mut list = String::new();
        let mut own = Vec::new();
        let mut parts = vec![("_rels/.rels".to_owned(), links(&main))];
        for (at, (name, number)) in sheets.iter().enumerate() {
            list.extend([format!(
                "<sheet name=\"{name}\" sheetId=\"{number}\" r:id=\"r{at}\"/>"
            )]);
            own.push(("worksheet", format!("s{at}.xml")));
            let table = format!("t{at}.xml");
            let cache = format!("c{at}.xml");
            parts.push((
                format!("_rels/s{at}.xml.rels"),
                links(&[("pivotTable", table.as_str())]),
            ));
            parts.push((
                format!("_rels/{table}.rels"),
                links(&[("pivotCacheDefinition", cache.as_str())]),
            ));
            parts.push((
                format!("s{at}.xml"),
                "<worksheet><c><v>1</v></c></worksheet>".to_owned(),
            ));
            parts.push((table, "<table/>".to_owned()));
            parts.push((cache, "<cache/>".to_owned()));
        }
        own.extend((0..sheets.len()).map(|at| ("pivotCacheDefinition", format!("c{at}.xml"))));
        let own: Vec<(&str, &str)> = own.iter().map(|(kind, part)| (*kind, part.as_str())).collect();
        parts.push(("_rels/book.xml.rels".to_owned(), links(&own)));
        parts.push((
            "book.xml".to_owned(),
            format!("<workbook xmlns:r=\"{RELATIONSHIPS}\"><sheets>{list}</sheets></workbook>"),
        ));
        parts.push(("[Content_Types].xml".to_owned(), "<Types/>".to_owned()));
        let parts: Vec<(&str, &str)> = parts.iter().map(|(n, t)| (n.as_str(), t.as_str())).collect();
        zipped(&parts)
    }

    #[test]
    fn the_highest_number_of_a_sheet_is_told() {
        let highest = |sheets: &[(&str, &str)]| crate::highest_sheet_id(&book(sheets));
        assert_eq!(highest(&[("One", "3"), ("Two", "12"), ("Three", "9")]), 12);
        assert_eq!(highest(&[("One", "x"), ("Two", "2")]), 2);
        assert_eq!(highest(&[]), 0);
        assert_eq!(crate::highest_sheet_id(b"no package"), 0);
    }

    #[test]
    fn half_of_the_cells_make_two_sheets_alike() {
        let cells = |all: std::ops::Range<u64>| all.map(|value| (value, 1)).collect();
        assert!(alike(&cells(0..10), &cells(5..20)));
        assert!(!alike(&cells(0..10), &cells(6..20)));
    }

    #[test]
    fn a_sheet_is_matched_once() {
        let tab = |(link, (name, number)): (usize, &(&str, &str))| Tab {
            link,
            part: String::new(),
            name: name.to_string(),
            number: number.to_string(),
        };
        let all = |tabs: &[(&str, &str)]| -> Vec<Tab> { tabs.iter().enumerate().map(tab).collect() };
        let pairs = |old: &[(&str, &str)], new: &[(&str, &str)]| matched(&all(old), &all(new), |_, _| true);
        assert_eq!(pairs(&[("A", "1")], &[("B", "1"), ("A", "3")]), [(0, 1)]);
        assert_eq!(pairs(&[("A", "1"), ("B", "2")], &[("A", "2")]), [(0, 0)]);
        assert_eq!(
            pairs(&[("A", "1"), ("B", "2")], &[("B", "2"), ("C", "1")]),
            [(1, 0), (0, 1)]
        );
    }

    #[test]
    fn a_pivot_table_is_followed_to_its_own_cache() {
        let (old, new) = (book(&[("One", "1")]), book(&[("One (2)", "1"), ("One", "2")]));
        let (old, new) = (opened(&old), opened(&new));
        let parts = Parts::new(&old, &old, &new);
        for part in ["s", "t", "c"] {
            let twin = parts.b_of_n.get(&format!("{part}1.xml")).map(String::as_str);
            assert_eq!(twin, Some(&*format!("{part}0.xml")));
            assert_eq!(parts.b_of_n.get(&format!("{part}0.xml")), None);
        }
    }
}
