// SPDX-License-Identifier: LGPL-2.1-or-later
use std::cell::RefCell;
use std::collections::HashMap;

use crate::book::{is_string, Looks};
use crate::ids::{on_sheet, renumbered, space, Space, LISTED};
use crate::package::Package;
use crate::parts::{references, RELATIONSHIPS};
use crate::xml::{hash_of, Attr, Id, Meaning, Tree, ROOT};

fn ignored(tree: &Tree, id: Id, a: &Attr) -> bool {
    match (tree.local(id), tree.attr_name(a)) {
        ("row", "ht") => tree.get(id, "customHeight").is_none(),
        ("cm", "idx") | ("cmAuthor", "lastIdx" | "clrIdx") => true,
        ("bodyPr", "anchor") => tree.attr_value(a) == "t",
        _ => false,
    }
}

fn says_nothing(tree: &Tree, id: Id) -> bool {
    let empty = tree.local(id) == "row" && tree.is_leaf(id);
    empty
        && tree
            .attrs(id)
            .iter()
            .all(|a| tree.attr_name(a) == "r" || ignored(tree, id, a))
}

const SKIPPED: &[&str] = &[
    "selection",
    "bookmarkStart",
    "bookmarkEnd",
    "uiPriority",
    "qFormat",
    "semiHidden",
    "unhideWhenUsed",
];
const GUID: usize = 38;
const DIGITS: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];

pub type Twins = HashMap<(Space, String), String>;
pub type Pairing<'a> = &'a dyn Fn(&str) -> Option<String>;

pub struct Sense<'a> {
    rels: HashMap<String, u64>,
    slides: HashMap<String, u64>,
    pub twins: Option<&'a Twins>,
    looks: Option<&'a Looks>,
    pub results: bool,
    pub loose: bool,
    met: RefCell<HashMap<(Space, String), usize>>,
}

pub fn slides(package: &Package, part: &str) -> Vec<(String, String)> {
    if !package.rels(part).iter().any(|r| r.is("slide")) {
        return Vec::new();
    }
    let Ok(tree) = package.tree(part) else {
        return Vec::new();
    };
    let own = |id: Id| {
        tree.attrs(id)
            .iter()
            .find(|a| tree.attr_name(a) == "id")
            .map(|a| tree.attr_value(a).into_owned())
    };
    let listed = references(&tree)
        .into_iter()
        .filter(|(id, _)| tree.local(*id) == "sldId");
    listed.filter_map(|(id, rel)| Some((own(id)?, rel))).collect()
}

impl<'a> Sense<'a> {
    pub fn new(package: &Package, part: &str, looks: Option<&'a Looks>, pairing: Pairing) -> Sense<'a> {
        let print = |r: &crate::package::Rel| match &r.part {
            Some(p) => match pairing(p) {
                Some(twin) => hash_of((r.short(), twin)),
                None => hash_of((r.short(), package.print(p))),
            },
            None => hash_of((r.short(), &r.target)),
        };
        let rels: HashMap<String, u64> = package
            .rels(part)
            .iter()
            .map(|r| (r.id.clone(), print(r)))
            .collect();
        let slides = slides(package, part)
            .into_iter()
            .filter_map(|(id, rel)| Some((id, *rels.get(&rel)?)))
            .collect();
        Sense {
            rels,
            slides,
            twins: None,
            looks,
            results: true,
            loose: false,
            met: RefCell::default(),
        }
    }

    fn result(&self, tree: &Tree, cell: Option<Id>) -> bool {
        !self.results && cell.is_some_and(|c| tree.local(c) == "c" && tree.kid(c, "f").is_some())
    }
}

type Seen<'t> = (&'t Tree, Id, &'t Attr, &'t str);

fn frame_name((tree, id, a, value): Seen) -> Option<u64> {
    let named = matches!(tree.local(id), "cNvPr" | "docPr") && tree.attr_name(a) == "name";
    let own = tree
        .get(id, "id")
        .filter(|_| named)
        .or_else(|| named.then_some("".into()))?;
    Some(hash_of(value.strip_suffix(&*own).unwrap_or(value)))
}

fn style_without_height((tree, _, a, value): Seen) -> Option<u64> {
    let (head, tail) = value
        .split_once("z-index:")
        .filter(|_| tree.attr_name(a) == "style")?;
    Some(hash_of((
        head,
        tail.trim_start_matches('-').trim_start_matches(DIGITS),
    )))
}

impl Sense<'_> {
    fn hidden(&self, tree: &Tree, id: Id, a: &Attr) -> bool {
        renumbered(tree, id, a)
            || (tree.attr_local(a) == "t" && self.result(tree, Some(id)))
            || (self.loose && ignored(tree, id, a))
    }

    fn first_met(&self, space: Space, value: &str) -> u64 {
        let mut met = self.met.borrow_mut();
        let next = met.len();
        *met.entry((space, value.to_string())).or_insert(next) as u64
    }

    fn shape_name(&self, (tree, id, a, value): Seen) -> Option<u64> {
        let free = self.loose || on_sheet(tree, id);
        let named = tree.local(id) == "cNvPr" && tree.attr_name(a) == "name";
        let (stem, kind) = value.rsplit_once('.').unwrap_or((value, ""));
        let bare = [stem, kind].map(|part| part.trim_end_matches(DIGITS));
        (named && free).then(|| hash_of(bare))
    }

    fn number(&self, (tree, id, a, value): Seen) -> Option<u64> {
        let guid = value.len() == GUID && value.starts_with('{');
        match space(tree, id, a).filter(|_| self.loose) {
            Some((Space::Style | Space::Person, _)) => None,
            Some((space, _)) => Some(self.first_met(space, value)),
            None => (self.loose && guid).then(|| self.first_met(Space::Shape, value)),
        }
    }

    fn entry(&self, (tree, id, a, value): Seen) -> Option<u64> {
        let (space, _) = space(tree, id, a)?;
        LISTED.iter().find(|(_, listed)| *listed == space)?;
        Some(match self.twins.map(|t| t.get(&(space, value.to_string()))) {
            Some(Some(twin)) => hash_of(twin),
            Some(None) => hash_of(("new", value)),
            None => hash_of(value),
        })
    }

    fn link(&self, (tree, id, a, value): Seen) -> Option<u64> {
        let slide = space(tree, id, a).is_some_and(|(s, _)| s == Space::Slide);
        if tree.attr_key(a).0 != hash_of(RELATIONSHIPS) {
            return self.slides.get(value).filter(|_| slide).copied();
        }
        self.rels.get(value).copied()
    }
}

impl Meaning for Sense<'_> {
    fn attr(&self, tree: &Tree, id: Id, a: &Attr) -> Option<u64> {
        if self.hidden(tree, id, a) {
            return None;
        }
        let value = tree.attr_value(a);
        let seen: Seen = (tree, id, a, &value);
        let found = self
            .shape_name(seen)
            .or_else(|| self.number(seen))
            .or_else(|| self.entry(seen))
            .or_else(|| frame_name(seen))
            .or_else(|| style_without_height(seen))
            .or_else(|| self.link(seen))
            .or_else(|| self.looks.and_then(|l| l.attr(tree, id, a)));
        Some(found.unwrap_or_else(|| hash_of(&*value)))
    }

    fn text(&self, tree: &Tree, id: Id) -> Option<u64> {
        if tree.local(id) == "v" && self.result(tree, tree.parent(id)) {
            return None;
        }
        let string = self
            .looks
            .filter(|_| is_string(tree, id))
            .and_then(|l| l.text(tree, id));
        Some(string.unwrap_or_else(|| hash_of(tree.leaf_text(id))))
    }

    fn splits_runs(&self) -> bool {
        !self.loose
    }

    fn skip(&self, tree: &Tree, id: Id) -> bool {
        let sized = matches!(tree.local(id), "to" | "ext") && self.unordered(tree, ROOT);
        self.loose && (sized || says_nothing(tree, id) || SKIPPED.contains(&tree.local(id)))
    }

    fn unordered(&self, tree: &Tree, id: Id) -> bool {
        self.loose && matches!(tree.local(id), "wsDr" | "definedNames")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::{SHEET, WORD};
    use crate::package::tests::{opened, zipped};

    const SHEET_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";
    const SLIDES: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
    const LINKS: &str = "<Relationships><Relationship Id=\"a\" Type=\"x/slide\" Target=\"one.xml\"/>\
        <Relationship Id=\"b\" Type=\"x/slide\" Target=\"one.xml\"/>\
        <Relationship Id=\"c\" Type=\"x/slide\" Target=\"two.xml\"/></Relationships>";

    fn root(uri: &str, inside: &str) -> String {
        format!("<x:root xmlns:x=\"{uri}\" xmlns:r=\"{RELATIONSHIPS}\">{inside}</x:root>")
    }

    fn with_links(main: &str) -> Vec<u8> {
        zipped(&[
            ("[Content_Types].xml", "<Types/>"),
            ("a.xml", main),
            ("_rels/a.xml.rels", LINKS),
            ("one.xml", "<a/>"),
            ("two.xml", "<b/>"),
        ])
    }

    fn meaning(uri: &str, inside: &str, loose: bool) -> u64 {
        meant(&root(uri, inside), loose)
    }

    fn meant(main: &str, loose: bool) -> u64 {
        let bytes = with_links(main);
        let package = opened(&bytes);
        let mut sense = Sense::new(&package, "a.xml", None, &|part| Some(part.to_string()));
        (sense.loose, sense.results) = (loose, !loose);
        let tree = package.tree("a.xml");
        tree.map_or(0, |tree| tree.hashes(&sense)[ROOT])
    }

    fn compared(loose: bool, alike: bool, cases: &[(&str, &str, &str)]) {
        for (uri, a, b) in cases {
            let same = meaning(uri, a, loose) == meaning(uri, b, loose);
            assert_eq!(same, alike, "{a} {b}");
        }
    }

    #[test]
    fn slides_are_listed_with_their_links() {
        let main = root(
            SLIDES,
            "<x:sldId r:id=\"a\" id=\"256\"/><x:other id=\"1\" r:id=\"b\"/><x:sldId id=\"257\"/>",
        );
        let bytes = with_links(&main);
        assert_eq!(
            slides(&opened(&bytes), "a.xml"),
            [("256".to_string(), "a".to_string())]
        );
        let bytes = zipped(&[("[Content_Types].xml", "<Types/>"), ("a.xml", &main)]);
        assert_eq!(slides(&opened(&bytes), "a.xml"), []);
    }

    const ALIKE_IN_THE_END: &[(&str, &str, &str)] = &[
        (SHEET, "<x:row ht=\"1\"/>", "<x:row ht=\"2\"/>"),
        (SHEET, "<x:row r=\"1\" ht=\"1\"/><x:b/>", "<x:b/>"),
        (SLIDES, "<x:cm idx=\"1\"/>", "<x:cm idx=\"2\"/>"),
        (
            SLIDES,
            "<x:cmAuthor lastIdx=\"1\" clrIdx=\"1\"/>",
            "<x:cmAuthor/>",
        ),
        (SLIDES, "<x:bodyPr anchor=\"t\"/>", "<x:bodyPr/>"),
        (
            SHEET,
            "<x:c t=\"str\"><x:f>a</x:f><x:v>1</x:v></x:c>",
            "<x:c><x:f>a</x:f><x:v>2</x:v></x:c>",
        ),
        (
            SLIDES,
            "<x:cNvPr id=\"1\" name=\"Box 1\"/>",
            "<x:cNvPr id=\"2\" name=\"Box 2\"/>",
        ),
        (
            SLIDES,
            "<x:cNvPr id=\"0\" name=\"image1.png\"/>",
            "<x:cNvPr id=\"0\" name=\"image2.png\"/>",
        ),
        (
            SLIDES,
            "<x:cNvPr id=\"1\"/><x:t spid=\"1\"/>",
            "<x:cNvPr id=\"7\"/><x:t spid=\"7\"/>",
        ),
        (
            SLIDES,
            "<x:a g=\"{00000000-0000-0000-0000-000000000001}\"/>",
            "<x:a g=\"{00000000-0000-0000-0000-000000000002}\"/>",
        ),
        (
            WORD,
            "<x:r><x:t>ab</x:t></x:r>",
            "<x:r><x:t>a</x:t></x:r><x:r><x:t>b</x:t></x:r>",
        ),
    ];

    #[test]
    fn a_result_may_differ_in_what_the_engine_counts_anew() {
        compared(true, true, ALIKE_IN_THE_END);
        compared(false, false, ALIKE_IN_THE_END);
    }

    #[test]
    fn a_result_may_not_differ_in_what_a_person_sees() {
        compared(
            true,
            false,
            &[
                (
                    SHEET,
                    "<x:row ht=\"1\" customHeight=\"1\"/>",
                    "<x:row ht=\"2\" customHeight=\"1\"/>",
                ),
                (
                    SLIDES,
                    "<x:cNvPr name=\"image1.png\"/>",
                    "<x:cNvPr name=\"image1.gif\"/>",
                ),
                (SHEET, "<x:row r=\"1\" hidden=\"1\"/><x:b/>", "<x:b/>"),
                (SHEET, "<x:row r=\"1\"><x:c/></x:row><x:b/>", "<x:b/>"),
                (
                    SHEET,
                    "<x:row r=\"1\" ht=\"1\" customHeight=\"1\"/><x:b/>",
                    "<x:b/>",
                ),
                (SLIDES, "<x:cm idy=\"1\"/>", "<x:cm idy=\"2\"/>"),
                (SLIDES, "<x:bodyPr anchor=\"b\"/>", "<x:bodyPr/>"),
                (
                    WORD,
                    "<x:anchor relativeHeight=\"10\"/>",
                    "<x:anchor relativeHeight=\"11\"/>",
                ),
                (SHEET, "<x:c><x:v>1</x:v></x:c>", "<x:c><x:v>2</x:v></x:c>"),
                (
                    SHEET,
                    "<x:c t=\"b\"><x:v>1</x:v></x:c>",
                    "<x:c><x:v>1</x:v></x:c>",
                ),
                (
                    SHEET,
                    "<x:d><x:f/><x:v>1</x:v></x:d>",
                    "<x:d><x:f/><x:v>2</x:v></x:d>",
                ),
                (
                    SHEET,
                    "<x:c><x:f/><x:w>1</x:w></x:c>",
                    "<x:c><x:f/><x:w>2</x:w></x:c>",
                ),
                (SHEET, "<x:c u=\"1\"><x:f/></x:c>", "<x:c u=\"2\"><x:f/></x:c>"),
                (SLIDES, "<x:cNvPr name=\"Box\"/>", "<x:cNvPr name=\"Cat\"/>"),
                (SLIDES, "<x:cNvPr descr=\"Box 1\"/>", "<x:cNvPr descr=\"Box 2\"/>"),
                (SLIDES, "<x:other name=\"Box 1\"/>", "<x:other name=\"Box 2\"/>"),
                (
                    SLIDES,
                    "<x:cNvPr id=\"1\"/><x:cNvPr id=\"2\"/><x:t spid=\"1\"/>",
                    "<x:cNvPr id=\"1\"/><x:cNvPr id=\"2\"/><x:t spid=\"2\"/>",
                ),
                (
                    SLIDES,
                    "<x:a g=\"a0000000-0000-0000-0000-00000000000001\"/>",
                    "<x:a g=\"a0000000-0000-0000-0000-00000000000002\"/>",
                ),
                (SLIDES, "<x:a g=\"{1}\"/>", "<x:a g=\"{2}\"/>"),
            ],
        );
    }

    #[test]
    fn numbers_in_names_heights_and_links_are_seen_through() {
        compared(
            false,
            true,
            &[
                (
                    WORD,
                    "<x:docPr id=\"1\" name=\"P1\"/>",
                    "<x:docPr id=\"2\" name=\"P2\"/>",
                ),
                (
                    SHEET_DRAWING,
                    "<x:cNvPr id=\"1\" name=\"P 1\"/>",
                    "<x:cNvPr id=\"2\" name=\"P 5\"/>",
                ),
                (
                    WORD,
                    "<x:s style=\"a;z-index:-1;b\"/>",
                    "<x:s style=\"a;z-index:25;b\"/>",
                ),
                (SLIDES, "<x:p r:id=\"a\"/>", "<x:p r:id=\"b\"/>"),
            ],
        );
        compared(
            false,
            false,
            &[
                (
                    WORD,
                    "<x:docPr id=\"1\" name=\"P1\"/>",
                    "<x:docPr id=\"2\" name=\"P1\"/>",
                ),
                (
                    WORD,
                    "<x:docPr id=\"1\" name=\"P\"/>",
                    "<x:docPr id=\"1\" name=\"Q\"/>",
                ),
                (
                    WORD,
                    "<x:docPr id=\"1\" descr=\"P1\"/>",
                    "<x:docPr id=\"2\" descr=\"P2\"/>",
                ),
                (
                    WORD,
                    "<x:other id=\"1\" name=\"P1\"/>",
                    "<x:other id=\"1\" name=\"P\"/>",
                ),
                (
                    WORD,
                    "<x:s style=\"a;z-index:1;b\"/>",
                    "<x:s style=\"a;z-index:1;c\"/>",
                ),
                (
                    WORD,
                    "<x:s other=\"a;z-index:1;b\"/>",
                    "<x:s other=\"a;z-index:2;b\"/>",
                ),
                (SLIDES, "<x:p r:id=\"a\"/>", "<x:p r:id=\"c\"/>"),
                (SLIDES, "<x:p r:id=\"a\"/>", "<x:p r:id=\"d\"/>"),
            ],
        );
    }

    #[test]
    fn a_slide_number_means_its_slide() {
        let deck = |id: &str, link: &str, named: &str, other: &str| {
            format!("<x:sldId id=\"{id}\" r:id=\"{link}\"/><x:sldId id=\"{named}\"/><x:q val=\"{other}\"/>")
        };
        let of = |main: String| meaning(SLIDES, &main, false);
        let known = of(deck("256", "a", "256", "256"));
        assert_eq!(known, of(deck("300", "b", "300", "256")));
        assert_ne!(known, of(deck("300", "c", "300", "256")));
        assert_ne!(known, of(deck("300", "a", "300", "300")));
        assert_ne!(known, of(deck("300", "a", "256", "256")));
    }

    #[test]
    fn pictures_on_a_sheet_may_change_places_in_the_list_only() {
        let alike = |name: &str, a: &str, b: &str, loose: bool| {
            let of = |inside: &str| meant(&format!("<{name}>{inside}</{name}>"), loose);
            of(a) == of(b)
        };
        for (a, b) in [
            ("<p><to>1</to></p>", "<p><to>2</to></p>"),
            ("<a/><b/>", "<b/><a/>"),
            ("<p><ext cx=\"1\"/></p>", "<p><ext cx=\"2\"/></p>"),
        ] {
            assert!(alike("wsDr", a, b, true), "{a}");
            assert!(!alike("wsDr", a, b, false), "{a}");
            assert!(!alike("other", a, b, true), "{a}");
        }
        assert!(!alike(
            "wsDr",
            "<p><from>1</from></p>",
            "<p><from>2</from></p>",
            true
        ));
        assert!(!alike("wsDr", "<a><b/><c/></a>", "<a><c/><b/></a>", true));
    }
}
