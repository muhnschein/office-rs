// SPDX-License-Identifier: LGPL-2.1-or-later
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use crate::align::{align, likeness};
use crate::book::index;
use crate::ids::{linked, on_sheet, renumbered, space, Space};
use crate::inline::closings;
use crate::order::{identity, position, Place, WHOLE, WORD};
use crate::xml::{hash_of, splice, Attr, Edits, Id, Meaning, Tree, ROOT};
use crate::Error;

const COMPATIBILITY: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const MAX_MOVED: usize = 4000;
const MAX_LEVELS: usize = 512;
const WHITE: [char; 4] = [' ', '\t', '\r', '\n'];

pub trait Refs {
    fn attr(&mut self, n: &Tree, id: Id, a: &Attr) -> Result<Option<String>, Error>;
    fn text(&mut self, n: &Tree, id: Id) -> Result<Option<String>, Error>;
    fn learn(&mut self, o: &Tree, o_id: Id, b: &Tree, b_id: Id);
    fn home(&self, _: &Tree, _: Id) -> Option<String> {
        None
    }
}

pub struct Weave<'t> {
    pub o: &'t Tree,
    pub b: &'t Tree,
    pub n: &'t Tree,
    hb: Vec<u64>,
    hn: Vec<u64>,
    text_o: Vec<(u64, u64)>,
    text_b: Vec<(u64, u64)>,
    b_means: &'t dyn Meaning,
    n_means: &'t dyn Meaning,
    pub refs: &'t mut dyn Refs,
    pub edits: Edits,
    fill: BTreeMap<Id, String>,
    moved: HashMap<u64, Vec<(u32, Id)>>,
    turns: [Vec<u32>; 2],
    pub ends: [HashMap<Id, String>; 2],
    root: BTreeMap<String, String>,
    pub coarse: bool,
    copies: Option<HashSet<u64>>,
    shown: HashSet<String>,
    redrawn: usize,
    next_effect: u32,
    saved: Load,
    rough: bool,
}

struct Own {
    id: Id,
    matched: bool,
    taken: bool,
}

struct Old {
    id: Id,
    own: Option<usize>,
    kept: bool,
    taken: bool,
}

struct Kids {
    o: Vec<Own>,
    b: Vec<Old>,
    n: Vec<(Id, Option<usize>)>,
}

const MARKS: &[&str] = &[
    "tab",
    "br",
    "cr",
    "softHyphen",
    "noBreakHyphen",
    "sym",
    "ptab",
    "commentReference",
    "footnoteReference",
    "endnoteReference",
    "fldChar",
    "drawing",
    "pict",
    "object",
];

const UNSEEN: &[&str] = &[
    "Fallback",
    "posOffset",
    "align",
    "pctWidth",
    "pctHeight",
    "pctPosHOffset",
    "pctPosVOffset",
];

pub fn source(tree: &Tree, range: Range<usize>) -> Result<&str, Error> {
    tree.src().get(range).ok_or(Error::Conflict)
}

pub fn rewritten(tree: &Tree, id: Id, edits: Edits) -> Result<String, Error> {
    let whole = tree.whole(id);
    let inside = |at: usize| at.checked_sub(whole.start).ok_or(Error::Conflict);
    let edits = edits
        .into_iter()
        .map(|(r, new)| Ok((inside(r.start)?..inside(r.end)?, new)))
        .collect::<Result<Edits, Error>>()?;
    splice(source(tree, whole)?, edits)
}

fn texts(tree: &Tree) -> Vec<(u64, u64)> {
    const STEP: u64 = 0x0100_0000_01b3;
    let joined =
        |(h, p): (u64, u64), (kh, kp): (u64, u64)| (h.wrapping_mul(kp).wrapping_add(kh), p.wrapping_mul(kp));
    let mut out = vec![(0u64, 1u64); tree.len()];
    for id in (0..tree.len()).rev() {
        if UNSEEN.contains(&tree.local(id)) {
            continue;
        }
        let mut own = (0, 1);
        if tree.is_leaf(id) {
            for byte in tree.leaf_text(id).bytes() {
                own = joined(own, (u64::from(byte), STEP));
            }
        }
        if MARKS.contains(&tree.local(id))
            && tree
                .parent(id)
                .is_some_and(|p| matches!(tree.local(p), "r" | "Choice"))
        {
            own = joined(own, (hash_of((family(tree, id), comment(tree, id))), STEP));
        }
        for kid in tree.kids(id).filter_map(|k| out.get(k)) {
            own = joined(own, *kid);
        }
        if let Some(place) = out.get_mut(id) {
            *place = own;
        }
    }
    out
}

pub fn comment(tree: &Tree, id: Id) -> Option<Cow<'_, str>> {
    tree.get(id, "id").filter(|_| COMMENTED.contains(&tree.local(id)))
}

pub fn chosen(tree: &Tree, id: Id) -> Id {
    if tree.local(id) != "AlternateContent" {
        return id;
    }
    tree.kid(id, "Choice")
        .and_then(|c| tree.kids(c).next())
        .unwrap_or(id)
}

pub fn kin(a: &Tree, i: Id, b: &Tree, j: Id) -> bool {
    family(a, i) == family(b, j)
}

pub fn family(tree: &Tree, id: Id) -> u64 {
    let at = chosen(tree, id);
    match tree.local(at) {
        "drawing" | "pict" | "object" => hash_of("drawing"),
        "pic" | "graphicFrame" | "contentPart" => hash_of("pic"),
        name if ANCHORS.contains(&name) => hash_of("anchor"),
        _ => tree.name_key(at),
    }
}

const ANCHORS: &[&str] = &["oneCellAnchor", "twoCellAnchor", "absoluteAnchor"];

fn anchored(tree: &Tree, id: Id) -> Option<u64> {
    let at = chosen(tree, id);
    let inside = |k: &Id| !matches!(tree.local(*k), "from" | "to" | "ext" | "pos" | "clientData");
    ANCHORS
        .contains(&tree.local(at))
        .then(|| tree.kids(at).find(inside).map_or(0, |k| family(tree, k)))
}

const RULERS: &[(&str, &str)] = &[
    ("w", "code"),
    ("h", "code"),
    ("val", "themeColor themeTint themeShade"),
    ("color", "themeColor themeTint themeShade"),
    ("fill", "themeFill themeFillTint themeFillShade"),
    ("ascii", "asciiTheme"),
    ("hAnsi", "hAnsiTheme"),
    ("eastAsia", "eastAsiaTheme"),
    ("cs", "cstheme"),
    ("before", "beforeLines beforeAutospacing"),
    ("after", "afterLines afterAutospacing"),
    ("left", "leftChars startChars start"),
    ("start", "leftChars startChars left"),
    ("right", "rightChars endChars end"),
    ("end", "rightChars endChars right"),
    ("firstLine", "firstLineChars hangingChars hanging"),
    ("hanging", "firstLineChars hangingChars firstLine"),
];

const BLOCKS: &[&str] = &["p", "style"];
const LISTS: &[&str] = &["definedNames", "extLst", "hyperlinks"];
const FRAMES: &[&str] = &[
    "sp",
    "pic",
    "graphicFrame",
    "grpSp",
    "cxnSp",
    "contentPart",
    "drawing",
    "inline",
    "anchor",
];

fn named(tree: &Tree, id: Id) -> Option<Id> {
    let at = chosen(tree, id);
    let own = matches!(tree.local(at), "cNvPr" | "docPr" | "tableColumn");
    if own {
        return Some(at);
    }
    let framed = FRAMES.contains(&tree.local(at));
    tree.below(at)
        .take(if framed { 10 } else { 0 })
        .find(|k| matches!(tree.local(*k), "cNvPr" | "docPr"))
}

fn title(tree: &Tree, id: Id) -> Option<String> {
    Some(tree.get(named(tree, id)?, "name")?.into_owned())
}

pub fn label(tree: &Tree, id: Id) -> String {
    let mut out = title(tree, id).unwrap_or_default();
    let mut skip = 0;
    for k in tree.below(id) {
        if UNSEEN.contains(&tree.local(k)) || matches!(tree.local(k), "instrText" | "delInstrText") {
            skip = tree.below(k).end;
        }
        if k >= skip && tree.is_leaf(k) && !tree.inside(k).is_empty() {
            out.push_str(&tree.leaf_text(k));
        }
        if out.len() > 2000 {
            break;
        }
    }
    out
}

fn shape_id(tree: &Tree, id: Id) -> Option<String> {
    if let Some(model) = tree.get(id, "modelId").filter(|_| tree.local(id) == "sp") {
        return Some(model.into_owned());
    }
    let named = named(tree, id).filter(|k| tree.local(*k) != "docPr" && !on_sheet(tree, *k))?;
    let own = tree.attrs(named).iter().find(|a| tree.attr_name(a) == "id")?;
    Some(tree.attr_value(own).into_owned())
}

fn on_slide(tree: &Tree, id: Id) -> Option<String> {
    let top = tree.parent(id).is_some_and(|p| tree.local(p) == "spTree");
    shape_id(tree, id).filter(|_| top)
}

fn turns(tree: &Tree, meanings: &[u64]) -> Vec<u32> {
    let mut met: HashMap<u64, u32> = HashMap::new();
    let mut turn = |(id, meaning): (Id, &u64)| {
        let count = met.entry(*meaning).or_default();
        *count = count.saturating_add(u32::from(!tree.local(id).ends_with("Pr")));
        *count
    };
    meanings.iter().enumerate().map(&mut turn).collect()
}

fn drawings(tree: &Tree) -> usize {
    (0..tree.len()).filter(|id| tree.local(*id) == "drawing").count()
}

fn place(tree: &Tree, parent: Id, kid: Id) -> Option<Place> {
    crate::order::place(tree, parent, chosen(tree, kid))
}

fn steady(tree: &Tree, id: Id) -> Option<String> {
    identity(tree, id).filter(|_| !SHIFTING.contains(&tree.local(id)))
}

const SHIFTING: &[&str] = &[
    "conditionalFormatting",
    "hyperlink",
    "mergeCell",
    "comment",
    "brk",
    "shape",
];

fn note_prefixes(tree: &Tree, id: Id, used: &mut HashSet<String>) {
    used.insert(tree.prefix(id).to_owned());
    if let Some(needs) = tree.get(id, "Requires") {
        used.extend(needs.split_whitespace().map(str::to_owned));
    }
    let names = tree
        .attrs(id)
        .iter()
        .filter(|a| !tree.is_binding(a))
        .map(|a| tree.attr_name(a));
    used.extend(names.filter_map(|name| Some(name.split_once(':')?.0.to_owned())));
}

fn ordered(a: Option<Place>, b: Option<Place>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a.rank <= b.rank)
}

fn attributes_below(tree: &Tree, id: Id) -> impl Iterator<Item = (Id, &Attr)> {
    tree.below(id)
        .flat_map(move |id| tree.attrs(id).iter().map(move |a| (id, a)))
}

fn own_numbers(tree: &Tree, id: Id) -> Vec<(Id, &Attr)> {
    let numbered = |(id, a): &(Id, &Attr)| {
        let own = space(tree, *id, a).is_some_and(|(s, _)| s == Space::Frame);
        let mark = COMMENTED.contains(&tree.local(*id)) && tree.attr_local(a) == "id";
        own || mark || (tree.local(*id) == "docPr" && tree.attr_name(a) == "name")
    };
    attributes_below(tree, id).filter(numbered).collect()
}

const COMMENTED: &[&str] = &["commentRangeStart", "commentRangeEnd", "commentReference"];

fn spans(tree: &Tree, cols: Id) -> Vec<Option<String>> {
    tree.kids(cols).map(|col| identity(tree, col)).collect()
}

fn top_effect(tree: &Tree) -> u32 {
    let all = (0..tree.len()).filter(|id| tree.local(*id) == "cTn");
    all.filter_map(|id| tree.get(id, "id")?.parse().ok())
        .max()
        .unwrap_or(0)
}

const UNWEIGHED: &[&str] = &[
    "proofErr",
    "lastRenderedPageBreak",
    "bookmarkStart",
    "bookmarkEnd",
];

type Load = HashMap<(u64, u64), i64>;

fn load(tree: &Tree, id: Id, sign: i64, out: &mut Load) {
    let heavy = |id: &Id| !UNWEIGHED.contains(&tree.local(*id));
    let mut add = |key: (u64, u64)| {
        let count = out.entry(key).or_default();
        *count = count.saturating_add(sign);
    };
    for id in tree.below(id).filter(heavy) {
        let own = tree.name_key(id);
        add((own, 0));
        for a in tree.attrs(id) {
            if !tree.is_binding(a) && !renumbered(tree, id, a) {
                add((own, hash_of(tree.attr_key(a))));
            }
        }
    }
}

impl<'t> Weave<'t> {
    pub fn new(
        trees: [&'t Tree; 3],
        b_means: &'t dyn Meaning,
        n_means: &'t dyn Meaning,
        refs: &'t mut dyn Refs,
    ) -> Self {
        let [o, b, n] = trees;
        let (hb, hn) = (b.hashes(b_means), n.hashes(n_means));
        Weave {
            turns: [turns(b, &hb), turns(n, &hn)],
            ends: [closings(b), closings(n)],
            hb,
            hn,
            text_o: texts(o),
            text_b: texts(b),
            b_means,
            n_means,
            o,
            b,
            n,
            refs,
            edits: Vec::new(),
            fill: BTreeMap::new(),
            moved: HashMap::new(),
            root: BTreeMap::new(),
            coarse: false,
            copies: None,
            shown: (0..b.len()).filter_map(|id| on_slide(b, id)).collect(),
            redrawn: 0,
            next_effect: top_effect(o).max(top_effect(n)),
            saved: Load::new(),
            rough: false,
        }
    }

    pub fn same(&self) -> bool {
        self.unchanged(ROOT, ROOT)
    }

    pub fn rough(&self) -> bool {
        let new = drawings(self.n).saturating_sub(drawings(self.b));
        self.rough || self.redrawn > new
    }

    pub fn run(&mut self) -> Result<(), Error> {
        if self.o.name_key(ROOT) != self.n.name_key(ROOT) {
            return Err(Error::Conflict);
        }
        if self.same() {
            return Ok(());
        }
        self.node(ROOT, Some(ROOT), ROOT)
    }

    pub fn replace_root(&mut self) -> Result<(), Error> {
        self.edits.clear();
        self.fill.clear();
        self.moved.clear();
        self.rough = true;
        self.attributes(ROOT, Some(ROOT), ROOT)?;
        let tree = self.n;
        let new = tree
            .kids(ROOT)
            .map(|k| self.emit(k, ROOT))
            .collect::<Result<String, Error>>()?;
        self.set_inside(ROOT, new);
        Ok(())
    }

    pub fn finish(mut self) -> Result<Vec<u8>, Error> {
        self.declare_root()?;
        for (id, content) in std::mem::take(&mut self.fill) {
            self.edits.push(self.opened(id, &content));
        }
        Ok(splice(self.o.src(), self.edits)?.into_bytes())
    }

    fn opened(&self, id: Id, content: &str) -> (Range<usize>, String) {
        let end = self.o.open(id).end;
        (
            end.saturating_sub(2)..end,
            format!(">{content}</{}>", self.o.qname(id)),
        )
    }

    fn declare_root(&mut self) -> Result<(), Error> {
        if self.root.is_empty() {
            return Ok(());
        }
        let mut new: String = self
            .root
            .iter()
            .map(|(prefix, uri)| binding(prefix, uri))
            .collect();
        let prefixes = self.root.keys().cloned().collect::<Vec<_>>().join(" ");
        let listed = self
            .o
            .attrs(ROOT)
            .iter()
            .find(|a| self.o.attr_local(a) == "Ignorable");
        if let Some(a) = listed {
            let end = self.o.attr_inside(a).end;
            self.edits.push((end..end, format!(" {prefixes}")));
        } else {
            match self.o.uri(ROOT, "mc").as_deref() {
                Some(COMPATIBILITY) => {}
                Some(_) => return Err(Error::Conflict),
                None => new.push_str(&binding("mc", COMPATIBILITY)),
            }
            new.extend([" mc:Ignorable=\"", &prefixes, "\""]);
        }
        let at = self.o.name_end(ROOT);
        self.edits.push((at..at, new));
        Ok(())
    }

    pub fn node(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let local = self.n.local(n);
        if self.at_once(o, b, n) {
            return self.renew(o, b, n);
        }
        if self.o.local(o) == "AlternateContent" && local != "AlternateContent" {
            return self.inner(o, b, n);
        }
        if self.o.name_key(o) != self.n.name_key(n) {
            let anchor = b.filter(|_| ANCHORS.contains(&local));
            return anchor.map_or(Err(Error::Conflict), |b| self.anchor(o, b, n));
        }
        if local == "c" && position(self.n, n).is_some() {
            return self.cell(o, b, n);
        }
        self.attributes(o, b, n)?;
        if self.n.is_leaf(n) && self.o.is_leaf(o) && b.is_none_or(|b| self.b.is_leaf(b)) {
            return self.leaf(o, b, n);
        }
        let done = b.map_or(Ok(false), |b| self.inline(o, b, n))?;
        if done {
            Ok(())
        } else {
            self.content(o, b, n)
        }
    }

    fn at_once(&self, o: Id, b: Option<Id>, n: Id) -> bool {
        match self.n.local(n) {
            "cols" => b.is_none_or(|b| spans(self.o, o) != spans(self.b, b)),
            "timing" => b.is_some(),
            local => WHOLE.contains(&local) || (self.coarse && BLOCKS.contains(&local)),
        }
    }

    fn renew(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        if let Some(b) = b.filter(|b| self.b.below(*b).len() <= MAX_MOVED) {
            self.remember(o, b, MAX_LEVELS);
        }
        let before = std::mem::take(&mut self.saved);
        self.replace(o, n)?;
        let mut left = std::mem::replace(&mut self.saved, before);
        load(self.o, o, 1, &mut left);
        match b {
            Some(b) => load(self.b, b, -1, &mut left),
            None => load(self.n, n, -1, &mut left),
        }
        if left.values().any(|count| *count > 0) {
            self.rough = true;
        }
        Ok(())
    }

    fn inner(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let inner = chosen(self.o, o);
        if self.o.name_key(inner) != self.n.name_key(n) {
            return Err(Error::Conflict);
        }
        self.node(inner, b, n)?;
        self.drop_fallback(o);
        Ok(())
    }

    fn content(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        self.children(o, b, n)?;
        match self.n.local(n) {
            "row" => self.drop_attr(o, "spans"),
            "AlternateContent" if self.n.kid(n, "Fallback").is_none() => self.drop_fallback(o),
            _ => {}
        }
        Ok(())
    }

    fn anchor(&mut self, o: Id, b: Id, n: Id) -> Result<(), Error> {
        if !ANCHORS.contains(&self.o.local(o)) || reach(self.b, b) != reach(self.n, n) {
            return Err(Error::Conflict);
        }
        let inside = |tree: &Tree, id: Id| {
            tree.kids(id)
                .filter(|k| !matches!(tree.local(*k), "to" | "ext" | "pos"))
                .collect::<Vec<_>>()
        };
        let (ours, old, new) = (inside(self.o, o), inside(self.b, b), inside(self.n, n));
        if [old.len(), new.len()] != [ours.len(); 2] {
            return Err(Error::Conflict);
        }
        for ((o, b), n) in ours.into_iter().zip(old).zip(new) {
            if !self.unchanged(b, n) {
                self.node(o, Some(b), n)?;
            }
        }
        Ok(())
    }

    fn drop_fallback(&mut self, o: Id) {
        if let Some(fallback) = self.o.kid(o, "Fallback") {
            self.delete(fallback);
        }
    }

    pub fn woven(&mut self, o: Id, b: Id, n: Id) -> Result<String, Error> {
        let mark = self.edits.len();
        self.node_or_replace(o, Some(b), n)?;
        let mut edits = self.edits.split_off(mark);
        for (id, content) in self.fill.split_off(&o) {
            if self.o.below(o).contains(&id) {
                edits.push(self.opened(id, &content));
            } else {
                self.fill.insert(id, content);
            }
        }
        rewritten(self.o, o, edits)
    }

    pub fn drop_attr(&mut self, o: Id, name: &str) {
        let known = self.o.attrs(o).iter().find(|a| self.o.attr_name(a) == name);
        self.edits
            .extend(known.map(|a| (self.o.attr_whole(a), String::new())));
    }

    pub fn delete(&mut self, o: Id) {
        self.edits.push((self.o.whole(o), String::new()));
    }

    pub fn replace(&mut self, o: Id, n: Id) -> Result<(), Error> {
        let new = self.emit(n, o)?;
        self.edits.push((self.o.whole(o), new));
        Ok(())
    }

    pub fn set_inside(&mut self, o: Id, content: String) {
        if self.o.self_closing(o) {
            self.fill.insert(o, content);
        } else {
            self.edits.push((self.o.inside(o), content));
        }
    }

    fn leaf(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let new = self.n.leaf_text(n);
        if new == b.map_or_else(|| self.o.leaf_text(o), |b| self.b.leaf_text(b)) {
            return Ok(());
        }
        let raw = match self.refs.text(self.n, n)? {
            Some(raw) => raw,
            None => source(self.n, self.n.inside(n))?.to_owned(),
        };
        if new.trim_matches(WHITE) != new
            && self.n.get(n, "space").is_some()
            && b.is_some_and(|b| self.b.get(b, "space").is_some())
            && self.o.get(o, "space").is_none()
        {
            let at = self.o.name_end(o);
            self.edits.push((at..at, " xml:space=\"preserve\"".to_owned()));
        }
        self.set_inside(o, raw);
        Ok(())
    }

    pub fn same_attr(&self, b: Id, n: Id, a: &Attr) -> bool {
        let Some(old) = self
            .b
            .attrs(b)
            .iter()
            .find(|x| self.b.attr_key(x) == self.n.attr_key(a))
        else {
            return false;
        };
        self.b_means.attr(self.b, b, old) == self.n_means.attr(self.n, n, a)
    }

    pub fn attributes(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let (old, new) = (self.o, self.n);
        for a in new.attrs(n).iter().filter(|a| !new.is_binding(a)) {
            if b.is_none_or(|b| !self.same_attr(b, n, a)) && new.attr_local(a) != "Ignorable" {
                self.set_attr(o, n, a)?;
                self.drop_rulers(o, n, new.attr_local(a));
            }
        }
        let Some(b) = b else { return Ok(()) };
        for a in self.b.attrs(b).iter().filter(|a| !self.b.is_binding(a)) {
            let key = self.b.attr_key(a);
            if new.attrs(n).iter().any(|x| new.attr_key(x) == key) {
                continue;
            }
            if let Some(gone) = old.attrs(o).iter().find(|x| old.attr_key(x) == key) {
                self.drop_own(gone);
            }
            self.drop_rulers(o, n, self.b.attr_local(a));
        }
        Ok(())
    }

    fn drop_own(&mut self, a: &Attr) {
        let gone = (self.o.attr_whole(a), String::new());
        if !self.edits.contains(&gone) {
            self.edits.push(gone);
        }
    }

    fn drop_rulers(&mut self, o: Id, n: Id, changed: &str) {
        if self.o.ns(o) != hash_of(WORD) {
            return;
        }
        for ruler in RULERS
            .iter()
            .filter(|(ruled, _)| *ruled == changed)
            .flat_map(|(_, rulers)| rulers.split(' '))
        {
            let known = self.o.attrs(o).iter().find(|a| self.o.attr_local(a) == ruler);
            if let Some(known) = known.filter(|_| self.n.get(n, ruler).is_none()) {
                self.drop_own(known);
            }
        }
    }

    pub fn set_attr(&mut self, o: Id, n: Id, a: &Attr) -> Result<(), Error> {
        let raw = self
            .refs
            .attr(self.n, n, a)?
            .unwrap_or_else(|| self.n.attr_raw(a).to_owned());
        let raw = raw.replace('"', "&quot;");
        let known = self
            .o
            .attrs(o)
            .iter()
            .find(|x| self.o.attr_key(x) == self.n.attr_key(a));
        if let Some(known) = known {
            let whole = self.o.attr_whole(known);
            let name = self.o.attr_name(known);
            self.edits.push((whole, format!("{name}=\"{raw}\"")));
            return Ok(());
        }
        let name = self.n.attr_name(a);
        let new = match name.split_once(':') {
            Some((prefix, _)) => self.bindings(&HashSet::from([prefix.to_owned()]), n, o, false)?,
            None => String::new(),
        };
        let at = self.o.name_end(o);
        self.edits.push((at..at, format!("{new} {name}=\"{raw}\"")));
        Ok(())
    }

    fn bindings(&mut self, used: &HashSet<String>, n: Id, scope: Id, nested: bool) -> Result<String, Error> {
        let ignorable = self.n.get(ROOT, "Ignorable").unwrap_or_default().into_owned();
        let mut out = String::new();
        let mut used: Vec<_> = used.iter().collect();
        used.sort();
        for prefix in used {
            let Some(uri) = self.n.uri(n, prefix) else {
                continue;
            };
            let here = self.o.uri(scope, prefix);
            if here.as_deref() == Some(&*uri) {
                continue;
            }
            if ignorable.split_whitespace().any(|p| p == prefix) {
                if here.is_some() {
                    return Err(Error::Conflict);
                }
                self.root.insert(prefix.clone(), uri.into_owned());
            } else if nested && here.is_some() {
                return Err(Error::Conflict);
            } else {
                out.push_str(&binding(prefix, &uri));
            }
        }
        Ok(out)
    }

    fn reused(&self, n: Id, id: Id) -> Option<Id> {
        let free = !self.coarse && !WHOLE.contains(&self.n.local(n));
        let known = self.moved.get(self.hn.get(id)?).filter(|_| free)?;
        let own_turn = self.turns[1].get(id);
        let same_turn = known.iter().find(|(turn, _)| Some(turn) == own_turn);
        same_turn.or_else(|| known.first()).map(|(_, o)| *o)
    }

    fn is_copy(&mut self, meaning: u64) -> bool {
        let (hb, hn) = (&self.hb, &self.hn);
        let copies = self.copies.get_or_insert_with(|| {
            let mut left: HashMap<u64, i64> = HashMap::new();
            for (h, sign) in hb.iter().map(|h| (h, 1)).chain(hn.iter().map(|h| (h, -1))) {
                let count = left.entry(*h).or_default();
                *count = count.saturating_add(sign);
            }
            left.into_iter().filter(|(_, n)| *n < 0).map(|(h, _)| h).collect()
        });
        copies.contains(&meaning)
    }

    fn again(&mut self, o: Id, n: Id) -> Result<Option<String>, Error> {
        let mut edits = Edits::new();
        let copied = self.meaning_n(n).is_none_or(|meaning| self.is_copy(meaning));
        if !self.own_effects(o, &mut edits) || (copied && !self.own_marks(o, n, &mut edits)?) {
            return Ok(None);
        }
        rewritten(self.o, o, edits).map(Some)
    }

    fn own_effects(&mut self, o: Id, edits: &mut Edits) -> bool {
        let mut known = HashMap::new();
        for (id, a) in attributes_below(self.o, o) {
            let value = self.o.attr_raw(a);
            match (self.o.local(id), self.o.attr_name(a)) {
                ("cTn", "id") => {
                    self.next_effect = self.next_effect.saturating_add(1);
                    known.insert(value, self.next_effect);
                    edits.push((self.o.attr_inside(a), self.next_effect.to_string()));
                }
                ("tn", "val") => match known.get(value) {
                    Some(new) => edits.push((self.o.attr_inside(a), new.to_string())),
                    None => return false,
                },
                _ => {}
            }
        }
        true
    }

    fn own_marks(&mut self, o: Id, n: Id, edits: &mut Edits) -> Result<bool, Error> {
        let (ours, theirs) = (own_numbers(self.o, o), own_numbers(self.n, n));
        if ours.len() != theirs.len() {
            return Ok(false);
        }
        let marks =
            attributes_below(self.o, o).filter(|(_, a)| matches!(self.o.attr_local(a), "paraId" | "textId"));
        edits.extend(marks.map(|(_, a)| (self.o.attr_whole(a), String::new())));
        let controls = self.o.below(o).filter(|id| {
            let above = self.o.parent(*id).map(|p| self.o.local(p));
            self.o.local(*id) == "id" && above == Some("sdtPr")
        });
        edits.extend(controls.map(|id| (self.o.whole(id), String::new())));
        for ((_, old), (id, new)) in ours.into_iter().zip(theirs) {
            let raw = self.refs.attr(self.n, id, new)?;
            let raw = raw.unwrap_or_else(|| self.n.attr_raw(new).to_owned());
            let mark = self.o.attr_name(old);
            edits.push((
                self.o.attr_whole(old),
                format!("{mark}=\"{}\"", raw.replace('"', "&quot;")),
            ));
        }
        Ok(true)
    }

    pub fn emit(&mut self, n: Id, scope: Id) -> Result<String, Error> {
        let tree = self.n;
        let mut edits = Vec::new();
        let mut used = HashSet::new();
        let mut nested = false;
        let below = tree.below(n);
        let mut id = below.start;
        while id < below.end {
            let known = self
                .reused(n, id)
                .map(|o| self.again(o, id))
                .transpose()?
                .flatten();
            if let Some(known) = known {
                if let Some(o) = self.reused(n, id) {
                    load(self.o, o, -1, &mut self.saved);
                    load(tree, id, 1, &mut self.saved);
                }
                edits.push((tree.whole(id), known));
                id = tree.below(id).end;
                nested = true;
            } else {
                if on_slide(tree, id).is_some_and(|own| self.shown.contains(&own)) {
                    self.rough = true;
                }
                let drawn = usize::from(tree.local(id) == "drawing");
                self.redrawn = self.redrawn.saturating_add(drawn);
                note_prefixes(tree, id, &mut used);
                self.translate(id, &mut edits)?;
                id = id.saturating_add(1);
            }
        }
        used.remove("xml");
        for a in tree.attrs(n).iter().filter(|a| tree.is_binding(a)) {
            used.remove(tree.attr_name(a).strip_prefix("xmlns:").unwrap_or(""));
        }
        if edits.first().is_none_or(|(r, _)| *r != tree.whole(n)) {
            let at = tree.name_end(n);
            edits.push((at..at, self.bindings(&used, n, scope, nested)?));
        }
        rewritten(tree, n, edits)
    }

    fn translate(&mut self, n: Id, edits: &mut Edits) -> Result<(), Error> {
        let tree = self.n;
        let home = self.refs.home(tree, n).filter(|_| tree.get(n, "s").is_none());
        if let Some(home) = home.filter(|home| home != "0") {
            let at = tree.name_end(n);
            edits.push((at..at, format!(" s=\"{home}\"")));
        }
        for a in tree.attrs(n).iter().filter(|a| !tree.is_binding(a)) {
            if let Some(new) = self.refs.attr(tree, n, a)? {
                let new = format!("{}=\"{}\"", tree.attr_name(a), new.replace('"', "&quot;"));
                edits.push((tree.attr_whole(a), new));
            }
        }
        if tree.is_leaf(n) {
            edits.extend(self.refs.text(tree, n)?.map(|new| (tree.inside(n), new)));
        }
        Ok(())
    }

    fn portable(&self, o: Id) -> bool {
        let bound = |id: Id| self.o.attrs(id).iter().any(|a| self.o.is_binding(a));
        let above = std::iter::successors(self.o.parent(o), |p| self.o.parent(*p)).filter(|p| *p != ROOT);
        let grouped = self.o.local(o) == "f" && self.o.get(o, "t").is_some();
        !grouped
            && !matches!(self.o.local(o), "bookmarkStart" | "bookmarkEnd")
            && !above.into_iter().any(bound)
    }

    pub fn remember(&mut self, o: Id, b: Id, depth: usize) {
        let same = kin(self.o, o, self.b, b) && self.text_o.get(o) == self.text_b.get(b) && self.agree(o, b);
        let meaning = self.meaning_b(b).filter(|_| same && self.portable(o));
        if let (Some(meaning), Some(turn)) = (meaning, self.turns[0].get(b)) {
            let known = self.moved.entry(meaning).or_default();
            if !known.iter().any(|(other, _)| other == turn) {
                known.push((*turn, o));
            }
        }
        let Some(depth) = depth.checked_sub(1) else {
            return;
        };
        let (o_kids, b_kids): (Vec<_>, Vec<_>) = (self.o.kids(o).collect(), self.b.kids(b).collect());
        for (i, j) in self.match_ob(&o_kids, &b_kids) {
            if let (Some(o), Some(b)) = (o_kids.get(i), b_kids.get(j)) {
                self.remember(*o, *b, depth);
            }
        }
    }

    fn agree(&self, o: Id, b: Id) -> bool {
        let (ours, theirs) = (self.o, self.b);
        theirs.attrs(b).iter().all(|a| {
            let Some(own) = ours
                .attrs(o)
                .iter()
                .find(|x| ours.attr_key(x) == theirs.attr_key(a))
            else {
                return true;
            };
            let free = theirs.attr_name(a).contains(':') && theirs.attr_local(a) == "id";
            free || self.b_means.attr(theirs, b, a).is_none()
                || space(theirs, b, a).is_some()
                || index(theirs, b, a).is_some()
                || alike(&ours.attr_value(own), &theirs.attr_value(a))
        })
    }

    fn match_ob(&self, o: &[Id], b: &[Id]) -> Vec<(usize, usize)> {
        let key = |tree: &Tree, text: &[(u64, u64)], id: Id| {
            let name = family(tree, id);
            match identity(tree, id) {
                Some(own) => hash_of((name, own)),
                None => hash_of((name, text.get(id), title(tree, id))),
            }
        };
        let o_keys: Vec<u64> = o.iter().map(|id| key(self.o, &self.text_o, *id)).collect();
        let b_keys: Vec<u64> = b.iter().map(|id| key(self.b, &self.text_b, *id)).collect();
        let only = |tree: &Tree, all: &[Id], id: Id| {
            let name = family(tree, id);
            all.iter().filter(|x| family(tree, **x) == name).take(2).count() == 1
        };
        let score = |i: usize, j: usize| {
            let (Some(&x), Some(&y)) = (o.get(i), b.get(j)) else {
                return 0;
            };
            if !kin(self.o, x, self.b, y) || identity(self.o, x) != identity(self.b, y) {
                return 0;
            }
            let alike = likeness(&label(self.o, x), &label(self.b, y));
            let sure = alike >= 50 || (only(self.o, o, x) && only(self.b, b, y));
            if sure {
                alike.saturating_add(1)
            } else {
                0
            }
        };
        if o.first().is_some_and(|id| anchored(self.o, *id).is_some()) {
            return self.match_anchors(o, b, &score);
        }
        let mut pairs = align(&o_keys, &b_keys, &score);
        self.cross(o, b, &mut pairs);
        self.level(o, b, &mut pairs);
        pairs
    }

    fn match_anchors(&self, o: &[Id], b: &[Id], score: &dyn Fn(usize, usize) -> u32) -> Vec<(usize, usize)> {
        let kinds = |tree: &Tree, text: &[(u64, u64)], all: &[Id]| {
            let mut out: HashMap<_, (Vec<usize>, Vec<u64>)> = HashMap::new();
            for (i, id) in all.iter().enumerate() {
                let (places, texts) = out.entry(anchored(tree, *id)).or_default();
                places.push(i);
                texts.push(hash_of(text.get(*id)));
            }
            out
        };
        let (ours, mut theirs) = (kinds(self.o, &self.text_o, o), kinds(self.b, &self.text_b, b));
        let mut pairs = Vec::new();
        for (kind, (x, x_text)) in ours {
            let (y, y_text) = theirs.remove(&kind).unwrap_or_default();
            if x.len() == y.len() {
                pairs.extend(x.into_iter().zip(y));
                continue;
            }
            let pair = |i: usize, j: usize| Some((*x.get(i)?, *y.get(j)?));
            let found = align(&x_text, &y_text, &|i, j| {
                pair(i, j).map_or(0, |(i, j)| score(i, j))
            });
            pairs.extend(found.into_iter().filter_map(|(i, j)| pair(i, j)));
        }
        pairs.sort_unstable();
        pairs
    }

    fn level(&self, o: &[Id], b: &[Id], pairs: &mut Vec<(usize, usize)>) {
        let ends = pairs.iter().copied().chain([(o.len(), b.len())]);
        let starts = std::iter::once((0, 0)).chain(
            pairs
                .iter()
                .map(|(i, j)| (i.saturating_add(1), j.saturating_add(1))),
        );
        let mut more = Vec::new();
        for ((i, j), (to_i, to_j)) in starts.zip(ends) {
            let (Some(ours), Some(theirs)) = (o.get(i..to_i), b.get(j..to_j)) else {
                continue;
            };
            let alike = |(x, y): (&Id, &Id)| {
                kin(self.o, *x, self.b, *y) && identity(self.o, *x) == identity(self.b, *y)
            };
            if ours.len() == theirs.len() && ours.iter().zip(theirs).all(alike) {
                more.extend((i..to_i).zip(j..to_j));
            }
        }
        pairs.append(&mut more);
        pairs.sort_unstable();
    }

    fn cross(&self, o: &[Id], b: &[Id], pairs: &mut Vec<(usize, usize)>) {
        let (mut left_o, mut left_b): (HashSet<usize>, HashSet<usize>) =
            ((0..o.len()).collect(), (0..b.len()).collect());
        for (i, j) in pairs.iter() {
            left_o.remove(i);
            left_b.remove(j);
        }
        let own = |tree: &Tree, id: Id| identity(tree, id).map(|own| (tree.name_key(id), own));
        let ours: HashMap<_, usize> = left_o
            .iter()
            .filter_map(|i| Some((own(self.o, *o.get(*i)?)?, *i)))
            .collect();
        pairs.extend(
            left_b
                .iter()
                .filter_map(|j| Some((*ours.get(&own(self.b, *b.get(*j)?)?)?, *j))),
        );
        pairs.sort_unstable();
    }

    fn match_bn(&self, b: &[Id], n: &[Id]) -> Vec<(usize, usize)> {
        let b_keys: Vec<u64> = b.iter().map(|id| hash_of(self.meaning_b(*id))).collect();
        let n_keys: Vec<u64> = n.iter().map(|id| hash_of(self.meaning_n(*id))).collect();
        let score = |i: usize, j: usize| {
            let (Some(&x), Some(&y)) = (b.get(i), n.get(j)) else {
                return 0;
            };
            let row = linked(self.n, y);
            let same = kin(self.b, x, self.n, y)
                && (!row || self.unchanged(x, y))
                && steady(self.b, x) == steady(self.n, y)
                && shape_id(self.b, x) == shape_id(self.n, y);
            if same {
                likeness(&label(self.b, x), &label(self.n, y)).saturating_add(1)
            } else {
                0
            }
        };
        align(&b_keys, &n_keys, &score)
    }

    fn kids(&self, o: Id, b: Option<Id>, n: Id) -> Kids {
        let o: Vec<Id> = self.o.kids(o).collect();
        let b: Vec<Id> = b.map(|b| self.b.kids(b).collect()).unwrap_or_default();
        let n: Vec<Id> = self.n.kids(n).collect();
        let (ob, bn) = (self.match_ob(&o, &b), self.match_bn(&b, &n));
        let own = |id: Id| Own {
            id,
            matched: false,
            taken: false,
        };
        let old = |id: Id| Old {
            id,
            own: None,
            kept: false,
            taken: false,
        };
        let mut kids = Kids {
            o: o.into_iter().map(own).collect(),
            b: b.into_iter().map(old).collect(),
            n: n.into_iter().map(|id| (id, None)).collect(),
        };
        for (i, j) in ob {
            if let (Some(own), Some(old)) = (kids.o.get_mut(i), kids.b.get_mut(j)) {
                own.matched = true;
                old.own = Some(i);
            }
        }
        for (j, k) in bn {
            if let (Some(old), Some((new, from))) = (kids.b.get_mut(j), kids.n.get_mut(k)) {
                old.kept = self.unchanged(old.id, *new);
                *from = Some(j);
            }
        }
        kids
    }

    fn take_strays(&self, parents: (Id, Id), kids: &mut Kids) {
        let all = kids.o.len();
        let mut from = 0;
        let alike = |x: &Old, y: &Old| x.own.is_some() == y.own.is_some();
        let mut runs = kids.b.chunk_by_mut(alike).peekable();
        while let Some(run) = runs.next() {
            if let Some(own) = run.last().and_then(|old| old.own) {
                from = own;
                continue;
            }
            let to = runs.peek().and_then(|next| next.first()?.own).unwrap_or(all);
            let changed = run.iter().filter(|old| !old.kept);
            let places: Vec<_> = changed.map(|old| place(self.b, parents.1, old.id)).collect();
            let mut found = false;
            for own in kids.o.iter_mut().take(to).skip(from) {
                if !own.matched && places.contains(&place(self.o, parents.0, own.id)) {
                    own.taken = true;
                    found = true;
                }
            }
            for old in run {
                old.taken = found;
            }
        }
    }

    fn remember_changed(&mut self, parent: Id, kids: &Kids) {
        if matches!(self.b.local(parent), "row" | "sheetData") {
            return;
        }
        for old in kids.b.iter().filter(|old| !old.kept) {
            if let Some(own) = old.own.and_then(|i| kids.o.get(i)) {
                let mut below = self.b.below(old.id);
                let depth = match below.len() <= MAX_MOVED {
                    true if below.any(|id| self.b.local(id) == "drawing") => 6,
                    true => 3,
                    false => 0,
                };
                self.remember(own.id, old.id, depth);
            }
        }
    }

    pub fn children(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let mut kids = self.kids(o, b, n);
        if let Some(b) = b {
            self.refs.learn(self.o, o, self.b, b);
            self.take_strays((o, b), &mut kids);
        }
        self.remember_changed(b.unwrap_or(ROOT), &kids);
        let mut free: Vec<bool> = kids.o.iter().map(|own| !own.taken && !own.matched).collect();
        let mut at = 0;
        for new in &kids.n {
            at = self.child((o, n), &kids, &mut free, *new, at)?;
        }
        let lives: HashSet<usize> = kids.n.iter().filter_map(|(_, from)| *from).collect();
        let gone = kids.b.iter().enumerate().filter(|(j, _)| !lives.contains(j));
        let dead = gone.filter_map(|(_, old)| kids.o.get(old.own?));
        let taken = kids.o.iter().filter(|own| own.taken);
        dead.chain(taken).for_each(|own| self.delete(own.id));
        Ok(())
    }

    fn child(
        &mut self,
        parents: (Id, Id),
        kids: &Kids,
        free: &mut [bool],
        (new, from): (Id, Option<usize>),
        at: usize,
    ) -> Result<usize, Error> {
        let Some(old) = from.and_then(|j| kids.b.get(j)) else {
            return self.insert(parents, kids, free, new, at);
        };
        match old.own.and_then(|i| Some((i.saturating_add(1), kids.o.get(i)?))) {
            Some((next, _)) if old.kept => Ok(next),
            Some((next, own)) => self.node_or_replace(own.id, Some(old.id), new).map(|()| next),
            None if old.kept && !old.taken => Ok(self.pass(parents.0, kids, free, at)),
            None => self.insert(parents, kids, free, new, at),
        }
    }

    fn pass(&self, o: Id, kids: &Kids, free: &[bool], at: usize) -> usize {
        let own = kids.o.get(at).filter(|_| free.get(at) == Some(&true));
        let stray = own.is_some_and(|own| place(self.o, o, own.id).is_none());
        at.saturating_add(usize::from(stray))
    }

    pub fn node_or_replace(&mut self, o: Id, b: Option<Id>, n: Id) -> Result<(), Error> {
        let (edits, rough, redrawn) = (self.edits.len(), self.rough, self.redrawn);
        let below = self.fill.split_off(&o);
        let mut done = self.node(o, b, n);
        if done == Err(Error::Conflict) {
            self.edits.truncate(edits);
            self.fill.split_off(&o);
            (self.rough, self.redrawn) = (rough, redrawn);
            done = self.renew(o, b, n);
        }
        self.fill.extend(below);
        done
    }

    fn insert(
        &mut self,
        (o, n): (Id, Id),
        kids: &Kids,
        free: &mut [bool],
        new: Id,
        at: usize,
    ) -> Result<usize, Error> {
        let own = identity(self.n, new);
        let spot = place(self.n, n, new);
        let key = self.n.name_key(new);
        let single = spot.filter(|s| !s.repeats).map(|s| s.rank);
        let mine = kids.o.iter().zip(free.iter_mut()).enumerate();
        for (i, (old, free)) in mine.filter(|(_, (_, free))| **free) {
            let old = old.id;
            let twin = own.is_some() && self.o.name_key(old) == key && identity(self.o, old) == own;
            if twin || (single.is_some() && place(self.o, o, old).map(|r| r.rank) == single) {
                *free = false;
                let done = if twin || (LISTS.contains(&self.n.local(new)) && self.o.name_key(old) == key) {
                    self.node_or_replace(old, None, new)
                } else {
                    self.renew(old, None, new)
                };
                return done.map(|()| at.max(i.saturating_add(1)));
            }
        }
        let ahead = kids.o.iter().zip(free.iter()).skip(at);
        let passed = ahead.take_while(|(own, free)| **free && self.goes_before(o, own.id, new, spot));
        let at = at.saturating_add(passed.count());
        let text = self.emit(new, o)?;
        let after = at.checked_sub(1).and_then(|i| kids.o.get(i));
        self.insert_at(o, after.map(|own| own.id), text);
        Ok(at)
    }

    fn goes_before(&self, parent: Id, old: Id, new: Id, spot: Option<Place>) -> bool {
        match (position(self.o, old), position(self.n, new)) {
            (Some(old), Some(new)) => old < new,
            _ => ordered(place(self.o, parent, old), spot),
        }
    }

    pub fn insert_at(&mut self, parent: Id, after: Option<Id>, text: String) {
        if self.o.self_closing(parent) {
            self.fill.entry(parent).or_default().push_str(&text);
            return;
        }
        let at = after.map_or_else(|| self.o.inside(parent).start, |k| self.o.whole(k).end);
        self.edits.push((at..at, text));
    }

    pub fn meaning_b(&self, id: Id) -> Option<u64> {
        self.hb.get(id).copied()
    }

    pub fn stays(&self, b: Id) -> bool {
        self.hb.get(b).is_some_and(|meaning| self.hn.contains(meaning))
    }

    pub fn meaning_n(&self, id: Id) -> Option<u64> {
        self.hn.get(id).copied()
    }

    pub fn unchanged(&self, b: Id, n: Id) -> bool {
        self.meaning_b(b)
            .is_some_and(|old| self.meaning_n(n) == Some(old))
    }
}

fn reach(tree: &Tree, anchor: Id) -> Option<[i64; 4]> {
    let mark = |corner: &str, name: &str| -> Option<i64> {
        tree.leaf_text(tree.kid(tree.kid(anchor, corner)?, name)?)
            .trim()
            .parse()
            .ok()
    };
    let grown = |name: &str| mark("to", name)?.checked_sub(mark("from", name)?);
    Some([grown("col")?, grown("colOff")?, grown("row")?, grown("rowOff")?])
}

fn alike(a: &str, b: &str) -> bool {
    let truth = |v: &str| match v {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    };
    let close = |x: f64, y: f64| (x - y).abs() <= 1e-6 * x.abs().max(1.0);
    a.eq_ignore_ascii_case(b)
        || truth(a).is_some_and(|t| truth(b) == Some(t))
        || a.parse()
            .is_ok_and(|x: f64| b.parse().is_ok_and(|y: f64| close(x, y)))
}

pub fn binding(prefix: &str, uri: &str) -> String {
    let colon = if prefix.is_empty() { "" } else { ":" };
    format!(" xmlns{colon}{prefix}=\"{}\"", crate::xml::escape(uri))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLIDES: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
    const SHEET_DRAWING: &str = "http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing";

    fn tree(uri: &str, inside: &str) -> Tree {
        let source = format!("<x:root xmlns:x=\"{uri}\" xmlns:y=\"y\">{inside}</x:root>");
        Tree::parse(source.into_bytes()).expect(inside)
    }

    fn asked<T>(uri: &str, inside: &str, ask: impl Fn(&Tree, Id) -> T) -> T {
        ask(&tree(uri, inside), 1)
    }

    #[test]
    fn kinds_of_drawings_are_one_family() {
        let own = |inside: &str| asked(SLIDES, inside, family);
        for (a, b) in [
            ("<x:drawing/>", "<x:pict/>"),
            ("<x:pict/>", "<x:object/>"),
            ("<x:pic/>", "<x:graphicFrame/>"),
            ("<x:contentPart/>", "<x:pic/>"),
            ("<x:oneCellAnchor/>", "<x:absoluteAnchor/>"),
            (
                "<x:pic/>",
                "<y:AlternateContent><y:Choice><x:pic/></y:Choice></y:AlternateContent>",
            ),
        ] {
            assert_eq!(own(a), own(b), "{a} {b}");
        }
        for (a, b) in [
            ("<x:pic/>", "<x:drawing/>"),
            ("<x:pic/>", "<x:oneCellAnchor/>"),
            ("<x:p/>", "<x:r/>"),
            ("<x:p/>", "<y:p/>"),
        ] {
            assert_ne!(own(a), own(b), "{a} {b}");
        }
    }

    #[test]
    fn an_anchor_is_of_the_kind_of_what_it_holds() {
        let own = |inside: &str| asked(SLIDES, inside, anchored);
        assert_eq!(own("<x:pic/>"), None);
        assert_eq!(
            own("<x:oneCellAnchor><x:from/><x:clientData/></x:oneCellAnchor>"),
            Some(0)
        );
        let held = own("<x:twoCellAnchor><x:from/><x:to/><x:pic/><x:clientData/></x:twoCellAnchor>");
        assert_eq!(held, Some(hash_of("pic")));
    }

    #[test]
    fn a_label_is_the_name_and_the_visible_words() {
        for (inside, wanted) in [
            ("<x:p><x:t>a</x:t><x:t>b</x:t></x:p>", "ab"),
            (
                "<x:p><x:instrText>a</x:instrText><x:delInstrText>a</x:delInstrText><x:t>b</x:t></x:p>",
                "b",
            ),
            (
                "<x:p><x:Fallback><x:t>a</x:t></x:Fallback><x:align>c</x:align><x:t>b</x:t></x:p>",
                "b",
            ),
            (
                "<x:sp><x:nv><x:cNvPr name=\"Box\"/></x:nv><x:t>b</x:t></x:sp>",
                "Boxb",
            ),
            ("<x:q><x:cNvPr name=\"Box\"/><x:t>b</x:t></x:q>", "b"),
            ("<x:tableColumn name=\"Price\"/>", "Price"),
            ("<x:drawing><x:docPr name=\"P\"/></x:drawing>", "P"),
        ] {
            assert_eq!(asked(SLIDES, inside, label), wanted, "{inside}");
        }
        let long = format!("<x:p>{}</x:p>", "<x:t>letters</x:t>".repeat(1000));
        assert_eq!(asked(SLIDES, &long, label).len(), 2002);
    }

    #[test]
    fn a_shape_is_known_by_its_number_where_the_engine_keeps_it() {
        for (uri, inside, wanted) in [
            (
                SLIDES,
                "<x:sp modelId=\"{1}\"><x:cNvPr id=\"3\"/></x:sp>",
                Some("{1}"),
            ),
            (
                SLIDES,
                "<x:pic modelId=\"{1}\"><x:cNvPr name=\"a\" id=\"3\"/></x:pic>",
                Some("3"),
            ),
            (SLIDES, "<x:sp><x:cNvPr id=\"3\"/></x:sp>", Some("3")),
            (SLIDES, "<x:drawing><x:docPr id=\"3\"/></x:drawing>", None),
            (SLIDES, "<x:p><x:cNvPr id=\"3\"/></x:p>", None),
            (SHEET_DRAWING, "<x:sp><x:cNvPr id=\"3\"/></x:sp>", None),
        ] {
            assert_eq!(asked(uri, inside, shape_id).as_deref(), wanted, "{inside}");
        }
    }

    #[test]
    fn places_are_in_order_when_both_are_known() {
        let at = |rank: usize| Some(Place { rank, repeats: false });
        assert!(ordered(at(1), at(2)) && ordered(at(2), at(2)));
        assert!(!ordered(at(3), at(2)) && !ordered(None, at(2)) && !ordered(at(1), None));
    }

    #[test]
    fn used_prefixes_are_those_of_names_and_needs() {
        let mut used = HashSet::new();
        let inside = "<x:a xmlns:z=\"z\" Requires=\"p q\" y:b=\"1\" c=\"2\"/>";
        note_prefixes(&tree(SLIDES, inside), 1, &mut used);
        assert_eq!(used, ["x", "p", "q", "y"].map(str::to_owned).into());
    }

    #[test]
    fn numbers_a_copy_must_not_share_are_found() {
        let of = |inside: &str| {
            asked(WORD, inside, |t, id| -> Vec<String> {
                let found = own_numbers(t, id).into_iter();
                found.map(|(_, a)| t.attr_name(a).to_owned()).collect()
            })
        };
        assert_eq!(of("<x:docPr id=\"1\" name=\"a\" descr=\"b\"/>"), ["id", "name"]);
        assert_eq!(of("<x:commentReference x:id=\"1\" x:initials=\"a\"/>"), ["x:id"]);
        assert_eq!(of("<x:other id=\"1\" name=\"a\"/>"), [""; 0]);
    }

    #[test]
    fn a_load_counts_each_name_and_unnumbered_attribute() {
        let mut out = Load::new();
        let inside = "<x:p x:val=\"1\" x:rsidR=\"2\" xmlns:z=\"z\"><x:proofErr/><x:b/></x:p>";
        let tree = tree(WORD, inside);
        load(&tree, 1, 3, &mut out);
        let mut counts: Vec<_> = out.values().copied().collect();
        counts.sort_unstable();
        assert_eq!(counts, [3, 3, 3]);
        assert!(out.contains_key(&(tree.name_key(1), 0)));
        let value = tree.attrs(1).iter().find(|a| tree.attr_name(a) == "x:val");
        let value = value.map_or(0, |a| hash_of(tree.attr_key(a)));
        assert!(out.contains_key(&(tree.name_key(1), value)));
        load(&tree, 1, -3, &mut out);
        assert!(out.values().all(|count| *count == 0));
    }

    struct Bare;

    impl Meaning for Bare {
        fn attr(&self, tree: &Tree, _: Id, a: &Attr) -> Option<u64> {
            (tree.attr_name(a) != "unseen").then(|| hash_of(tree.attr_value(a)))
        }

        fn text(&self, tree: &Tree, id: Id) -> Option<u64> {
            Some(hash_of(tree.leaf_text(id)))
        }
    }

    impl Refs for Bare {
        fn attr(&mut self, _: &Tree, _: Id, _: &Attr) -> Result<Option<String>, Error> {
            Ok(None)
        }

        fn text(&mut self, _: &Tree, _: Id) -> Result<Option<String>, Error> {
            Ok(None)
        }

        fn learn(&mut self, _: &Tree, _: Id, _: &Tree, _: Id) {}
    }

    fn between<T>(uri: &str, o: &str, b: &str, ask: impl FnOnce(&mut Weave) -> T) -> T {
        let (o, b) = (tree(uri, o), tree(uri, b));
        let mut refs = Bare;
        ask(&mut Weave::new([&o, &b, &b], &Bare, &Bare, &mut refs))
    }

    fn matched(uri: &str, o: &str, b: &str) -> Vec<(usize, usize)> {
        between(uri, o, b, |weave| {
            let (ours, theirs): (Vec<_>, Vec<_>) =
                (weave.o.kids(ROOT).collect(), weave.b.kids(ROOT).collect());
            weave.match_ob(&ours, &theirs)
        })
    }

    fn para(text: &str) -> String {
        format!("<x:p><x:t>{text}</x:t></x:p>")
    }

    #[test]
    fn only_what_is_surely_the_same_comes_back_elsewhere() {
        let comes_back = |o: &str, b: &str, coarse: bool| {
            between(WORD, o, b, |weave| {
                weave.coarse = coarse;
                weave.remember(1, 1, 0);
                weave.reused(ROOT, 1) == Some(1)
            })
        };
        let unseen = "<x:p unseen=\"1\" val=\"1\"><x:t>a</x:t></x:p>";
        let read = "<x:p val=\"1\"><x:t>a</x:t></x:p>";
        assert!(comes_back(unseen, read, false));
        assert!(!comes_back(unseen, read, true));
        assert!(!comes_back(&unseen.replace(">a<", ">b<"), read, false));
        assert!(!comes_back(
            &unseen.replace(" val=\"1\"", " val=\"2\""),
            read,
            false
        ));
        assert!(!comes_back(&unseen.replace("x:p", "x:tbl"), read, false));
        let whole = |coarse: bool| {
            between(WORD, "<x:tblGrid/>", "<x:tblGrid/>", |weave| {
                weave.coarse = coarse;
                weave.remember(1, 1, 0);
                weave.reused(1, 1)
            })
        };
        assert_eq!((whole(false), whole(true)), (None, None));
    }

    #[test]
    fn what_the_engine_read_is_matched_with_what_was_there() {
        let greeting = para("hello big world");
        let (other, strange) = (para("zzz"), para("qqqqqqqqqqqq"));
        for (o, b, wanted) in [
            (other.clone(), format!("<x:q/>{strange}"), vec![(0, 1)]),
            (format!("{greeting}{other}"), strange.clone(), vec![]),
            (strange, format!("{greeting}{other}"), vec![]),
            (format!("{greeting}{other}"), para("hello big word"), vec![(0, 0)]),
            (
                format!("<x:tbl><x:t>abc</x:t></x:tbl>{other}{other}"),
                para("abc"),
                vec![],
            ),
            (
                format!("{greeting}<x:q/>{other}"),
                format!("{other}{greeting}"),
                vec![(2, 0)],
            ),
        ] {
            assert_eq!(matched(WORD, &o, &b), wanted, "{o} {b}");
        }
        let rows = |all: &[u32]| -> String {
            let row = |at: &u32| ["<x:row r=\"", &at.to_string(), "\"/>"].concat();
            all.iter().map(row).collect()
        };
        let sheet = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        assert_eq!(matched(sheet, &rows(&[1, 2, 3]), &rows(&[2, 4])), [(1, 0)]);
        assert_eq!(
            matched(sheet, &rows(&[1, 2]), &rows(&[2, 3, 1])),
            [(0, 2), (1, 0)]
        );
        assert_eq!(matched(sheet, &rows(&[1, 2]), &rows(&[3, 4])), []);
    }

    #[test]
    fn drawings_on_a_sheet_are_matched_by_kind_and_order() {
        let held = |kind: &str, text: &str| {
            format!("<x:twoCellAnchor><x:from/><x:{kind}><x:t>{text}</x:t></x:{kind}></x:twoCellAnchor>")
        };
        let (one, two) = (held("sp", "one"), held("sp", "two"));
        let (pic, new) = (held("pic", "p"), held("sp", "new"));
        for (o, b, wanted) in [
            (
                vec![&pic, &one, &two],
                vec![&one, &two, &pic],
                vec![(0, 2), (1, 0), (2, 1)],
            ),
            (vec![&one, &two], vec![&two, &one], vec![(0, 0), (1, 1)]),
            (vec![&one, &two, &pic], vec![&two, &pic], vec![(1, 0), (2, 1)]),
            (vec![&one, &two], vec![&one, &new, &two], vec![(0, 0), (1, 2)]),
        ] {
            let all = |list: &[&String]| list.iter().map(|k| k.as_str()).collect::<String>();
            assert_eq!(matched(SHEET_DRAWING, &all(&o), &all(&b)), wanted);
        }
    }

    #[test]
    fn an_original_is_reused_only_where_the_engine_read_it_right() {
        let agree = |o: &str, b: &str| {
            let (o, b) = (format!("<x:c {o}/>"), format!("<x:c {b}/>"));
            between(WORD, &o, &b, |weave| weave.agree(1, 1))
        };
        for (o, b, wanted) in [
            ("a=\"1\"", "a=\"1.0\"", true),
            ("a=\"1\"", "a=\"2\"", false),
            ("a=\"1\"", "b=\"2\"", true),
            ("a=\"1\" b=\"2\"", "b=\"2\"", true),
            ("x:id=\"1\"", "x:id=\"2\"", true),
            ("id=\"1\"", "id=\"2\"", false),
            ("x:val=\"1\"", "x:val=\"2\"", false),
            ("unseen=\"1\"", "unseen=\"2\"", true),
            ("spid=\"1\"", "spid=\"2\"", true),
            ("s=\"1\"", "s=\"2\"", true),
            ("a=\"1\" s=\"1\"", "s=\"2\" a=\"2\"", false),
        ] {
            assert_eq!(agree(o, b), wanted, "{o} {b}");
        }
    }

    #[test]
    fn what_may_move_is_remembered_down_to_a_depth() {
        let nested = "<x:a><x:b><x:c><x:d/></x:c></x:b></x:a>";
        for (depth, wanted) in [(0, 1), (2, 3), (9, 4)] {
            let count = between(WORD, nested, nested, |weave| {
                weave.remember(1, 1, depth);
                weave.moved.len()
            });
            assert_eq!(count, wanted);
        }
        for (inside, wanted) in [
            ("<x:f/>", true),
            ("<x:f t=\"shared\"/>", false),
            ("<x:v t=\"s\"/>", true),
            ("<x:bookmarkStart/>", false),
            ("<x:bookmarkEnd/>", false),
        ] {
            assert_eq!(
                between(WORD, inside, inside, |weave| weave.portable(1)),
                wanted,
                "{inside}"
            );
        }
        let bound = "<x:a xmlns:z=\"z\"><x:b/></x:a>";
        assert!(between(WORD, bound, bound, |weave| weave.portable(1)));
        assert!(!between(WORD, bound, bound, |weave| weave.portable(2)));
    }

    #[test]
    fn a_copy_is_what_the_edit_holds_more_often() {
        let (old, new) = ("<x:a/><x:b/>", "<x:b/><x:a/><x:a/>");
        let (o, n) = (tree(WORD, old), tree(WORD, new));
        let mut refs = Bare;
        let mut weave = Weave::new([&o, &o, &n], &Bare, &Bare, &mut refs);
        let copies: Vec<bool> = (1..4).map(|id| weave.is_copy(weave.hn[id])).collect();
        assert_eq!(copies, [false, true, true]);
    }

    fn wove(uri: &str, o: &str, b: &str, n: &str) -> String {
        let (o, b, n) = (tree(uri, o), tree(uri, b), tree(uri, n));
        let mut refs = Bare;
        let mut weave = Weave::new([&o, &b, &n], &Bare, &Bare, &mut refs);
        assert_eq!(weave.run(), Ok(()));
        let new = weave.finish().and_then(Tree::parse);
        let new = new.unwrap();
        source(&new, new.inside(ROOT)).unwrap().to_owned()
    }

    fn weaves(uri: &str, cases: &[[&str; 4]]) {
        for [o, b, n, wanted] in cases {
            assert_eq!(&wove(uri, o, b, n), wanted, "{o} | {b} | {n}");
        }
    }

    #[test]
    fn things_too_unlike_to_match_are_matched_by_their_place() {
        let list = |all: &[&str]| all.iter().map(|text| para(text)).collect::<String>();
        let (known, strange) = (list(&["same", "aaa", "bbb"]), list(&["same", "xxx", "yyy"]));
        assert_eq!(matched(WORD, &known, &strange), [(0, 0), (1, 1), (2, 2)]);
        assert_eq!(
            matched(WORD, &known, &list(&["same", "xxx", "yyy", "zzz"])),
            [(0, 0)]
        );
        assert_eq!(
            matched(WORD, &known, &format!("{}{}<x:q/>", para("same"), para("xxx"))),
            [(0, 0)]
        );
        let (two, three) = (
            "<x:brk id=\"1\"/><x:brk id=\"2\"/>",
            "<x:brk id=\"1\"/><x:brk id=\"3\"/>",
        );
        assert_eq!(matched(WORD, two, three), [(0, 0)]);
    }

    #[test]
    fn what_the_engine_read_as_something_else_goes_when_that_changes() {
        let (odd, plain) = ("<x:pattFill/>", "<x:solidFill v=\"1\"/>");
        let (red, wide) = ("<x:solidFill v=\"2\"/>", "<x:ln w=\"2\"/>");
        let of = |fill: &str, ln: &str| format!("<x:spPr><x:xfrm/>{fill}{ln}</x:spPr>");
        let ln = "<x:ln w=\"1\"/>";
        let own = format!("{odd}<x:own/>");
        weaves(
            SLIDES,
            &[
                [&of(odd, ln), &of(plain, ln), &of(red, ln), &of(red, ln)],
                [&of(odd, ln), &of(plain, ln), &of("", ln), &of("", ln)],
                [&of(odd, ln), &of(plain, ln), &of(plain, wide), &of(odd, wide)],
                [&of(&own, ln), &of(plain, ln), &of("", ln), &of("<x:own/>", ln)],
                [&of("", ln), &of(plain, ln), &of(plain, wide), &of("", wide)],
            ],
        );
    }

    #[test]
    fn new_things_go_behind_what_the_engine_does_not_show() {
        let (a, b, new) = (para("a"), para("b"), para("new"));
        let (own, seen) = ("<x:own/>", "<x:seen/>");
        let of = |all: &[&str]| all.concat();
        weaves(
            WORD,
            &[
                [
                    &of(&[&a, own, &b]),
                    &of(&[&a, seen, &b]),
                    &of(&[&a, seen, &new, &b]),
                    &of(&[&a, own, &new, &b]),
                ],
                [&a, &of(&[&a, seen]), &of(&[&a, seen, &new]), &of(&[&a, &new])],
                [
                    &of(&[&a, &b]),
                    &of(&[seen, &a, &b]),
                    &of(&[seen, &new, &a, &b]),
                    &of(&[&new, &a, &b]),
                ],
            ],
        );
    }

    #[test]
    fn new_rows_go_between_rows_the_engine_does_not_show() {
        let sheet = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let of = |all: &[u32]| {
            let rows = all.iter().map(|at| format!("<x:row r=\"{at}\"/>"));
            format!("<x:sheetData>{}</x:sheetData>", rows.collect::<String>())
        };
        weaves(
            sheet,
            &[
                [&of(&[1, 5]), &of(&[1]), &of(&[1, 3, 9]), &of(&[1, 3, 5, 9])],
                [&of(&[1, 5, 7]), &of(&[1]), &of(&[1, 6]), &of(&[1, 5, 6, 7])],
            ],
        );
    }

    #[test]
    fn a_new_thing_joins_one_of_its_kind_the_engine_does_not_show() {
        let sheet = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let names = |all: &str| format!("<x:workbook>{all}</x:workbook>");
        let (own, new) = ("<x:definedName name=\"a\"/>", "<x:definedName name=\"b\"/>");
        let list = |all: &str| names(&format!("<x:definedNames>{all}</x:definedNames>"));
        let both = format!("{new}{own}");
        weaves(
            sheet,
            &[
                [&list(own), &names(""), &list(new), &list(&both)],
                [
                    "<x:row r=\"1\" own=\"1\"/><x:row r=\"2\"/>",
                    "",
                    "<x:row r=\"1\" ht=\"5\"/><x:row r=\"3\"/>",
                    "<x:row ht=\"5\" r=\"1\" own=\"1\"/><x:row r=\"2\"/><x:row r=\"3\"/>",
                ],
            ],
        );
        weaves(
            WORD,
            &[[
                "<x:rPr><x:color own=\"1\"/></x:rPr>",
                "<x:rPr/>",
                "<x:rPr><x:color v=\"1\"/><x:sz/></x:rPr>",
                "<x:rPr><x:color v=\"1\"/><x:sz/></x:rPr>",
            ]],
        );
    }

    #[test]
    fn values_written_another_way_are_the_same() {
        for (a, b) in [
            ("a", "A"),
            ("1", "true"),
            ("on", "1"),
            ("0", "off"),
            ("false", "0"),
            ("1.50", "1.5"),
            ("3000000", "3000001"),
        ] {
            assert!(alike(a, b) && alike(b, a), "{a} {b}");
        }
        for (a, b) in [
            ("a", "b"),
            ("true", "off"),
            ("on", "false"),
            ("on", "x"),
            ("1", "2"),
            ("1", "x"),
            ("0.5", "0.50001"),
            ("5", "-5"),
            ("3000000", "3000010"),
            ("-3000000", "-3000010"),
        ] {
            assert!(!alike(a, b) && !alike(b, a), "{a} {b}");
        }
    }

    #[test]
    fn only_letters_and_marks_of_a_run_are_its_words() {
        let words = |inside: &str| {
            let tree = Tree::parse(format!("<p>{inside}</p>").into_bytes());
            tree.map_or((0, 0), |tree| texts(&tree)[0])
        };
        let plain = words("<r><t>ab</t></r>");
        assert_eq!(plain, words("<r><rPr/><t>a</t></r><r><t>b</t></r><tab/>"));
        assert_eq!(plain, words("<r><t>ab</t><posOffset>7</posOffset></r>"));
        assert_ne!(plain, words("<r><t>ba</t></r>"));
        assert_ne!(plain, words("<r><t>ab</t><tab/></r>"));
        assert_ne!(words("<r><tab/></r>"), words("<r><br/></r>"));
        let mark = |name: &str, id: u32| words(&format!("<r><{name} id=\"{id}\"/></r>"));
        assert_ne!(mark("commentReference", 1), mark("commentReference", 2));
        assert_eq!(mark("footnoteReference", 1), mark("footnoteReference", 2));
    }

    #[test]
    fn a_table_grid_is_always_replaced_and_a_paragraph_only_if_told() {
        let at_once = |inside: &str, coarse: bool| {
            between(WORD, inside, inside, |weave| {
                weave.coarse = coarse;
                weave.at_once(1, Some(1), 1)
            })
        };
        let whole = "<x:tblGrid/>";
        assert!(at_once(whole, false) && at_once(whole, true));
        assert!(!at_once("<x:p/>", false) && at_once("<x:p/>", true));
        assert!(!at_once("<x:tbl/>", false) && !at_once("<x:tbl/>", true));
    }
}
