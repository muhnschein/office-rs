// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{HashMap, HashSet};

use crate::order::{corner, position};
use crate::weave::Weave;
use crate::xml::{splice, Edits, Id, Tree, ROOT};
use crate::Error;

type Cell = ((usize, usize), Id);

pub struct Cells(Vec<Cell>);

impl Cells {
    pub fn of(tree: &Tree) -> Cells {
        let all = (0..tree.len()).filter(|id| tree.local(*id) == "c");
        let mut all: Vec<Cell> = all
            .filter_map(|id| Some((corner(&tree.get(id, "r")?)?, id)))
            .collect();
        all.sort_unstable();
        Cells(all)
    }

    fn find(&self, place: (usize, usize)) -> Option<Id> {
        let i = self.0.binary_search_by_key(&place, |(at, _)| *at).ok()?;
        Some(self.0[i].1)
    }

    pub fn shared<'c>(&'c self, other: &'c Cells) -> impl Iterator<Item = (Id, Id)> + 'c {
        let mut left = other.0.iter().peekable();
        self.0.iter().filter_map(move |(place, id)| {
            while left.next_if(|(at, _)| at < place).is_some() {}
            let (_, twin) = left.peek().filter(|(at, _)| at == place)?;
            Some((*id, *twin))
        })
    }
}

pub fn numbered(tree: &Tree) -> Result<Option<Tree>, Error> {
    let mut edits = Vec::new();
    for data in tree.kids(ROOT).filter(|k| tree.local(*k) == "sheetData") {
        let mut row = 0;
        for r in tree.kids(data) {
            row = number(tree, r, row, &mut edits, |at| at.to_string());
            let mut column = 0;
            for c in tree.kids(r) {
                column = number(tree, c, column, &mut edits, |at| format!("{}{row}", letters(at)));
            }
        }
    }
    if edits.is_empty() {
        return Ok(None);
    }
    Tree::parse(splice(tree.src(), edits)?.into_bytes()).map(Some)
}

pub struct Changed {
    pub rules: bool,
    pub choices: bool,
}

impl Changed {
    pub fn between(b: &Tree, n: &Tree) -> Changed {
        let differs = |name| sources(b, name) != sources(n, name);
        Changed {
            rules: differs("conditionalFormatting"),
            choices: differs("dataValidations"),
        }
    }
}

fn sources<'t>(tree: &'t Tree, name: &str) -> Vec<&'t str> {
    let groups = tree.kids(ROOT).filter(|k| tree.local(*k) == name);
    groups.map(|k| &tree.src()[tree.whole(k)]).collect()
}

pub fn settled(tree: &Tree, changed: &Changed) -> Result<Option<Tree>, Error> {
    let mut edits = Edits::new();
    let mut next: HashMap<Id, Id> = HashMap::new();
    for id in (0..tree.len()).rev() {
        let Some(parent) = tree.parent(id) else { continue };
        if tree.local(id) == "p" && !tree.self_closing(id) {
            next.insert(parent, id);
        }
        let loose = matches!(tree.local(id), "commentRangeStart" | "commentRangeEnd");
        let Some(next) = next
            .get(&parent)
            .filter(|_| loose && BLOCK_LEVEL.contains(&tree.local(parent)))
        else {
            continue;
        };
        let at = tree
            .kid(*next, "pPr")
            .map_or(tree.inside(*next).start, |k| tree.whole(k).end);
        edits.push((at..at, tree.src()[tree.whole(id)].to_string()));
        edits.push((tree.whole(id), String::new()));
    }
    edits.reverse();
    if changed.rules {
        split_rules(tree, &mut edits)?;
    }
    if changed.choices {
        clear_choices(tree, &mut edits);
    }
    if edits.is_empty() {
        return Ok(None);
    }
    Tree::parse(splice(tree.src(), edits)?.into_bytes()).map(Some)
}

fn clear_choices(tree: &Tree, edits: &mut Edits) {
    let Some(rest) = tree.kid(ROOT, "extLst") else {
        return;
    };
    let Some(newer) = tree
        .kids(rest)
        .find(|ext| tree.kid(*ext, "dataValidations").is_some())
    else {
        return;
    };
    let gone = if tree.kids(rest).count() == 1 { rest } else { newer };
    let known = tree.kid(ROOT, "dataValidations");
    edits.extend(
        known
            .into_iter()
            .chain([gone])
            .map(|id| (tree.whole(id), String::new())),
    );
}

const COPIES: usize = 1 << 20;

fn split_rules(tree: &Tree, edits: &mut Edits) -> Result<(), Error> {
    let mut left = tree.src().len().saturating_mul(8).max(COPIES);
    for group in tree
        .kids(ROOT)
        .filter(|k| tree.local(*k) == "conditionalFormatting")
    {
        let open = &tree.src()[tree.open(group)];
        let close = format!("</{}>", tree.qname(group));
        for rule in tree.kids(group).filter(|k| tree.local(*k) == "cfRule").skip(1) {
            left = left.checked_sub(open.len()).ok_or(Error::TooLarge)?;
            let at = tree.whole(rule).start;
            edits.push((at..at, format!("{close}{open}")));
        }
    }
    Ok(())
}

const BLOCK_LEVEL: &[&str] = &[
    "body",
    "tc",
    "sdtContent",
    "hdr",
    "ftr",
    "footnote",
    "endnote",
    "comment",
    "txbxContent",
];

fn number(tree: &Tree, id: Id, before: usize, edits: &mut Edits, name: impl Fn(usize) -> String) -> usize {
    if let Some(own) = position(tree, id) {
        return own;
    }
    let (at, next) = (tree.name_end(id), before.saturating_add(1));
    edits.push((at..at, format!(" r=\"{}\"", name(next))));
    next
}

fn letters(column: usize) -> String {
    let mut out = Vec::new();
    let mut left = column;
    while left > 0 {
        out.push(char::from(b'A' + ((left - 1) % 26) as u8));
        left = (left - 1) / 26;
    }
    out.iter().rev().collect()
}

struct Shared {
    formula: Id,
    at: (usize, usize),
    group: String,
    first: bool,
}

fn shared(tree: &Tree, (at, cell): &Cell) -> Option<Shared> {
    let formula = tree
        .kid(*cell, "f")
        .filter(|f| tree.get(*f, "t").as_deref() == Some("shared"))?;
    Some(Shared {
        formula,
        at: *at,
        group: tree.get(formula, "si")?.into_owned(),
        first: tree.get(formula, "ref").is_some(),
    })
}

pub fn unshared(o: &Tree, b: &Tree, n: &Tree) -> Result<Option<Tree>, Error> {
    let ours: Vec<Shared> = Cells::of(o).0.iter().filter_map(|cell| shared(o, cell)).collect();
    if ours.is_empty() {
        return Ok(None);
    }
    let (old, new) = (Cells::of(b), Cells::of(n));
    let formula = |tree: &Tree, cells: &Cells, at| {
        let own = tree.kid(cells.find(at)?, "f")?;
        Some(tree.src()[tree.inside(own)].to_string())
    };
    let firsts = ours.iter().filter(|s| s.first);
    let broken: HashSet<&str> = firsts
        .filter(|s| formula(b, &old, s.at) != formula(n, &new, s.at))
        .map(|s| s.group.as_str())
        .collect();
    let mut edits = Edits::new();
    for s in ours.iter().filter(|s| broken.contains(s.group.as_str())) {
        let own = formula(b, &old, s.at).ok_or(Error::Conflict)?;
        let name = o.qname(s.formula);
        edits.push((o.whole(s.formula), format!("<{name}>{own}</{name}>")));
    }
    if edits.is_empty() {
        return Ok(None);
    }
    Tree::parse(splice(o.src(), edits)?.into_bytes()).map(Some)
}

impl Weave<'_> {
    pub fn cell(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let same = b.is_some_and(|b| self.same_content(b, n));
        let home = self.refs.home(self.n, n).filter(|_| !same);
        match home {
            Some(home) => self.put_style(o, &home),
            None => self.style(o, b, n)?,
        }
        if same {
            return Ok(());
        }
        self.fill_cell(o, b, n)
    }

    fn put_style(&mut self, o: Id, home: &str) {
        let known = self.o.attrs(o).iter().find(|a| self.o.attr_name(a) == "s");
        let edit = match known {
            Some(a) if home == "0" => (self.o.attr_whole(a), String::new()),
            Some(a) => (self.o.attr_inside(a), home.to_string()),
            None if home == "0" => return,
            None => {
                let at = self.o.name_end(o);
                (at..at, format!(" s=\"{home}\""))
            }
        };
        self.edits.push(edit);
    }

    fn style(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let style = self.n.attrs(n).iter().find(|a| self.n.attr_name(a) == "s");
        match style {
            Some(a) if b.is_none_or(|b| !self.same_attr(b, n, a)) => self.set_attr(o, n, a)?,
            None if b.is_some_and(|b| self.b.get(b, "s").is_some()) => self.drop_attr(o, "s"),
            _ => {}
        }
        Ok(())
    }

    fn same_content(&self, b: Id, n: Id) -> bool {
        self.b.get(b, "t") == self.n.get(n, "t")
            && self
                .b
                .kids(b)
                .map(|k| self.meaning_b(k))
                .eq(self.n.kids(n).map(|k| self.meaning_n(k)))
    }

    fn same_formula(&self, b: Option<Id>, n: Id) -> bool {
        match (b.and_then(|b| self.b.kid(b, "f")), self.n.kid(n, "f")) {
            (Some(old), Some(new)) => self.meaning_b(old) == self.meaning_n(new),
            _ => false,
        }
    }

    fn fill_cell(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let kind = self.n.attrs(n).iter().find(|a| self.n.attr_name(a) == "t");
        match kind {
            Some(a) => self.set_attr(o, n, a)?,
            None => self.drop_attr(o, "t"),
        }
        self.drop_attr(o, "vm");
        let mut inside = String::new();
        let formula = self.o.kid(o, "f").filter(|_| self.same_formula(b, n));
        match formula {
            Some(f) => inside.push_str(&self.o.src()[self.o.whole(f)]),
            None => self.spill(o, n)?,
        }
        for k in self
            .n
            .kids(n)
            .filter(|k| formula.is_none() || self.n.local(*k) != "f")
            .collect::<Vec<_>>()
        {
            inside.push_str(&self.emit(k, o)?);
        }
        if let Some(rest) = self.o.kid(o, "extLst") {
            inside.push_str(&self.o.src()[self.o.whole(rest)]);
        }
        self.set_inside(o, inside);
        Ok(())
    }

    fn spill(&mut self, o: Id, n: Id) -> Result<(), Error> {
        let spills = self.n.attrs(n).iter().find(|a| self.n.attr_name(a) == "cm");
        match spills {
            None => self.drop_attr(o, "cm"),
            Some(a) if self.o.get(o, "cm").is_none() => self.set_attr(o, n, a)?,
            Some(_) => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STILL: Changed = Changed {
        rules: false,
        choices: false,
    };

    fn tree(source: &str) -> Tree {
        Tree::parse(source.into()).unwrap_or_else(|_| unreachable!("{source}"))
    }

    fn turned(source: &str, turn: impl Fn(&Tree) -> Result<Option<Tree>, Error>) -> Option<String> {
        let new = turn(&tree(source)).unwrap_or_else(|_| unreachable!("{source}"));
        new.map(|new| new.src().to_string())
    }

    #[test]
    fn columns_have_letters() {
        for (column, wanted) in [
            (1, "A"),
            (26, "Z"),
            (27, "AA"),
            (52, "AZ"),
            (702, "ZZ"),
            (16_384, "XFD"),
        ] {
            assert_eq!(letters(column), wanted);
        }
    }

    #[test]
    fn a_comment_mark_between_paragraphs_goes_into_the_next_one() {
        let (from, to) = ("<commentRangeStart/>", "<commentRangeEnd/>");
        let moved = |inside: &str| turned(&format!("<body>{inside}</body>"), |t| settled(t, &STILL));
        let into = |inside: &str| Some(format!("<body>{inside}</body>"));
        assert_eq!(
            moved(&format!("{from}<p>a</p>{to}")),
            into(&format!("<p>{from}a</p>{to}"))
        );
        let settled = format!("<p><pPr/>{from}{to}a</p>");
        assert_eq!(moved(&format!("{from}{to}<p><pPr/>a</p>")), into(&settled));
        assert_eq!(
            moved(&format!("{from}<p/><p>a</p>")),
            into(&format!("<p/><p>{from}a</p>"))
        );
        assert_eq!(moved(&format!("{from}<q>a</q>")), None);
        assert_eq!(moved(&format!("{from}<p/>")), None);
        assert_eq!(moved(&format!("<p>{from}<p>a</p></p>")), None);
        assert_eq!(moved("<other/><p>a</p>"), None);
    }

    #[test]
    fn cells_are_found_by_their_place() {
        let sheet = |cells: &str| tree(&format!("<s><row>{cells}</row></s>"));
        let (one, two) = (
            sheet("<c r=\"B1\"/><c r=\"A1\"/><c r=\"A2\"/><d r=\"C1\"/><c/>"),
            sheet("<c r=\"A2\"/><c r=\"C1\"/><c r=\"B1\"/>"),
        );
        let (ours, theirs) = (Cells::of(&one), Cells::of(&two));
        assert_eq!(ours.shared(&theirs).collect::<Vec<_>>(), [(2, 4), (4, 2)]);
        assert_eq!(ours.find((1, 2)), Some(2));
        assert_eq!(ours.find((1, 3)), None);
    }
}
