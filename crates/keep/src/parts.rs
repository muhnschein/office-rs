// SPDX-License-Identifier: LGPL-2.1-or-later
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::align::likeness;
use crate::package::{is_xml, relative, rels_name, Changes, Package, Rel};
use crate::tabs::{tabs, Tabs};
use crate::weave::label;
use crate::xml::{escape, hash_of, splice, Tree, ROOT};
use crate::Error;

pub const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const ALIKE: u32 = 25;
const SAME_SOURCE: u32 = 80;
const SINGLE: &[&str] = &[
    "numbering",
    "styles",
    "settings",
    "fontTable",
    "footnotes",
    "endnotes",
    "comments",
    "commentAuthors",
    "authors",
    "sharedStrings",
];
const TOLD_AGAIN: &[&str] = &["HeadingPairs", "TitlesOfParts", "HLinks"];
const RELS_ROOT: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
    <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"></Relationships>";

type Pairs = Vec<(usize, usize)>;

pub fn matched<'r>(
    pairs: &'r [(usize, usize)],
    old: &'r [Rel],
    new: &'r [Rel],
) -> impl Iterator<Item = (&'r Rel, &'r Rel)> {
    pairs.iter().filter_map(|(i, j)| old.get(*i).zip(new.get(*j)))
}

pub struct Parts<'p, 'a> {
    pub o: &'p Package<'a>,
    pub b: &'p Package<'a>,
    pub n: &'p Package<'a>,
    from: Between,
    pub b_of_n: BTreeMap<String, String>,
    above: HashMap<String, String>,
    o_of_b: HashMap<String, Option<String>>,
    copied: HashMap<String, String>,
    rels: BTreeMap<String, Vec<Rel>>,
    paired: RefCell<HashMap<(String, String), Pairs>>,
    pub changes: Changes,
    pub rough: bool,
    unread: Vec<String>,
}

pub fn references(tree: &Tree) -> Vec<(usize, String)> {
    let ns = hash_of(RELATIONSHIPS);
    let mut out = Vec::new();
    for id in 0..tree.len() {
        for a in tree.attrs(id).iter().filter(|a| tree.attr_key(a).0 == ns) {
            out.push((id, tree.attr_value(a).into_owned()));
        }
    }
    out
}

struct Side<'p, 'a> {
    package: &'p Package<'a>,
    part: &'p str,
    rels: Rc<Vec<Rel>>,
    order: HashMap<String, usize>,
    keys: HashMap<String, String>,
}

impl<'p, 'a> Side<'p, 'a> {
    fn new(package: &'p Package<'a>, part: &'p str) -> Self {
        Side {
            package,
            part,
            rels: package.rels(part),
            order: HashMap::new(),
            keys: HashMap::new(),
        }
    }

    fn look(&mut self) {
        if !is_xml(self.part) {
            return;
        }
        let Ok(tree) = self.package.tree(self.part) else {
            return;
        };
        let sections: Vec<usize> = (0..tree.len()).filter(|id| tree.local(*id) == "sectPr").collect();
        for (at, (id, rel)) in references(&tree).into_iter().enumerate() {
            if matches!(tree.local(id), "headerReference" | "footerReference") {
                let section = sections.partition_point(|s| *s < id);
                let kind = tree.get(id, "type").unwrap_or_default();
                self.keys
                    .entry(rel.clone())
                    .or_insert_with(|| format!("{} {kind} {section}", tree.local(id)));
            }
            if let Some(key) = tree.get(id, "sheetId").filter(|_| tree.local(id) == "sheet") {
                self.keys.insert(rel.clone(), format!("sheet {key}"));
            }
            self.order.entry(rel).or_insert(at);
        }
    }

    fn print(&self, i: usize) -> Option<(u32, u64)> {
        self.package.print(self.rels.get(i)?.part.as_ref()?)
    }

    fn deep_print(&self, i: usize) -> Option<u64> {
        let rels = self.package.rels(self.rels.get(i)?.part.as_ref()?);
        let mut below: Vec<_> = rels
            .iter()
            .map(|r| (r.short(), r.part.as_ref().and_then(|p| self.package.print(p))))
            .collect();
        below.sort_unstable();
        Some(hash_of((self.print(i), below)))
    }

    fn tree(&self, i: usize) -> Option<Tree> {
        self.package.tree(self.rels.get(i)?.part.as_ref()?).ok()
    }

    fn words(&self, i: usize) -> (String, String) {
        let tree = self.tree(i);
        tree.map(|t| (label(&t, ROOT), t.src().to_owned()))
            .unwrap_or_default()
    }

    fn shapes(&self, i: usize) -> HashSet<(String, String)> {
        let tree = self.tree(i);
        let own = |tree: &Tree, id: usize| {
            let get = |name: &str| tree.get(id, name).filter(|value| !value.is_empty());
            Some((get("id")?.into_owned(), get("name")?.into_owned()))
        };
        let all = |tree: Tree| -> HashSet<_> {
            let shapes = (0..tree.len()).filter(|id| tree.local(*id) == "cNvPr");
            shapes.filter_map(|id| own(&tree, id)).collect()
        };
        tree.map(all).unwrap_or_default()
    }

    fn place(&self, i: usize) -> (usize, usize) {
        let order = self.rels.get(i).and_then(|r| self.order.get(&r.id)).copied();
        (order.unwrap_or(usize::MAX), i)
    }

    fn file(&self, i: usize) -> &str {
        let target = self.rels.get(i).map_or("", |r| &r.target);
        target.rsplit('/').next().unwrap_or("")
    }
}

struct Matching {
    x: Vec<usize>,
    y: Vec<usize>,
    out: Pairs,
}

impl Matching {
    fn settled(&mut self, sheets: &Tabs) {
        let own = |(i, j): &&(usize, usize)| self.x.contains(i) && self.y.contains(j);
        self.out.extend(sheets.pairs.iter().filter(own));
        self.x.retain(|i| !sheets.ours.contains(i));
        self.y.retain(|j| !sheets.theirs.contains(j));
    }

    fn by<K: std::hash::Hash + Eq>(
        &mut self,
        x_key: impl Fn(usize) -> Option<K>,
        y_key: impl Fn(usize) -> Option<K>,
    ) {
        let mut by_key: HashMap<K, VecDeque<usize>> = HashMap::new();
        for i in &self.x {
            if let Some(key) = x_key(*i) {
                by_key.entry(key).or_default().push_back(*i);
            }
        }
        let mut paired = HashSet::new();
        let out = &mut self.out;
        self.y.retain(
            |j| match y_key(*j).and_then(|key| by_key.get_mut(&key)?.pop_front()) {
                Some(i) => {
                    paired.insert(i);
                    out.push((i, *j));
                    false
                }
                None => true,
            },
        );
        self.x.retain(|i| !paired.contains(i));
    }

    fn by_shapes(&mut self, x: &Side, y: &Side) {
        let ours: Vec<_> = self.x.iter().map(|i| x.shapes(*i)).collect();
        let theirs: Vec<_> = self.y.iter().map(|j| y.shapes(*j)).collect();
        self.best_first(&ours, &theirs, |a, b| {
            Some(a.intersection(b).count()).filter(|shared| *shared > 0)
        });
        if self.x.iter().any(|i| x.shapes(*i).is_empty()) {
            return;
        }
        let free: HashSet<_> = self.x.iter().map(|i| self.before(x, *i, |pair| pair.0)).collect();
        let mut left = std::mem::take(&mut self.y);
        left.retain(|j| y.shapes(*j).is_empty() || free.contains(&self.before(y, *j, |pair| pair.1)));
        self.y = left;
    }

    fn before(&self, side: &Side, i: usize, pick: fn(&(usize, usize)) -> usize) -> Option<(usize, usize)> {
        let nearer = |pair: &&(usize, usize)| side.place(pick(pair)) < side.place(i);
        let last = self
            .out
            .iter()
            .filter(nearer)
            .max_by_key(|pair| side.place(pick(pair)));
        last.copied()
    }

    fn by_likeness(&mut self, x: &Side, y: &Side) {
        let ours: Vec<_> = self.x.iter().map(|i| x.words(*i)).collect();
        let theirs: Vec<_> = self.y.iter().map(|j| y.words(*j)).collect();
        self.best_first(&ours, &theirs, |a, b| {
            let (words, source) = (likeness(&a.0, &b.0), likeness(&a.1, &b.1));
            (words >= ALIKE || source >= SAME_SOURCE).then_some((words, source))
        });
    }

    fn best_first<T, S: Ord>(&mut self, ours: &[T], theirs: &[T], score: impl Fn(&T, &T) -> Option<S>) {
        let mut scores = Vec::new();
        for (i, (x, a)) in self.x.iter().zip(ours).enumerate() {
            for (j, (y, b)) in self.y.iter().zip(theirs).enumerate() {
                scores.extend(score(a, b).map(|s| (std::cmp::Reverse(s), i.abs_diff(j), *x, *y)));
            }
        }
        scores.sort_unstable();
        for (_, _, i, j) in scores {
            if self.x.contains(&i) && self.y.contains(&j) {
                self.out.push((i, j));
                self.x.retain(|x| *x != i);
                self.y.retain(|y| *y != j);
            }
        }
    }

    fn in_order(&mut self, x: &Side, y: &Side) {
        if self.x.len() != self.y.len() {
            return;
        }
        self.x.sort_by_key(|i| x.place(*i));
        self.y.sort_by_key(|j| y.place(*j));
        self.out.extend(self.x.drain(..).zip(self.y.drain(..)));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Between {
    Original,
    Session,
    Result,
}

fn pair(x: &mut Side, y: &mut Side, from: Between) -> Pairs {
    let engine = from != Between::Original;
    let by_kind = |side: &Side| {
        let mut out: BTreeMap<(String, bool), Vec<usize>> = BTreeMap::new();
        for (i, rel) in side.rels.iter().enumerate() {
            out.entry(kind_of(rel)).or_default().push(i);
        }
        out
    };
    let (mut ours, theirs) = (by_kind(x), by_kind(y));
    let mut kinds: Vec<_> = theirs.into_iter().collect();
    kinds.sort_by_key(|(kind, _)| kind.0 == "slide");
    let alone = |(kind, theirs): &(_, Vec<usize>)| {
        let ours = ours.get(kind).map_or(0, Vec::len);
        (ours, theirs.len()) == (1, 1)
    };
    if !kinds.iter().all(alone) {
        x.look();
        y.look();
    }
    let sheets = engine
        .then(|| tabs((x.package, x.part), (y.package, y.part)))
        .flatten();
    let mut out = Vec::new();
    for (kind, theirs) in kinds {
        let mut m = Matching {
            x: ours.remove(&kind).unwrap_or_default(),
            y: theirs,
            out: Vec::new(),
        };
        if let Some(sheets) = &sheets {
            m.settled(sheets);
        }
        m.by(
            |i| x.keys.get(&x.rels.get(i)?.id),
            |j| y.keys.get(&y.rels.get(j)?.id),
        );
        let slides = kind.0 == "slide";
        if slides && from == Between::Result {
            m.in_order(x, y);
        }
        let slides = slides && from == Between::Session;
        if slides {
            m.by(|i| x.deep_print(i), |j| y.deep_print(j));
        }
        if engine {
            m.by(
                |i| Some((&x.rels.get(i)?.id, x.print(i)?)),
                |j| Some((&y.rels.get(j)?.id, y.print(j)?)),
            );
        }
        if kind.1 {
            m.by(|i| Some(&x.rels.get(i)?.target), |j| Some(&y.rels.get(j)?.target));
        }
        m.by(|i| x.print(i), |j| y.print(j));
        if slides {
            m.by_shapes(x, y);
            m.by_likeness(x, y);
        }
        m.in_order(x, y);
        m.by(|i| Some(x.file(i)), |j| Some(y.file(j)));
        out.append(&mut m.out);
    }
    out
}

fn kind_of(rel: &Rel) -> (String, bool) {
    (rel.short().to_owned(), rel.part.is_none())
}

impl<'p, 'a> Parts<'p, 'a> {
    pub fn new(o: &'p Package<'a>, b: &'p Package<'a>, n: &'p Package<'a>) -> Self {
        Parts::from([o, b, n], Between::Session)
    }

    pub fn of_result(seen: &'p Package<'a>, wanted: &'p Package<'a>) -> Self {
        Parts::from([seen, seen, wanted], Between::Result)
    }

    fn from([o, b, n]: [&'p Package<'a>; 3], from: Between) -> Self {
        let mut parts = Parts::unpaired([o, b, n], from);
        parts.pair_all();
        parts
    }

    fn unpaired([o, b, n]: [&'p Package<'a>; 3], from: Between) -> Self {
        Parts {
            o,
            b,
            n,
            from,
            b_of_n: BTreeMap::from([(String::new(), String::new())]),
            above: HashMap::new(),
            o_of_b: HashMap::from([(String::new(), Some(String::new()))]),
            copied: HashMap::new(),
            rels: BTreeMap::new(),
            paired: RefCell::default(),
            changes: Changes::default(),
            rough: false,
            unread: Vec::new(),
        }
    }

    fn pair_all(&mut self) {
        let mut todo = VecDeque::from([(String::new(), String::new(), String::new())]);
        let mut caches = VecDeque::new();
        let mut taken = HashSet::new();
        while let Some((above, to_b, to_n)) = todo.pop_front().or_else(|| caches.pop_front()) {
            let (root, book) = (to_n.is_empty(), above.is_empty());
            if !root && (self.b_of_n.contains_key(&to_n) || !taken.insert(to_b.clone())) {
                continue;
            }
            if !root {
                self.b_of_n.insert(to_n.clone(), to_b.clone());
                self.above.insert(to_b.clone(), above);
            }
            let (old, new) = (self.b.rels(&to_b), self.n.rels(&to_n));
            for (old, new) in matched(&self.pairs(&to_b, &to_n), &old, &new) {
                let (Some(old_part), Some(new_part)) = (&old.part, &new.part) else {
                    continue;
                };
                let next = (to_b.clone(), old_part.clone(), new_part.clone());
                if book && old.is("pivotCacheDefinition") {
                    caches.push_back(next);
                } else {
                    todo.push_back(next);
                }
            }
        }
    }

    pub fn leads_elsewhere(&self, old: &Rel, new: &Rel) -> bool {
        let (Some(old), Some(new)) = (&old.part, &new.part) else {
            return false;
        };
        let home = self.b_of_n.get(new);
        home.is_some_and(|home| home != old) && self.n.has(new) && self.b.print(old) != self.n.print(new)
    }

    pub fn crossed(&self, b: &str, n: &str) -> bool {
        let (x, y) = (self.b.rels(b), self.n.rels(n));
        let pairs = self.pairs(b, n);
        let theirs: HashSet<&String> = y.iter().map(|r| &r.id).collect();
        let shared = x.iter().filter(|r| theirs.contains(&r.id)).count();
        shared != pairs.len() || matched(&pairs, &x, &y).any(|(old, new)| old.id != new.id)
    }

    pub fn pairs(&self, b: &str, n: &str) -> Pairs {
        let key = (b.to_owned(), n.to_owned());
        if let Some(known) = self.paired.borrow().get(&key) {
            return known.clone();
        }
        let new = pair(&mut Side::new(self.b, b), &mut Side::new(self.n, n), self.from);
        self.paired.borrow_mut().insert(key, new.clone());
        new
    }

    pub fn original(&mut self, b: &str) -> Option<String> {
        let mut path = vec![b.to_owned()];
        while let Some(unknown) = path.last().filter(|p| !self.o_of_b.contains_key(*p)) {
            path.push(self.above.get(unknown)?.clone());
        }
        while let Some(above) = path.pop() {
            if let Some(below) = path.last() {
                self.find_below(&above);
                self.o_of_b.entry(below.clone()).or_default();
            }
        }
        self.o_of_b.get(b)?.clone()
    }

    fn find_below(&mut self, b: &str) {
        let Some(o) = self.o_of_b.get(b).cloned().flatten() else {
            return;
        };
        let (o_rels, b_rels) = (self.o.rels(&o), self.b.rels(b));
        for (ours, theirs) in matched(&self.pairs_with_original(&o, b), &o_rels, &b_rels) {
            if let (Some(from), Some(to)) = (&ours.part, &theirs.part) {
                self.o_of_b
                    .entry(to.clone())
                    .or_insert_with(|| Some(from.clone()));
            }
        }
    }

    pub fn pairs_with_original(&self, o: &str, b: &str) -> Pairs {
        pair(
            &mut Side::new(self.o, o),
            &mut Side::new(self.b, b),
            Between::Original,
        )
    }

    pub fn add_strings(&mut self, book: &str, strings: Vec<u8>) -> Result<(), Error> {
        let theirs = self
            .n
            .rels("")
            .iter()
            .find(|r| r.is("officeDocument"))
            .and_then(|r| r.part.clone())
            .ok_or(Error::Conflict)?;
        let rel = self
            .n
            .rels(&theirs)
            .iter()
            .find(|r| r.is("sharedStrings"))
            .cloned()
            .ok_or(Error::Conflict)?;
        let id = self.carry(book, &rel)?;
        let part = self
            .current(book)
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| r.part.clone())
            .ok_or(Error::Conflict)?;
        self.changes.parts.insert(part, strings);
        Ok(())
    }

    pub fn current(&mut self, o_part: &str) -> &mut Vec<Rel> {
        let o = self.o;
        self.rels
            .entry(o_part.to_owned())
            .or_insert_with(|| o.rels(o_part).to_vec())
    }

    pub fn carry(&mut self, o_part: &str, rel: &Rel) -> Result<String, Error> {
        let part = match &rel.part {
            None => None,
            Some(n_part) => {
                self.fill_only(o_part, rel, n_part)?;
                let home = self.home(n_part)?;
                self.install_below()?;
                Some(home)
            }
        };
        let same = |r: &Rel| {
            r.short() == rel.short() && r.part == part && (part.is_some() || r.target == rel.target)
        };
        let rels = self.current(o_part);
        if let Some(known) = rels.iter().find(|r| same(r)) {
            return Ok(known.id.clone());
        }
        let free = |id: &String| !rels.iter().any(|r| r.id == *id);
        let others = (1..).map(|i| format!("rIdK{i}"));
        let id = std::iter::once(rel.id.clone()).chain(others).find(free);
        let id = id.unwrap_or_default();
        let target = self.target(o_part, rel, part.as_deref());
        let new = Rel {
            id: id.clone(),
            target,
            part,
            ..rel.clone()
        };
        self.current(o_part).push(new);
        Ok(id)
    }

    fn fill_only(&mut self, o_part: &str, rel: &Rel, n_part: &str) -> Result<(), Error> {
        if self.settled(n_part).is_some() || !SINGLE.contains(&rel.short()) {
            return Ok(());
        }
        let own = self
            .current(o_part)
            .iter()
            .find(|r| r.is(rel.short()))
            .and_then(|r| r.part.clone());
        let Some(own) = own.filter(|own| self.o.has(own)) else {
            return Ok(());
        };
        self.rough = true;
        self.install(n_part, self.o.written_name(&own).to_owned())
            .map(drop)
    }

    fn settled(&mut self, n_part: &str) -> Option<String> {
        let paired = self.b_of_n.get(n_part).cloned().and_then(|b| self.original(&b));
        paired.or_else(|| self.copied.get(n_part).cloned())
    }

    fn home(&mut self, n_part: &str) -> Result<String, Error> {
        if let Some(known) = self.settled(n_part) {
            return Ok(known);
        }
        let written = self.free_name(self.n.written_name(n_part));
        self.install(n_part, written)
    }

    fn install(&mut self, n_part: &str, written: String) -> Result<String, Error> {
        let name = written.to_lowercase();
        self.copied.insert(n_part.to_owned(), name.clone());
        self.changes.parts.insert(name.clone(), self.n.read(n_part)?);
        if let Some(kind) = self.n.content_type(n_part) {
            self.changes.types.insert(written.clone(), kind.clone());
        }
        self.changes.names.insert(name.clone(), written);
        self.rels.insert(name.clone(), Vec::new());
        self.unread.push(n_part.to_owned());
        Ok(name)
    }

    fn install_below(&mut self) -> Result<(), Error> {
        while let Some(n_part) = self.unread.pop() {
            let name = self.home(&n_part)?;
            for rel in self.n.rels(&n_part).iter() {
                let part = rel.part.as_ref().map(|p| self.home(p)).transpose()?;
                let target = self.target(&name, rel, part.as_deref());
                self.current(&name).push(Rel {
                    target,
                    part,
                    ..rel.clone()
                });
            }
        }
        Ok(())
    }

    fn target(&self, from: &str, rel: &Rel, part: Option<&str>) -> String {
        let Some(part) = part else {
            return rel.target.clone();
        };
        let written = self.changes.names.get(part);
        relative(
            from,
            written.map_or_else(|| self.o.written_name(part), String::as_str),
        )
    }

    pub fn new_parts(&self) -> Vec<(String, String)> {
        self.copied.iter().map(|(n, o)| (n.clone(), o.clone())).collect()
    }

    pub fn homes(&mut self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (n, b) in self.b_of_n.clone() {
            out.extend(self.original(&b).map(|o| (n, o)));
        }
        out.extend(self.new_parts());
        out
    }

    fn free_name(&self, wanted: &str) -> String {
        let taken = |name: &String| {
            let low = name.to_lowercase();
            self.o.has(&low) || self.changes.parts.contains_key(&low)
        };
        if !taken(&wanted.to_owned()) {
            return wanted.to_owned();
        }
        let (stem, extension) = wanted.rsplit_once('.').unwrap_or((wanted, "bin"));
        let stem = stem.trim_end_matches(|c: char| c.is_ascii_digit());
        (1..=u32::MAX)
            .map(|i| format!("{stem}{i}.{extension}"))
            .find(|n| !taken(n))
            .unwrap_or_default()
    }

    pub fn finish(mut self) -> Result<Vec<u8>, Error> {
        self.current("").retain(|r| !is_outdated(r));
        self.forget_titles()?;
        for (part, rels) in std::mem::take(&mut self.rels) {
            if *self.o.rels(&part) != rels {
                let name = rels_name(&part);
                let bytes = self.written_rels(&part, &rels)?;
                self.changes.parts.insert(name, bytes);
                self.rels.insert(part, rels);
            }
        }
        let before = self.reachable(&BTreeMap::new());
        let after = self.reachable(&self.rels);
        for part in before.difference(&after) {
            self.changes.parts.remove(part);
            self.changes.gone.insert(rels_name(part));
            self.changes.gone.insert(part.clone());
        }
        self.o.rewrite(self.changes)
    }

    fn forget_titles(&mut self) -> Result<(), Error> {
        let properties = self.current("").iter().find(|r| r.is("extended-properties"));
        let Some(part) = properties.and_then(|r| r.part.clone()) else {
            return Ok(());
        };
        let tree = match self.changes.parts.get(&part) {
            Some(new) => Tree::parse(new.clone()),
            None => self.o.tree(&part),
        };
        let Ok(tree) = tree else { return Ok(()) };
        let old = tree.kids(ROOT).filter(|k| TOLD_AGAIN.contains(&tree.local(*k)));
        let edits: Vec<_> = old.map(|k| (tree.whole(k), String::new())).collect();
        if !edits.is_empty() {
            let new = splice(tree.src(), edits)?.into_bytes();
            self.changes.parts.insert(part, new);
        }
        Ok(())
    }

    fn written_rels(&self, part: &str, rels: &[Rel]) -> Result<Vec<u8>, Error> {
        let tree = self
            .o
            .tree(&rels_name(part))
            .or_else(|_| Tree::parse(RELS_ROOT.into()))?;
        let mut edits = Vec::new();
        let mut known = HashSet::new();
        let left: HashSet<&String> = rels.iter().map(|r| &r.id).collect();
        for k in tree.kids(ROOT) {
            let id = tree.get(k, "Id").unwrap_or_default().into_owned();
            if !left.contains(&id) {
                edits.push((tree.whole(k), String::new()));
            }
            known.insert(id);
        }
        let prefix = tree.qname(ROOT).strip_suffix("Relationships").unwrap_or("");
        let added = rels.iter().filter(|r| !known.contains(&r.id)).map(|r| {
            let mode = if r.external {
                " TargetMode=\"External\""
            } else {
                ""
            };
            let (id, kind, target) = (escape(&r.id), escape(&r.kind), escape(&r.target));
            format!("<{prefix}Relationship Id=\"{id}\" Type=\"{kind}\" Target=\"{target}\"{mode}/>")
        });
        let end = tree.inside(ROOT).end;
        if tree.self_closing(ROOT) {
            let added: String = added.collect();
            edits.push((
                end.saturating_sub(2)..end,
                format!(">{added}</{}>", tree.qname(ROOT)),
            ));
        } else {
            edits.push((end..end, added.collect()));
        }
        Ok(splice(tree.src(), edits)?.into_bytes())
    }

    fn reachable(&self, changed: &BTreeMap<String, Vec<Rel>>) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![String::new()];
        while let Some(part) = todo.pop() {
            let rels = changed
                .get(&part)
                .cloned()
                .unwrap_or_else(|| self.o.rels(&part).to_vec());
            todo.extend(
                rels.into_iter()
                    .filter_map(|r| r.part)
                    .filter(|p| seen.insert(p.clone())),
            );
        }
        seen
    }
}

pub fn is_outdated(rel: &Rel) -> bool {
    rel.is("thumbnail") || rel.kind.contains("/digital-signature/")
}

pub fn up_to_date(edited: &Package) -> Result<Vec<u8>, Error> {
    Parts::unpaired([edited; 3], Between::Session).finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::{opened, zipped};

    type Named<T> = Vec<(String, T)>;

    fn looked(main: &str) -> (Named<String>, Named<usize>) {
        let main = format!("<d xmlns:r=\"{RELATIONSHIPS}\">{main}</d>");
        let bytes = zipped(&[("[Content_Types].xml", "<Types/>"), ("a.xml", &main)]);
        let package = opened(&bytes);
        let mut side = Side::new(&package, "a.xml");
        side.look();
        let mut keys: Vec<_> = side.keys.into_iter().collect();
        let mut order: Vec<_> = side.order.into_iter().collect();
        keys.sort_unstable();
        order.sort_unstable();
        (keys, order)
    }

    fn owned<T: Clone>(list: &[(&str, T)]) -> Named<T> {
        list.iter()
            .map(|(key, value)| (key.to_string(), value.clone()))
            .collect()
    }

    #[test]
    fn headers_are_known_by_their_kind_and_section() {
        let (keys, order) = looked(
            "<link r:id=\"x\"/><sectPr><headerReference type=\"first\" r:id=\"a\"/></sectPr>\
             <sectPr><footerReference r:id=\"b\"/><headerReference type=\"first\" r:id=\"a\"/></sectPr>",
        );
        let wanted = [
            ("a", "headerReference first 1".to_owned()),
            ("b", "footerReference  2".to_owned()),
        ];
        assert_eq!(keys, owned(&wanted));
        assert_eq!(order, owned(&[("a", 1), ("b", 2), ("x", 0)]));
    }

    #[test]
    fn sheets_are_known_by_their_number() {
        let (keys, _) = looked("<sheet sheetId=\"7\" r:id=\"a\"/><other sheetId=\"8\" r:id=\"b\"/>");
        assert_eq!(keys, owned(&[("a", "sheet 7".to_owned())]));
    }

    type Link<'l> = (&'l str, &'l str, &'l str, &'l str);

    fn holding(main: &str, links: &[Link]) -> Vec<u8> {
        let rels: Vec<_> = links
            .iter()
            .map(|(id, kind, target, _)| {
                format!("<Relationship Id=\"{id}\" Type=\"x/{kind}\" Target=\"{target}\"/>")
            })
            .collect();
        let rels = format!("<Relationships>{}</Relationships>", rels.concat());
        let main = format!("<d xmlns:r=\"{RELATIONSHIPS}\">{main}</d>");
        let mut all = vec![
            ("[Content_Types].xml", "<Types/>"),
            ("a.xml", &main),
            ("_rels/a.xml.rels", &rels),
        ];
        all.extend(links.iter().map(|(_, _, target, text)| (*target, *text)));
        zipped(&all)
    }

    fn paired(ours: (&str, &[Link]), theirs: (&str, &[Link]), from: Between) -> Named<String> {
        let (x_bytes, y_bytes) = (holding(ours.0, ours.1), holding(theirs.0, theirs.1));
        let (x_pack, y_pack) = (opened(&x_bytes), opened(&y_bytes));
        let (mut x, mut y) = (Side::new(&x_pack, "a.xml"), Side::new(&y_pack, "a.xml"));
        let pairs = pair(&mut x, &mut y, from).into_iter();
        pairs
            .map(|(i, j)| (x.rels[i].id.clone(), y.rels[j].id.clone()))
            .collect()
    }

    fn pairs(list: &[(&str, &str)]) -> Named<String> {
        list.iter().map(|(x, y)| (x.to_string(), y.to_string())).collect()
    }

    const HELLO: &str = "<s><t>hello and welcome to our yearly meeting</t></s>";
    const HELLO_AGAIN: &str = "<s><t>hello and welcome to our monthly meeting</t></s>";
    const SALES: &str = "<s><t>sales went up by a third last quarter</t></s>";
    const SALES_AGAIN: &str = "<s><t>sales went up by a tenth last quarter</t></s>";
    const OTHER_WORDS: &str = "<s><t>what we want to do about it next year</t></s>";
    const LAST_WORDS: &str = "<s><t>thank you all for coming</t></s>";
    const OTHER: &str = "<z>0123456789 0123456789 0123456789</z>";
    const THIRD: &str = "<q>#####################</q>";

    #[test]
    fn edited_slides_are_known_by_their_words() {
        let ours = [
            ("a", "slide", "s1.xml", HELLO),
            ("b", "slide", "s2.xml", SALES),
            ("t", "theme", "t.xml", OTHER),
        ];
        let theirs = [
            ("t", "theme", "t.xml", THIRD),
            ("e", "slide", "s3.xml", OTHER),
            ("f", "slide", "s4.xml", SALES_AGAIN),
            ("g", "slide", "s5.xml", HELLO_AGAIN),
        ];
        let got = paired(("", &ours), ("", &theirs), Between::Session);
        assert_eq!(got[0], pairs(&[("t", "t")])[0]);
        let slides: BTreeSet<_> = got[1..].iter().cloned().collect();
        assert_eq!(slides, pairs(&[("a", "g"), ("b", "f")]).into_iter().collect());
        let strange = [("e", "slide", "s3.xml", OTHER), ("f", "slide", "s4.xml", THIRD)];
        assert_eq!(paired(("", &ours[..1]), ("", &strange), Between::Session), []);
    }

    #[test]
    fn slides_are_known_by_shapes_within_a_session_and_by_place_in_the_result() {
        let numbered =
            |id: u32, text: &str| text.replace("<s>", &format!("<s><cNvPr id=\"{id}\" name=\"Box\"/>"));
        let ours = [("a", "slide", "s1.xml", &*numbered(2, HELLO))];
        let (turned, again) = (numbered(2, SALES), numbered(3, HELLO_AGAIN));
        let theirs = [
            ("e", "slide", "s2.xml", &*turned),
            ("f", "slide", "s3.xml", &*again),
        ];
        let got = paired(("", &ours), ("", &theirs), Between::Session);
        assert_eq!(got, pairs(&[("a", "e")]));
        let both = [ours[0], ("b", "slide", "s4.xml", &*again)];
        let shown = "<sldId r:id=\"f\"/><sldId r:id=\"e\"/>";
        for (from, wanted) in [
            (Between::Session, [("a", "e"), ("b", "f")]),
            (Between::Result, [("a", "f"), ("b", "e")]),
        ] {
            let got: BTreeSet<_> = paired(("", &both), (shown, &theirs), from).into_iter().collect();
            assert_eq!(got, pairs(&wanted).into_iter().collect());
        }
        let unnamed = |text: &str| text.replace("name=\"Box\"", "name=\"\"");
        let (ours, turned) = (unnamed(ours[0].3), unnamed(&turned));
        let theirs = [("e", "slide", "s2.xml", &*turned), theirs[1]];
        let got = paired(
            ("", &[("a", "slide", "s1.xml", &*ours)]),
            ("", &theirs),
            Between::Session,
        );
        assert_eq!(got, pairs(&[("a", "f")]));
    }

    #[test]
    fn a_slide_of_other_shapes_is_the_old_one_only_in_its_place() {
        let slide =
            |id: u32, text: &str| text.replace("<s>", &format!("<s><cNvPr id=\"{id}\" name=\"Box\"/>"));
        let texts = [
            slide(2, OTHER_WORDS),
            slide(3, HELLO),
            slide(4, SALES),
            slide(5, LAST_WORDS),
        ];
        let again = slide(9, HELLO_AGAIN);
        let list = |names: &[&str]| -> String {
            names
                .iter()
                .map(|id| format!("<x r:id=\"{id}\"/>"))
                .collect::<Vec<_>>()
                .concat()
        };
        let ours = [
            ("a", "slide", "s1.xml", &*texts[0]),
            ("b", "slide", "s2.xml", &*texts[1]),
            ("c", "slide", "s3.xml", &*texts[2]),
            ("d", "slide", "s4.xml", &*texts[3]),
        ];
        let theirs = [ours[0], ("n", "slide", "s5.xml", &*again), ours[2], ours[3]];
        let met = |order: &[&str]| {
            let got = paired(
                (&list(&["a", "b", "c", "d"]), &ours),
                (&list(order), &theirs),
                Between::Session,
            );
            got.contains(&("b".to_owned(), "n".to_owned()))
        };
        assert!(met(&["a", "n", "c", "d"]));
        assert!(!met(&["a", "c", "n", "d"]));
    }

    #[test]
    fn slides_with_the_same_words_are_known_by_their_source() {
        let long = "<s><p a=\"1\"/><p a=\"2\"/><p a=\"3\"/><p a=\"4\"/></s>";
        let longer = "<s><p a=\"1\"/><p a=\"2\"/><p a=\"3\"/><p a=\"5\"/></s>";
        let ours = [("a", "slide", "s1.xml", long)];
        let theirs = [("e", "slide", "s3.xml", OTHER), ("f", "slide", "s4.xml", longer)];
        assert_eq!(
            paired(("", &ours), ("", &theirs), Between::Session),
            pairs(&[("a", "f")])
        );
    }

    #[test]
    fn the_original_and_the_engines_copy_agree_in_order() {
        let ours = [("a", "slide", "s1.xml", HELLO), ("b", "slide", "s2.xml", SALES)];
        let theirs = [
            ("a", "slide", "s1.xml", SALES_AGAIN),
            ("b", "slide", "s2.xml", HELLO_AGAIN),
        ];
        let got = paired(("", &ours), ("", &theirs), Between::Original);
        assert_eq!(got, pairs(&[("a", "a"), ("b", "b")]));
        let turned = "<x r:id=\"b\"/><x r:id=\"a\"/>";
        let got = paired(("", &ours), (turned, &theirs), Between::Original);
        assert_eq!(got, pairs(&[("a", "b"), ("b", "a")]));
    }

    #[test]
    fn a_chart_sheet_is_no_twin_of_a_sheet_of_cells() {
        let sheet = |name: &str, id: &str| format!("<sheet name=\"{name}\" sheetId=\"{id}\" r:id=\"{id}\"/>");
        let list = format!("<sheets>{}{}</sheets>", sheet("Plot", "1"), sheet("Data", "2"));
        let ours = [
            ("1", "chartsheet", "c.xml", OTHER),
            ("2", "worksheet", "d.xml", OTHER),
        ];
        let theirs = [
            ("1", "worksheet", "e.xml", THIRD),
            ("2", "worksheet", "d.xml", OTHER),
        ];
        let got = paired((&list, &ours), (&list, &theirs), Between::Session);
        assert_eq!(got, pairs(&[("2", "2")]));
    }

    #[test]
    fn what_differs_in_number_is_known_by_its_file() {
        let ours = [("a", "chart", "c1.xml", HELLO)];
        let theirs = [("e", "chart", "c0.xml", OTHER), ("f", "chart", "c1.xml", SALES)];
        assert_eq!(
            paired(("", &ours), ("", &theirs), Between::Session),
            pairs(&[("a", "f")])
        );
    }

    #[test]
    fn a_header_beside_a_new_one_keeps_its_section() {
        let one = "<sectPr><headerReference r:id=\"a\"/></sectPr>";
        let two =
            "<sectPr><headerReference r:id=\"f\"/></sectPr><sectPr><headerReference r:id=\"e\"/></sectPr>";
        let ours = [("a", "header", "h1.xml", HELLO)];
        let theirs = [("e", "header", "h1.xml", OTHER), ("f", "header", "h2.xml", SALES)];
        assert_eq!(
            paired((one, &ours), (two, &theirs), Between::Session),
            pairs(&[("a", "f")])
        );
        assert_eq!(
            paired((two, &theirs), (one, &ours), Between::Session),
            pairs(&[("f", "a")])
        );
    }

    #[test]
    fn a_slide_has_one_partner_even_if_two_are_alike() {
        let ours = [("a", "slide", "s1.xml", HELLO)];
        let theirs = [
            (
                "e",
                "slide",
                "s2.xml",
                "<s><t>hello and welcome to our yearly dinner</t></s>",
            ),
            ("f", "slide", "s3.xml", HELLO_AGAIN),
        ];
        assert_eq!(
            paired(("", &ours), ("", &theirs), Between::Session),
            pairs(&[("a", "f")])
        );
    }

    #[test]
    fn a_slide_with_its_words_in_new_clothes_is_known() {
        let dressed = format!(
            "<s><look all=\"{}\"/>{}",
            "blue ".repeat(200),
            HELLO.trim_start_matches("<s>")
        );
        let ours = [("a", "slide", "s1.xml", HELLO)];
        let theirs = [
            ("e", "slide", "s2.xml", OTHER),
            ("f", "slide", "s3.xml", &dressed),
        ];
        assert_eq!(
            paired(("", &ours), ("", &theirs), Between::Session),
            pairs(&[("a", "f")])
        );
    }

    #[test]
    fn slides_that_differ_only_in_their_picture_are_told_apart() {
        let shows = |target: &str| {
            format!("<Relationships><Relationship Id=\"p\" Type=\"x/image\" Target=\"{target}\"/></Relationships>")
        };
        let (one, two) = (shows("one.png"), shows("two.png"));
        let ours = [
            ("a", "slide", "s1.xml", HELLO),
            ("b", "slide", "s2.xml", HELLO),
            ("c", "links", "_rels/s1.xml.rels", &one),
            ("d", "links", "_rels/s2.xml.rels", &two),
            ("p", "image", "one.png", "1"),
            ("q", "image", "two.png", "2"),
        ];
        let theirs = [
            ("e", "slide", "s7.xml", HELLO),
            ("f", "links", "_rels/s7.xml.rels", &two),
            ("p", "image", "two.png", "2"),
        ];
        let mut got = paired(("", &ours), ("", &theirs), Between::Session);
        got.retain(|(_, theirs)| theirs == "e");
        assert_eq!(got, pairs(&[("b", "e")]));
    }
}
