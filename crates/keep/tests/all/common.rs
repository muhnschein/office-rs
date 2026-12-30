// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};

use keep::{How, Kind, Saved};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

pub type Parts = BTreeMap<String, Vec<u8>>;

pub const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
pub const S: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
pub const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";

pub fn zip(parts: &Parts) -> Vec<u8> {
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        out.start_file(name.as_str(), SimpleFileOptions::default())
            .unwrap();
        out.write_all(bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

pub fn unzip(bytes: &[u8]) -> Parts {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = Parts::new();
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).unwrap();
        let mut text = Vec::new();
        file.read_to_end(&mut text).unwrap();
        out.insert(file.name().unwrap().to_string(), text);
    }
    out
}

pub fn rels(list: &[(&str, &str, &str)]) -> String {
    let all: String = list
        .iter()
        .map(|(id, kind, target)| {
            let mode = if target.contains("://") {
                " TargetMode=\"External\""
            } else {
                ""
            };
            format!("<Relationship Id=\"{id}\" Type=\"{R}/{kind}\" Target=\"{target}\"{mode}/>")
        })
        .collect();
    format!("<Relationships xmlns=\"{RELS}\">{all}</Relationships>")
}

pub fn package(parts: &[(&str, &str)]) -> Parts {
    let mut out: Parts = parts
        .iter()
        .map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()))
        .collect();
    let overrides: String = parts
        .iter()
        .filter(|(name, _)| name.ends_with(".xml"))
        .map(|(name, _)| {
            let stem = name.rsplit('/').next().unwrap().trim_end_matches(".xml");
            format!(
                "<Override PartName=\"/{name}\" ContentType=\"test/{}\"/>",
                stem.trim_end_matches(char::is_numeric)
            )
        })
        .collect();
    let types = format!(
        "<Types xmlns=\"{TYPES}\"><Default Extension=\"rels\" ContentType=\"test/rels\"/>\
         <Default Extension=\"png\" ContentType=\"image/png\"/>{overrides}</Types>"
    );
    out.insert("[Content_Types].xml".into(), types.into_bytes());
    out
}

pub fn with_main(main: &str, parts: &[(&str, &str)]) -> Parts {
    let root = rels(&[("rId1", "officeDocument", main)]);
    let mut all = vec![("_rels/.rels", root.as_str())];
    all.extend(parts);
    package(&all)
}

pub fn document(body: &str) -> String {
    format!("<w:document xmlns:w=\"{W}\" xmlns:r=\"{R}\"><w:body>{body}<w:sectPr/></w:body></w:document>")
}

pub fn word(body: &str) -> Parts {
    with_main("word/document.xml", &[("word/document.xml", &document(body))])
}

#[derive(Default, Clone)]
pub struct Engine {
    turns: Vec<(String, String)>,
    drops: Vec<String>,
    cuts: Vec<(String, String)>,
    adds: Vec<(String, String, String)>,
    unlike: bool,
}

fn cut(text: String, from: &str, to: &str) -> String {
    let mut pieces = text.split(from);
    let mut out = pieces.next().unwrap_or_default().to_string();
    pieces.for_each(|piece| out.push_str(piece.split_once(to).unwrap().1));
    out
}

fn tell_shapes_apart(parts: &mut Parts) {
    const SHAPE: &str = "cNvPr id=\"";
    let mut free = 100..;
    let mut taken = BTreeSet::new();
    let main = text_of(parts, "ppt/presentation.xml");
    let links = text_of(parts, "ppt/_rels/presentation.xml.rels");
    let target = |id: &str| {
        let link = links.split_once(&format!("Id=\"{id}\"")).unwrap().1;
        let target = link.split_once("Target=\"").unwrap().1;
        format!("ppt/{}", target.split('"').next().unwrap())
    };
    let shown = main.split("r:id=\"").skip(1);
    let slides: Vec<String> = shown
        .map(|rest| target(rest.split('"').next().unwrap()))
        .collect();
    for name in slides {
        let text = text_of(parts, &name).to_string();
        let mut pieces = text.split(SHAPE);
        let mut out = pieces.next().unwrap().to_string();
        for piece in pieces {
            let (id, rest) = piece.split_once('"').unwrap();
            let mut id = id.parse().unwrap();
            if !taken.insert(id) {
                id = free.next().unwrap();
            }
            out += &format!("{SHAPE}{id}\"{rest}");
        }
        put(parts, &name, &out);
    }
}

impl Engine {
    pub fn new(forgets: &[&str]) -> Engine {
        Engine {
            turns: forgets.iter().map(|f| (f.to_string(), String::new())).collect(),
            drops: Vec::new(),
            cuts: Vec::new(),
            adds: Vec::new(),
            unlike: false,
        }
    }

    pub fn turning(mut self, from: &str, to: &str) -> Engine {
        self.turns.push((from.to_string(), to.to_string()));
        self
    }

    pub fn cutting(mut self, from: &str, to: &str) -> Engine {
        self.cuts.push((from.to_string(), to.to_string()));
        self
    }

    pub fn adding(mut self, main: &str, kind: &str, text: &str) -> Engine {
        self.adds
            .push((main.to_string(), kind.to_string(), text.to_string()));
        self
    }

    pub fn telling_shapes_apart(mut self) -> Engine {
        self.unlike = true;
        self
    }

    pub fn dropping(mut self, part: &str) -> Engine {
        self.drops.push(part.to_string());
        self
    }

    fn reread(&self, text: &str) -> String {
        let turned = self.turns.iter();
        let turned = turned.fold(text.to_string(), |t, (from, to)| t.replace(from, to));
        self.cuts.iter().fold(turned, |t, (from, to)| cut(t, from, to))
    }

    fn add(&self, parts: &mut Parts) {
        for (main, kind, text) in &self.adds {
            let (folder, file) = main.split_once('/').unwrap();
            let links = format!("{folder}/_rels/{file}.rels");
            if !parts.contains_key(&links) {
                put(parts, &links, &rels(&[]));
            }
            if !text_of(parts, &links).contains(&format!("/{kind}\"")) {
                let link =
                    format!("<Relationship Id=\"e{kind}\" Type=\"{R}/{kind}\" Target=\"{kind}.xml\"/>");
                swap(
                    parts,
                    &links,
                    "</Relationships>",
                    &format!("{link}</Relationships>"),
                );
                put(parts, &format!("{folder}/{kind}.xml"), text);
            }
        }
    }

    pub fn resave(&self, parts: &Parts) -> Parts {
        let mut out = self.kept(parts);
        self.add(&mut out);
        if self.unlike {
            tell_shapes_apart(&mut out);
        }
        out
    }

    fn kept(&self, parts: &Parts) -> Parts {
        let kept = parts.iter().filter(|(name, _)| !self.drops.contains(name));
        kept.map(|(name, bytes)| {
            let new = match std::str::from_utf8(bytes) {
                Ok(text) => self.reread(text).into_bytes(),
                Err(_) => bytes.clone(),
            };
            (name.clone(), new)
        })
        .collect()
    }

    pub fn save(&self, original: &Parts, edit: impl Fn(&mut Parts)) -> Saved {
        let mut edited = self.resave(original);
        edit(&mut edited);
        let reopen = |bytes: &[u8]| Some(zip(&self.resave(&unzip(bytes))));
        keep::save(&zip(original), zip(&edited), usize::MAX, &reopen)
    }
}

pub fn text_of<'p>(parts: &'p Parts, name: &str) -> &'p str {
    std::str::from_utf8(&parts[name]).unwrap()
}

pub fn swap(parts: &mut Parts, name: &str, from: &str, to: &str) {
    let text = text_of(parts, name);
    assert!(text.contains(from), "{from} is not in {text}");
    let new = text.replacen(from, to, 1).into_bytes();
    parts.insert(name.to_string(), new);
}

pub fn put(parts: &mut Parts, name: &str, text: &str) {
    parts.insert(name.to_string(), text.as_bytes().to_vec());
}

pub fn assert_saved(saved: &Saved, how: How, wanted: &Parts) {
    let got = unzip(&saved.bytes);
    for (name, text) in wanted {
        let own = got.get(name).map(|t| String::from_utf8_lossy(t).into_owned());
        assert_eq!(own.as_deref(), Some(&*String::from_utf8_lossy(text)), "{name}");
    }
    let names = |p: &Parts| p.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&got), names(wanted));
    assert_eq!(saved.how, how);
}

pub fn weaves(engine: &Engine, original: &Parts, edit: impl Fn(&mut Parts), wish: impl Fn(&mut Parts)) {
    let saved = engine.save(original, edit);
    let mut wanted = original.clone();
    wish(&mut wanted);
    assert_saved(&saved, How::Woven, &wanted);
    assert_eq!(saved.lost, vec![]);
}

pub fn body(engine: &Engine, original: &str, edit: (&str, &str), wish: (&str, &str)) {
    const MAIN: &str = "word/document.xml";
    let change = |parts: &mut Parts| swap(parts, MAIN, edit.0, edit.1);
    weaves(engine, &word(original), change, |parts| {
        swap(parts, MAIN, wish.0, wish.1)
    });
}

pub fn lost(saved: &Saved) -> Vec<(Kind, usize)> {
    saved.lost.iter().map(|l| (l.kind, l.count)).collect()
}
