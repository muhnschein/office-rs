// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::align::align;
use crate::order::WORD;
use crate::weave::{comment, family, source, Weave};
use crate::xml::{escape, hash_of, Id, Tree};
use crate::Error;

const HOLDERS: &[&str] = &[
    "p",
    "hyperlink",
    "ins",
    "del",
    "moveFrom",
    "moveTo",
    "smartTag",
    "sdtContent",
    "fldSimple",
    "customXml",
];
const LONGEST: usize = 1 << 19;
const PROPERTIES: &[&str] = &["pPr", "endParaRPr", "smartTagPr", "customXmlPr"];
const FRONT: &[&str] = &["pPr", "smartTagPr", "customXmlPr"];
const BACK: &[&str] = &["endParaRPr"];
const MARKS: &[&str] = &[
    "proofErr",
    "bookmarkStart",
    "bookmarkEnd",
    "lastRenderedPageBreak",
    "commentRangeStart",
    "commentRangeEnd",
    "permStart",
    "permEnd",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
];

#[derive(Clone)]
struct Token {
    strict: u64,
    loose: u64,
    letter: Option<char>,
    mark: bool,
    kid: usize,
    item: Id,
}

enum Body {
    Text(String, String),
    Raw(String),
}

struct Run {
    raw: Option<String>,
    open: String,
    look: String,
    close: String,
    body: Vec<Body>,
}

enum Piece {
    Raw(String),
    Run(Run),
}

struct Line {
    kids: Vec<Id>,
    tokens: Vec<Token>,
    wraps: Vec<Option<Id>>,
}

impl Line {
    fn unwrapped(&self, first: usize, last: usize) -> (usize, usize) {
        let joined = |i: usize| {
            let from = self.wraps.get(i..).unwrap_or_default();
            matches!(from, [Some(own), Some(next), ..] if own == next)
        };
        let first = (0..first)
            .rev()
            .take_while(|i| joined(*i))
            .last()
            .unwrap_or(first);
        let last = (last..self.kids.len().saturating_sub(1))
            .take_while(|i| joined(*i))
            .last()
            .map_or(last, |i| i.saturating_add(1));
        (first, last)
    }
}

const WRAPPERS: &[&str] = &["smartTag", "customXml", "bdo", "dir"];

fn units(tree: &Tree, parent: Id, wrap: Option<Id>, open: bool, out: &mut Vec<(Id, Option<Id>)>) {
    for k in tree
        .kids(parent)
        .filter(|k| !PROPERTIES.contains(&tree.local(*k)))
    {
        if open && WRAPPERS.contains(&tree.local(k)) {
            units(tree, k, wrap.or(Some(k)), open, out);
        } else {
            out.push((k, wrap));
        }
    }
}

fn is_text(tree: &Tree, id: Id) -> bool {
    matches!(tree.local(id), "t" | "delText") && tree.is_leaf(id)
}

fn look_of(tree: &Tree, run: Id) -> Option<Id> {
    tree.kid(run, "rPr")
}

fn sort_of(tree: &Tree, item: Id) -> u64 {
    let kind = tree
        .get(item, "fldCharType")
        .or_else(|| tree.get(item, "type").filter(|_| tree.local(item) == "br"));
    hash_of((
        family(tree, item),
        kind.filter(|k| k != "textWrapping"),
        comment(tree, item),
    ))
}

pub fn closings(tree: &Tree) -> HashMap<Id, String> {
    let (mut names, mut out) = (HashMap::new(), HashMap::new());
    for id in 0..tree.len() {
        let own = |name| tree.get(id, name).unwrap_or_default().into_owned();
        match tree.local(id) {
            "bookmarkStart" => drop(names.insert(own("id"), own("name"))),
            "bookmarkEnd" => out.extend(names.get(&own("id")).map(|name| (id, name.clone()))),
            _ => {}
        }
    }
    out
}

fn line(tree: &Tree, parent: Id, open: bool, meaning: &dyn Fn(Id) -> u64) -> Line {
    let mut found = Vec::new();
    units(tree, parent, None, open, &mut found);
    let (kids, wraps): (Vec<Id>, Vec<Option<Id>>) = found.into_iter().unzip();
    let mut tokens = Vec::new();
    for (kid, id) in kids.iter().enumerate() {
        let thing = |item: Id, look: u64| Token {
            strict: hash_of((meaning(item), look)),
            loose: sort_of(tree, item),
            letter: None,
            mark: MARKS.contains(&tree.local(item)),
            kid,
            item,
        };
        if tree.local(*id) != "r" {
            tokens.push(thing(*id, 0));
            continue;
        }
        let look = look_of(tree, *id);
        let look_hash = look.map_or(0, meaning);
        for item in tree.kids(*id).filter(|k| Some(*k) != look) {
            if is_text(tree, item) {
                let name = tree.name_key(item);
                tokens.extend(tree.leaf_text(item).chars().map(|c| Token {
                    strict: hash_of((name, c, look_hash)),
                    loose: hash_of((name, c)),
                    letter: Some(c),
                    mark: false,
                    kid,
                    item,
                }));
            } else {
                tokens.push(thing(item, look_hash));
            }
        }
    }
    Line { kids, tokens, wraps }
}

type Step<'t> = Box<dyn Iterator<Item = (usize, &'t Token)> + 't>;

fn walk<'t>(o: Step<'t>, b: Step<'t>, out: &mut [Option<usize>]) -> bool {
    let (mut o, mut b) = (o.peekable(), b.peekable());
    loop {
        match (o.peek().copied(), b.peek().copied()) {
            (None, None) => return true,
            (Some((i, ours)), Some((j, old))) if ours.loose == old.loose => {
                if let Some(place) = out.get_mut(j) {
                    place.get_or_insert(i);
                }
                o.next();
                b.next();
            }
            (_, Some((_, old))) if old.mark => drop(b.next()),
            (Some((_, ours)), _) if ours.letter.is_none() => drop(o.next()),
            _ => return false,
        }
    }
}

fn follow(o: &[Token], b: &[Token]) -> (Vec<Option<usize>>, bool) {
    let mut out = vec![None; b.len()];
    let whole = walk(
        Box::new(o.iter().enumerate()),
        Box::new(b.iter().enumerate()),
        &mut out,
    );
    if !whole {
        let last = out.iter().flatten().max().copied();
        let known = out.iter().rposition(Option::is_some);
        let from = known.map_or(0, |j| j.saturating_add(1));
        let mut back = vec![None; b.len()];
        walk(
            Box::new(o.iter().enumerate().rev()),
            Box::new(b.iter().enumerate().rev()),
            &mut back,
        );
        for (place, i) in out.iter_mut().zip(back).skip(from) {
            *place = i.filter(|i| last.is_none_or(|last| *i > last));
        }
    }
    (out, whole)
}

fn located(b: &[Token], o_of_b: &[Option<usize>], head: usize, end: usize) -> bool {
    let known = |j: usize| o_of_b.get(j).is_some_and(Option::is_some);
    let beside = head.checked_sub(1).is_some_and(known) || known(end);
    (head..end).all(|j| known(j) || b.get(j).is_some_and(|token| token.mark)) && (beside || head < end)
}

type Hunk = (Range<usize>, Range<usize>);

const COINCIDENCE: usize = 4;

fn words(tokens: &[Token]) -> Vec<Range<usize>> {
    let space = |t: &Token| t.letter.is_none_or(char::is_whitespace);
    let mut end = 0usize;
    let mut place = |word: &[Token]| {
        let start = end;
        end = start.saturating_add(word.len());
        start..end
    };
    tokens
        .chunk_by(|x, y| !space(x) && !space(y))
        .map(&mut place)
        .collect()
}

fn part<'t>(tokens: &'t [Token], range: &Range<usize>) -> &'t [Token] {
    tokens.get(range.clone()).unwrap_or_default()
}

fn trimmed(b: &[Token], n: &[Token], (old, new): Hunk) -> Hunk {
    let (x, y) = (part(b, &old), part(n, &new));
    let most = x.len().min(y.len());
    let head = x.iter().zip(y).take_while(|(x, y)| x.strict == y.strict).count();
    let ends = x.iter().rev().zip(y.iter().rev()).take(most.saturating_sub(head));
    let tail = ends.take_while(|(x, y)| x.strict == y.strict).count();
    let inner = |r: &Range<usize>| r.start.saturating_add(head)..r.end.saturating_sub(tail);
    (inner(&old), inner(&new))
}

fn hunks(b: &[Token], n: &[Token]) -> Vec<Hunk> {
    let (old, new) = trimmed(b, n, (0..b.len(), 0..n.len()));
    let (b_part, n_part) = (part(b, &old), part(n, &new));
    let (x, y) = (words(b_part), words(n_part));
    let keys = |tokens: &[Token], words: &[Range<usize>]| -> Vec<u64> {
        let of = |w: &Range<usize>| part(tokens, w).iter().map(|t| t.strict);
        words.iter().map(|w| hash_of(of(w).collect::<Vec<_>>())).collect()
    };
    let (x_keys, y_keys) = (keys(b_part, &x), keys(n_part, &y));
    let score = |i: usize, j: usize| {
        let same = x.get(i).filter(|_| x_keys.get(i) == y_keys.get(j));
        same.map_or(0, |word| u32::try_from(word.len()).unwrap_or(u32::MAX))
    };
    let moved = |word: &Range<usize>, by: usize| word.start.saturating_add(by)..word.end.saturating_add(by);
    let mut same: Vec<Hunk> = Vec::new();
    for (i, j) in align(&x_keys, &y_keys, &score) {
        let (Some(ours), Some(theirs)) = (x.get(i), y.get(j)) else {
            continue;
        };
        let (from, to) = (moved(ours, old.start), moved(theirs, new.start));
        match same.last_mut() {
            Some(last) if last.0.end == from.start && last.1.end == to.start => {
                (last.0.end, last.1.end) = (from.end, to.end);
            }
            _ => same.push((from, to)),
        }
    }
    same.retain(|(kept, _)| kept.len() >= COINCIDENCE || part(b, kept).iter().any(|t| t.letter.is_none()));
    let mut out = Vec::new();
    let mut at = (old.start, new.start);
    for (kept_b, kept_n) in same.into_iter().chain([(old.end..old.end, new.end..new.end)]) {
        out.push(trimmed(b, n, (at.0..kept_b.start, at.1..kept_n.start)));
        at = (kept_b.end, kept_n.end);
    }
    out.retain(|(b, n)| !(b.is_empty() && n.is_empty()));
    out
}

fn region(o_of_b: &[Option<usize>], changed: &Range<usize>, len: usize) -> Range<usize> {
    let mut hits = o_of_b.iter().take(changed.end).skip(changed.start).flatten();
    if let Some(first) = hits.next() {
        let last = hits.next_back().unwrap_or(first);
        return *first..last.saturating_add(1);
    }
    let before = o_of_b.iter().take(changed.start).rev().flatten().next();
    let before = before.map(|i| i.saturating_add(1));
    let after = o_of_b.iter().skip(changed.end).flatten().next().copied();
    let known = |j: usize| o_of_b.get(j).is_some_and(Option::is_some);
    let near = changed.start.checked_sub(1).is_some_and(known);
    let beside = after.filter(|_| !near && known(changed.start));
    let at = beside.or(before).or(after).unwrap_or(len);
    at..at
}

fn text_item(tree: &Tree, item: Id, tokens: &[&Token]) -> Body {
    Body::Text(
        tree.qname(item).to_owned(),
        tokens.iter().filter_map(|t| t.letter).collect(),
    )
}

fn write_run(run: &Run, word: bool) -> String {
    if let Some(raw) = &run.raw {
        return raw.clone();
    }
    let space = if word { " xml:space=\"preserve\"" } else { "" };
    let mut out = format!("{}{}", run.open, run.look);
    for body in &run.body {
        match body {
            Body::Text(name, text) => out.extend(["<", name, space, ">", &escape(text), "</", name, ">"]),
            Body::Raw(raw) => out.push_str(raw),
        }
    }
    out.push_str(&run.close);
    out
}

fn join(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for piece in pieces {
        if let (Some(Piece::Run(last)), Piece::Run(next)) = (out.last_mut(), &piece) {
            if let Some(text) = joined(last, next) {
                last.body = vec![text];
                last.raw = None;
                continue;
            }
        }
        out.push(piece);
    }
    out
}

fn joined(a: &Run, b: &Run) -> Option<Body> {
    if a.look != b.look || (a.raw.is_some() && b.raw.is_some()) {
        return None;
    }
    match (a.body.as_slice(), b.body.as_slice()) {
        ([Body::Text(name, x)], [Body::Text(other, y)]) if name == other => {
            Some(Body::Text(name.clone(), format!("{x}{y}")))
        }
        _ => None,
    }
}

type Spare = Vec<(Id, Id)>;
type Patch = (Range<usize>, Vec<Piece>);

struct Todo {
    known: HashSet<usize>,
    left: std::iter::Peekable<std::vec::IntoIter<Patch>>,
    gone: Range<usize>,
    out: Vec<Piece>,
}

struct Looks<'l> {
    ours: &'l Line,
    old: &'l Line,
    o_of_b: &'l [Option<usize>],
    near: usize,
}

impl Weave<'_> {
    pub fn inline(&mut self, o: Id, b: Id, n: Id) -> Result<bool, Error> {
        if !HOLDERS.contains(&self.n.local(n)) {
            return Ok(false);
        }
        let wrapped = self.b.kids(b).any(|k| WRAPPERS.contains(&self.b.local(k)));
        if self.o.whole(o).len().max(self.n.whole(n).len()) > LONGEST {
            return Err(Error::Conflict);
        }
        let ours = line(self.o, o, !wrapped, &|_| 0);
        let old = line(self.b, b, false, &|id| {
            hash_of((self.meaning_b(id), self.ends[0].get(&id)))
        });
        let new = line(self.n, n, false, &|id| {
            hash_of((self.meaning_n(id), self.ends[1].get(&id)))
        });
        let (o_of_b, whole) = follow(&ours.tokens, &old.tokens);
        let hunks = hunks(&old.tokens, &new.tokens);
        let lost = |(b, _): &Hunk| !located(&old.tokens, &o_of_b, b.start, b.end);
        if !whole && hunks.iter().any(lost) {
            return Err(Error::Conflict);
        }
        self.properties(o, b, n, FRONT)?;
        if !hunks.is_empty() {
            let mut spare = self.spare(&ours, &old, &o_of_b, &hunks);
            let mut patches = Vec::new();
            for (b, n) in hunks {
                let region = region(&o_of_b, &b, ours.tokens.len());
                let look = Looks {
                    ours: &ours,
                    old: &old,
                    o_of_b: &o_of_b,
                    near: b.start,
                };
                patches.push((region, self.middle(&look, &new, n, &mut spare)?));
            }
            self.rebuild(o, &ours, &o_of_b, patches)?;
        }
        self.properties(o, b, n, BACK)?;
        Ok(true)
    }

    fn run_part(&self, run: Id, tokens: &[&Token], whole: bool) -> Result<Run, Error> {
        let tree = self.o;
        let raw = |id: Id| source(tree, tree.whole(id)).map(str::to_owned);
        let mut body: Vec<Body> = Vec::new();
        for item in tree.kids(run).filter(|k| Some(*k) != look_of(tree, run)) {
            let own: Vec<&Token> = tokens.iter().filter(|t| t.item == item).copied().collect();
            if is_text(tree, item) && !own.is_empty() {
                body.push(text_item(tree, item, &own));
            } else if !own.is_empty() {
                body.push(Body::Raw(raw(item)?));
            }
        }
        Ok(Run {
            raw: whole.then(|| raw(run)).transpose()?,
            open: source(tree, tree.open(run))?.to_owned(),
            look: look_of(tree, run).map(raw).transpose()?.unwrap_or_default(),
            close: format!("</{}>", tree.qname(run)),
            body,
        })
    }

    fn spare(&mut self, ours: &Line, old: &Line, o_of_b: &[Option<usize>], hunks: &[Hunk]) -> Spare {
        let mut spare = Vec::new();
        let known = |b: &Range<usize>| {
            let (tokens, places) = (old.tokens.iter().skip(b.start), o_of_b.iter().skip(b.start));
            tokens.zip(places).take(b.len())
        };
        for (token, i) in hunks.iter().flat_map(|(b, _)| known(b)) {
            let i = i.filter(|_| token.letter.is_none());
            if let Some(own) = i.and_then(|i| ours.tokens.get(i)) {
                let pair = (own.item, token.item);
                self.remember(pair.0, pair.1, 0);
                spare.push(pair);
            }
        }
        spare
    }

    fn middle(
        &mut self,
        looks: &Looks,
        new: &Line,
        range: Range<usize>,
        spare: &mut Spare,
    ) -> Result<Vec<Piece>, Error> {
        let mut pieces = Vec::new();
        let tokens = new.tokens.get(range).ok_or(Error::Conflict)?;
        for group in tokens.chunk_by(|x, y| x.kid == y.kid) {
            let kid = group.first().and_then(|token| new.kids.get(token.kid));
            let kid = *kid.ok_or(Error::Conflict)?;
            if self.n.local(kid) != "r" {
                pieces.push(Piece::Raw(self.thing(kid, spare)?));
                continue;
            }
            let look = self.look(kid, looks)?;
            let mut body = Vec::new();
            for part in group.chunk_by(|x, y| x.item == y.item) {
                let first = part.first().ok_or(Error::Conflict)?;
                let item = first.item;
                if first.letter.is_some() {
                    body.push(text_item(self.n, item, &part.iter().collect::<Vec<_>>()));
                } else {
                    body.push(Body::Raw(self.thing(item, spare)?));
                }
            }
            let name = self.n.qname(kid);
            pieces.push(Piece::Run(Run {
                raw: None,
                open: format!("<{name}>"),
                look,
                close: format!("</{name}>"),
                body,
            }));
        }
        Ok(pieces)
    }

    fn thing(&mut self, n: Id, spare: &mut Spare) -> Result<String, Error> {
        let twin = spare.iter().position(|(_, b)| self.unchanged(*b, n));
        let near = || {
            spare
                .iter()
                .position(|(_, b)| crate::weave::kin(self.b, *b, self.n, n) && !self.stays(*b))
        };
        match twin.or_else(near) {
            Some(at) => {
                let (o, b) = spare.remove(at);
                if twin.is_some() {
                    return Ok(source(self.o, self.o.whole(o))?.to_owned());
                }
                self.woven(o, b, n)
            }
            None => self.emit(n, crate::xml::ROOT),
        }
    }

    fn look(&mut self, run: Id, at: &Looks) -> Result<String, Error> {
        let wanted = look_of(self.n, run);
        let meaning = wanted.map(|l| self.meaning_n(l));
        let same =
            |kid: Id| self.b.local(kid) == "r" && look_of(self.b, kid).map(|l| self.meaning_b(l)) == meaning;
        let fits = |token: &Token| at.old.kids.get(token.kid).is_some_and(|kid| same(*kid));
        let known = at.old.tokens.iter().zip(at.o_of_b).enumerate();
        let twin = known
            .filter_map(|(j, (token, i))| Some((j, token, (*i)?)))
            .filter(|(_, token, _)| fits(token))
            .min_by_key(|(j, token, _)| (token.letter.is_none(), j.abs_diff(at.near)));
        match (twin, wanted) {
            (Some((_, _, i)), _) => {
                let token = at.ours.tokens.get(i);
                let kid = token.and_then(|token| at.ours.kids.get(token.kid));
                let look = look_of(self.o, *kid.ok_or(Error::Conflict)?);
                let look = look.map(|l| source(self.o, self.o.whole(l))).transpose()?;
                Ok(look.unwrap_or_default().to_owned())
            }
            (None, Some(wanted)) => self.emit(wanted, crate::xml::ROOT),
            (None, None) => Ok(String::new()),
        }
    }

    fn rebuild(
        &mut self,
        o: Id,
        ours: &Line,
        o_of_b: &[Option<usize>],
        patches: Vec<Patch>,
    ) -> Result<(), Error> {
        let word = self.o.ns(o) == hash_of(WORD);
        let write = |pieces: Vec<Piece>| -> String { pieces.iter().map(|p| write_piece(p, word)).collect() };
        let kid_of = |i: usize| ours.tokens.get(i).map(|t| t.kid);
        let start = patches.first().map_or(0, |(r, _)| r.start);
        let end = patches.last().map_or(0, |(r, _)| r.end);
        let first = kid_of(start.saturating_sub(1)).or_else(|| kid_of(start));
        let last = kid_of(end).or_else(|| kid_of(end.saturating_sub(1)));
        let (Some(first), Some(last)) = (first, last) else {
            let text = write(patches.into_iter().flat_map(|(_, new)| new).collect());
            let after = self.o.kids(o).filter(|k| self.o.local(*k) != "endParaRPr").last();
            self.insert_at(o, after, text);
            return Ok(());
        };
        let (first, last) = ours.unwrapped(first, last);
        let known: HashSet<usize> = o_of_b.iter().flatten().copied().collect();
        let mut todo = Todo {
            known,
            left: patches.into_iter().peekable(),
            gone: 0..0,
            out: Vec::new(),
        };
        for kid in first..=last {
            self.rebuild_kid(ours, kid, &mut todo)?;
        }
        let mut out = todo.out;
        out.extend(todo.left.flat_map(|(_, new)| new));
        let outer = |i: usize| {
            let wrap = ours.wraps.get(i).copied().flatten();
            let id = wrap.or_else(|| ours.kids.get(i).copied());
            id.map(|id| self.o.whole(id)).ok_or(Error::Conflict)
        };
        let range = outer(first)?.start..outer(last)?.end;
        self.edits.push((range, write(join(out))));
        Ok(())
    }

    fn rebuild_kid(&self, ours: &Line, kid: usize, todo: &mut Todo) -> Result<(), Error> {
        let id = *ours.kids.get(kid).ok_or(Error::Conflict)?;
        let from = ours.tokens.partition_point(|t| t.kid < kid);
        let to = ours.tokens.partition_point(|t| t.kid <= kid);
        if from == to {
            let raw = source(self.o, self.o.whole(id))?;
            todo.out.push(Piece::Raw(raw.to_owned()));
        }
        let mut kept: Vec<&Token> = Vec::new();
        for (i, token) in ours.tokens.iter().enumerate().take(to).skip(from) {
            while let Some((region, new)) = todo.left.next_if(|(region, _)| region.start <= i) {
                todo.out
                    .extend(self.piece(id, &std::mem::take(&mut kept), false)?);
                todo.out.extend(new);
                todo.gone = region;
            }
            let stays = !todo.gone.contains(&i) || (!todo.known.contains(&i) && self.o.local(id) != "r");
            kept.extend(stays.then_some(token));
        }
        let whole = kept.len() == to.saturating_sub(from);
        todo.out.extend(self.piece(id, &kept, whole)?);
        Ok(())
    }

    fn piece(&self, id: Id, tokens: &[&Token], whole: bool) -> Result<Option<Piece>, Error> {
        if tokens.is_empty() {
            return Ok(None);
        }
        Ok(Some(match self.o.local(id) {
            "r" => Piece::Run(self.run_part(id, tokens, whole)?),
            _ => Piece::Raw(source(self.o, self.o.whole(id))?.to_owned()),
        }))
    }

    fn properties(&mut self, o: Id, b: Id, n: Id, names: &[&str]) -> Result<(), Error> {
        for name in names {
            let (ours, old, new) = (self.o.kid(o, name), self.b.kid(b, name), self.n.kid(n, name));
            match (ours, old, new) {
                (Some(ours), Some(_), None) => self.delete(ours),
                (Some(ours), old, Some(new)) => self.node_or_replace(ours, old, new)?,
                (None, _, Some(new)) => {
                    let text = self.emit(new, o)?;
                    let after = self.o.kids(o).last().filter(|_| *name == "endParaRPr");
                    self.insert_at(o, after, text);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

fn write_piece(piece: &Piece, word: bool) -> String {
    match piece {
        Piece::Raw(raw) => raw.clone(),
        Piece::Run(run) => write_run(run, word),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<Token> {
        let token = |(at, c): (usize, char)| {
            let letter = Some(c).filter(|c| !c.is_ascii_uppercase());
            Token {
                strict: hash_of(c),
                loose: hash_of(c),
                letter,
                mark: matches!(c, 'M' | 'N'),
                kid: at,
                item: at,
            }
        };
        text.chars().enumerate().map(token).collect()
    }

    fn followed(o: &str, b: &str, wanted: &[Option<usize>], whole: bool) {
        assert_eq!(
            follow(&tokens(o), &tokens(b)),
            (wanted.to_vec(), whole),
            "{o} {b}"
        );
    }

    #[test]
    fn letters_find_their_original() {
        followed("abc", "abc", &[Some(0), Some(1), Some(2)], true);
        followed("aMb", "ab", &[Some(0), Some(2)], true);
        followed("ab", "aMb", &[Some(0), None, Some(1)], true);
        followed("Mb", "NMb", &[None, Some(0), Some(1)], true);
        followed("aXb", "ab", &[Some(0), Some(2)], true);
        followed("aX", "a", &[Some(0)], true);
        followed("abc", "azc", &[Some(0), None, Some(2)], false);
        followed("a", "aza", &[Some(0), None, None], false);
        followed("ab", "b", &[Some(1)], false);
        followed("bc", "zbc", &[None, Some(0), Some(1)], false);
    }

    #[test]
    fn a_place_needs_a_known_neighbour() {
        let b = tokens("aMbc");
        let known = [Some(0), None, Some(1), None];
        assert!(located(&b, &known, 0, 3));
        assert!(located(&b, &known, 0, 0));
        assert!(located(&b, &known, 1, 1));
        assert!(located(&b, &known, 1, 2));
        assert!(!located(&b, &known, 0, 4));
        assert!(!located(&b, &known, 4, 4));
        assert!(!located(&b, &[None; 4], 0, 0));
        assert!(!located(&b, &[None; 4], 2, 2));
        assert!(located(&b, &[None; 4], 1, 2));
    }

    #[test]
    fn words_end_at_spaces_and_things() {
        assert_eq!(words(&tokens("ab  cdXef")), [0..2, 2..3, 3..4, 4..6, 6..7, 7..9]);
        assert_eq!(words(&tokens("")), []);
    }

    #[test]
    fn hunks_turn_the_old_line_into_the_new() {
        for (old, new, count) in [
            ("same", "same", 0),
            ("one two three four", "One two big three Four", 3),
            ("one two big three four", "One two three Four", 3),
            ("a b c d", "x b y d", 1),
        ] {
            let (b, n) = (tokens(old), tokens(new));
            let found = hunks(&b, &n);
            assert_eq!(found.len(), count, "{old} {found:?}");
            let mut text: Vec<char> = old.chars().collect();
            for (gone, come) in found.into_iter().rev() {
                text.splice(gone, new.chars().collect::<Vec<_>>()[come].iter().copied());
            }
            assert_eq!(text.into_iter().collect::<String>(), new);
        }
    }

    #[test]
    fn a_change_lands_beside_its_nearest_known_letter() {
        let known = [Some(1), None, Some(5), Some(6)];
        assert_eq!(region(&known, &(0..3), 9), 1..6);
        assert_eq!(region(&known, &(0..0), 9), 1..1);
        assert_eq!(region(&known, &(1..1), 9), 2..2);
        assert_eq!(region(&known, &(1..2), 9), 2..2);
        assert_eq!(region(&known, &(2..2), 9), 5..5);
        assert_eq!(region(&known, &(3..3), 9), 6..6);
        assert_eq!(region(&known, &(4..4), 9), 7..7);
        assert_eq!(region(&[None, Some(3)], &(0..0), 9), 3..3);
        assert_eq!(region(&[Some(1), Some(5)], &(1..1), 9), 2..2);
        assert_eq!(region(&[None], &(0..1), 9), 9..9);
    }

    #[test]
    fn a_wrapper_is_rebuilt_as_a_whole() {
        let line = Line {
            kids: vec![0; 6],
            tokens: Vec::new(),
            wraps: vec![None, None, Some(1), Some(1), Some(1), Some(2)],
        };
        for (inside, wanted) in [
            ((0, 0), (0, 0)),
            ((0, 1), (0, 1)),
            ((3, 3), (2, 4)),
            ((2, 2), (2, 4)),
            ((4, 5), (2, 5)),
            ((5, 5), (5, 5)),
        ] {
            assert_eq!(line.unwrapped(inside.0, inside.1), wanted, "{inside:?}");
        }
    }

    #[test]
    fn breaks_and_field_marks_are_told_apart() {
        let sort = |element: &str| {
            let tree = Tree::parse(format!("<r>{element}</r>").into_bytes());
            sort_of(&tree.expect(element), 1)
        };
        assert_eq!(sort("<br/>"), sort("<br type=\"textWrapping\"/>"));
        assert_eq!(sort("<tab type=\"a\"/>"), sort("<tab/>"));
        for (a, b) in [
            ("<br/>", "<br type=\"page\"/>"),
            ("<br/>", "<tab/>"),
            ("<f fldCharType=\"begin\"/>", "<f fldCharType=\"end\"/>"),
        ] {
            assert_ne!(sort(a), sort(b));
        }
    }

    #[test]
    fn only_runs_of_one_look_and_kind_join() {
        let run = |look: &str, name: &str, raw: bool| Run {
            raw: raw.then(String::new),
            open: String::new(),
            look: look.to_owned(),
            close: String::new(),
            body: vec![Body::Text(name.to_owned(), "a".to_owned())],
        };
        let one = run("x", "t", false);
        assert!(matches!(joined(&one, &run("x", "t", true)), Some(Body::Text(_, text)) if text == "aa"));
        assert!(joined(&one, &run("x", "delText", false)).is_none());
        assert!(joined(&one, &run("y", "t", false)).is_none());
        assert!(joined(&run("x", "t", true), &run("x", "t", true)).is_none());
    }
}
