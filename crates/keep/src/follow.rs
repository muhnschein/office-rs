// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::align::align;
use crate::order::{corner, position};
use crate::package::Package;
use crate::parts::RELATIONSHIPS;
use crate::xml::{escape, hash_of, splice, Attr, Edits, Id, Meaning, Tree, ROOT};
use crate::Error;

pub const FILTER: &str = "_xlnm._FilterDatabase";

#[derive(Clone)]
pub struct Sheet {
    pub part: Option<String>,
    pub name: String,
}

pub fn sheets(package: &Package, part: &str, tree: &Tree) -> Vec<Sheet> {
    let rels = package.rels(part);
    let own = |id: Id| {
        let link = |a: &&Attr| tree.attr_key(a).0 == hash_of(RELATIONSHIPS);
        let link = tree.attrs(id).iter().find(link).map(|a| tree.attr_value(a))?;
        rels.iter().find(|r| r.id == link)?.part.clone()
    };
    let list = tree.kid(ROOT, "sheets");
    list.into_iter()
        .flat_map(|list| tree.kids(list))
        .map(|id| Sheet {
            part: own(id),
            name: tree.get(id, "name").unwrap_or_default().into_owned(),
        })
        .collect()
}

pub fn relocated(tree: &Tree, old: &[Sheet], new: &[Sheet]) -> Result<Option<Tree>, Error> {
    let home = |at: &str| {
        let sheet = old.get(at.parse::<usize>().ok()?)?;
        let twin = new
            .iter()
            .position(|s| s.part.is_some() && s.part == sheet.part)?;
        Some((twin, sheet.name == new[twin].name))
    };
    let mut edits = Edits::new();
    let mut settle = |id: Id, a: &Attr, whole: bool| {
        let filter = tree.get(id, "name").as_deref() == Some(FILTER);
        let old = tree.attr_value(a);
        match home(&old).filter(|(_, same_name)| *same_name || !filter) {
            Some((twin, _)) => edits.push((tree.attr_inside(a), twin.to_string())),
            None if whole => edits.push((tree.whole(id), String::new())),
            None => edits.push((tree.attr_whole(a), String::new())),
        }
    };
    for (list, attrs, whole) in [
        ("definedNames", ["localSheetId"].as_slice(), true),
        ("bookViews", &["firstSheet"], false),
    ] {
        let all = tree.kid(ROOT, list).into_iter().flat_map(|list| tree.kids(list));
        for id in all {
            let own = tree
                .attrs(id)
                .iter()
                .filter(|a| attrs.contains(&tree.attr_name(a)));
            own.for_each(|a| settle(id, a, whole));
        }
    }
    if edits.is_empty() {
        return Ok(None);
    }
    Tree::parse(splice(tree.src(), edits)?.into_bytes()).map(Some)
}

pub fn unfiltered(book: &Tree, places: &[usize]) -> Edits {
    let Some(list) = book.kid(ROOT, "definedNames") else {
        return Edits::new();
    };
    let old = |id: &Id| {
        let at = book.get(*id, "localSheetId").and_then(|at| at.parse().ok());
        book.get(*id, "name").as_deref() == Some(FILTER) && at.is_some_and(|at| places.contains(&at))
    };
    let mut gone: Vec<Id> = book.kids(list).filter(old).collect();
    if gone.len() == book.kids(list).count() {
        gone = vec![list];
    }
    let all = gone.into_iter().map(|id| (book.whole(id), String::new()));
    all.collect()
}

fn main_rules(tree: &Tree) -> HashMap<String, Id> {
    let groups = tree
        .kids(ROOT)
        .filter(|k| tree.local(*k) == "conditionalFormatting");
    let marks = groups.flat_map(|group| tree.below(group).map(move |k| (group, k)));
    marks
        .filter(|(_, k)| tree.local(*k) == "id")
        .map(|(group, k)| (tree.leaf_text(k), group))
        .collect()
}

const PLACED: &[&str] = &["conditionalFormatting", "sparkline", "dataValidation"];

struct Placed {
    id: Id,
    key: Option<String>,
    at: Id,
}

fn placed(tree: &Tree) -> Vec<Placed> {
    let rest = tree.kid(ROOT, "extLst").into_iter().flat_map(|k| tree.below(k));
    let read = |id: Id| {
        let rule = tree.kid(id, "cfRule");
        Some(Placed {
            id,
            key: rule.and_then(|rule| Some(tree.get(rule, "id")?.into_owned())),
            at: tree.kid(id, "sqref")?,
        })
    };
    rest.filter(|id| PLACED.contains(&tree.local(*id)))
        .filter_map(read)
        .collect()
}

pub struct Steady {
    row: usize,
    column: usize,
}

impl Steady {
    pub fn moves(&self) -> bool {
        (self.row, self.column) != (usize::MAX, usize::MAX)
    }

    fn holds(&self, places: &str) -> bool {
        let mut corners = places.split([' ', ':']).map(corner);
        corners.all(|c| c.is_some_and(|(row, column)| row <= self.row && column <= self.column))
    }
}

type Lines = BTreeMap<usize, Vec<(usize, u64)>>;

fn filled(tree: &Tree, means: &dyn Meaning) -> [Lines; 2] {
    let mut out = [Lines::new(), Lines::new()];
    for row in tree.kid(ROOT, "sheetData").into_iter().flat_map(|k| tree.kids(k)) {
        for cell in tree.kids(row) {
            let word = tree.kid(cell, "v").and_then(|value| means.text(tree, value));
            let place = position(tree, row).zip(position(tree, cell));
            if let Some(((row, column), word)) = place.zip(word) {
                out[0].entry(row).or_default().push((column, word));
                out[1].entry(column).or_default().push((row, word));
            }
        }
    }
    out
}

type Moves = BTreeSet<(usize, usize)>;

fn follow(old: &Lines, new: &Lines, along: &mut Moves, across: &mut Moves) {
    let key = |line: &Vec<(usize, u64)>| hash_of(line.iter().map(|(_, word)| *word).collect::<Vec<_>>());
    let keys = |lines: &Lines| -> Vec<u64> { lines.values().map(key).collect() };
    let (old_lines, new_lines): (Vec<_>, Vec<_>) = (old.iter().collect(), new.iter().collect());
    for (i, j) in align(&keys(old), &keys(new), &|_, _| 0) {
        let ((was, before), (now, after)) = (old_lines[i], new_lines[j]);
        along.insert((*was, *now));
        across.extend(before.iter().zip(after).map(|((was, _), (now, _))| (*was, *now)));
    }
}

fn last_steady(moves: &Moves) -> usize {
    let first = moves.iter().find(|(was, now)| was != now);
    first.map_or(usize::MAX, |(first, _)| {
        moves.range(..(*first, 0)).last().map_or(0, |(was, _)| *was)
    })
}

pub fn steady(b: (&Tree, &dyn Meaning), n: (&Tree, &dyn Meaning)) -> Steady {
    let ([old_rows, old_columns], [new_rows, new_columns]) = (filled(b.0, b.1), filled(n.0, n.1));
    let (mut rows, mut columns) = (Moves::new(), Moves::new());
    follow(&old_rows, &new_rows, &mut rows, &mut columns);
    follow(&old_columns, &new_columns, &mut columns, &mut rows);
    Steady {
        row: last_steady(&rows),
        column: last_steady(&columns),
    }
}

fn emptied(tree: &Tree, gone: &[Id], all: &[Placed]) -> HashSet<Id> {
    let holds = |id: Id| {
        let mut inside = all.iter().filter(|p| tree.below(id).contains(&p.id));
        inside.all(|p| gone.contains(&p.id))
    };
    let top = |id: &Id| {
        let above = std::iter::successors(Some(*id), |p| tree.parent(*p));
        let own = above.take_while(|p| tree.local(*p) != "extLst");
        own.take_while(|p| holds(*p)).last().unwrap_or(*id)
    };
    gone.iter().map(top).collect()
}

pub struct SheetAfter {
    paired: HashSet<String>,
    known: HashSet<String>,
    ranks: Vec<i64>,
    pub steady: Steady,
}

impl SheetAfter {
    pub fn of(o: &Tree, b: (&Tree, &dyn Meaning), n: (&Tree, &dyn Meaning)) -> SheetAfter {
        let place = |p: Placed| n.0.leaf_text(p.at);
        let own = |id: Id| Some(n.0.get(id, "ref")?.into_owned());
        let linked = (0..n.0.len())
            .filter(|id| matches!(n.0.local(*id), "hyperlink" | "sortState" | "sortCondition"))
            .filter_map(own);
        SheetAfter {
            paired: main_rules(o).into_keys().collect(),
            known: placed(n.0).into_iter().map(place).chain(linked).collect(),
            ranks: priorities(n.0).into_iter().map(|(_, rank)| rank).collect(),
            steady: steady(b, n),
        }
    }

    pub fn settle(&self, new: Tree) -> Result<Tree, Error> {
        let mut edits = self.newer_rules(&new);
        edits.extend(self.ranked_rules(&new));
        if self.steady.moves() {
            edits.extend(self.left_behind(&new));
        }
        mended(new, edits)
    }

    fn left_behind(&self, new: &Tree) -> Edits {
        let refs = |id: Id| new.below(id).filter_map(|k| new.get(k, "ref"));
        let stays = |id: &Id| refs(*id).all(|at| self.known.contains(&*at) || self.steady.holds(&at));
        let links = new.kid(ROOT, "hyperlinks");
        let own: Vec<Id> = links.into_iter().flat_map(|k| new.kids(k)).collect();
        let sorts = (0..new.len()).filter(|id| new.local(*id) == "sortState");
        let mut gone: Vec<Id> = own.iter().copied().filter(|id| !stays(id)).collect();
        if gone.len() == own.len() {
            gone = links.into_iter().collect();
        }
        gone.extend(sorts.filter(|id| !stays(id)));
        let all = gone.into_iter().map(|id| (new.whole(id), String::new()));
        all.collect()
    }

    fn newer_rules(&self, new: &Tree) -> Edits {
        let (all, mains) = (placed(new), main_rules(new));
        let mut edits = Edits::new();
        let mut gone = Vec::new();
        for rule in &all {
            let place = new.leaf_text(rule.at);
            if let Some(key) = rule.key.as_ref().filter(|key| self.paired.contains(*key)) {
                match mains.get(key).and_then(|group| new.get(*group, "sqref")) {
                    Some(now) => edits.push((new.inside(rule.at), escape(&now))),
                    None => gone.push(rule.id),
                }
            } else if !self.known.contains(&place) && !stays(new, rule, &self.steady) {
                gone.push(rule.id);
            }
        }
        let gone = emptied(new, &gone, &all);
        edits.extend(gone.into_iter().map(|id| (new.whole(id), String::new())));
        edits
    }

    fn ranked_rules(&self, new: &Tree) -> Edits {
        let ours = priorities(new);
        let order = |ranks: &[i64]| {
            let mut order: Vec<usize> = (0..ranks.len()).collect();
            order.sort_by_key(|i| ranks[*i]);
            order
        };
        let own: Vec<i64> = ours.iter().map(|(_, rank)| *rank).collect();
        if own.len() != self.ranks.len() || order(&own) == order(&self.ranks) {
            return Edits::new();
        }
        let renumbered = ours.iter().zip(&self.ranks);
        renumbered
            .map(|((a, _), rank)| (new.attr_inside(a), rank.to_string()))
            .collect()
    }
}

fn mended(new: Tree, edits: Edits) -> Result<Tree, Error> {
    if edits.is_empty() {
        return Ok(new);
    }
    Tree::parse(splice(new.src(), edits)?.into_bytes())
}

fn stays(tree: &Tree, rule: &Placed, steady: &Steady) -> bool {
    let source = tree.kid(rule.id, "f").map(|f| tree.leaf_text(f));
    let source = source
        .as_deref()
        .map_or("A1", |f| f.rsplit('!').next().unwrap_or(f));
    steady.holds(&tree.leaf_text(rule.at)) && steady.holds(source)
}

fn own(tree: &Tree, id: Id, name: &str) -> String {
    tree.get(id, name).unwrap_or_default().into_owned()
}

type Counts = HashMap<(bool, String), usize>;

fn add(counts: &mut Counts, key: (bool, String)) -> usize {
    let count = counts.entry(key).or_default();
    *count += 1;
    *count
}

fn marks(tree: &Tree) -> Counts {
    let mut out = Counts::new();
    for id in 0..tree.len() {
        match tree.local(id) {
            "bookmarkStart" => add(&mut out, (true, own(tree, id, "name"))),
            "bookmarkEnd" => add(&mut out, (false, own(tree, id, "id"))),
            _ => 0,
        };
    }
    out
}

fn paragraphs(tree: &Tree) -> Vec<(Id, String)> {
    let all = (0..tree.len()).filter_map(|id| Some((id, tree.get(id, "paraId")?.into_owned())));
    all.collect()
}

pub struct WordAfter {
    marks: Counts,
    single: bool,
}

impl WordAfter {
    pub fn of(o: &Tree) -> WordAfter {
        let mut met = HashSet::new();
        WordAfter {
            marks: marks(o),
            single: paragraphs(o).into_iter().all(|(_, number)| met.insert(number)),
        }
    }

    pub fn settle(&self, new: Tree) -> Result<Tree, Error> {
        let mut edits = self.single_marks(&new);
        if self.single {
            edits.extend(doubled_paragraphs(&new));
        }
        mended(new, edits)
    }

    fn single_marks(&self, new: &Tree) -> Edits {
        let mut met = Counts::new();
        let mut open: HashMap<String, usize> = HashMap::new();
        let mut edits = Edits::new();
        for id in 0..new.len() {
            let starts = new.local(id) == "bookmarkStart";
            if !starts && new.local(id) != "bookmarkEnd" {
                continue;
            }
            let key = (starts, own(new, id, if starts { "name" } else { "id" }));
            let most = self.marks.get(&key).copied().unwrap_or(0);
            let count = add(&mut met, key);
            let left = open.entry(own(new, id, "id")).or_default();
            let kept = count <= most.max(usize::from(starts)) || (!starts && *left > 0);
            if !kept {
                edits.push((new.whole(id), String::new()));
            } else if starts {
                *left += 1;
            } else {
                *left = left.saturating_sub(1);
            }
        }
        edits
    }
}

fn doubled_paragraphs(new: &Tree) -> Edits {
    let mut met = HashSet::new();
    let doubled = paragraphs(new)
        .into_iter()
        .filter(|(_, number)| !met.insert(number.clone()))
        .collect::<Vec<_>>();
    let numbers = doubled.iter().flat_map(|(id, _)| new.attrs(*id));
    numbers
        .filter(|a| matches!(new.attr_local(a), "paraId" | "textId"))
        .map(|a| (new.attr_whole(a), String::new()))
        .collect()
}

fn slides(tree: &Tree) -> HashSet<String> {
    let list = tree.kid(ROOT, "sldIdLst").into_iter().flat_map(|k| tree.kids(k));
    list.map(|id| plain_id(tree, id)).collect()
}

pub struct DeckAfter {
    slides: HashSet<String>,
}

impl DeckAfter {
    pub fn of(o: &Tree) -> DeckAfter {
        DeckAfter { slides: slides(o) }
    }

    pub fn settle(&self, new: Tree) -> Result<Tree, Error> {
        let after = slides(&new);
        let rest = new.kid(ROOT, "extLst").into_iter().flat_map(|k| new.below(k));
        let gone = rest.filter(|id| {
            let at = plain_id(&new, *id);
            new.local(*id) == "sldId" && self.slides.contains(&at) && !after.contains(&at)
        });
        let edits = gone.map(|id| (new.whole(id), String::new())).collect();
        mended(new, edits)
    }
}

pub enum After {
    Sheet(SheetAfter),
    Word(WordAfter),
    Deck(DeckAfter),
    Rest,
}

impl After {
    pub fn settle(&self, new: Tree) -> Result<Tree, Error> {
        match self {
            After::Sheet(sheet) => sheet.settle(new),
            After::Word(word) => word.settle(new),
            After::Deck(deck) => deck.settle(new),
            After::Rest => Ok(new),
        }
    }
}

fn plain_id(tree: &Tree, id: Id) -> String {
    let own = tree.attrs(id).iter().find(|a| tree.attr_name(a) == "id");
    own.map(|a| tree.attr_value(a).into_owned()).unwrap_or_default()
}

fn priorities(tree: &Tree) -> Vec<(&Attr, i64)> {
    let groups = tree
        .kids(ROOT)
        .filter(|k| tree.local(*k) == "conditionalFormatting");
    let own = |rule: Id| {
        let a = tree
            .attrs(rule)
            .iter()
            .find(|a| tree.attr_name(a) == "priority")?;
        Some((a, tree.attr_value(a).parse().ok()?))
    };
    groups
        .flat_map(|group| tree.kids(group))
        .filter_map(own)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruled(priorities: &[i64]) -> Tree {
        let own = |rank: &i64| {
            format!(
                "<conditionalFormatting sqref=\"A1\"><cfRule priority=\"{rank}\"/></conditionalFormatting>"
            )
        };
        let all: String = priorities.iter().map(own).collect();
        Tree::parse(format!("<worksheet>{all}</worksheet>").into_bytes()).unwrap_or_else(|_| unreachable!())
    }

    fn settled(ours: &[i64], wanted: &[i64]) -> Vec<i64> {
        let sheet = SheetAfter {
            paired: HashSet::new(),
            known: HashSet::new(),
            ranks: wanted.to_vec(),
            steady: Steady {
                row: usize::MAX,
                column: usize::MAX,
            },
        };
        let tree = sheet.settle(ruled(ours)).unwrap_or_else(|_| unreachable!());
        priorities(&tree).into_iter().map(|(_, rank)| rank).collect()
    }

    fn parsed(source: &str) -> Tree {
        Tree::parse(source.into()).unwrap_or_else(|_| unreachable!("{source}"))
    }

    #[test]
    fn only_the_filter_names_of_the_given_sheets_go() {
        let name = |name: &str, at: u8| {
            format!("<definedName name=\"{name}\" localSheetId=\"{at}\">A!A1</definedName>")
        };
        let left = |all: &[String]| {
            let source = format!(
                "<workbook><definedNames>{}</definedNames></workbook>",
                all.concat()
            );
            let tree = Tree::parse(source.into()).unwrap_or_else(|_| unreachable!());
            splice(tree.src(), unfiltered(&tree, &[1])).unwrap_or_default()
        };
        let (area, other, own) = (name("Area", 1), name(FILTER, 0), name(FILTER, 1));
        let wanted = left(&[area.clone(), other.clone()]);
        assert!(wanted.contains(&area) && wanted.contains(&other));
        assert_eq!(left(&[area, other, own.clone()]), wanted);
        assert_eq!(left(&[own]), "<workbook></workbook>");
    }

    #[test]
    fn what_moved_in_one_line_is_steady_in_none() {
        let last = |moves: &[(usize, usize)]| last_steady(&moves.iter().copied().collect());
        assert_eq!(last(&[(1, 1), (5, 5), (5, 6), (8, 8)]), 1);
        assert_eq!(last(&[(2, 3)]), 0);
        assert_eq!(last(&[(1, 1), (9, 9)]), usize::MAX);
    }

    #[test]
    fn only_the_id_of_a_rule_leads_to_a_newer_one() {
        let group = "<conditionalFormatting><cfRule><formula>1</formula><x><id>a</id></x></cfRule></conditionalFormatting>";
        let tree = parsed(&format!(
            "<worksheet><other><id>b</id></other>{group}</worksheet>"
        ));
        let keys: Vec<_> = main_rules(&tree).into_keys().collect();
        assert_eq!(keys, ["a"]);
    }

    #[test]
    fn places_of_a_removed_sheet_go_but_the_window_stays() {
        let sheet = |part: &str| Sheet {
            part: Some(part.to_string()),
            name: part.to_string(),
        };
        let book = parsed(
            "<workbook><bookViews><workbookView firstSheet=\"0\" activeTab=\"0\"/></bookViews><definedNames>\
             <definedName name=\"a\" localSheetId=\"0\"/><definedName name=\"b\" localSheetId=\"1\"/>\
             </definedNames></workbook>",
        );
        let new = relocated(&book, &[sheet("one"), sheet("two")], &[sheet("two")]);
        let new = new.ok().flatten().map(|t| t.src().to_string());
        let wanted = "<workbook><bookViews><workbookView  activeTab=\"0\"/></bookViews><definedNames>\
             <definedName name=\"b\" localSheetId=\"0\"/></definedNames></workbook>";
        assert_eq!(new.as_deref(), Some(wanted));
    }

    #[test]
    fn rules_are_applied_in_the_wanted_order() {
        assert_eq!(settled(&[2, 4, 9], &[2, 1, 3]), [2, 1, 3]);
    }

    #[test]
    fn rules_in_the_wanted_order_keep_their_numbers() {
        assert_eq!(settled(&[7, 4, 9], &[2, 1, 3]), [7, 4, 9]);
        assert_eq!(settled(&[2, 4], &[2, 1, 3]), [2, 4]);
    }

    const START: &str = "<bookmarkStart id=\"1\" name=\"a\"/>";
    const AGAIN: &str = "<bookmarkStart id=\"2\" name=\"a\"/>";
    const OTHER: &str = "<bookmarkStart id=\"3\" name=\"b\"/>";
    const END: &str = "<bookmarkEnd id=\"1\"/>";
    const AGAIN_END: &str = "<bookmarkEnd id=\"2\"/>";
    const OTHER_END: &str = "<bookmarkEnd id=\"3\"/>";

    fn body(all: &[&str]) -> Tree {
        let source = format!("<body>{}</body>", all.concat());
        Tree::parse(source.into_bytes()).unwrap_or_else(|_| unreachable!())
    }

    fn tidied(old: &[&str], new: &[&str], wanted: &[&str]) {
        let got = WordAfter::of(&body(old)).settle(body(new));
        let got = got.unwrap_or_else(|_| unreachable!());
        assert_eq!(got.src(), body(wanted).src());
    }

    #[test]
    fn a_second_bookmark_of_one_name_goes_with_its_end() {
        let old = [START, END, OTHER, OTHER_END];
        tidied(&old, &old, &old);
        let doubled = [START, END, OTHER, AGAIN, AGAIN_END, OTHER_END];
        tidied(&old, &doubled, &old);
        tidied(&old, &[START, START, END, END], &[START, END]);
        tidied(&old, &[START, END, END], &[START, END]);
        tidied(
            &[],
            &[START, OTHER, OTHER_END, END],
            &[START, OTHER, OTHER_END, END],
        );
    }

    #[test]
    fn marks_the_original_had_too_many_of_stay() {
        let old = [END, START, AGAIN, AGAIN_END, END];
        tidied(&old, &old, &old);
        tidied(&old, &[&old[..], &[AGAIN]].concat(), &old);
    }

    #[test]
    fn paragraph_numbers_stay_single_if_they_were() {
        let (one, two) = ("<p paraId=\"1\" textId=\"7\" x=\"y\"/>", "<p paraId=\"2\"/>");
        let bare = "<p   x=\"y\"/>";
        tidied(&[one, two], &[one, two, one], &[one, two, bare]);
        tidied(&[one, one], &[one, two, one], &[one, two, one]);
    }
}
