// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{BTreeMap, HashSet};

use crate::follow::FILTER;
use crate::package::{is_xml, Package};
use crate::xml::{Id, Tree};
use crate::How;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Text,
    Cells,
    Pictures,
    Drawings,
    Charts,
    Diagrams,
    Embedded,
    Macros,
    Controls,
    Media,
    Comments,
    TrackedChanges,
    Notes,
    Fields,
    Equations,
    ContentControls,
    Links,
    Bookmarks,
    Animations,
    Transitions,
    FormatRules,
    Validations,
    Names,
    PivotTables,
    Signatures,
    Properties,
    Formatting,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loss {
    pub kind: Kind,
    pub count: usize,
}

type Facts = BTreeMap<Kind, i64>;

const PARTS: &[(&str, Kind)] = &[
    ("image", Kind::Pictures),
    ("chart", Kind::Charts),
    ("chartEx", Kind::Charts),
    ("diagramData", Kind::Diagrams),
    ("oleObject", Kind::Embedded),
    ("package", Kind::Embedded),
    ("vbaProject", Kind::Macros),
    ("control", Kind::Controls),
    ("ctrlProp", Kind::Controls),
    ("audio", Kind::Media),
    ("video", Kind::Media),
    ("media", Kind::Media),
    ("pivotTable", Kind::PivotTables),
    ("signature", Kind::Signatures),
];

fn listed(list: &[(&str, Kind)], name: &str) -> Option<Kind> {
    list.iter()
        .find(|(known, _)| *known == name)
        .map(|(_, kind)| *kind)
}

const CHANGES: &[&str] = &[
    "ins",
    "del",
    "moveFrom",
    "moveTo",
    "rPrChange",
    "pPrChange",
    "cellIns",
    "cellDel",
];

const ELEMENTS: &[(&str, Kind)] = &[
    ("docPr", Kind::Drawings),
    ("oneCellAnchor", Kind::Drawings),
    ("twoCellAnchor", Kind::Drawings),
    ("absoluteAnchor", Kind::Drawings),
    ("pict", Kind::Drawings),
    ("comment", Kind::Comments),
    ("threadedComment", Kind::Comments),
    ("cm", Kind::Comments),
    ("fldSimple", Kind::Fields),
    ("fld", Kind::Fields),
    ("oMath", Kind::Equations),
    ("sdt", Kind::ContentControls),
    ("hyperlink", Kind::Links),
    ("hlinkClick", Kind::Links),
    ("timing", Kind::Animations),
    ("transition", Kind::Transitions),
    ("sparkline", Kind::Charts),
    ("dataValidation", Kind::Validations),
    ("property", Kind::Properties),
];

const EFFECTS: &[&str] = &[
    "anim",
    "animClr",
    "animEffect",
    "animMotion",
    "animRot",
    "animScale",
    "audio",
    "set",
    "video",
];

const FRAMES: &[&str] = &["nvSpPr", "nvPicPr", "nvCxnSpPr", "nvGraphicFramePr"];

fn element_kind(tree: &Tree, id: Id) -> Option<Kind> {
    let local = tree.local(id);
    let is = |name: &str, value: &str| tree.get(id, name).as_deref() == Some(value);
    let has = |name: &str| tree.get(id, name).is_some();
    let special = [
        (
            Kind::Cells,
            local == "c" && tree.kids(id).any(|k| matches!(tree.local(k), "v" | "f" | "is")),
        ),
        (Kind::Drawings, FRAMES.contains(&local) && tree.prefix(id) == "p"),
        (Kind::TrackedChanges, CHANGES.contains(&local) && has("author")),
        (
            Kind::Notes,
            matches!(local, "footnote" | "endnote") && !has("type"),
        ),
        (Kind::Fields, local == "fldChar" && is("fldCharType", "begin")),
        (
            Kind::FormatRules,
            local == "cfRule" && (has("priority") || !has("id")),
        ),
        (Kind::Names, local == "definedName" && !is("name", FILTER)),
        (
            Kind::Animations,
            EFFECTS.contains(&local) && tree.prefix(id) == "p",
        ),
        (
            Kind::Bookmarks,
            local == "bookmarkStart" && !is("name", "_GoBack"),
        ),
    ];
    let special = special.iter().find(|(_, holds)| *holds).map(|(kind, _)| *kind);
    special.or_else(|| listed(ELEMENTS, local))
}

fn count(tree: &Tree, sign: i64, sheet: bool, facts: &mut Facts) {
    let mut hidden = 0;
    for id in 0..tree.len() {
        if tree.local(id) == "Fallback" {
            hidden = tree.below(id).end;
        }
        if id < hidden {
            continue;
        }
        if !sheet && matches!(tree.local(id), "t" | "delText") && tree.is_leaf(id) {
            let letters = tree.leaf_text(id).chars().filter(|c| !c.is_whitespace()).count();
            *facts.entry(Kind::Text).or_default() += sign * letters as i64;
        }
        if let Some(kind) = element_kind(tree, id) {
            *facts.entry(kind).or_default() += sign;
        }
    }
}

fn measure(package: &Package, other: &Package, sign: i64, dropped: bool, facts: &mut Facts) {
    let mut met = HashSet::new();
    let shared = |part: &str| package.print(part).is_some() && package.print(part) == other.print(part);
    let read = |part: &str, short: &str| short != "sharedStrings" && is_xml(part) && !shared(part);
    for (part, short) in package.reach() {
        if dropped && short != "signature" && !other.has(&part) {
            continue;
        }
        if let Some(kind) =
            listed(PARTS, &short).filter(|kind| *kind != Kind::Pictures || met.insert(package.print(&part)))
        {
            *facts.entry(kind).or_default() += sign;
        }
        match read(&part, &short).then(|| package.tree(&part)) {
            Some(Ok(tree)) => count(&tree, sign, short == "worksheet", facts),
            Some(Err(_)) if sign > 0 => *facts.entry(Kind::Unknown).or_default() += 1,
            _ => {}
        }
    }
}

fn gone(from: &Package, to: &Package, dropped: bool) -> Facts {
    let mut facts = Facts::new();
    measure(from, to, 1, dropped, &mut facts);
    measure(to, from, -1, false, &mut facts);
    let turned = facts.get(&Kind::Links).copied().unwrap_or(0).min(0);
    facts.entry(Kind::Fields).and_modify(|fields| *fields += turned);
    facts.retain(|_, count| *count > 0);
    facts
}

pub fn lost(
    original: &[u8],
    baseline: Option<&[u8]>,
    edited: &[u8],
    result: &[u8],
    how: How,
    rough: bool,
    most: usize,
) -> Vec<Loss> {
    if how == How::Untouched {
        return Vec::new();
    }
    let unknown = vec![Loss {
        kind: Kind::Unknown,
        count: 1,
    }];
    let (Ok(o), Ok(m)) = (Package::open(original, most), Package::open(result, most)) else {
        return unknown;
    };
    let opened = baseline.map(|bytes| Package::open(bytes, most));
    let mut wanted = match (opened, Package::open(edited, most)) {
        (Some(Ok(b)), Ok(n)) => gone(&b, &n, false),
        _ => Facts::new(),
    };
    wanted.remove(&Kind::Unknown);
    let mut out: Vec<Loss> = gone(&o, &m, how != How::EngineOnly)
        .into_iter()
        .filter_map(|(kind, count)| {
            let count = usize::try_from(count - wanted.get(&kind).copied().unwrap_or(0)).ok()?;
            (count > 0).then_some(Loss { kind, count })
        })
        .collect();
    if rough {
        out.push(Loss {
            kind: Kind::Formatting,
            count: 1,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::{opened, zipped};

    #[test]
    fn elements_are_counted_as_what_they_are() {
        for (element, wanted) in [
            ("<c><v/></c>", Some(Kind::Cells)),
            ("<c><is/></c>", Some(Kind::Cells)),
            ("<c><x/></c>", None),
            ("<d><v/></d>", None),
            ("<p:nvSpPr/>", Some(Kind::Drawings)),
            ("<a:nvSpPr/>", None),
            ("<p:cNvPr/>", None),
            ("<ins author=\"a\"/>", Some(Kind::TrackedChanges)),
            ("<ins/>", None),
            ("<x author=\"a\"/>", None),
            ("<footnote id=\"1\"/>", Some(Kind::Notes)),
            ("<endnote id=\"1\"/>", Some(Kind::Notes)),
            ("<footnote type=\"separator\"/>", None),
            ("<fldChar fldCharType=\"begin\"/>", Some(Kind::Fields)),
            ("<fldChar fldCharType=\"end\"/>", None),
            ("<x fldCharType=\"begin\"/>", None),
            ("<cfRule priority=\"1\" id=\"a\"/>", Some(Kind::FormatRules)),
            ("<cfRule/>", Some(Kind::FormatRules)),
            ("<cfRule id=\"a\"/>", None),
            ("<x priority=\"1\"/>", None),
            ("<definedName name=\"a\"/>", Some(Kind::Names)),
            ("<definedName name=\"_xlnm._FilterDatabase\"/>", None),
            ("<p:anim/>", Some(Kind::Animations)),
            ("<a:anim/>", None),
            ("<p:x/>", None),
            ("<bookmarkStart name=\"a\"/>", Some(Kind::Bookmarks)),
            ("<bookmarkStart name=\"_GoBack\"/>", None),
            ("<hyperlink/>", Some(Kind::Links)),
        ] {
            let source = format!("<r xmlns:p=\"p\" xmlns:a=\"a\">{element}</r>");
            let tree = Tree::parse(source.into_bytes()).unwrap_or_else(|_| unreachable!("{element}"));
            assert_eq!(element_kind(&tree, 1), wanted, "{element}");
        }
    }

    #[test]
    fn letters_count_without_spaces_and_copies_for_old_readers() {
        let source = "<r><t>a b</t><delText>c</delText><t><x/></t><Fallback><t>d</t></Fallback><t>e</t></r>";
        let tree = Tree::parse(source.into()).unwrap_or_else(|_| unreachable!());
        let mut facts = Facts::new();
        count(&tree, 2, false, &mut facts);
        assert_eq!(facts, Facts::from([(Kind::Text, 8)]));
        count(&tree, 1, true, &mut facts);
        assert_eq!(facts, Facts::from([(Kind::Text, 8)]));
    }

    fn missing(from: &str, to: &str) -> Facts {
        let kind = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
        let links = format!(
            "<Relationships><Relationship Id=\"a\" Type=\"{kind}\" Target=\"a.xml\"/></Relationships>"
        );
        let file = |text: &str| {
            zipped(&[
                ("[Content_Types].xml", "<Types/>"),
                ("_rels/.rels", &links),
                ("a.xml", text),
            ])
        };
        let (from, to) = (file(from), file(to));
        gone(&opened(&from), &opened(&to), false)
    }

    #[test]
    fn a_field_that_became_a_link_is_no_loss() {
        let (field, link) = ("<fldChar fldCharType=\"begin\"/>", "<hyperlink/>");
        let body = |inside: &[&str]| format!("<body>{}</body>", inside.concat());
        let fields = |from: &[&str], to: &[&str]| {
            let facts = missing(&body(from), &body(to));
            facts.get(&Kind::Fields).copied()
        };
        assert_eq!(fields(&[field], &[]), Some(1));
        assert_eq!(fields(&[field], &[link]), None);
        assert_eq!(fields(&[field, field], &[link]), Some(1));
        assert_eq!(fields(&[field, link], &[]), Some(1));
    }

    #[test]
    fn only_an_unreadable_original_hides_a_loss() {
        let hidden = Facts::from([(Kind::Unknown, 1)]);
        assert_eq!(missing("<a", "<a/>"), hidden);
        assert_eq!(missing("<a/>", "<a"), Facts::new());
    }
}
