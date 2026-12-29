// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{HashMap, HashSet};

use crate::book::{book_part, Looks};
use crate::charts::is_followed;
use crate::ids::{entries, Space, LISTED};
use crate::package::{is_xml, Package, Rel};
use crate::parts::Parts;
use crate::sense::{Pairing, Sense, Twins};
use crate::xml::{Id, Tree, ROOT};
use crate::Error;

const PROPERTIES: &[&str] = &[
    "core-properties",
    "extended-properties",
    "custom-properties",
    "calcChain",
    "thumbnail",
    "fontTable",
];

const LISTS: &[&str] = &[
    "styles",
    "fonts",
    "tblStyleLst",
    "personList",
    "authorLst",
    "cmAuthorLst",
];

fn entry(tree: &Tree, id: Id) -> String {
    let own = tree
        .get(id, "styleId")
        .or_else(|| tree.get(id, "displayName"))
        .or_else(|| tree.get(id, "name"))
        .unwrap_or_default();
    format!("{} {own}", tree.local(id))
}

fn covers(seen: &Read, wanted: &Read, package: &Package, part: &str) -> Result<bool, Error> {
    let have: HashMap<String, u64> = seen
        .0
        .kids(ROOT)
        .map(|k| (entry(&seen.0, k), seen.1[k]))
        .collect();
    let mut missing = HashSet::new();
    for k in wanted.0.kids(ROOT) {
        match have.get(&entry(&wanted.0, k)) {
            Some(hash) if *hash == wanted.1[k] => {}
            Some(_) => return Ok(false),
            None => missing.extend(wanted.0.get(k, "styleId").map(|id| id.into_owned())),
        }
    }
    let others = package.names().filter(|p| p.ends_with(".xml") && *p != part);
    for other in others.filter(|_| !missing.is_empty()) {
        let tree = package.tree(other)?;
        let uses = |id: Id| {
            tree.attrs(id)
                .iter()
                .any(|a| missing.contains(&*tree.attr_value(a)))
        };
        if (0..tree.len()).any(|id| uses(id) || (tree.is_leaf(id) && missing.contains(&tree.leaf_text(id)))) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn names(package: &Package) -> Result<Twins, Error> {
    let mut out = Twins::new();
    for (kind, space) in LISTED.iter().filter(|(_, space)| *space == Space::Person) {
        if let Some(part) = book_part(package, kind) {
            out.extend(
                entries(&package.tree(&part)?)
                    .into_iter()
                    .map(|(id, name)| ((*space, id), name)),
            );
        }
    }
    Ok(out)
}

pub fn same(a: &[u8], b: &[u8], most: usize) -> bool {
    compare(a, b, most).unwrap_or(false)
}

type Read = (Tree, Vec<u64>);

fn read(package: &Package, part: &str, looks: Option<&Looks>, pairing: Pairing) -> Result<Read, Error> {
    let mut sense = Sense::new(package, part, looks, pairing);
    sense.results = false;
    sense.loose = true;
    let names = names(package)?;
    sense.twins = Some(&names);
    let tree = package.tree(part)?;
    let hashes = tree.hashes(&sense);
    Ok((tree, hashes))
}

fn same_rels(parts: &Parts, x: &str, y: &str) -> bool {
    let (x_rels, y_rels) = (parts.b.rels(x), parts.n.rels(y));
    let count = |rels: &[Rel]| rels.iter().filter(|r| !PROPERTIES.contains(&r.short())).count();
    let shared: Vec<Rel> = parts
        .pairs(x, y)
        .into_iter()
        .map(|(i, _)| x_rels[i].clone())
        .collect();
    count(&shared) == count(&x_rels) && count(&shared) == count(&y_rels)
}

fn compare(a: &[u8], b: &[u8], most: usize) -> Result<bool, Error> {
    let (a, b) = (Package::open(a, most)?, Package::open(b, most)?);
    let is_book = b.has("xl/workbook.xml");
    let looks = is_book.then(|| Ok((Looks::of(&a)?, Looks::of(&b)?)));
    let looks = looks.transpose()?;
    let owned = [book_part(&b, "sharedStrings"), book_part(&b, "styles")];
    let parts = Parts::new(&a, &a, &b);
    let followed = |x: &str, y: &str| is_followed((&a, x), (&b, y));
    let linked = |x: &str, y: &str| same_rels(&parts, x, y) || followed(x, y);
    if !parts.b_of_n.iter().all(|(y, x)| linked(x, y)) {
        return Ok(false);
    }
    let skip = |y: &String| y.starts_with("docprops/") || (is_book && owned.contains(&Some(y.clone())));
    let differs = |x: &str, y: &str| (a.print(x) != b.print(y) || parts.crossed(x, y)) && !followed(x, y);
    for (y, x) in parts.b_of_n.iter().filter(|(y, x)| !skip(y) && differs(x, y)) {
        if !is_xml(y) {
            return Ok(false);
        }
        let seen = read(&a, x, looks.as_ref().map(|l| &l.0), &|p| Some(p.to_string()))?;
        let wanted = read(&b, y, looks.as_ref().map(|l| &l.1), &|p| {
            parts.b_of_n.get(p).cloned()
        })?;
        let list = LISTS.contains(&wanted.0.local(ROOT));
        let alike = seen.1[ROOT] == wanted.1[ROOT] || (list && covers(&seen, &wanted, &b, y)?);
        if !alike {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::zipped;

    fn styled(styles: &str) -> Vec<u8> {
        let rels = "http://schemas.openxmlformats.org/package/2006/relationships";
        let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let links = |kind_and_target: &str| {
            let (short, target) = kind_and_target.split_once(' ').unwrap_or_default();
            format!("<Relationships xmlns=\"{rels}\"><Relationship Id=\"r\" Type=\"{kind}/{short}\" Target=\"{target}\"/></Relationships>")
        };
        zipped(&[
            ("[Content_Types].xml", "<Types/>"),
            ("_rels/.rels", &links("officeDocument word/document.xml")),
            ("word/_rels/document.xml.rels", &links("styles styles.xml")),
            (
                "word/document.xml",
                "<document><p><pStyle val=\"used\"/></p></document>",
            ),
            ("word/styles.xml", &format!("<styles>{styles}</styles>")),
        ])
    }

    #[test]
    fn a_list_of_styles_may_hold_more_but_nothing_else() {
        let (one, other) = (
            "<style styleId=\"a\"><b/></style>",
            "<style styleId=\"a\"><i/></style>",
        );
        let (used, spare) = ("<style styleId=\"used\"/>", "<style styleId=\"spare\"/>");
        let alike = |a: &[&str], b: &[&str]| same(&styled(&a.concat()), &styled(&b.concat()), usize::MAX);
        assert!(alike(&[one, used], &[one, used]));
        assert!(alike(&[one, used, spare], &[one, used]));
        assert!(alike(&[one, used], &[one, used, spare]));
        assert!(!alike(&[one], &[one, used]));
        assert!(!alike(&[one, used], &[other, used]));
        assert!(!alike(&[one, used, spare], &[other, used]));
    }
}
