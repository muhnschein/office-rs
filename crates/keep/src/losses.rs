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

fn add(facts: &mut Facts, kind: Kind, count: i64) {
    let sum = facts.entry(kind).or_default();
    *sum = sum.saturating_add(count);
}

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
            let letters = i64::try_from(letters).unwrap_or(i64::MAX);
            add(facts, Kind::Text, sign.saturating_mul(letters));
        }
        if let Some(kind) = element_kind(tree, id) {
            add(facts, kind, sign);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Missing {
    Counts,
    CountsBelowKept,
    Ignored,
}

const HOLDERS: &[&str] = &["drawing", "vmlDrawing"];

fn below_kept(package: &Package, other: &Package) -> HashSet<String> {
    let mut homes: Vec<String> = package.reach().into_keys().filter(|p| other.has(p)).collect();
    homes.push(String::new());
    let mut out = HashSet::new();
    while let Some(home) = homes.pop() {
        for rel in package.rels(&home).iter() {
            let Some(part) = &rel.part else { continue };
            if out.insert(part.clone()) && !other.has(part) && HOLDERS.contains(&rel.short()) {
                homes.push(part.clone());
            }
        }
    }
    out
}

fn measure(package: &Package, other: &Package, sign: i64, missing: Missing, facts: &mut Facts) {
    let mut met = HashSet::new();
    let kept = match missing {
        Missing::CountsBelowKept => below_kept(package, other),
        _ => HashSet::new(),
    };
    let shared = |part: &str| package.print(part).is_some() && package.print(part) == other.print(part);
    let read = |part: &str, short: &str| short != "sharedStrings" && is_xml(part) && !shared(part);
    for (part, short) in package.reach() {
        let gone = missing != Missing::Counts && !other.has(&part);
        if gone && short != "signature" && !kept.contains(&part) {
            continue;
        }
        if let Some(kind) =
            listed(PARTS, &short).filter(|kind| *kind != Kind::Pictures || met.insert(package.print(&part)))
        {
            add(facts, kind, sign);
        }
        if (!gone || HOLDERS.contains(&short.as_str())) && read(&part, &short) {
            count_part(package, &part, short == "worksheet", sign, facts);
        }
    }
}

fn count_part(package: &Package, part: &str, sheet: bool, sign: i64, facts: &mut Facts) {
    match package.tree(part) {
        Ok(tree) => count(&tree, sign, sheet, facts),
        Err(_) if sign > 0 => add(facts, Kind::Unknown, 1),
        Err(_) => {}
    }
}

fn gone(from: &Package, to: &Package, missing: Missing) -> Facts {
    let mut facts = Facts::new();
    measure(from, to, 1, missing, &mut facts);
    measure(to, from, -1, Missing::Counts, &mut facts);
    let turned = facts.get(&Kind::Links).copied().unwrap_or(0).min(0);
    facts
        .entry(Kind::Fields)
        .and_modify(|fields| *fields = fields.saturating_add(turned));
    facts
}

fn chart_sheets(package: &Package) -> usize {
    let all = package.reach().into_values();
    all.filter(|kind| kind == "chartsheet").count()
}

fn wish(baseline: &Package, edited: &Package, missing: Missing) -> (Facts, usize) {
    let mut facts = gone(baseline, edited, Missing::Counts);
    facts.remove(&Kind::Unknown);
    if missing == Missing::Ignored {
        facts.retain(|_, count| *count > 0);
    }
    (facts, chart_sheets(baseline).saturating_sub(chart_sheets(edited)))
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
    let missing = match how {
        How::EngineOnly => Missing::Counts,
        How::PartsReplaced => Missing::CountsBelowKept,
        _ => Missing::Ignored,
    };
    let opened = baseline.map(|bytes| Package::open(bytes, most));
    let (wanted, sheets) = match (opened, Package::open(edited, most)) {
        (Some(Ok(b)), Ok(n)) => wish(&b, &n, missing),
        _ => (Facts::new(), 0),
    };
    let mut facts = gone(&o, &m, missing);
    for (kind, count) in wanted {
        add(&mut facts, kind, count.saturating_neg());
    }
    if o.hides_links() {
        add(&mut facts, Kind::Unknown, 1);
    }
    let left = |(kind, count): (Kind, i64)| Some((kind, usize::try_from(count).ok()?));
    let mut counts: BTreeMap<Kind, usize> = facts.into_iter().filter_map(left).collect();
    let charts = counts.entry(Kind::Charts).or_default();
    *charts = charts.saturating_add(sheets);
    counts.retain(|_, count| *count > 0);
    let mut out: Vec<Loss> = counts
        .into_iter()
        .map(|(kind, count)| Loss { kind, count })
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
            let tree = Tree::parse(source.into_bytes()).expect(element);
            assert_eq!(element_kind(&tree, 1), wanted, "{element}");
        }
    }

    #[test]
    fn letters_count_without_spaces_and_copies_for_old_readers() {
        let source = "<r><t>a b</t><delText>c</delText><t><x/></t><Fallback><t>d</t></Fallback><t>e</t></r>";
        let tree = Tree::parse(source.into()).unwrap();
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
        gone(&opened(&from), &opened(&to), Missing::Counts)
    }

    #[test]
    fn a_field_that_became_a_link_is_no_loss() {
        let (field, link) = ("<fldChar fldCharType=\"begin\"/>", "<hyperlink/>");
        let body = |inside: &[&str]| format!("<body>{}</body>", inside.concat());
        let fields = |from: &[&str], to: &[&str]| {
            let facts = missing(&body(from), &body(to));
            facts.get(&Kind::Fields).copied().filter(|left| *left > 0)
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

    #[test]
    fn what_a_kept_part_held_is_missed_unless_its_holder_went_too() {
        let links = |all: &[(&str, &str)]| {
            let row = |(at, (kind, target)): (usize, &(&str, &str))| {
                format!("<Relationship Id=\"r{at}\" Type=\"x/{kind}\" Target=\"{target}\"/>")
            };
            let rows: String = all.iter().enumerate().map(row).collect();
            format!("<Relationships>{rows}</Relationships>")
        };
        let file = |slides: &[(&str, &str)], controls: &[&str]| {
            let main = links(&[("officeDocument", "main.xml")]);
            let (own, control) = (links(slides), links(&[("control", "control.xml")]));
            let mut parts = vec![
                ("[Content_Types].xml", "<Types/>"),
                ("_rels/.rels", &main),
                ("main.xml", "<a/>"),
            ];
            parts.push(("_rels/main.xml.rels", &own));
            parts.extend(slides.iter().map(|(_, at)| (*at, "<hyperlink/>")));
            parts.extend(controls.iter().map(|at| (*at, control.as_str())));
            parts.extend(controls.first().map(|_| ("control.xml", "<c/>")));
            zipped(&parts)
        };
        let (one, two) = (("slide", "one.xml"), ("slide", "two.xml"));
        let original = file(&[one, two], &["_rels/one.xml.rels"]);
        let of = |left: Vec<u8>, missing: Missing| gone(&opened(&original), &opened(&left), missing);
        let control = Facts::from([(Kind::Controls, 1)]);
        assert_eq!(of(file(&[one, two], &[]), Missing::CountsBelowKept), control);
        assert_eq!(of(file(&[one, two], &[]), Missing::Ignored), Facts::new());
        assert_eq!(of(file(&[two], &[]), Missing::CountsBelowKept), Facts::new());
        let all = Facts::from([(Kind::Controls, 1), (Kind::Links, 1)]);
        assert_eq!(of(file(&[two], &[]), Missing::Counts), all);
    }
}
