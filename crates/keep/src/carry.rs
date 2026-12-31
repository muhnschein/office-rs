// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use crate::book::{book_part, main_part, Book, Looks};
use crate::cells::{numbered, settled, unshared, Changed};
use crate::charts::{followed, is_chart, untold};
use crate::follow::{relocated, sheets, unfiltered, After, DeckAfter, Sheet, SheetAfter, WordAfter};
use crate::ids::{entries, space, twins, Ids, Role, Space, LISTED};
use crate::order::{SHEET, WORD};
use crate::package::{is_xml, Package, Rel};
use crate::parts::{matched, references, Parts, RELATIONSHIPS};
use crate::sense::{slides, Sense, Twins};
use crate::weave::{Refs, Weave};
use crate::xml::{hash_of, splice, Attr, Edits, Id, Tree, ROOT};
use crate::{Error, How};

struct Carrier<'c, 'p, 'a> {
    parts: &'c mut Parts<'p, 'a>,
    ids: &'c mut Ids,
    book: Option<&'c mut Book>,
    o_part: String,
    n_part: String,
}

impl Refs for Carrier<'_, '_, '_> {
    fn attr(&mut self, n: &Tree, id: Id, a: &Attr) -> Result<Option<String>, Error> {
        if n.attr_key(a).0 == hash_of(RELATIONSHIPS) {
            let wanted = n.attr_value(a);
            let rel = self
                .parts
                .n
                .rels(&self.n_part)
                .iter()
                .find(|r| r.id == wanted)
                .cloned();
            return rel.map(|r| self.parts.carry(&self.o_part, &r)).transpose();
        }
        if let Some(book) = &mut self.book {
            if let Some(new) = book.attr(n, id, a)? {
                return Ok(Some(new));
            }
        }
        Ok(self.ids.translate(n, id, a))
    }

    fn text(&mut self, n: &Tree, id: Id) -> Result<Option<String>, Error> {
        self.book.as_mut().map_or(Ok(None), |book| book.text(n, id))
    }

    fn home(&self, n: &Tree, cell: Id) -> Option<String> {
        Some(self.book.as_ref()?.home(n, cell)?.to_string())
    }

    fn learn(&mut self, o: &Tree, o_id: Id, b: &Tree, b_id: Id) {
        self.ids.learn(o, o_id, b, b_id);
    }
}

type Edit = (std::ops::Range<usize>, String);

fn named(tree: &Tree) -> BTreeSet<String> {
    references(tree).into_iter().map(|(_, id)| id).collect()
}

fn linked_part(package: &Package, from: &str, id: &str) -> Option<String> {
    package.rels(from).iter().find(|r| r.id == id)?.part.clone()
}

fn filter(sheet: &Tree) -> Option<String> {
    let own = sheet.kid(ROOT, "autoFilter")?;
    sheet.get(own, "ref").map(std::borrow::Cow::into_owned)
}

#[allow(clippy::struct_excessive_bools)]
struct Job<'p, 'a> {
    parts: Parts<'p, 'a>,
    ids: Ids,
    book: Option<Book>,
    looks: Option<Rc<(Looks, Looks)>>,
    how: How,
    sheets: bool,
    moves: bool,
    refiltered: BTreeSet<String>,
    untold: Vec<String>,
    shifted: bool,
    rough: bool,
    twins: Rc<Twins>,
}

pub struct Carried {
    pub bytes: Vec<u8>,
    pub rough: bool,
}

pub fn carry<'a>(
    o: &Package<'a>,
    b: &Package<'a>,
    n: &Package<'a>,
    how: How,
) -> Result<Option<Carried>, Error> {
    let mut job = Job {
        parts: Parts::new(o, b, n),
        ids: Ids::default(),
        book: None,
        looks: None,
        how,
        sheets: false,
        moves: false,
        refiltered: BTreeSet::new(),
        untold: Vec::new(),
        shifted: false,
        rough: false,
        twins: Rc::default(),
    };
    job.listed()?;
    let owned = [book_part(n, "sharedStrings"), book_part(n, "styles")];
    let is_book = n.has("xl/workbook.xml");
    if is_book {
        let looks = Rc::new((Looks::of(b)?, Looks::of(n)?));
        let print = |package: &Package, kind| book_part(package, kind).and_then(|p| package.print(&p));
        job.shifted = ["styles", "sharedStrings"]
            .iter()
            .any(|kind| print(b, kind) != print(n, kind));
        job.looks = Some(Rc::clone(&looks));
        job.book = Some(Book::read([o, b, n], looks)?);
    } else if let (Some(ours), Some(theirs)) = (book_part(o, "styles"), book_part(b, "styles")) {
        job.ids.learn_styles(&o.tree(&ours)?, &b.tree(&theirs)?);
    }
    let pairs: Vec<(String, String)> = job
        .parts
        .b_of_n
        .iter()
        .map(|(n, b)| (n.clone(), b.clone()))
        .collect();
    let mut changed = false;
    for (n_part, b_part) in pairs {
        let apart = is_book && owned.contains(&Some(n_part.clone()));
        if !apart && job.part(&n_part, &b_part)? {
            changed = true;
        }
    }
    if !changed {
        return Ok(None);
    }
    job.new_parts()?;
    job.missing_styles()?;
    job.finish_book()?;
    let rough = job.rough || job.parts.rough || job.book.as_ref().is_some_and(|book| book.rough);
    let bytes = job.parts.finish()?;
    Ok(Some(Carried { bytes, rough }))
}

impl Job<'_, '_> {
    fn part(&mut self, n_part: &str, b_part: &str) -> Result<bool, Error> {
        let pairs = self.parts.pairs(b_part, n_part);
        let (old, new) = (self.parts.b.rels(b_part), self.parts.n.rels(n_part));
        let moved = matched(&pairs, &old, &new).any(|(old, new)| self.parts.leads_elsewhere(old, new));
        let linked = pairs.len() == old.len()
            && pairs.len() == new.len()
            && !self.any_outdated(b_part, n_part, &pairs);
        let shifted = self.shifted && (b_part.contains("/worksheets/") || b_part.contains("/tables/"));
        let shifted = shifted || moved || self.parts.crossed(b_part, n_part);
        let same = !shifted && self.parts.b.print(b_part) == self.parts.n.print(n_part);
        let home = self.parts.original(b_part);
        if let Some(o_part) = home.as_ref().filter(|_| is_chart(self.parts.b, b_part)) {
            self.keep_untold(o_part, b_part)?;
        }
        if same && linked {
            return Ok(false);
        }
        let Some(o_part) = home else {
            return Ok(false);
        };
        if !same && self.follow_chart(&o_part, b_part, n_part)? {
            return Ok(true);
        }
        let written = !same && self.write(&o_part, b_part, n_part)?;
        if !written && linked {
            return Ok(false);
        }
        self.add_rels(&o_part, n_part, b_part, &pairs)?;
        self.drop_rels(&o_part, b_part, n_part, &pairs)?;
        Ok(true)
    }

    fn follow_chart(&mut self, o_part: &str, b_part: &str, n_part: &str) -> Result<bool, Error> {
        let (o, b, n) = (self.parts.o, self.parts.b, self.parts.n);
        if !is_chart(n, n_part) || o.print(o_part) != b.print(b_part) {
            return Ok(false);
        }
        let old = o.tree(o_part)?;
        let edits = followed(&old, &n.tree(n_part)?).filter(|edits| !edits.is_empty());
        let Some(edits) = edits else {
            self.rough = true;
            return Ok(false);
        };
        let new = splice(old.src(), edits)?.into_bytes();
        self.parts.changes.parts.insert(o_part.to_owned(), new);
        Ok(true)
    }

    fn keep_untold(&mut self, o_part: &str, b_part: &str) -> Result<(), Error> {
        let (o, b) = (self.parts.o, self.parts.b);
        if o.print(o_part) != b.print(b_part) {
            self.untold.extend(untold(&o.tree(o_part)?, &b.tree(b_part)?));
        }
        Ok(())
    }

    fn write(&mut self, o_part: &str, b_part: &str, n_part: &str) -> Result<bool, Error> {
        if is_xml(n_part) {
            return self.weave(o_part, b_part, n_part);
        }
        let bytes = self.parts.n.read(n_part)?;
        self.parts.changes.parts.insert(o_part.to_owned(), bytes);
        Ok(true)
    }

    fn add_rels(
        &mut self,
        o_part: &str,
        n_part: &str,
        b_part: &str,
        pairs: &[(usize, usize)],
    ) -> Result<(), Error> {
        let used = if is_xml(n_part) {
            named(&self.parts.n.tree(n_part)?)
        } else {
            BTreeSet::new()
        };
        let twins: HashMap<usize, usize> = pairs.iter().map(|(i, j)| (*j, *i)).collect();
        for (j, rel) in self
            .parts
            .n
            .rels(n_part)
            .iter()
            .enumerate()
            .filter(|(_, rel)| !used.contains(&rel.id))
        {
            let twin = twins
                .get(&j)
                .and_then(|i| self.parts.b.rels(b_part).get(*i).cloned());
            if twin.is_none_or(|twin| self.outdated(&twin, rel)) {
                self.parts.carry(o_part, rel)?;
            }
        }
        Ok(())
    }

    fn any_outdated(&mut self, b_part: &str, n_part: &str, pairs: &[(usize, usize)]) -> bool {
        let (b, n) = (self.parts.b.rels(b_part), self.parts.n.rels(n_part));
        let mut both = matched(pairs, &b, &n);
        both.any(|(old, new)| self.outdated(old, new))
    }

    fn outdated(&mut self, old: &Rel, new: &Rel) -> bool {
        if self.parts.leads_elsewhere(old, new) {
            return true;
        }
        let (Some(old), Some(new)) = (&old.part, &new.part) else {
            return false;
        };
        self.parts.b.print(old) != self.parts.n.print(new) && self.parts.original(old).is_none()
    }

    fn drop_rels(
        &mut self,
        o_part: &str,
        b_part: &str,
        n_part: &str,
        pairs: &[(usize, usize)],
    ) -> Result<(), Error> {
        let (mut gone, mut left) = (BTreeSet::new(), BTreeSet::new());
        if let Some(new) = self.parts.changes.parts.get(o_part).filter(|_| is_xml(o_part)) {
            left = named(&Tree::parse(new.clone())?);
            let old = named(&self.parts.o.tree(o_part)?);
            gone.extend(old.difference(&left).cloned());
        }
        let (b, n) = (self.parts.b.rels(b_part), self.parts.n.rels(n_part));
        let stays = |(i, j): &&(usize, usize)| {
            let both = b.get(*i).zip(n.get(*j));
            !both.is_some_and(|(old, new)| self.parts.leads_elsewhere(old, new))
        };
        let kept: BTreeSet<usize> = pairs.iter().filter(stays).map(|(i, _)| *i).collect();
        let ours = self.parts.o.rels(o_part);
        for (i, j) in self.parts.pairs_with_original(o_part, b_part) {
            if !kept.contains(&j) {
                gone.extend(ours.get(i).map(|r| r.id.clone()));
            }
        }
        let current = self.parts.current(o_part);
        current.retain(|r| !gone.contains(&r.id) || left.contains(&r.id));
        Ok(())
    }

    fn weave(&mut self, o_part: &str, b_part: &str, n_part: &str) -> Result<bool, Error> {
        let (o_pack, b_pack, n_pack) = (self.parts.o, self.parts.b, self.parts.n);
        let (o, b, n) = (o_pack.tree(o_part)?, b_pack.tree(b_part)?, n_pack.tree(n_part)?);
        let o = numbered(&o)?.unwrap_or(o);
        let o = settled(&o, &Changed::between(&b, &n))?.unwrap_or(o);
        let o = unshared(&o, &b, &n)?.unwrap_or(o);
        let (o, b) = self.relocated((o_part, o), (b_part, b), (n_part, &n))?;
        let sheet = n.name_key(ROOT) == hash_of((hash_of(SHEET), "worksheet"));
        self.ids.enter(&o, &n);
        if let Some(book) = self.book.as_mut().filter(|_| sheet) {
            book.enter(&o, &b, self.how != How::PartsReplaced);
        }
        let looks = self.looks.clone();
        let twins = self.parts.b_of_n.clone();
        let listed = Rc::clone(&self.twins);
        let mut senses = (
            Sense::new(b_pack, b_part, looks.as_ref().map(|l| &l.0), &|p| {
                Some(p.to_owned())
            }),
            Sense::new(n_pack, n_part, looks.as_ref().map(|l| &l.1), &|p| {
                twins.get(p).cloned()
            }),
        );
        senses.1.twins = Some(&listed);
        self.pair_slides(o_part, n_part);
        let (parts, ids, book) = (&mut self.parts, &mut self.ids, self.book.as_mut());
        let mut refs = Carrier {
            parts,
            ids,
            book,
            o_part: o_part.to_owned(),
            n_part: n_part.to_owned(),
        };
        let mut weave = Weave::new([&o, &b, &n], &senses.0, &senses.1, &mut refs);
        if weave.same() {
            return Ok(false);
        }
        weave.coarse = self.how == How::Coarse;
        let woven = if self.how == How::PartsReplaced {
            Err(Error::Conflict)
        } else {
            weave.run()
        };
        match woven {
            Err(Error::Conflict) => weave.replace_root()?,
            other => other?,
        }
        if weave.rough() {
            self.rough = true;
        }
        let new = weave.finish()?;
        if filter(&b) != filter(&n) {
            self.refiltered.insert(n_part.to_owned());
        }
        let after = if sheet {
            After::Sheet(SheetAfter::of(&o, (&b, &senses.0), (&n, &senses.1)))
        } else if n.ns(ROOT) == hash_of(WORD) {
            After::Word(WordAfter::of(&o))
        } else if n.local(ROOT) == "presentation" {
            After::Deck(DeckAfter::of(&o))
        } else {
            After::Rest
        };
        drop((o, b, n));
        let new = after.settle(Tree::parse(new)?)?.into_bytes();
        if let (Some(book), After::Sheet(sheet)) = (&mut self.book, &after) {
            book.moved(&sheet.steady);
            self.moves = self.moves || sheet.steady.moves();
        }
        if sheet {
            self.sheets = true;
        }
        self.parts.changes.parts.insert(o_part.to_owned(), new);
        Ok(true)
    }

    fn relocated(
        &mut self,
        (o_part, o): (&str, Tree),
        (b_part, b): (&str, Tree),
        (n_part, n): (&str, &Tree),
    ) -> Result<(Tree, Tree), Error> {
        if n.name_key(ROOT) != hash_of((hash_of(SHEET), "workbook")) {
            return Ok((o, b));
        }
        let mut new = sheets(self.parts.n, n_part, n);
        let old = sheets(self.parts.b, b_part, &b);
        for sheet in &mut new {
            sheet.part = sheet.part.take().and_then(|p| self.parts.b_of_n.get(&p).cloned());
        }
        let b = relocated(&b, &old, &new)?.unwrap_or(b);
        for sheet in &mut new {
            sheet.part = sheet.part.take().and_then(|p| self.parts.original(&p));
        }
        let ours = sheets(self.parts.o, o_part, &o);
        let o = relocated(&o, &ours, &new)?.unwrap_or(o);
        Ok((o, b))
    }

    fn listed(&mut self) -> Result<(), Error> {
        let mut found = Twins::new();
        for (kind, space) in LISTED {
            let read = |package: &Package| -> Result<Vec<(String, String)>, Error> {
                let part = book_part(package, kind);
                Ok(part
                    .map(|p| package.tree(&p))
                    .transpose()?
                    .map(|t| entries(&t))
                    .unwrap_or_default())
            };
            let (ours, old, new) = (read(self.parts.o)?, read(self.parts.b)?, read(self.parts.n)?);
            for (id, _) in &ours {
                self.ids.take(*space, id.clone());
            }
            let home = twins(&old, &ours, *space);
            for (from, to) in twins(&new, &old, *space) {
                if let Some(home) = home.get(&to) {
                    self.ids.pair(*space, from.clone(), home.clone());
                }
                found.insert((*space, from), to);
            }
        }
        self.twins = Rc::new(found);
        self.tables()?;
        self.layouts()
    }

    fn tables(&mut self) -> Result<(), Error> {
        for (part, _) in self
            .parts
            .o
            .reach()
            .into_iter()
            .filter(|(_, kind)| kind == "table")
        {
            let own = self
                .parts
                .o
                .tree(&part)?
                .get(ROOT, "id")
                .map(std::borrow::Cow::into_owned);
            if let Some(id) = own {
                self.ids.take(Space::Table, id);
            }
        }
        Ok(())
    }

    fn layouts(&mut self) -> Result<(), Error> {
        let Some(main) = main_part(self.parts.o) else {
            return Ok(());
        };
        let rels = self.parts.o.rels(&main);
        let masters = rels
            .iter()
            .filter(|r| r.is("slideMaster"))
            .filter_map(|r| r.part.clone());
        let mut lists: Vec<String> = masters.collect();
        if lists.is_empty() {
            return Ok(());
        }
        lists.push(main);
        for part in lists {
            let tree = self.parts.o.tree(&part)?;
            let all = (0..tree.len()).flat_map(|id| tree.attrs(id).iter().map(move |a| (id, a)));
            let own = all.filter(|(id, a)| space(&tree, *id, a).is_some_and(|(s, _)| s == Space::Layout));
            own.for_each(|(_, a)| self.ids.take(Space::Layout, tree.attr_value(a).into_owned()));
        }
        Ok(())
    }

    fn pair_slides(&mut self, o_part: &str, n_part: &str) {
        let ours: HashMap<String, String> = slides(self.parts.o, o_part)
            .into_iter()
            .filter_map(|(id, rel)| Some((linked_part(self.parts.o, o_part, &rel)?, id)))
            .collect();
        for (from, rel) in slides(self.parts.n, n_part) {
            let part = linked_part(self.parts.n, n_part, &rel);
            let home = part
                .and_then(|p| self.parts.b_of_n.get(&p).cloned())
                .and_then(|b| self.parts.original(&b));
            if let Some(to) = home.and_then(|home| ours.get(&home)) {
                self.ids.pair(Space::Slide, from, to.clone());
            }
        }
    }

    fn new_parts(&mut self) -> Result<(), Error> {
        for (n_part, o_part) in self.parts.new_parts() {
            if !is_xml(&n_part) {
                continue;
            }
            let tree = self.parts.n.tree(&n_part)?;
            let mut edits = Vec::new();
            for id in 0..tree.len() {
                self.adopt(&tree, id, &mut edits)?;
            }
            self.people(&tree)?;
            edits.extend(self.drawing_link(&n_part, &tree)?);
            if !edits.is_empty() {
                let new = splice(tree.src(), edits)?.into_bytes();
                self.parts.changes.parts.insert(o_part, new);
            }
        }
        Ok(())
    }

    fn adopt(&mut self, tree: &Tree, id: Id, edits: &mut Edits) -> Result<(), Error> {
        for a in tree.attrs(id) {
            let shared = space(tree, id, a)
                .is_some_and(|(s, _)| matches!(s, Space::Style | Space::Person | Space::Table));
            let new = self
                .book
                .as_mut()
                .map_or(Ok(None), |book| book.attr(tree, id, a))?;
            let new = match new {
                None if shared => self.ids.translate(tree, id, a),
                new => new,
            };
            edits.extend(new.map(|new| (tree.attr_inside(a), new)));
        }
        if let Some(book) = self.book.as_mut().filter(|_| tree.is_leaf(id)) {
            edits.extend(book.text(tree, id)?.map(|new| (tree.inside(id), new)));
        }
        Ok(())
    }

    fn carry_main(&mut self, kind: &str) -> Result<(), Error> {
        let (Some(ours), Some(theirs)) = (main_part(self.parts.o), main_part(self.parts.n)) else {
            return Ok(());
        };
        let rel = self.parts.n.rels(&theirs).iter().find(|r| r.is(kind)).cloned();
        rel.map_or(Ok(()), |rel| self.parts.carry(&ours, &rel).map(drop))
    }

    fn people(&mut self, tree: &Tree) -> Result<(), Error> {
        let uses = |id: Id| {
            tree.attrs(id)
                .iter()
                .any(|a| space(tree, id, a) == Some((Space::Person, Role::Uses)))
        };
        if !(0..tree.len()).any(uses) {
            return Ok(());
        }
        let lists = LISTED
            .iter()
            .filter(|(_, space)| *space == Space::Person)
            .map(|(kind, _)| *kind);
        let absent: Vec<&str> = lists
            .filter(|kind| book_part(self.parts.o, kind).is_none())
            .collect();
        absent.into_iter().try_for_each(|kind| self.carry_main(kind))
    }

    fn drawing_link(&mut self, n_part: &str, tree: &Tree) -> Result<Option<Edit>, Error> {
        let link = (0..tree.len()).find(|id| tree.local(*id) == "dataModelExt");
        let link = link.and_then(|id| tree.attrs(id).iter().find(|a| tree.attr_name(a) == "relId"));
        let Some(a) = link else { return Ok(None) };
        let wanted = tree.attr_value(a);
        for (owner, home) in self.parts.homes() {
            let rels = self.parts.n.rels(&owner);
            let owns = rels.iter().any(|r| r.part.as_deref() == Some(n_part));
            if let Some(rel) = rels.iter().find(|r| owns && r.id == wanted) {
                return Ok(Some((tree.attr_inside(a), self.parts.carry(&home, rel)?)));
            }
        }
        Ok(None)
    }

    fn missing_styles(&mut self) -> Result<(), Error> {
        let Some(n_part) = book_part(self.parts.n, "styles") else {
            return Ok(());
        };
        if self.ids.unknown_styles.is_empty() || self.book.is_some() {
            return Ok(());
        }
        let Some(o_part) = book_part(self.parts.o, "styles") else {
            return self.carry_main("styles");
        };
        let written = self.parts.changes.parts.get(&o_part).cloned();
        let bytes = written.map_or_else(|| self.parts.o.read(&o_part), Ok)?;
        let (ours, theirs) = (Tree::parse(bytes)?, self.parts.n.tree(&n_part)?);
        let added = self.new_styles(&ours, &theirs)?;
        if added.is_empty() {
            return Ok(());
        }
        if ours.uri(ROOT, "w").as_deref() != Some(WORD) {
            return Err(Error::Conflict);
        }
        let end = ours.inside(ROOT).end;
        let new = splice(ours.src(), vec![(end..end, added)])?.into_bytes();
        Tree::parse(new.clone())?;
        self.parts.changes.parts.insert(o_part, new);
        Ok(())
    }

    fn new_styles(&mut self, ours: &Tree, theirs: &Tree) -> Result<String, Error> {
        let find = |tree: &Tree, id: &str| {
            tree.kids(ROOT)
                .find(|k| tree.get(*k, "styleId").as_deref() == Some(id))
        };
        let mut done = BTreeSet::new();
        let mut added = String::new();
        while let Some(id) = self.ids.unknown_styles.difference(&done).next().cloned() {
            done.insert(id.clone());
            if let Some(style) = find(theirs, &id).filter(|_| find(ours, &id).is_none()) {
                added.push_str(&self.style(theirs, style)?);
            }
        }
        Ok(added)
    }

    fn style(&mut self, tree: &Tree, style: Id) -> Result<String, Error> {
        let base = tree.whole(style).start;
        let mut edits = Vec::new();
        for (id, a) in tree
            .below(style)
            .flat_map(|id| tree.attrs(id).iter().map(move |a| (id, a)))
        {
            if let Some(new) = self.ids.translate(tree, id, a) {
                let r = tree.attr_inside(a);
                edits.push((r.start.saturating_sub(base)..r.end.saturating_sub(base), new));
            }
        }
        splice(tree.piece(tree.whole(style)), edits)
    }

    fn finish_book(&mut self) -> Result<(), Error> {
        let Some(book) = &self.book else { return Ok(()) };
        if let (Some(styles), Some(part)) = (book.styles()?, book_part(self.parts.o, "styles")) {
            self.parts.changes.parts.insert(part, styles);
        }
        let main = main_part(self.parts.o).ok_or(Error::NotAPackage)?;
        if let Some(strings) = book.shared_strings()? {
            match book_part(self.parts.o, "sharedStrings") {
                Some(part) => drop(self.parts.changes.parts.insert(part, strings)),
                None => self.parts.add_strings(&main, strings)?,
            }
        }
        if self.sheets || self.parts.changes.parts.contains_key(&main) {
            self.parts.current(&main).retain(|r| !r.is("calcChain"));
        }
        self.finish_sheets(&main)
    }

    fn finish_sheets(&mut self, main: &str) -> Result<(), Error> {
        let names = |package: &Package| -> Result<Vec<Sheet>, Error> {
            let part = main_part(package).ok_or(Error::NotAPackage)?;
            Ok(sheets(package, &part, &package.tree(&part)?))
        };
        let (old, new) = (names(self.parts.o)?, names(self.parts.n)?);
        let gone = old.iter().filter(|a| !new.iter().any(|b| a.name == b.name));
        let gone: Vec<String> = gone.map(|sheet| sheet.name.replace('\'', "''")).collect();
        let lost = |at: &String| gone.iter().any(|name| at.contains(name.as_str()));
        if self.untold.iter().any(|at| self.moves || lost(at)) {
            self.rough = true;
        }
        let refiltered = |sheet: &Sheet| sheet.part.as_ref().is_some_and(|p| self.refiltered.contains(p));
        let places = new.iter().enumerate().filter(|(_, sheet)| refiltered(sheet));
        let places: Vec<usize> = places.map(|(at, _)| at).collect();
        if places.is_empty() {
            return Ok(());
        }
        let book = match self.parts.changes.parts.get(main) {
            Some(new) => Tree::parse(new.clone())?,
            None => self.parts.o.tree(main)?,
        };
        let edits = unfiltered(&book, &places);
        if !edits.is_empty() {
            let new = splice(book.src(), edits)?.into_bytes();
            self.parts.changes.parts.insert(main.to_owned(), new);
        }
        Ok(())
    }
}
