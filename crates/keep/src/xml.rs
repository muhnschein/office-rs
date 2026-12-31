// SPDX-License-Identifier: LGPL-2.1-or-later
use std::borrow::Cow;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use crate::Error;

pub type Id = usize;
pub const ROOT: Id = 0;
const NONE: u32 = u32::MAX;
const MAX_DEPTH: usize = 256;
const NO_SPACE: u16 = 0;
const BINDING: u16 = 1;
const XML_SPACE: u16 = 2;
const NODE_WEIGHT: usize = 72;
const MAX_ENTITY: usize = 12;
const MAX_BOUND: usize = 1024;

pub type Edits = Vec<(Range<usize>, String)>;

pub fn hash_of(value: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    value.hash(&mut h);
    h.finish()
}

#[derive(Clone)]
pub struct Attr {
    name: u32,
    value: u32,
    value_end: u32,
    name_len: u16,
    ns: u16,
}

impl Attr {
    fn name(&self) -> Range<usize> {
        let start = self.name as usize;
        start..start.saturating_add(usize::from(self.name_len))
    }

    fn value(&self) -> Range<usize> {
        self.value as usize..self.value_end as usize
    }
}

struct Node {
    start: u32,
    open_end: u32,
    close: u32,
    end: u32,
    first_attr: u32,
    parent: u32,
    first: u32,
    next: u32,
    name_len: u16,
    ns: u16,
}

pub struct Tree {
    src: String,
    uris: Vec<u64>,
    nodes: Vec<Node>,
    attrs: Vec<Attr>,
}

pub trait Meaning {
    fn attr(&self, tree: &Tree, id: Id, a: &Attr) -> Option<u64>;
    fn text(&self, tree: &Tree, id: Id) -> Option<u64>;
    fn skip(&self, _: &Tree, _: Id) -> bool {
        false
    }
    fn unordered(&self, _: &Tree, _: Id) -> bool {
        false
    }
    fn splits_runs(&self) -> bool {
        true
    }
}

struct Parser {
    tree: Tree,
    open: Vec<(Id, usize)>,
    bound: Vec<(String, u16)>,
    last: Vec<u32>,
    at: usize,
    most: usize,
}

fn short(len: usize) -> Result<u16, Error> {
    u16::try_from(len).or(Err(Error::Malformed))
}

fn place(at: usize) -> Result<u32, Error> {
    u32::try_from(at).or(Err(Error::Malformed))
}

fn piece(src: &str, at: Range<usize>) -> Result<&str, Error> {
    src.get(at).ok_or(Error::Malformed)
}

fn space_of(uris: &mut Vec<u64>, uri: u64) -> Result<u16, Error> {
    let known = uris.iter().position(|u| *u == uri);
    let space = known.unwrap_or(uris.len());
    if known.is_none() {
        if space == MAX_BOUND {
            return malformed();
        }
        uris.push(uri);
    }
    short(space)
}

fn uri_of(bound: &[(String, u16)], prefix: &str) -> Option<u16> {
    bound.iter().rev().find(|(p, _)| p == prefix).map(|(_, uri)| *uri)
}

fn malformed<T>() -> Result<T, Error> {
    Err(Error::Malformed)
}

impl Parser {
    fn byte(&self, at: usize) -> u8 {
        self.tree.src.as_bytes().get(at).copied().unwrap_or(0)
    }

    fn find(&self, from: usize, hit: impl Fn(u8) -> bool) -> Option<usize> {
        let rest = self.tree.src.as_bytes().get(from..)?;
        rest.iter().position(|b| hit(*b)).map(|i| from.saturating_add(i))
    }

    fn skip_past(&mut self, end: &str) -> Result<(), Error> {
        let rest = self.tree.src.get(self.at..).unwrap_or("");
        let Some((_, after)) = rest.split_once(end) else {
            return malformed();
        };
        self.at = self.tree.src.len().saturating_sub(after.len());
        Ok(())
    }

    fn run(&mut self) -> Result<(), Error> {
        while let Some(at) = self.find(self.at, |b| b == b'<') {
            self.at = at;
            match self.byte(at.saturating_add(1)) {
                b'/' => self.close_tag()?,
                b'?' => self.skip_past("?>")?,
                b'!' => self.aside()?,
                _ => self.open_tag()?,
            }
        }
        if self.open.is_empty() && !self.tree.nodes.is_empty() {
            Ok(())
        } else {
            malformed()
        }
    }

    fn aside(&mut self) -> Result<(), Error> {
        let rest = self.tree.src.get(self.at..).unwrap_or("");
        if rest.starts_with("<!--") {
            self.skip_past("-->")
        } else if rest.starts_with("<![CDATA[") {
            self.skip_past("]]>")
        } else {
            malformed()
        }
    }

    fn close_tag(&mut self) -> Result<(), Error> {
        let start = self.at;
        let Some((id, bound)) = self.open.pop() else {
            return malformed();
        };
        let name = start.saturating_add(2);
        let name = name..self.name_end(name);
        let end = self.skip_space(name.end);
        if piece(&self.tree.src, name)? != self.tree.qname(id) || self.byte(end) != b'>' {
            return malformed();
        }
        self.at = end.saturating_add(1);
        self.bound.truncate(bound);
        let node = self.tree.nodes.get_mut(id).ok_or(Error::Malformed)?;
        node.close = place(start)?;
        node.end = place(self.at)?;
        Ok(())
    }

    fn name_end(&self, from: usize) -> usize {
        let ends = |b: u8| b.is_ascii_whitespace() || matches!(b, b'/' | b'>' | b'=');
        self.find(from, ends).unwrap_or(from)
    }

    fn skip_space(&self, from: usize) -> usize {
        self.find(from, |b| !b.is_ascii_whitespace())
            .unwrap_or(self.tree.src.len())
    }

    fn attribute(&mut self, from: usize) -> Result<usize, Error> {
        let name_end = self.name_end(from);
        let equals = self.skip_space(name_end);
        let quote = self.skip_space(equals.saturating_add(1));
        let mark = self.byte(quote);
        if name_end == from || self.byte(equals) != b'=' || !matches!(mark, b'"' | b'\'') {
            return malformed();
        }
        let value = quote.saturating_add(1);
        let Some(end) = self.find(value, |b| b == mark) else {
            return malformed();
        };
        self.tree.attrs.push(Attr {
            name: place(from)?,
            value: place(value)?,
            value_end: place(end)?,
            name_len: short(name_end.saturating_sub(from))?,
            ns: NO_SPACE,
        });
        Ok(end.saturating_add(1))
    }

    fn bind(&mut self, first_attr: usize) -> Result<(), Error> {
        let Tree { src, uris, attrs, .. } = &mut self.tree;
        for a in attrs.iter_mut().skip(first_attr) {
            let name = piece(src, a.name())?;
            let prefix = if name == "xmlns" {
                Some("")
            } else {
                name.strip_prefix("xmlns:")
            };
            if let Some(prefix) = prefix {
                let uri = hash_of(&*unescape(piece(src, a.value())?));
                self.bound.push((prefix.to_owned(), space_of(uris, uri)?));
                a.ns = BINDING;
            }
        }
        if self.bound.len() > MAX_BOUND {
            return malformed();
        }
        for a in attrs.iter_mut().skip(first_attr).filter(|a| a.ns != BINDING) {
            if let Some((prefix, _)) = piece(src, a.name())?.split_once(':') {
                a.ns = uri_of(&self.bound, prefix).ok_or(Error::Malformed)?;
            }
        }
        Ok(())
    }

    fn no_twins(&self, first_attr: usize) -> Result<(), Error> {
        let own = self.tree.attrs.iter().skip(first_attr);
        if own.len() < 2 {
            return Ok(());
        }
        let mut names: Vec<&str> = own.map(|a| self.tree.attr_name(a)).collect();
        names.sort_unstable();
        if names.is_sorted_by(|a, b| a < b) {
            Ok(())
        } else {
            malformed()
        }
    }

    fn open_tag(&mut self) -> Result<(), Error> {
        let start = self.at;
        let from = start.saturating_add(1);
        let name = from..self.name_end(from);
        let first_attr = self.tree.attrs.len();
        let mut at = self.skip_space(name.end);
        while !matches!(self.byte(at), b'/' | b'>') {
            at = self.attribute(at)?;
            at = self.skip_space(at);
        }
        self.no_twins(first_attr)?;
        let empty = self.byte(at) == b'/' && self.byte(at.saturating_add(1)) == b'>';
        if name.is_empty() || !(empty || self.byte(at) == b'>') {
            return malformed();
        }
        self.at = at.saturating_add(if empty { 2 } else { 1 });
        let bound = self.bound.len();
        self.bind(first_attr)?;
        let id = self.add(name, first_attr)?;
        if empty {
            self.bound.truncate(bound);
        } else {
            self.open.push((id, bound));
        }
        if self.open.len() > MAX_DEPTH {
            return malformed();
        }
        Ok(())
    }

    fn add(&mut self, name: Range<usize>, first_attr: usize) -> Result<Id, Error> {
        let id = self.tree.nodes.len();
        let weight = id
            .saturating_add(self.tree.attrs.len() / 4)
            .saturating_add(self.at / NODE_WEIGHT);
        if weight > self.most {
            return Err(Error::TooLarge);
        }
        let own = place(id)?;
        let parent = self.open.last().map(|(parent, _)| *parent);
        if parent.is_none() != (id == ROOT) {
            return malformed();
        }
        if let Some(parent) = parent {
            let last = self.last.get_mut(parent).ok_or(Error::Malformed)?;
            let link = match std::mem::replace(last, own) {
                NONE => self.tree.nodes.get_mut(parent).map(|node| &mut node.first),
                previous => self
                    .tree
                    .nodes
                    .get_mut(previous as usize)
                    .map(|node| &mut node.next),
            };
            *link.ok_or(Error::Malformed)? = own;
        }
        let prefix = piece(&self.tree.src, name.clone())?
            .split_once(':')
            .map_or("", |(p, _)| p);
        let ns = match uri_of(&self.bound, prefix) {
            Some(uri) => uri,
            None if prefix.is_empty() => NO_SPACE,
            None => return malformed(),
        };
        let end = place(self.at)?;
        self.last.push(NONE);
        self.tree.nodes.push(Node {
            start: place(name.start.saturating_sub(1))?,
            open_end: end,
            close: end,
            end,
            first_attr: place(first_attr)?,
            parent: parent.map_or(Ok(NONE), place)?,
            first: NONE,
            next: NONE,
            name_len: short(name.len())?,
            ns,
        });
        Ok(id)
    }
}

impl Tree {
    pub fn parse(bytes: Vec<u8>) -> Result<Self, Error> {
        Self::within(bytes, usize::MAX)
    }

    pub fn within(bytes: Vec<u8>, most: usize) -> Result<Self, Error> {
        let src = String::from_utf8(bytes).or(Err(Error::Malformed))?;
        if src.len() >= NONE as usize {
            return malformed();
        }
        let uris = vec![
            0,
            hash_of("http://www.w3.org/2000/xmlns/"),
            hash_of("http://www.w3.org/XML/1998/namespace"),
        ];
        let tree = Self {
            src,
            uris,
            nodes: Vec::new(),
            attrs: Vec::new(),
        };
        let mut parser = Parser {
            tree,
            open: Vec::new(),
            bound: vec![("xml".to_owned(), XML_SPACE)],
            last: Vec::new(),
            at: 0,
            most: most / NODE_WEIGHT,
        };
        parser.run()?;
        Ok(parser.tree)
    }

    pub fn src(&self) -> &str {
        &self.src
    }

    #[allow(clippy::string_slice)]
    pub fn piece(&self, at: Range<usize>) -> &str {
        &self.src[at]
    }

    #[allow(clippy::indexing_slicing)]
    fn node(&self, id: Id) -> &Node {
        &self.nodes[id]
    }

    #[allow(clippy::indexing_slicing)]
    fn space(&self, ns: u16) -> u64 {
        self.uris[usize::from(ns)]
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.src.into_bytes()
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn qname(&self, id: Id) -> &str {
        self.piece((self.node(id).start as usize).saturating_add(1)..self.name_end(id))
    }

    pub fn local(&self, id: Id) -> &str {
        let name = self.qname(id);
        name.split_once(':').map_or(name, |(_, local)| local)
    }

    pub fn prefix(&self, id: Id) -> &str {
        self.qname(id).split_once(':').map_or("", |(prefix, _)| prefix)
    }

    pub fn name_key(&self, id: Id) -> u64 {
        hash_of((self.ns(id), self.local(id)))
    }

    pub fn ns(&self, id: Id) -> u64 {
        self.space(self.node(id).ns)
    }

    pub fn parent(&self, id: Id) -> Option<Id> {
        Some(self.node(id).parent).filter(|p| *p != NONE).map(|p| p as Id)
    }

    pub fn kids(&self, id: Id) -> impl Iterator<Item = Id> + '_ {
        let link = |i: u32| Some(i).filter(|i| *i != NONE).map(|i| i as Id);
        std::iter::successors(link(self.node(id).first), move |k| link(self.node(*k).next))
    }

    pub fn kid(&self, id: Id, local: &str) -> Option<Id> {
        self.kids(id).find(|k| self.local(*k) == local)
    }

    pub fn is_leaf(&self, id: Id) -> bool {
        self.node(id).first == NONE
    }

    pub fn below(&self, id: Id) -> Range<Id> {
        let end = self.node(id).end;
        id..self.nodes.partition_point(|n| n.start < end)
    }

    pub fn whole(&self, id: Id) -> Range<usize> {
        self.node(id).start as usize..self.node(id).end as usize
    }

    pub fn open(&self, id: Id) -> Range<usize> {
        self.node(id).start as usize..self.node(id).open_end as usize
    }

    pub fn inside(&self, id: Id) -> Range<usize> {
        self.node(id).open_end as usize..self.node(id).close as usize
    }

    pub fn name_end(&self, id: Id) -> usize {
        let node = self.node(id);
        (node.start as usize)
            .saturating_add(1)
            .saturating_add(usize::from(node.name_len))
    }

    pub fn self_closing(&self, id: Id) -> bool {
        self.piece(self.open(id)).ends_with("/>")
    }

    #[allow(clippy::indexing_slicing)]
    pub fn attrs(&self, id: Id) -> &[Attr] {
        let end = self
            .nodes
            .get(id.saturating_add(1))
            .map_or(self.attrs.len(), |n| n.first_attr as usize);
        &self.attrs[self.node(id).first_attr as usize..end]
    }

    pub fn attr_name(&self, a: &Attr) -> &str {
        self.piece(a.name())
    }

    pub fn attr_local(&self, a: &Attr) -> &str {
        let name = self.attr_name(a);
        name.split_once(':').map_or(name, |(_, local)| local)
    }

    pub fn attr_raw(&self, a: &Attr) -> &str {
        self.piece(a.value())
    }

    pub fn attr_value(&self, a: &Attr) -> Cow<'_, str> {
        unescape(self.attr_raw(a))
    }

    #[allow(clippy::unused_self)]
    pub fn attr_whole(&self, a: &Attr) -> Range<usize> {
        a.name as usize..(a.value_end as usize).saturating_add(1)
    }

    #[allow(clippy::unused_self)]
    pub fn attr_inside(&self, a: &Attr) -> Range<usize> {
        a.value()
    }

    pub fn attr_key(&self, a: &Attr) -> (u64, &str) {
        (self.space(a.ns), self.attr_local(a))
    }

    #[allow(clippy::unused_self)]
    pub fn is_binding(&self, a: &Attr) -> bool {
        a.ns == BINDING
    }

    pub fn get(&self, id: Id, local: &str) -> Option<Cow<'_, str>> {
        self.attrs(id)
            .iter()
            .find(|a| self.attr_local(a) == local && !self.is_binding(a))
            .map(|a| self.attr_value(a))
    }

    pub fn uri(&self, id: Id, prefix: &str) -> Option<Cow<'_, str>> {
        let own = self.attrs(id).iter().filter(|a| self.is_binding(a)).find(|a| {
            let name = self.attr_name(a);
            if prefix.is_empty() {
                name == "xmlns"
            } else {
                name.strip_prefix("xmlns:") == Some(prefix)
            }
        });
        match own {
            Some(a) => Some(self.attr_value(a)),
            None => self.parent(id).and_then(|p| self.uri(p, prefix)),
        }
    }

    pub fn leaf_text(&self, id: Id) -> String {
        chars_of(self.piece(self.inside(id)))
    }

    pub fn hashes(&self, meaning: &dyn Meaning) -> Vec<u64> {
        let mut out = vec![0; self.nodes.len()];
        for id in (0..self.nodes.len()).rev() {
            let mut h = DefaultHasher::new();
            let hash = |k: Id| out.get(k).copied().unwrap_or(0);
            self.name_key(id).hash(&mut h);
            let mut attrs: Vec<_> = self
                .attrs(id)
                .iter()
                .filter(|a| !self.is_binding(a))
                .filter_map(|a| Some((self.attr_key(a), meaning.attr(self, id, a)?)))
                .collect();
            attrs.sort_unstable();
            attrs.hash(&mut h);
            if self.is_leaf(id) {
                meaning.text(self, id).hash(&mut h);
            }
            if meaning.unordered(self, id) {
                let mut all: Vec<u64> = self.kids(id).map(hash).collect();
                all.sort_unstable();
                all.hash(&mut h);
            } else {
                for k in self.kids(id).filter(|k| !meaning.skip(self, *k)) {
                    if meaning.splits_runs() || self.local(k) != "r" {
                        hash(k).hash(&mut h);
                    } else {
                        self.run_hash(k, &out, &mut h);
                    }
                }
            }
            if let Some(own) = out.get_mut(id) {
                *own = h.finish();
            }
        }
        out
    }

    fn run_hash(&self, run: Id, hashes: &[u64], h: &mut DefaultHasher) {
        let look = self.kid(run, "rPr");
        let hash = |id: Id| hashes.get(id).copied().unwrap_or(0);
        let look_hash = look.map_or(0, hash);
        for item in self.kids(run).filter(|k| Some(*k) != look) {
            if self.local(item) == "t" && self.is_leaf(item) {
                self.leaf_text(item).chars().for_each(|c| (c, look_hash).hash(h));
            } else {
                (hash(item), look_hash).hash(h);
            }
        }
    }
}

fn chars_of(content: &str) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some((before, marked)) = rest.split_once('<') {
        out.push_str(&unescape(before));
        let section = marked.strip_prefix("![CDATA[");
        let (body, close) = if let Some(body) = section {
            (body, "]]>")
        } else if let Some(body) = marked.strip_prefix("!--") {
            (body, "-->")
        } else {
            (marked, ">")
        };
        let (kept, after) = body.split_once(close).unwrap_or((body, ""));
        if section.is_some() {
            out.push_str(kept);
        }
        rest = after;
    }
    out.push_str(&unescape(rest));
    out
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let digits = name.strip_prefix('#')?;
            let code = match digits.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => digits.parse(),
            };
            char::from_u32(code.ok()?)
        }
    }
}

pub fn unescape(raw: &str) -> Cow<'_, str> {
    if !raw.contains('&') {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        let end = after.bytes().take(MAX_ENTITY).position(|b| b == b';');
        let named = end.and_then(|end| after.split_at_checked(end));
        let known = named.and_then(|(name, left)| Some((entity(name)?, left.strip_prefix(';')?)));
        let (c, left) = known.unwrap_or(('&', after));
        out.push(c);
        rest = left;
    }
    out.push_str(rest);
    Cow::Owned(out)
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn splice(src: &str, mut edits: Edits) -> Result<String, Error> {
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    let mut out = String::with_capacity(src.len().saturating_add(256));
    let mut at = 0;
    for (r, new) in edits {
        out.push_str(src.get(at..r.start).ok_or(Error::Conflict)?);
        out.push_str(&new);
        at = r.end;
    }
    out.push_str(src.get(at..).ok_or(Error::Conflict)?);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(src: &str) -> Tree {
        Tree::parse(src.into()).unwrap_or_else(|_| panic!("{src}"))
    }

    fn refused(src: &str) -> bool {
        Tree::parse(src.into()).is_err()
    }

    struct Plain;

    impl Meaning for Plain {
        fn attr(&self, tree: &Tree, _: Id, a: &Attr) -> Option<u64> {
            Some(hash_of(tree.attr_value(a)))
        }
        fn text(&self, tree: &Tree, id: Id) -> Option<u64> {
            Some(hash_of(tree.leaf_text(id)))
        }
    }

    struct Loose;

    impl Meaning for Loose {
        fn attr(&self, tree: &Tree, id: Id, a: &Attr) -> Option<u64> {
            Plain.attr(tree, id, a)
        }
        fn text(&self, tree: &Tree, id: Id) -> Option<u64> {
            Plain.text(tree, id)
        }
        fn skip(&self, tree: &Tree, id: Id) -> bool {
            tree.local(id) == "skip"
        }
        fn unordered(&self, tree: &Tree, id: Id) -> bool {
            tree.local(id) == "set"
        }
        fn splits_runs(&self) -> bool {
            false
        }
    }

    fn same(meaning: &dyn Meaning, a: &str, b: &str) -> bool {
        tree(a).hashes(meaning)[ROOT] == tree(b).hashes(meaning)[ROOT]
    }

    #[test]
    fn nodes_know_their_place() {
        let src = "<?xml version=\"1.0\"?><!-- <x> --><a><b k = 'v'  j=\"w\"/><c>t<d></d >u</c ></a>";
        let t = tree(src);
        assert_eq!(t.len(), 4);
        let kids: Vec<Id> = t.kids(ROOT).collect();
        assert_eq!(kids, [1, 2]);
        assert_eq!((t.parent(ROOT), t.parent(3)), (None, Some(2)));
        assert_eq!(t.piece(t.whole(1)), "<b k = 'v'  j=\"w\"/>");
        assert_eq!(t.piece(t.open(2)), "<c>");
        assert_eq!(t.piece(t.inside(2)), "t<d></d >u");
        assert_eq!(t.piece(t.whole(2)), "<c>t<d></d >u</c >");
        assert_eq!(t.piece(t.attr_whole(&t.attrs(1)[0])), "k = 'v'");
        assert_eq!(t.piece(t.attr_inside(&t.attrs(1)[1])), "w");
        assert_eq!(Some(t.name_end(1)), src.find(" k"));
        assert!(t.self_closing(1) && !t.self_closing(3));
        assert!(t.is_leaf(1) && t.is_leaf(3) && !t.is_leaf(2));
        assert_eq!((t.below(ROOT), t.below(2), t.below(1)), (0..4, 2..4, 1..2));
        assert_eq!((t.kid(ROOT, "c"), t.kid(ROOT, "d")), (Some(2), None));
    }

    #[test]
    fn broken_text_is_refused() {
        for src in [
            "",
            "text",
            "<a>",
            "</a>",
            "<a></b>",
            "<a/><b/>",
            "<a b/>",
            "<a b=c/>",
            "<a b=\"c/>",
            "<a b=\"c\"",
            "<a",
            "<a/ >",
            "< a/>",
            "<a ='x'/>",
            "<a b='1' c='1' b='2'/>",
            "<!DOCTYPE a><a/>",
            "<a><!-- </a>",
            "<a><![CDATA[</a>",
            "<?xml <a/>",
            "<p:a/>",
            "<a p:b=\"c\"/>",
            "<a></a",
            "<a><b></a></b>",
        ] {
            assert!(refused(src), "{src}");
        }
        assert!(Tree::parse(vec![b'<', b'a', 0xff, b'/', b'>']).is_err());
    }

    #[test]
    fn depth_has_a_limit() {
        let nested = |n: usize| format!("{}{}", "<a>".repeat(n), "</a>".repeat(n));
        assert!(!refused(&nested(MAX_DEPTH)));
        assert!(refused(&nested(MAX_DEPTH + 1)));
    }

    #[test]
    fn names_follow_their_bindings() {
        let t = tree("<a xmlns=\"u\" xmlns:p=\"v\"><p:b p:k=\"1\" k=\"2\"/><c xmlns=\"v\"/><c/><d xmlns:p=\"u\"><p:c/></d><xml:e/></a>");
        let v = hash_of("v");
        assert_eq!(
            (t.ns(ROOT), t.ns(1), t.ns(2), t.ns(3), t.ns(5)),
            (hash_of("u"), v, v, hash_of("u"), hash_of("u"))
        );
        assert_eq!(t.name_key(3), t.name_key(5));
        assert_ne!(t.name_key(2), t.name_key(3));
        assert_eq!((t.prefix(1), t.local(1), t.qname(1)), ("p", "b", "p:b"));
        assert_eq!((t.prefix(2), t.local(2)), ("", "c"));
        let attrs = t.attrs(1);
        assert_eq!(t.attr_key(&attrs[0]), (v, "k"));
        assert_eq!(t.attr_key(&attrs[1]), (0, "k"));
        assert!(t.is_binding(&t.attrs(ROOT)[0]) && !t.is_binding(&attrs[0]));
        assert_eq!(t.uri(1, "p").as_deref(), Some("v"));
        assert_eq!(t.uri(5, "p").as_deref(), Some("u"));
        assert_eq!(t.uri(2, "").as_deref(), Some("v"));
        assert_eq!(t.uri(1, "").as_deref(), Some("u"));
        assert_eq!(t.uri(1, "q"), None);
        assert_eq!(t.get(ROOT, "p"), None);
        assert_eq!(t.get(1, "k").as_deref(), Some("1"));
    }

    #[test]
    fn text_is_read_through_entities_sections_and_comments() {
        let t = tree("<a>x&amp;y<!-- no --><![CDATA[<&amp;>]]><?no?>&#65;&#x42;&lt;&gt;&quot;&apos;&nope;&#xD800;&</a>");
        assert_eq!(t.leaf_text(ROOT), "x&y<&amp;>AB<>\"'&nope;&#xD800;&");
        assert_eq!(tree("<a/>").leaf_text(ROOT), "");
        assert!(matches!(unescape("plain"), Cow::Borrowed("plain")));
        assert_eq!(escape("a&<>\"\r\n"), "a&amp;&lt;&gt;&quot;&#13;\n");
        assert_eq!(unescape(&escape("a&<>\"\r\n")), "a&<>\"\r\n");
    }

    #[test]
    fn meaning_ignores_writing_but_not_content() {
        let a = "<a xmlns:p=\"u\" x=\"1\" y=\"2\"><p:b>t&#65;</p:b></a>";
        assert!(same(
            &Plain,
            a,
            "<a y='2' x=\"1\" xmlns:q=\"u\"><q:b>tA</q:b></a>"
        ));
        assert!(!same(
            &Plain,
            a,
            "<a y='2' x=\"1\" xmlns:q=\"w\"><q:b>tA</q:b></a>"
        ));
        assert!(!same(
            &Plain,
            a,
            "<a y='1' x=\"2\" xmlns:q=\"u\"><q:b>tA</q:b></a>"
        ));
        assert!(!same(
            &Plain,
            a,
            "<a y='2' x=\"1\" xmlns:q=\"u\"><q:b>tB</q:b></a>"
        ));
        assert!(!same(&Plain, "<a><b/><c/></a>", "<a><c/><b/></a>"));
        assert!(!same(&Plain, "<a><b/></a>", "<a/>"));
    }

    #[test]
    fn loose_meaning_joins_runs_of_one_look() {
        let whole = "<p><r><rPr><b/></rPr><t>one two</t><tab/></r></p>";
        let halves = "<p><r><rPr><b/></rPr><t>one </t></r><r><rPr><b/></rPr><t>two</t></r><r><rPr><b/></rPr><tab/></r></p>";
        assert!(same(&Loose, whole, halves));
        assert!(!same(&Plain, whole, halves));
        assert!(!same(&Loose, whole, &halves.replacen("<b/>", "<i/>", 1)));
        assert!(!same(&Loose, whole, &halves.replace("two", "tow")));
        assert!(!same(&Loose, whole, &halves.replace("<tab/>", "<br/>")));
        assert!(!same(&Loose, whole, "<p><r><t>one two</t><tab/></r></p>"));
    }

    #[test]
    fn loose_meaning_skips_and_sorts_what_it_is_told_to() {
        assert!(same(&Loose, "<a><skip/><b/></a>", "<a><b/></a>"));
        assert!(!same(&Plain, "<a><skip/><b/></a>", "<a><b/></a>"));
        assert!(same(&Loose, "<set><b/><c/></set>", "<set><c/><b/></set>"));
        assert!(!same(&Loose, "<set><b/><c/></set>", "<set><b/></set>"));
        assert!(!same(&Loose, "<a><b/><c/></a>", "<a><c/><b/></a>"));
    }

    #[test]
    fn edits_that_overlap_are_a_conflict() {
        let edit = |r: Range<usize>, new: &str| (r, new.to_owned());
        let done = splice(
            "abcdef",
            vec![edit(3..4, "X"), edit(0..1, ""), edit(1..1, "Y"), edit(6..6, "Z")],
        );
        assert_eq!(done.as_deref(), Ok("YbcXefZ"));
        assert_eq!(
            splice("abcdef", vec![edit(0..3, ""), edit(2..4, "")]),
            Err(Error::Conflict)
        );
        assert_eq!(
            splice("abc", vec![edit(0..2, "x"), edit(2..3, "y")]).as_deref(),
            Ok("xy")
        );
        assert_eq!(splice("abc", vec![edit(2..9, "")]), Err(Error::Conflict));
    }

    #[test]
    fn halves_of_marks_are_refused() {
        assert_eq!(tree("<!-- <b>--><a/>").len(), 1);
        for src in [
            "<a b=1x1/>",
            "<a b 'x'/>",
            "<a b=\"1\" b=\"2\"/>",
            "<a><></></a>",
            "<a/x>",
            "< a/>",
            "<a =\"1\"/>",
        ] {
            assert!(refused(src), "{src}");
        }
    }

    #[test]
    fn a_tree_takes_no_more_room_than_it_may() {
        let attrs: Vec<_> = (0..9).map(|i| format!(" k{i}=\"{}\"", "v".repeat(20))).collect();
        let attrs = attrs.concat();
        let src = format!("<a><b{attrs}/><c/></a>");
        let cost = (2 + 2 + (src.len() - "</a>".len()) / NODE_WEIGHT) * NODE_WEIGHT;
        assert_eq!(Tree::within(src.clone().into(), cost).map(|t| t.len()), Ok(3));
        assert_eq!(Tree::within(src.into(), cost - 1).err(), Some(Error::TooLarge));
    }

    #[test]
    fn a_tag_binds_only_so_many_prefixes() {
        let bound = |count: usize| {
            let all: Vec<_> = (0..count).map(|i| format!(" xmlns:p{i}=\"u\"")).collect();
            let all = all.concat();
            format!("<a{all}/>")
        };
        assert_eq!(tree(&bound(MAX_BOUND - 1)).len(), 1);
        assert!(refused(&bound(MAX_BOUND + 9)));
    }
}
