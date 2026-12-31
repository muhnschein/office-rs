// SPDX-License-Identifier: LGPL-2.1-or-later
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Cursor, Read, Write};
use std::rc::Rc;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::xml::{escape, Tree, ROOT};
use crate::Error;

const MAX_PART: u64 = 268_435_456;
const LINKS: &str = "application/vnd.openxmlformats-package.relationships+xml";
const TYPES: &str = "[content_types].xml";

pub struct Stored {
    index: usize,
    name: String,
    pub print: (u32, u64),
}

pub struct Package<'a> {
    zip: RefCell<ZipArchive<Cursor<&'a [u8]>>>,
    stored: HashMap<String, Stored>,
    rels: RefCell<HashMap<String, Rc<Vec<Rel>>>>,
    types: Types,
    most: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rel {
    pub id: String,
    pub kind: String,
    pub target: String,
    pub part: Option<String>,
    pub external: bool,
}

impl Rel {
    pub fn is(&self, short: &str) -> bool {
        self.short() == short
    }

    pub fn short(&self) -> &str {
        self.kind.rsplit('/').next().unwrap_or("")
    }
}

#[derive(Default)]
struct Types {
    by_extension: HashMap<String, String>,
    by_part: HashMap<String, String>,
}

impl Types {
    fn read(tree: &Tree) -> Self {
        let mut types = Self::default();
        for k in tree.kids(ROOT) {
            let kind = tree.get(k, "ContentType").unwrap_or_default().into_owned();
            if let Some(ext) = tree.get(k, "Extension") {
                types.by_extension.insert(ext.to_lowercase(), kind);
            } else if let Some(part) = tree.get(k, "PartName") {
                types
                    .by_part
                    .insert(part.trim_start_matches('/').to_lowercase(), kind);
            }
        }
        types
    }

    fn of(&self, part: &str) -> Option<&String> {
        self.by_part
            .get(part)
            .or_else(|| self.by_extension.get(part.rsplit_once('.')?.1))
    }
}

pub fn extension(part: &str) -> &str {
    part.rsplit_once('.').map_or("", |(_, extension)| extension)
}

pub fn is_xml(part: &str) -> bool {
    matches!(extension(part), "xml" | "vml")
}

pub fn folder(part: &str) -> &str {
    part.rsplit_once('/').map_or("", |(folder, _)| folder)
}

pub fn rels_name(part: &str) -> String {
    let (folder, file) = part
        .rsplit_once('/')
        .map_or(("", part), |(folder, file)| (folder, file));
    let slash = if folder.is_empty() { "" } else { "/" };
    format!("{folder}{slash}_rels/{file}.rels")
}

fn resolve(from: &str, target: &str) -> String {
    let start = if target.starts_with('/') { "" } else { folder(from) };
    let mut out: Vec<&str> = start.split('/').filter(|s| !s.is_empty()).collect();
    for step in target.split(['/', '\\']) {
        match step {
            "" | "." => {}
            ".." => drop(out.pop()),
            _ => out.push(step),
        }
    }
    out.join("/")
}

pub fn relative(from: &str, to: &str) -> String {
    let from: Vec<&str> = folder(from).split('/').filter(|s| !s.is_empty()).collect();
    let to: Vec<&str> = to.split('/').collect();
    let shared = from
        .iter()
        .zip(&to)
        .take_while(|(a, b)| a.eq_ignore_ascii_case(b))
        .count();
    let mut out: Vec<&str> = from.iter().skip(shared).map(|_| "..").collect();
    out.extend(to.iter().skip(shared));
    out.join("/")
}

impl<'a> Package<'a> {
    pub fn open(bytes: &'a [u8], most: usize) -> Result<Self, Error> {
        let mut zip = ZipArchive::new(Cursor::new(bytes)).or(Err(Error::NotAPackage))?;
        let mut stored = HashMap::new();
        for index in 0..zip.len() {
            let file = zip.by_index_raw(index).or(Err(Error::NotAPackage))?;
            if file.is_dir() {
                continue;
            }
            let name = file
                .name()
                .or(Err(Error::NotAPackage))?
                .trim_start_matches('/')
                .to_owned();
            let print = (file.crc32(), file.size());
            if stored
                .insert(
                    name.replace('\\', "/").to_lowercase(),
                    Stored { index, name, print },
                )
                .is_some()
            {
                return Err(Error::NotAPackage);
            }
        }
        let mut package = Package {
            zip: RefCell::new(zip),
            stored,
            rels: RefCell::default(),
            types: Types::default(),
            most,
        };
        let links = package
            .stored
            .iter()
            .filter(|(name, _)| extension(name) == "rels");
        let links = links.fold(0, |all: u64, (_, own)| all.saturating_add(own.print.1));
        if links > most as u64 {
            return Err(Error::TooLarge);
        }
        package.types = Types::read(&package.tree(TYPES)?);
        Ok(package)
    }

    pub fn has(&self, part: &str) -> bool {
        self.stored.contains_key(part)
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.stored.keys()
    }

    pub fn print(&self, part: &str) -> Option<(u32, u64)> {
        self.stored.get(part).map(|s| s.print)
    }

    pub fn content_type(&self, part: &str) -> Option<&String> {
        self.types.of(part)
    }

    pub fn written_name<'s>(&'s self, part: &'s str) -> &'s str {
        self.stored.get(part).map_or(part, |s| &s.name)
    }

    pub fn read(&self, part: &str) -> Result<Vec<u8>, Error> {
        self.read_within(part, MAX_PART)
    }

    fn read_within(&self, part: &str, most: u64) -> Result<Vec<u8>, Error> {
        let stored = self.stored.get(part).ok_or(Error::NotAPackage)?;
        if stored.print.1 > most {
            return Err(Error::TooLarge);
        }
        let mut zip = self.zip.borrow_mut();
        let file = zip.by_index(stored.index).or(Err(Error::NotAPackage))?;
        let mut out = Vec::new();
        file.take(stored.print.1.saturating_add(1))
            .read_to_end(&mut out)
            .or(Err(Error::NotAPackage))?;
        if out.len() as u64 == stored.print.1 {
            Ok(out)
        } else {
            Err(Error::NotAPackage)
        }
    }

    pub fn tree(&self, part: &str) -> Result<Tree, Error> {
        let mut bytes = self.read_within(part, MAX_PART.min(self.most as u64))?;
        if bytes.starts_with(b"\xef\xbb\xbf") {
            bytes.drain(..3);
        }
        Tree::within(bytes, self.most)
    }

    pub fn rels(&self, part: &str) -> Rc<Vec<Rel>> {
        if let Some(known) = self.rels.borrow().get(part) {
            return Rc::clone(known);
        }
        let read = Rc::new(self.read_rels(part).unwrap_or_default());
        self.rels.borrow_mut().insert(part.to_owned(), Rc::clone(&read));
        read
    }

    pub fn reach(&self) -> BTreeMap<String, String> {
        let mut seen = BTreeMap::new();
        let mut todo = vec![String::new()];
        while let Some(part) = todo.pop() {
            for rel in self.rels(&part).iter() {
                let Some(target) = rel.part.as_ref().filter(|p| !seen.contains_key(*p)) else {
                    continue;
                };
                seen.insert(target.clone(), rel.short().to_owned());
                todo.push(target.clone());
            }
        }
        seen
    }

    pub fn hides_links(&self) -> bool {
        let mut parts = self.reach().into_keys().chain([String::new()]);
        parts.any(|part| self.has(&rels_name(&part)) && self.read_rels(&part).is_err())
    }

    fn read_rels(&self, part: &str) -> Result<Vec<Rel>, Error> {
        let tree = self.tree(&rels_name(part))?;
        let attr = |k, name| tree.get(k, name).unwrap_or_default().into_owned();
        Ok(tree
            .kids(ROOT)
            .map(|k| {
                let target = attr(k, "Target");
                let external = attr(k, "TargetMode").eq_ignore_ascii_case("external");
                let path = target.split('#').next().unwrap_or("");
                let part = Some(resolve(part, path).to_lowercase()).filter(|p| !external && self.has(p));
                Rel {
                    id: attr(k, "Id"),
                    kind: attr(k, "Type"),
                    target,
                    part,
                    external,
                }
            })
            .collect())
    }

    pub fn rewrite(&self, changes: Changes) -> Result<Vec<u8>, Error> {
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        let mut order: Vec<_> = self.stored.iter().collect();
        order.sort_by_key(|(_, s)| s.index);
        let mut parts = changes.parts;
        parts.insert(TYPES.to_owned(), self.retype(&changes.types, &changes.gone)?);
        for (part, stored) in order {
            if let Some(new) = parts.remove(part) {
                write(&mut out, &stored.name, &new)?;
            } else if !changes.gone.contains(part) {
                let mut zip = self.zip.borrow_mut();
                let file = zip.by_index_raw(stored.index).or(Err(Error::NotAPackage))?;
                out.raw_copy_file(file).or(Err(Error::Write))?;
            }
        }
        for (name, new) in &parts {
            write(&mut out, changes.names.get(name).unwrap_or(name), new)?;
        }
        Ok(out.finish().or(Err(Error::Write))?.into_inner())
    }

    fn retype(&self, new: &BTreeMap<String, String>, gone: &BTreeSet<String>) -> Result<Vec<u8>, Error> {
        let tree = self.tree(TYPES)?;
        let mut edits = Vec::new();
        for k in tree.kids(ROOT) {
            let named = tree
                .get(k, "PartName")
                .map(|n| n.trim_start_matches('/').to_lowercase());
            if named.is_some_and(|n| gone.contains(&n) || new.keys().any(|part| part.to_lowercase() == n)) {
                edits.push((tree.whole(k), String::new()));
            }
        }
        let prefix = tree.qname(ROOT).strip_suffix("Types").unwrap_or("");
        if !self.types.by_extension.contains_key("rels") {
            let at = tree
                .kids(ROOT)
                .next()
                .map_or_else(|| tree.inside(ROOT).start, |k| tree.whole(k).start);
            let links = format!("<{prefix}Default Extension=\"rels\" ContentType=\"{LINKS}\"/>");
            edits.push((at..at, links));
        }
        let added = new.iter().map(|(part, kind)| {
            format!(
                "<{prefix}Override PartName=\"/{}\" ContentType=\"{}\"/>",
                escape(part),
                escape(kind)
            )
        });
        let end = tree.inside(ROOT).end;
        edits.push((end..end, added.collect()));
        Ok(crate::xml::splice(tree.src(), edits)?.into_bytes())
    }
}

fn write(out: &mut ZipWriter<Cursor<Vec<u8>>>, name: &str, bytes: &[u8]) -> Result<(), Error> {
    out.start_file(name, SimpleFileOptions::default())
        .or(Err(Error::Write))?;
    out.write_all(bytes).or(Err(Error::Write))
}

#[derive(Default)]
pub struct Changes {
    pub parts: BTreeMap<String, Vec<u8>>,
    pub names: HashMap<String, String>,
    pub types: BTreeMap<String, String>,
    pub gone: BTreeSet<String>,
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn zipped(parts: &[(&str, &str)]) -> Vec<u8> {
        let mut out = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in parts {
            assert_eq!(write(&mut out, name, text.as_bytes()), Ok(()));
        }
        out.finish().map(Cursor::into_inner).unwrap_or_default()
    }

    pub fn opened(bytes: &[u8]) -> Package<'_> {
        Package::open(bytes, usize::MAX).unwrap_or_else(|error| panic!("{error:?}"))
    }

    const NO_TYPES: (&str, &str) = ("[Content_Types].xml", "<Types/>");

    #[test]
    fn a_part_is_read_only_within_the_limit() {
        let bytes = zipped(&[NO_TYPES, ("a.txt", "four")]);
        let package = opened(&bytes);
        assert_eq!(package.read_within("a.txt", 4), Ok(b"four".to_vec()));
        assert_eq!(package.read_within("a.txt", 5), Ok(b"four".to_vec()));
        assert_eq!(package.read_within("a.txt", 3), Err(Error::TooLarge));
        assert_eq!(package.read("b.txt"), Err(Error::NotAPackage));
    }

    #[test]
    fn links_and_types_are_read_only_within_the_limit() {
        let links = "<Relationships><Relationship Id=\"a\" Target=\"b.xml\"/></Relationships>";
        let bytes = zipped(&[
            NO_TYPES,
            ("_rels/.rels", links),
            ("_rels/b.xml.rels", links),
            ("b.xml", links),
        ]);
        let refused = |most: usize| Package::open(&bytes, most).err();
        assert_eq!(refused(links.len() * 2), None);
        assert_eq!(refused(links.len() * 2 - 1), Some(Error::TooLarge));
        let types = zipped(&[("[Content_Types].xml", links)]);
        assert_eq!(Package::open(&types, 10).err(), Some(Error::TooLarge));
    }

    #[test]
    fn links_that_cannot_be_read_are_told() {
        let good = "<Relationships><Relationship Id=\"a\" Target=\"b.xml\"/></Relationships>";
        let hides = |links: &[(&str, &str)]| {
            let all = [&[NO_TYPES, ("b.xml", "<b/>")], links].concat();
            opened(&zipped(&all)).hides_links()
        };
        assert!(!hides(&[]));
        assert!(!hides(&[("_rels/.rels", good)]));
        assert!(hides(&[("_rels/.rels", "<a")]));
        assert!(hides(&[("_rels/.rels", good), ("_rels/b.xml.rels", "<a")]));
        assert!(!hides(&[("_rels/.rels", good), ("_rels/c.xml.rels", "<a")]));
    }

    #[test]
    fn targets_are_paths_from_their_part() {
        for (from, target, wanted) in [
            ("a/b.xml", "c/d.xml", "a/c/d.xml"),
            ("a/b.xml", "./c//d.xml", "a/c/d.xml"),
            ("a/b.xml", "../d.xml", "d.xml"),
            ("a/b.xml", "/c/d.xml", "c/d.xml"),
            ("a/b.xml", "..\\c\\d.xml", "c/d.xml"),
            ("", "a/b.xml", "a/b.xml"),
        ] {
            assert_eq!(resolve(from, target), wanted);
        }
        assert_eq!(relative("a/b/c.xml", "a/d/e.xml"), "../d/e.xml");
        assert_eq!(relative("a/b/c.xml", "A/b/e.xml"), "e.xml");
        assert_eq!(relative("", "a/b.xml"), "a/b.xml");
    }

    #[test]
    fn a_link_leads_to_a_part_only_inside_the_file() {
        let links = "<Relationships><Relationship Id=\"1\" Type=\"x/a\" Target=\"a.xml#b\"/>\
            <Relationship Id=\"2\" Type=\"x/a\" Target=\"a.xml\" TargetMode=\"External\"/>\
            <Relationship Id=\"3\" Type=\"x/a\" Target=\"gone.xml\"/></Relationships>";
        let bytes = zipped(&[NO_TYPES, ("_rels/.rels", links), ("A.xml", "<a/>")]);
        let rels = opened(&bytes).rels("");
        let parts: Vec<_> = rels.iter().map(|r| r.part.as_deref()).collect();
        assert_eq!(parts, [Some("a.xml"), None, None]);
        assert!(rels.iter().all(|r| r.is("a")));
    }

    #[test]
    fn a_new_type_takes_the_place_of_an_old_one() {
        let types = "<x:Types xmlns:x=\"x\"><x:Default Extension=\"rels\" ContentType=\"r\"/>\
            <x:Override PartName=\"/A.xml\" ContentType=\"old\"/>\
            <x:Override PartName=\"/b.xml\" ContentType=\"b\"/>\
            <x:Override PartName=\"/c.xml\" ContentType=\"c\"/></x:Types>";
        let bytes = zipped(&[("[Content_Types].xml", types)]);
        let new = BTreeMap::from([("a.xml".to_owned(), "new".to_owned())]);
        let gone = BTreeSet::from(["c.xml".to_owned()]);
        let got = opened(&bytes).retype(&new, &gone).unwrap_or_default();
        let wanted = "<x:Types xmlns:x=\"x\"><x:Default Extension=\"rels\" ContentType=\"r\"/>\
            <x:Override PartName=\"/b.xml\" ContentType=\"b\"/>\
            <x:Override PartName=\"/a.xml\" ContentType=\"new\"/></x:Types>";
        assert_eq!(String::from_utf8_lossy(&got), wanted);
    }
}
