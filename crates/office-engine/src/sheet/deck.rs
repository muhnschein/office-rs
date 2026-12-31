// SPDX-License-Identifier: LGPL-2.1-or-later
use craft_opc::zip_entries;
use deckcraft_engine::cmd::file::open_checked;
use deckcraft_engine::model::Presentation;
use gridcraft_engine::model::DrawnObject;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Arc;

const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NAMESPACES: &str = concat!(
    r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
    r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" "#,
    r#"xmlns:xdr="http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing" "#,
    r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
    r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" "#,
    r#"xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" "#,
    r#"xmlns:a16="http://schemas.microsoft.com/office/drawing/2014/main" "#,
    r#"xmlns:asvg="http://schemas.microsoft.com/office/drawing/2016/SVG/main""#,
);
const TYPES: &str = concat!(
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
    r#"<Default Extension="xml" ContentType="application/xml"/></Types>"#,
);
const DEFAULT_TEXT: &str =
    r#"<p:defaultTextStyle><a:lvl1pPr><a:defRPr sz="1100"/></a:lvl1pPr></p:defaultTextStyle>"#;
const COLOURS: &str = concat!(
    r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" "#,
    r#"accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>"#,
);

type Part = (String, Vec<u8>);

fn tree(root: &str, shapes: &str, rest: &str) -> Vec<u8> {
    let tree = format!("<p:cSld><p:spTree>{shapes}</p:spTree></p:cSld>");
    format!("<p:{root} {NAMESPACES}>{tree}{rest}</p:{root}>").into_bytes()
}

fn links(part: &str, links: &[(&str, &str, &str)]) -> Part {
    let mut xml = String::from(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for (id, kind, target) in links {
        write!(
            xml,
            r#"<Relationship Id="{id}" Type="{RELATIONSHIPS}/{kind}" Target="/{target}"/>"#
        )
        .unwrap_or_default();
    }
    xml.push_str("</Relationships>");
    (part.to_owned(), xml.into_bytes())
}

struct Used<'a> {
    name: String,
    kind: &'static str,
    bytes: &'a Arc<Vec<u8>>,
}

impl Used<'_> {
    fn new<'a>(number: usize, name: &str, bytes: &'a Arc<Vec<u8>>) -> Used<'a> {
        let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
        let extension: String = extension
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(5)
            .collect();
        let kind = if extension == "xml" { "chart" } else { "image" };
        Used {
            name: format!("part{number}.{extension}"),
            kind,
            bytes,
        }
    }

    fn part(&self) -> Part {
        let stored = if self.kind == "chart" {
            self.bytes.to_vec()
        } else {
            b"-".to_vec()
        };
        (self.name.clone(), stored)
    }
}

pub fn deck_of(objects: &[&DrawnObject], theme: &[u8]) -> Option<Presentation> {
    let mut used: BTreeMap<&str, Used> = BTreeMap::new();
    let mut ids: BTreeMap<&str, &str> = BTreeMap::new();
    for (id, name, bytes) in objects.iter().flat_map(|object| &object.parts) {
        let number = used.len();
        used.entry(name).or_insert_with(|| Used::new(number, name, bytes));
        ids.insert(id, name);
    }
    let shown: Vec<(&str, &str, &str)> = ids
        .iter()
        .filter_map(|(id, name)| used.get(name).map(|used| (*id, used.kind, used.name.as_str())))
        .chain([("office-layout", "slideLayout", "layout.xml")])
        .collect();
    let shapes: String = objects.iter().map(|object| object.xml.as_ref()).collect();
    let lists = concat!(
        r#"<p:sldMasterIdLst><p:sldMasterId id="1" r:id="master"/></p:sldMasterIdLst>"#,
        r#"<p:sldIdLst><p:sldId id="256" r:id="slide"/></p:sldIdLst>"#,
    );
    let mut parts: Vec<Part> = vec![
        ("[Content_Types].xml".to_owned(), TYPES.into()),
        links("_rels/.rels", &[("deck", "officeDocument", "deck.xml")]),
        (
            "deck.xml".to_owned(),
            format!("<p:presentation {NAMESPACES}>{lists}{DEFAULT_TEXT}</p:presentation>").into(),
        ),
        links(
            "_rels/deck.xml.rels",
            &[
                ("master", "slideMaster", "master.xml"),
                ("slide", "slide", "slide.xml"),
            ],
        ),
        ("master.xml".to_owned(), tree("sldMaster", "", COLOURS)),
        links(
            "_rels/master.xml.rels",
            &[
                ("layout", "slideLayout", "layout.xml"),
                ("theme", "theme", "theme.xml"),
            ],
        ),
        ("layout.xml".to_owned(), tree("sldLayout", "", "")),
        links(
            "_rels/layout.xml.rels",
            &[("master", "slideMaster", "master.xml")],
        ),
        ("slide.xml".to_owned(), tree("sld", &shapes, "")),
        links("_rels/slide.xml.rels", &shown),
    ];
    if !theme.is_empty() {
        parts.push(("theme.xml".to_owned(), theme.to_vec()));
    }
    parts.extend(used.values().map(Used::part));
    let (mut deck, _) = open_checked("sheet.pptx", &zip_entries(&parts).ok()?).ok()?;
    for media in &mut deck.media {
        if let Some(used) = used.values().find(|used| used.name == media.name) {
            media.data = Arc::clone(used.bytes);
        }
    }
    Some(deck)
}
