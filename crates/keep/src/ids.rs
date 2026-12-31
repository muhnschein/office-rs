// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::align::{align, likeness};
use crate::order::{identity, SHEET, WORD};
use crate::weave::label;
use crate::xml::{hash_of, Attr, Id, Tree, ROOT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Space {
    Bookmark,
    Endnote,
    Footnote,
    Frame,
    Layout,
    Paragraph,
    Person,
    Shape,
    Slide,
    Style,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Names,
    Uses,
}

#[derive(Clone, Copy)]
enum Where {
    Word,
    Plain,
    Sheet,
    OffSheet,
    Any,
}

type Rule = (
    &'static [&'static str],
    &'static [&'static str],
    Where,
    Space,
    Role,
);

const RULES: &[Rule] = &[
    (&["footnote"], &["id"], Where::Word, Space::Footnote, Role::Names),
    (
        &["footnoteReference"],
        &["id"],
        Where::Word,
        Space::Footnote,
        Role::Uses,
    ),
    (&["endnote"], &["id"], Where::Word, Space::Endnote, Role::Names),
    (
        &["endnoteReference"],
        &["id"],
        Where::Word,
        Space::Endnote,
        Role::Uses,
    ),
    (
        &["person", "author", "cmAuthor"],
        &["id"],
        Where::Any,
        Space::Person,
        Role::Names,
    ),
    (
        &[],
        &["personId", "authorId", "mentionpersonId"],
        Where::OffSheet,
        Space::Person,
        Role::Uses,
    ),
    (&["style"], &["styleId"], Where::Word, Space::Style, Role::Names),
    (STYLE_USES, &["val"], Where::Word, Space::Style, Role::Uses),
    (
        &["bookmarkStart", "bookmarkEnd"],
        &["id"],
        Where::Any,
        Space::Bookmark,
        Role::Names,
    ),
    (&["docPr"], &["id"], Where::Any, Space::Frame, Role::Names),
    (
        &[],
        &["paraId", "paraIdParent"],
        Where::Any,
        Space::Paragraph,
        Role::Uses,
    ),
    (&["cNvPr"], &["id"], Where::Any, Space::Shape, Role::Names),
    (&["table"], &["id"], Where::Sheet, Space::Table, Role::Names),
    (
        &["stCxn", "endCxn"],
        &["id"],
        Where::Any,
        Space::Shape,
        Role::Uses,
    ),
    (
        &["sldLayoutId", "sldMasterId"],
        &["id"],
        Where::Plain,
        Space::Layout,
        Role::Names,
    ),
];

const STYLE_USES: &[&str] = &[
    "basedOn",
    "link",
    "next",
    "pStyle",
    "rStyle",
    "tblStyle",
    "styleLink",
    "numStyleLink",
];

fn fits(tree: &Tree, id: Id, a: &Attr, place: Where) -> bool {
    match place {
        Where::Word => tree.ns(id) == hash_of(WORD),
        Where::Plain => !tree.attr_name(a).contains(':'),
        Where::Sheet => tree.ns(id) == hash_of(SHEET),
        Where::OffSheet => tree.ns(id) != hash_of(SHEET),
        Where::Any => true,
    }
}

const NUMBERS: &[&str] = &[
    "id",
    "val",
    "spid",
    "styleId",
    "paraId",
    "paraIdParent",
    "personId",
    "authorId",
    "mentionpersonId",
];

pub fn space(tree: &Tree, id: Id, a: &Attr) -> Option<(Space, Role)> {
    let name = tree.attr_local(a);
    if !NUMBERS.contains(&name) {
        return None;
    }
    let local = tree.local(id);
    let plain = fits(tree, id, a, Where::Plain);
    if name == "spid" && plain && !matches!(local, "oleObj" | "control") {
        return Some((Space::Shape, Role::Uses));
    }
    if local == "sldId" && name == "id" && plain {
        return Some((
            Space::Slide,
            if linked(tree, id) { Role::Names } else { Role::Uses },
        ));
    }
    let known = RULES.iter().find(|(elements, names, place, ..)| {
        names.contains(&name)
            && (elements.is_empty() || elements.contains(&local))
            && fits(tree, id, a, *place)
    });
    known.map(|(.., space, role)| (*space, *role))
}

const SHEET_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";

pub fn on_sheet(tree: &Tree, id: Id) -> bool {
    tree.ns(id) == hash_of(SHEET_DRAWING)
}

pub fn linked(tree: &Tree, id: Id) -> bool {
    let listed = matches!(tree.local(id), "sldId" | "sldMasterId" | "sldLayoutId");
    listed
        && tree
            .attrs(id)
            .iter()
            .any(|a| tree.attr_name(a) != "id" && tree.attr_local(a) == "id")
}

const CHANGES: &[&str] = &[
    "ins",
    "del",
    "moveFrom",
    "moveTo",
    "cellIns",
    "cellDel",
    "cellMerge",
    "rPrChange",
    "pPrChange",
    "sectPrChange",
    "tblPrChange",
    "tblGridChange",
    "trPrChange",
    "tcPrChange",
    "tblPrExChange",
    "numberingChange",
];

pub fn renumbered(tree: &Tree, id: Id, a: &Attr) -> bool {
    let local = tree.local(id);
    match tree.attr_local(a) {
        "relId" => local == "dataModelExt",
        "id" if local == "table" && fits(tree, id, a, Where::Sheet) => true,
        "id" if local == "cNvPr" && on_sheet(tree, id) => true,
        "id" if linked(tree, id) => tree.attr_name(a) == "id",
        "id" => {
            matches!(local, "bookmarkStart" | "bookmarkEnd" | "docPr" | "cTn")
                || (tree.ns(id) == hash_of(WORD) && CHANGES.contains(&local))
        }
        "paraId" | "textId" => true,
        name => name.starts_with("rsid"),
    }
}

#[derive(Default)]
pub struct Ids {
    known: HashMap<(Space, String), String>,
    pub unknown_styles: BTreeSet<String>,
    used: HashMap<Space, HashSet<String>>,
    taken: HashMap<Space, HashSet<String>>,
}

const WIDE: &[Space] = &[
    Space::Endnote,
    Space::Footnote,
    Space::Layout,
    Space::Person,
    Space::Table,
];

pub const LISTED: &[(&str, Space)] = &[
    ("footnotes", Space::Footnote),
    ("endnotes", Space::Endnote),
    ("person", Space::Person),
    ("authors", Space::Person),
    ("commentAuthors", Space::Person),
];

type Entry = (String, String);

pub fn entries(tree: &Tree) -> Vec<Entry> {
    let own = |id: Id| {
        Some(
            tree.attrs(id)
                .iter()
                .find(|a| tree.attr_local(a) == "id")
                .map(|a| tree.attr_value(a))?
                .into_owned(),
        )
    };
    let words = |id: Id| match tree.get(id, "displayName").or_else(|| tree.get(id, "name")) {
        Some(name) => name.into_owned(),
        None => format!(
            "{}\n{}",
            tree.get(id, "type").unwrap_or_default(),
            label(tree, id)
        ),
    };
    tree.kids(ROOT)
        .filter_map(|id| Some((own(id)?, words(id))))
        .collect()
}

pub fn twins(from: &[Entry], to: &[Entry], space: Space) -> HashMap<String, String> {
    if space == Space::Person {
        let named = |name: &str| {
            to.iter()
                .find(|(_, other)| other == name)
                .map(|(id, _)| id.clone())
        };
        return from
            .iter()
            .filter_map(|(id, name)| Some((id.clone(), named(name)?)))
            .collect();
    }
    let keys = |all: &[Entry]| -> Vec<u64> { all.iter().map(|(_, words)| hash_of(words)).collect() };
    let score = |i: usize, j: usize| {
        let both = from.get(i).zip(to.get(j));
        let alike = both.map(|((_, old), (_, new))| likeness(old, new));
        alike.filter(|alike| *alike >= 30).unwrap_or(0)
    };
    align(&keys(from), &keys(to), &score)
        .into_iter()
        .filter_map(|(i, j)| Some((from.get(i)?.0.clone(), to.get(j)?.0.clone())))
        .collect()
}

fn list(tree: &Tree, range: std::ops::Range<Id>) -> HashMap<Space, Vec<String>> {
    let mut out: HashMap<Space, Vec<String>> = HashMap::new();
    for id in range {
        for a in tree.attrs(id) {
            if let Some((space, _)) = space(tree, id, a) {
                out.entry(space)
                    .or_default()
                    .push(tree.attr_value(a).into_owned());
            }
        }
    }
    out
}

fn bookmarks(tree: &Tree) -> impl Iterator<Item = (String, String)> + '_ {
    let starts = (0..tree.len()).filter(|id| tree.local(*id) == "bookmarkStart");
    starts.filter_map(|id| {
        Some((
            tree.get(id, "name")?.into_owned(),
            tree.get(id, "id")?.into_owned(),
        ))
    })
}

impl Ids {
    pub fn enter(&mut self, o: &Tree, n: &Tree) {
        self.used = list(o, 0..o.len())
            .into_iter()
            .map(|(space, all)| (space, all.into_iter().collect()))
            .collect();
        for (space, all) in &self.taken {
            self.used.entry(*space).or_default().extend(all.iter().cloned());
        }
        self.known
            .retain(|(space, _), _| !matches!(space, Space::Shape | Space::Frame | Space::Bookmark));
        let ours: HashMap<String, String> = bookmarks(o).collect();
        let shared =
            bookmarks(n).filter_map(|(name, from)| Some(((Space::Bookmark, from), ours.get(&name)?.clone())));
        self.known.extend(shared);
    }

    pub fn take(&mut self, space: Space, id: String) {
        self.taken.entry(space).or_default().insert(id);
    }

    pub fn pair(&mut self, space: Space, from: String, to: String) {
        self.known.insert((space, from), to);
    }

    pub fn learn(&mut self, o: &Tree, o_id: Id, b: &Tree, b_id: Id) {
        let ours = list(o, o.below(o_id));
        let theirs = list(b, b.below(b_id));
        for (space, theirs) in theirs
            .into_iter()
            .filter(|(space, _)| matches!(space, Space::Shape | Space::Paragraph))
        {
            let ours = ours.get(&space).filter(|ours| ours.len() == theirs.len());
            for (from, to) in theirs.into_iter().zip(ours.into_iter().flatten()) {
                self.known.insert((space, from), to.clone());
            }
        }
    }

    pub fn learn_styles(&mut self, o: &Tree, b: &Tree) {
        let named = |tree: &Tree| -> Vec<(String, String)> {
            let styles = tree.kids(ROOT).filter(|k| tree.local(*k) == "style");
            styles
                .filter_map(|k| Some((identity(tree, k)?, tree.get(k, "styleId")?.into_owned())))
                .collect()
        };
        let ours: HashMap<String, String> = named(o).into_iter().collect();
        for (name, from) in named(b) {
            if let Some(to) = ours.get(&name) {
                self.known.insert((Space::Style, from), to.clone());
            }
        }
    }

    pub fn translate(&mut self, tree: &Tree, id: Id, a: &Attr) -> Option<String> {
        let (space, role) = space(tree, id, a)?;
        let value = tree.attr_value(a).into_owned();
        if let Some(to) = self.known.get(&(space, value.clone())) {
            return Some(to.clone());
        }
        if space == Space::Style {
            self.unknown_styles.insert(value);
            return None;
        }
        let used = self.used.entry(space).or_default();
        let wide = WIDE.contains(&space);
        if role == Role::Uses && !wide {
            return None;
        }
        let fresh = if used.contains(&value) {
            fresh(used, &value)?
        } else {
            value.clone()
        };
        used.insert(fresh.clone());
        if wide {
            self.taken.entry(space).or_default().insert(fresh.clone());
        }
        if wide || space == Space::Bookmark || fresh != value {
            self.known.insert((space, value), fresh.clone());
        }
        Some(fresh)
    }
}

fn fresh(used: &HashSet<String>, value: &str) -> Option<String> {
    if let Some((stem, tail)) = value.strip_suffix('}').and_then(|v| v.rsplit_once('-')) {
        let start = u64::from_str_radix(tail, 16).ok()?;
        return (start.checked_add(1)?..=u64::MAX)
            .map(|n| format!("{stem}-{n:012X}}}"))
            .find(|id| !used.contains(id));
    }
    let top = used.iter().filter_map(|v| v.parse::<u32>().ok()).max()?;
    Some(top.checked_add(1)?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::RELATIONSHIPS;

    const SLIDES: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

    fn own<T>(uri: &str, element: &str, name: &str, ask: fn(&Tree, Id, &Attr) -> T) -> T {
        let source = format!("<e xmlns:x=\"{uri}\" xmlns:r=\"{RELATIONSHIPS}\"><{element}/></e>");
        let tree = Tree::parse(source.into_bytes()).unwrap_or_else(|_| panic!("{element}"));
        let attr = tree.attrs(1).iter().find(|a| tree.attr_name(a) == name);
        ask(&tree, 1, attr.unwrap_or_else(|| panic!("{name}")))
    }

    #[test]
    fn numbers_belong_to_their_own_spaces() {
        let names = Some(Role::Names);
        let uses = Some(Role::Uses);
        for (uri, element, attr, role, wanted) in [
            (WORD, "x:footnote x:id=\"1\"", "x:id", names, Space::Footnote),
            (
                WORD,
                "x:footnoteReference x:id=\"1\"",
                "x:id",
                uses,
                Space::Footnote,
            ),
            (WORD, "x:pStyle x:val=\"1\"", "x:val", uses, Space::Style),
            (WORD, "x:style x:styleId=\"1\"", "x:styleId", names, Space::Style),
            (SHEET, "x:table id=\"1\"", "id", names, Space::Table),
            (SLIDES, "x:spTgt spid=\"1\"", "spid", uses, Space::Shape),
            (SLIDES, "x:sldId id=\"1\" r:id=\"2\"", "id", names, Space::Slide),
            (SLIDES, "x:sldId id=\"1\"", "id", uses, Space::Slide),
            (
                SLIDES,
                "x:sldLayoutId id=\"1\" r:id=\"2\"",
                "id",
                names,
                Space::Layout,
            ),
            (SLIDES, "x:cm authorId=\"1\"", "authorId", uses, Space::Person),
        ] {
            let found = own(uri, element, attr, space);
            assert_eq!(found, role.map(|role| (wanted, role)), "{element}");
        }
        for (uri, element, attr) in [
            (SLIDES, "x:pStyle x:val=\"1\"", "x:val"),
            (SHEET, "x:footnote x:id=\"1\"", "x:id"),
            (SLIDES, "x:table id=\"1\"", "id"),
            (SHEET, "x:comment authorId=\"1\"", "authorId"),
            (SLIDES, "x:oleObj spid=\"1\"", "spid"),
            (SLIDES, "x:other x:spid=\"1\"", "x:spid"),
            (SLIDES, "x:sldId id=\"1\" r:id=\"2\"", "r:id"),
            (SLIDES, "x:sldId val=\"1\"", "val"),
        ] {
            assert_eq!(own(uri, element, attr, space), None, "{element}");
        }
    }

    #[test]
    fn only_numbers_the_engine_counts_anew_are_ignored() {
        for (uri, element, attr, wanted) in [
            (WORD, "x:ins x:id=\"1\"", "x:id", true),
            (WORD, "x:footnote x:id=\"1\"", "x:id", false),
            (SLIDES, "x:ins x:id=\"1\"", "x:id", false),
            (WORD, "x:docPr id=\"1\"", "id", true),
            (SHEET, "x:table id=\"1\"", "id", true),
            (WORD, "x:table id=\"1\"", "id", false),
            (SHEET, "x:other id=\"1\"", "id", false),
            (SHEET_DRAWING, "x:cNvPr id=\"1\"", "id", true),
            (SLIDES, "x:cNvPr id=\"1\"", "id", false),
            (SHEET_DRAWING, "x:other id=\"1\"", "id", false),
            (SLIDES, "x:sldId id=\"1\" r:id=\"2\"", "id", true),
            (SLIDES, "x:sldId id=\"1\" r:id=\"2\"", "r:id", false),
            (SLIDES, "x:sldId id=\"1\"", "id", false),
            (WORD, "x:p x:rsidR=\"1\"", "x:rsidR", true),
            (WORD, "x:p x:val=\"1\"", "x:val", false),
        ] {
            assert_eq!(own(uri, element, attr, renumbered), wanted, "{element} {attr}");
        }
    }

    #[test]
    fn notes_pair_by_their_words() {
        let entry = |id: &str, words: &str| (id.to_owned(), words.to_owned());
        let ours = [entry("1", "a note about the first thing"), entry("2", "zzzz")];
        let theirs = [entry("7", "a note about the first thinge"), entry("8", "qqqqqq")];
        let found = twins(&ours, &theirs, Space::Footnote);
        assert_eq!(found, HashMap::from([("1".to_owned(), "7".to_owned())]));
    }

    #[test]
    fn notes_with_few_words_in_common_are_no_pair() {
        let entry = |id: &str, words: &str| (id.to_owned(), words.to_owned());
        let ours = [entry("1", "abcdefghijklmnopqrst")];
        let theirs = [entry("7", "abc0123456789012345678")];
        let alike = likeness(&ours[0].1, &theirs[0].1);
        assert!(alike > 0 && alike < 30, "{alike}");
        assert_eq!(twins(&ours, &theirs, Space::Footnote), HashMap::new());
    }

    #[test]
    fn the_end_of_a_known_bookmark_takes_its_old_number() {
        let tree = |inside: &str| {
            let source = format!("<body>{inside}</body>");
            Tree::parse(source.into_bytes()).unwrap_or_else(|_| panic!("{inside}"))
        };
        let ours =
            tree("<other id=\"9\" name=\"a\"/><bookmarkStart id=\"40\" name=\"a\"/><bookmarkEnd id=\"40\"/>");
        let new = numbered("<bookmarkEnd id=\"0\"/><bookmarkStart id=\"0\" name=\"a\"/>");
        let mut ids = Ids::default();
        ids.enter(&ours, &new);
        let end = &new.attrs(1)[0];
        assert_eq!(ids.translate(&new, 1, end).as_deref(), Some("40"));
    }

    fn numbered(inside: &str) -> Tree {
        let source = format!("<body>{inside}</body>");
        Tree::parse(source.into_bytes()).unwrap_or_else(|_| panic!("{inside}"))
    }

    #[test]
    fn a_line_follows_its_new_shape_to_a_free_number() {
        let ours = numbered("<cNvPr id=\"2\"/>");
        let new = numbered("<cNvPr id=\"2\"/><stCxn id=\"2\"/><cNvPr id=\"8\"/>");
        let mut ids = Ids::default();
        ids.enter(&ours, &new);
        let told: Vec<_> = (1..4)
            .map(|id| ids.translate(&new, id, &new.attrs(id)[0]))
            .collect();
        assert_eq!(told, ["3", "3", "8"].map(|id| Some(id.to_owned())));
    }

    #[test]
    fn shapes_are_known_by_their_place_only_if_none_is_missing() {
        let told = |ours: &str, theirs: &str| {
            let (ours, theirs) = (numbered(ours), numbered(theirs));
            let mut ids = Ids::default();
            ids.learn(&ours, 0, &theirs, 0);
            ids.translate(&numbered("<stCxn id=\"1\"/>"), 1, &theirs.attrs(1)[0])
        };
        let two = "<cNvPr id=\"7\"/><cNvPr id=\"9\"/>";
        assert_eq!(
            told(two, "<cNvPr id=\"1\"/><cNvPr id=\"2\"/>").as_deref(),
            Some("7")
        );
        assert_eq!(told(two, "<cNvPr id=\"1\"/>"), None);
    }
}
