// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::cells::Cells;
use crate::follow::Steady;
use crate::order::SHEET;
use crate::package::Package;
use crate::weave::binding;
use crate::xml::{escape, hash_of, splice, Attr, Edits, Id, Meaning, Tree, ROOT};
use crate::Error;

struct Plain;

impl Meaning for Plain {
    fn attr(&self, tree: &Tree, _: Id, a: &Attr) -> Option<u64> {
        (tree.attr_name(a) != "numFmtId").then(|| hash_of(tree.attr_value(a)))
    }

    fn text(&self, tree: &Tree, id: Id) -> Option<u64> {
        Some(hash_of(tree.leaf_text(id)))
    }
}

const PARTS_OF_LOOK: &[(&str, &str)] = &[("fontId", "fonts"), ("fillId", "fills"), ("borderId", "borders")];
const MAX_FORMAT: usize = 1 << 31;
const SECTIONS: &[&str] = &[
    "numFmts",
    "fonts",
    "fills",
    "borders",
    "cellStyleXfs",
    "cellXfs",
    "cellStyles",
    "dxfs",
];

pub fn main_part(package: &Package) -> Option<String> {
    package
        .rels("")
        .iter()
        .find(|r| r.is("officeDocument"))?
        .part
        .clone()
}

pub fn book_part(package: &Package, kind: &str) -> Option<String> {
    let book = main_part(package)?;
    package.rels(&book).iter().find(|r| r.is(kind))?.part.clone()
}

struct Sheetful {
    styles: Option<Tree>,
    hashes: Vec<u64>,
    strings: Option<Tree>,
    entries: Vec<Id>,
    formats: HashMap<usize, Id>,
    names: HashMap<usize, Id>,
    codes: HashMap<usize, u64>,
    titles: HashMap<usize, u64>,
}

impl Sheetful {
    fn read(package: &Package) -> Result<Self, Error> {
        let part = |kind| book_part(package, kind).map(|p| package.tree(&p)).transpose();
        let styles = part("styles")?;
        let hashes = styles.as_ref().map(|t| t.hashes(&Plain)).unwrap_or_default();
        let strings = part("sharedStrings")?;
        let entries = strings.iter().flat_map(|t| t.kids(ROOT)).collect();
        let mut out = Self {
            styles,
            hashes,
            strings,
            entries,
            formats: HashMap::new(),
            names: HashMap::new(),
            codes: HashMap::new(),
            titles: HashMap::new(),
        };
        out.formats = out.numbered("numFmts", "numFmtId");
        out.names = out.numbered("cellStyles", "xfId");
        out.codes = out.hashed(&out.formats, "formatCode");
        out.titles = out.hashed(&out.names, "name");
        Ok(out)
    }

    fn section(&self, name: &str) -> Vec<Id> {
        let Some(tree) = &self.styles else {
            return Vec::new();
        };
        tree.kid(ROOT, name)
            .map(|s| tree.kids(s).collect())
            .unwrap_or_default()
    }

    fn numbered(&self, section: &str, name: &str) -> HashMap<usize, Id> {
        let all = self.section(section).into_iter().rev();
        all.filter_map(|id| Some((self.number(id, name)?, id))).collect()
    }

    fn hash_at(&self, section: &[Id], index: Option<usize>) -> u64 {
        index
            .and_then(|i| self.hashes.get(*section.get(i)?))
            .copied()
            .unwrap_or(0)
    }

    fn number(&self, id: Id, name: &str) -> Option<usize> {
        self.styles.as_ref()?.get(id, name)?.parse().ok()
    }

    fn format_code(&self, number: usize) -> Option<String> {
        let own = *self.formats.get(&number)?;
        Some(self.styles.as_ref()?.get(own, "formatCode")?.into_owned())
    }

    fn hashed(&self, all: &HashMap<usize, Id>, name: &str) -> HashMap<usize, u64> {
        let hash = |(number, id): (&usize, &Id)| {
            let value = self.styles.as_ref()?.get(*id, name)?;
            Some((*number, hash_of(value)))
        };
        all.iter().filter_map(hash).collect()
    }

    fn looks(&self) -> Looks {
        let parts: Vec<(&str, Vec<Id>)> = PARTS_OF_LOOK
            .iter()
            .map(|(attr, name)| (*attr, self.section(name)))
            .collect();
        let look = |id: &Id| {
            let own: Vec<u64> = parts
                .iter()
                .map(|(attr, all)| self.hash_at(all, self.number(*id, attr)))
                .collect();
            let number = self.number(*id, "numFmtId").unwrap_or(0);
            let rest: Vec<_> = self
                .styles
                .iter()
                .flat_map(|t| t.kids(*id))
                .map(|k| self.hashes.get(k))
                .collect();
            hash_of((
                own,
                number.min(164),
                self.codes.get(&number),
                self.number(*id, "xfId").and_then(|x| self.titles.get(&x)),
                rest,
            ))
        };
        let strings = self.strings.as_ref().map(|t| (t, t.hashes(&Plain)));
        let known = |hash: Option<&u64>| hash.copied().unwrap_or(0);
        Looks {
            cells: self.section("cellXfs").iter().map(look).collect(),
            rules: self
                .section("dxfs")
                .iter()
                .map(|id| known(self.hashes.get(*id)))
                .collect(),
            strings: strings
                .map(|(t, h)| t.kids(ROOT).map(|k| known(h.get(k))).collect())
                .unwrap_or_default(),
        }
    }
}

pub struct Looks {
    cells: Vec<u64>,
    rules: Vec<u64>,
    strings: Vec<u64>,
}

pub enum Index {
    Cell,
    Rule,
}

pub fn index(tree: &Tree, id: Id, a: &Attr) -> Option<Index> {
    match (tree.local(id), tree.attr_name(a)) {
        ("c" | "row", "s") | ("col", "style") => Some(Index::Cell),
        (_, name) if name == "dxfId" || name.ends_with("DxfId") => Some(Index::Rule),
        _ => None,
    }
}

pub fn is_string(tree: &Tree, id: Id) -> bool {
    let cell = tree.parent(id).filter(|_| tree.local(id) == "v");
    cell.is_some_and(|c| tree.get(c, "t").as_deref() == Some("s"))
}

impl Looks {
    pub fn attr(&self, tree: &Tree, id: Id, a: &Attr) -> Option<u64> {
        let list = match index(tree, id, a)? {
            Index::Cell => &self.cells,
            Index::Rule => &self.rules,
        };
        list.get(tree.attr_value(a).parse::<usize>().ok()?).copied()
    }

    pub fn text(&self, tree: &Tree, id: Id) -> Option<u64> {
        let at: usize = tree
            .leaf_text(id)
            .trim()
            .parse()
            .ok()
            .filter(|_| is_string(tree, id))?;
        self.strings.get(at).copied()
    }

    pub fn value(&self, tree: &Tree, cell: Id) -> Option<u64> {
        let value = tree.kid(cell, "v").filter(|_| tree.local(cell) == "c")?;
        let text = self.text(tree, value);
        Some(text.unwrap_or_else(|| hash_of(tree.leaf_text(value))))
    }

    fn cell(&self, tree: &Tree, cell: Id) -> Option<(u64, u64)> {
        let look = self.cells.get(style(tree, cell)?).copied().unwrap_or(0);
        Some((look, self.value(tree, cell)?))
    }

    pub fn of(package: &Package) -> Result<Self, Error> {
        Ok(Sheetful::read(package)?.looks())
    }
}

type Homes<K> = HashMap<K, Option<usize>>;

fn note<K: std::hash::Hash + Eq>(homes: &mut Homes<K>, key: K, home: usize) {
    let known = homes.entry(key).or_insert(Some(home));
    if *known != Some(home) {
        *known = None;
    }
}

fn style(tree: &Tree, cell: Id) -> Option<usize> {
    tree.get(cell, "s").map_or(Some(0), |s| s.parse().ok())
}

pub struct Book {
    o: Sheetful,
    n: Sheetful,
    looks: Rc<(Looks, Looks)>,
    b_to_o: HashMap<usize, usize>,
    cells: HashMap<usize, usize>,
    rules: HashMap<usize, usize>,
    strings: HashMap<usize, usize>,
    by_text: Homes<u64>,
    by_cell: Homes<(u64, u64)>,
    formats: HashMap<String, usize>,
    known_strings: HashMap<u64, usize>,
    added: BTreeMap<&'static str, Vec<String>>,
    added_strings: Vec<String>,
    own_looks: Vec<u64>,
    by_look: HashMap<u64, usize>,
    mixed: HashSet<u64>,
    forgotten: HashSet<u64>,
    pub rough: bool,
}

fn plain_text(tree: &Tree, entry: Id) -> u64 {
    let spoken = |id: &Id| {
        let sound = tree.parent(*id).is_some_and(|above| tree.local(above) == "rPh");
        tree.local(*id) == "t" && !sound
    };
    let all: Vec<_> = tree
        .below(entry)
        .filter(spoken)
        .map(|id| tree.leaf_text(id))
        .collect();
    let all: String = all.iter().flat_map(|text| text.split_whitespace()).collect();
    hash_of(all)
}

fn texts(package: &Package) -> Result<HashSet<u64>, Error> {
    let Some(part) = book_part(package, "sharedStrings") else {
        return Ok(HashSet::new());
    };
    let tree = package.tree(&part)?;
    Ok(tree.kids(ROOT).map(|entry| plain_text(&tree, entry)).collect())
}

fn graft(n: &Tree, id: Id, o: Option<&Tree>, mut edits: Edits) -> Result<String, Error> {
    let base = n.whole(id).start;
    let mut prefixes: Vec<&str> = n.below(id).map(|k| n.prefix(k)).collect();
    prefixes.extend(
        n.below(id)
            .flat_map(|k| n.attrs(k))
            .filter_map(|a| Some(n.attr_name(a).split_once(':')?.0)),
    );
    prefixes.sort_unstable();
    prefixes.dedup();
    let missing = prefixes.into_iter().filter_map(|prefix| {
        let uri = n.uri(id, prefix)?;
        let known = match o {
            Some(o) => o.uri(ROOT, prefix).as_deref() == Some(&*uri),
            None => prefix.is_empty() && uri == SHEET,
        };
        (!known).then(|| binding(prefix, &uri))
    });
    let at = n.name_end(id);
    edits.push((at..at, missing.collect()));
    let edits = edits
        .into_iter()
        .map(|(r, new)| (r.start.saturating_sub(base)..r.end.saturating_sub(base), new))
        .collect();
    splice(n.piece(n.whole(id)), edits)
}

impl Book {
    pub fn read([o, b, n]: [&Package; 3], looks: Rc<(Looks, Looks)>) -> Result<Self, Error> {
        let (mut old, new) = (texts(b)?, texts(n)?);
        old.remove(&hash_of(""));
        let (o, n) = (Sheetful::read(o)?, Sheetful::read(n)?);
        let known = o.looks();
        Ok(Self {
            looks,
            o,
            n,
            b_to_o: HashMap::new(),
            cells: HashMap::new(),
            rules: HashMap::new(),
            strings: HashMap::new(),
            by_text: HashMap::new(),
            by_cell: HashMap::new(),
            formats: HashMap::new(),
            known_strings: known
                .strings
                .into_iter()
                .enumerate()
                .map(|(i, h)| (h, i))
                .collect(),
            added: BTreeMap::new(),
            added_strings: Vec::new(),
            own_looks: known.cells,
            by_look: HashMap::new(),
            mixed: HashSet::new(),
            forgotten: old.difference(&new).copied().collect(),
            rough: false,
        })
    }

    pub fn enter(&mut self, o: &Tree, b: &Tree, finely: bool) {
        self.by_text.clear();
        self.by_cell.clear();
        for (b_cell, o_cell) in Cells::of(b).shared(&Cells::of(o)) {
            if finely {
                self.settle(o, o_cell, b, b_cell);
            }
            if let (Some(from), Some(to)) = (style(b, b_cell), style(o, o_cell)) {
                self.b_to_o.entry(from).or_insert(to);
                let Some(look) = self.looks.0.cells.get(from) else {
                    continue;
                };
                let first = *self.by_look.entry(*look).or_insert(to);
                self.mixed
                    .extend((self.own_looks.get(first) != self.own_looks.get(to)).then_some(*look));
            }
        }
    }

    fn settle(&mut self, o: &Tree, o_cell: Id, b: &Tree, b_cell: Id) {
        let looks = &self.looks.0;
        let own = |tree: &Tree, cell: Id| tree.kid(cell, "v").filter(|v| is_string(tree, *v));
        if let (Some(from), Some(to)) = (own(b, b_cell), own(o, o_cell)) {
            let text = looks.text(b, from).zip(o.leaf_text(to).trim().parse().ok());
            if let Some((text, home)) = text {
                note(&mut self.by_text, text, home);
            }
        }
        if let Some((key, home)) = looks.cell(b, b_cell).zip(style(o, o_cell)) {
            note(&mut self.by_cell, key, home);
        }
    }

    pub fn home(&self, n: &Tree, cell: Id) -> Option<usize> {
        *self.by_cell.get(&self.looks.1.cell(n, cell)?)?
    }

    pub fn moved(&mut self, steady: &Steady) {
        if steady.moves() && !self.mixed.is_empty() {
            self.rough = true;
        }
    }

    pub fn attr(&mut self, tree: &Tree, id: Id, a: &Attr) -> Result<Option<String>, Error> {
        let Some(index) = index(tree, id, a) else {
            return Ok(None);
        };
        let Ok(at) = tree.attr_value(a).parse() else {
            return Ok(None);
        };
        let new = match index {
            Index::Cell => match self.home(tree, id) {
                Some(home) => home,
                None => self.cell_look(at)?,
            },
            Index::Rule => self.rule_look(at)?,
        };
        Ok(Some(new.to_string()))
    }

    pub fn text(&mut self, tree: &Tree, id: Id) -> Result<Option<String>, Error> {
        if !is_string(tree, id) {
            return Ok(None);
        }
        let Ok(at) = tree.leaf_text(id).trim().parse::<usize>() else {
            return Ok(None);
        };
        if let Some(known) = self.strings.get(&at) {
            return Ok(Some(known.to_string()));
        }
        let old = self.looks.1.strings.get(at).and_then(|text| {
            let home = self.by_text.get(text).copied().flatten();
            home.or_else(|| self.known_strings.get(text).copied())
        });
        if let Some(old) = old {
            return Ok(Some(old.to_string()));
        }
        let theirs = self.n.strings.as_ref().ok_or(Error::Conflict)?;
        let id = *self.n.entries.get(at).ok_or(Error::Conflict)?;
        let xml = graft(theirs, id, self.o.strings.as_ref(), Vec::new())?;
        let new = self.o.entries.len().saturating_add(self.added_strings.len());
        self.added_strings.push(xml);
        self.strings.insert(at, new);
        Ok(Some(new.to_string()))
    }

    fn add(&mut self, section: &'static str, xml: String) -> usize {
        let ours = self.o.section(section);
        let own = |id: &Id| {
            self.o
                .styles
                .as_ref()
                .is_some_and(|t| t.piece(t.whole(*id)) == xml)
        };
        if let Some(known) = ours.iter().position(own) {
            return known;
        }
        let base = ours.len();
        let added = self.added.entry(section).or_default();
        let known = added.iter().position(|x| *x == xml);
        let at = known.unwrap_or(added.len());
        if known.is_none() {
            added.push(xml);
        }
        base.saturating_add(at)
    }

    fn component(&mut self, section: &'static str, at: usize) -> Result<usize, Error> {
        let (Some(o), Some(n)) = (&self.o.styles, &self.n.styles) else {
            return Err(Error::Conflict);
        };
        let id = *self.n.section(section).get(at).ok_or(Error::Conflict)?;
        let wanted = self.n.hashes.get(id).ok_or(Error::Conflict)?;
        let same = self
            .o
            .section(section)
            .iter()
            .position(|k| self.o.hashes.get(*k) == Some(wanted));
        if let Some(known) = same {
            return Ok(known);
        }
        let xml = graft(n, id, Some(o), Vec::new())?;
        Ok(self.add(section, xml))
    }

    fn number_format(&mut self, number: usize) -> usize {
        let Some(code) = self.n.format_code(number).filter(|_| number >= 164) else {
            return number;
        };
        if let Some(known) = self.formats.get(&code) {
            return *known;
        }
        let ours = self.o.section("numFmts");
        let same = ours.iter().find(|id| {
            self.o
                .styles
                .as_ref()
                .is_some_and(|t| t.get(**id, "formatCode").as_deref() == Some(&code))
        });
        if let Some(known) = same.and_then(|id| self.o.number(*id, "numFmtId")) {
            return known;
        }
        let top = ours
            .iter()
            .filter_map(|id| self.o.number(*id, "numFmtId"))
            .filter(|id| *id < MAX_FORMAT)
            .max()
            .unwrap_or(0)
            .max(163);
        let next = top
            .saturating_add(1)
            .saturating_add(self.added.get("numFmts").map_or(0, Vec::len));
        let prefix = self
            .o
            .styles
            .as_ref()
            .map(|t| t.prefix(ROOT))
            .filter(|p| !p.is_empty());
        let prefix = prefix.map(|p| format!("{p}:")).unwrap_or_default();
        self.add(
            "numFmts",
            format!(
                "<{prefix}numFmt numFmtId=\"{next}\" formatCode=\"{}\"/>",
                escape(&code)
            ),
        );
        self.formats.insert(code, next);
        next
    }

    fn same_style(&self, own: Id) -> Option<usize> {
        let (o, n) = (self.o.styles.as_ref()?, self.n.styles.as_ref()?);
        let ours = self.o.section("cellStyles");
        let alike = |names: &[&str]| -> Vec<Id> {
            let same = |id: &Id| names.iter().all(|name| o.get(*id, name) == n.get(own, name));
            ours.iter().copied().filter(same).collect()
        };
        let built_in = n.get(own, "builtinId").map(|_| alike(&["builtinId", "iLevel"]));
        let same = built_in.filter(|all| all.len() == 1);
        let same = same.unwrap_or_else(|| alike(&["name"]));
        self.o.number(*same.first()?, "xfId")
    }

    fn named_style(&mut self, xf: usize) -> Result<usize, Error> {
        let Some(own) = self.n.names.get(&xf).copied() else {
            return Ok(0);
        };
        if let Some(known) = self.same_style(own) {
            return Ok(known);
        }
        let look = self.look("cellStyleXfs", xf, None)?;
        let Some(n) = &self.n.styles else {
            return Err(Error::Conflict);
        };
        let edits = attr_edit(n, own, "xfId", look).into_iter().collect();
        let xml = graft(n, own, self.o.styles.as_ref(), edits)?;
        self.add("cellStyles", xml);
        Ok(look)
    }

    fn look(&mut self, section: &'static str, at: usize, style: Option<usize>) -> Result<usize, Error> {
        let id = *self.n.section(section).get(at).ok_or(Error::Conflict)?;
        let mut new = Vec::new();
        for (attr, list) in PARTS_OF_LOOK {
            if let Some(index) = self.n.number(id, attr) {
                new.push((*attr, self.component(list, index)?));
            }
        }
        if let Some(number) = self.n.number(id, "numFmtId") {
            new.push(("numFmtId", self.number_format(number)));
        }
        new.extend(style.map(|s| ("xfId", s)));
        let (Some(o), Some(n)) = (&self.o.styles, &self.n.styles) else {
            return Err(Error::Conflict);
        };
        let edits = new
            .into_iter()
            .filter_map(|(name, value)| attr_edit(n, id, name, value))
            .collect();
        let xml = graft(n, id, Some(o), edits)?;
        Ok(self.add(section, xml))
    }

    fn cell_look(&mut self, at: usize) -> Result<usize, Error> {
        if let Some(known) = self.cells.get(&at) {
            return Ok(*known);
        }
        let wanted = self.looks.1.cells.get(at).copied();
        let mut twins = self
            .looks
            .0
            .cells
            .iter()
            .enumerate()
            .filter(|(_, h)| Some(**h) == wanted);
        let known = twins.find_map(|(i, _)| self.b_to_o.get(&i).copied());
        if let Some(known) = known {
            if wanted.is_some_and(|look| self.mixed.contains(&look)) {
                self.rough = true;
            }
            return Ok(known);
        }
        if at > 0 && self.o.section("cellXfs").is_empty() && !self.added.contains_key("cellXfs") {
            self.cell_look(0)?;
        }
        let id = *self.n.section("cellXfs").get(at).ok_or(Error::Conflict)?;
        let style = self
            .n
            .number(id, "xfId")
            .map(|xf| self.named_style(xf))
            .transpose()?;
        let new = self.look("cellXfs", at, style)?;
        self.cells.insert(at, new);
        Ok(new)
    }

    fn rule_look(&mut self, at: usize) -> Result<usize, Error> {
        if let Some(known) = self.rules.get(&at) {
            return Ok(*known);
        }
        let new = self.component("dxfs", at)?;
        self.rules.insert(at, new);
        Ok(new)
    }

    pub fn styles(&self) -> Result<Option<Vec<u8>>, Error> {
        let Some(tree) = self.o.styles.as_ref().filter(|_| !self.added.is_empty()) else {
            return Ok(None);
        };
        let prefix = tree.qname(ROOT).strip_suffix("styleSheet").unwrap_or("");
        let mut edits = Vec::new();
        for (section, new) in &self.added {
            let count = self.o.section(section).len().saturating_add(new.len());
            let xml = new.concat();
            match tree.kid(ROOT, section) {
                Some(id) if tree.self_closing(id) => {
                    edits.push((
                        tree.whole(id),
                        format!("<{prefix}{section} count=\"{count}\">{xml}</{prefix}{section}>"),
                    ));
                }
                Some(id) => {
                    let end = tree.inside(id).end;
                    edits.push((end..end, xml));
                    edits.extend(attr_edit(tree, id, "count", count));
                }
                None => {
                    let rank = SECTIONS.iter().position(|s| s == section).unwrap_or(0);
                    let before = tree
                        .kids(ROOT)
                        .filter(|k| SECTIONS.iter().take(rank).any(|s| *s == tree.local(*k)))
                        .last();
                    let at = before.map_or_else(|| tree.inside(ROOT).start, |k| tree.whole(k).end);
                    edits.push((
                        at..at,
                        format!("<{prefix}{section} count=\"{count}\">{xml}</{prefix}{section}>"),
                    ));
                }
            }
        }
        Ok(Some(splice(tree.src(), edits)?.into_bytes()))
    }

    fn forget(&self, tree: &Tree) -> Edits {
        let known = |entry: &Id| self.forgotten.contains(&plain_text(tree, *entry));
        let blank = |entry: Id| {
            let prefix = tree.prefix(entry);
            let colon = if prefix.is_empty() { "" } else { ":" };
            (tree.inside(entry), format!("<{prefix}{colon}t/>"))
        };
        self.o.entries.iter().copied().filter(known).map(blank).collect()
    }

    pub fn shared_strings(&self) -> Result<Option<Vec<u8>>, Error> {
        let xml = self.added_strings.concat();
        let Some(tree) = &self.o.strings else {
            let count = self.added_strings.len();
            let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
            let all =
                format!("{head}<sst xmlns=\"{SHEET}\" count=\"{count}\" uniqueCount=\"{count}\">{xml}</sst>");
            return Ok((count > 0).then(|| all.into_bytes()));
        };
        let mut edits = self.forget(tree);
        if !xml.is_empty() {
            self.add_strings(tree, xml, &mut edits);
        }
        if edits.is_empty() {
            return Ok(None);
        }
        Ok(Some(splice(tree.src(), edits)?.into_bytes()))
    }

    fn add_strings(&self, tree: &Tree, xml: String, edits: &mut Edits) {
        for name in ["count", "uniqueCount"] {
            let old = tree.get(ROOT, name).and_then(|c| c.parse::<usize>().ok());
            edits.extend(
                old.and_then(|old| attr_edit(tree, ROOT, name, old.saturating_add(self.added_strings.len()))),
            );
        }
        if tree.self_closing(ROOT) {
            let end = tree.open(ROOT).end;
            edits.push((
                end.saturating_sub(2)..end,
                format!(">{xml}</{}>", tree.qname(ROOT)),
            ));
        } else {
            let end = tree
                .kids(ROOT)
                .filter(|k| tree.local(*k) == "si")
                .last()
                .map_or_else(|| tree.inside(ROOT).start, |k| tree.whole(k).end);
            edits.push((end..end, xml));
        }
    }
}

fn attr_edit(tree: &Tree, id: Id, name: &str, value: usize) -> Option<(std::ops::Range<usize>, String)> {
    let a = tree.attrs(id).iter().find(|a| tree.attr_name(a) == name)?;
    Some((tree.attr_inside(a), value.to_string()))
}
