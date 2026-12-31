// SPDX-License-Identifier: LGPL-2.1-or-later
#![no_main]
use std::hint::black_box;
use std::io::{Cursor, Write};

use keep::How;
use libfuzzer_sys::fuzz_target;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const TYPES: &[u8] = b"<Types><Default Extension=\"rels\" ContentType=\"r\"/>\
<Default Extension=\"xml\" ContentType=\"x\"/>\
<Override PartName=\"/xl/chart.xml\" ContentType=\"chart\"/></Types>";
const KINDS: [(&str, &str, &str); 3] = [
    ("word", "document", "styles"),
    ("xl", "workbook", "worksheet"),
    ("ppt", "presentation", "slide"),
];

fn package<'d>(kind: u8, mut next: impl FnMut() -> &'d [u8]) -> Option<Vec<u8>> {
    let (folder, main_name, second) = KINDS.iter().cycle().nth(usize::from(kind))?;
    let link = |id: u8, kind: &str, target: &str| {
        format!("<Relationship Id=\"rId{id}\" Type=\"o/{kind}\" Target=\"{target}\"/>")
    };
    let root = link(1, "officeDocument", &format!("{folder}/{main_name}.xml"));
    let links = [
        link(1, second, "second.xml"),
        link(2, "styles", "styles.xml"),
        link(3, "sharedStrings", "strings.xml"),
        link(4, "chart", "chart.xml"),
    ];
    let list = |links: &str, more: &[u8]| {
        let head = format!("<Relationships xmlns=\"r\">{links}").into_bytes();
        [&head, more, b"</Relationships>"].concat()
    };
    let main = next();
    let parts = [
        ("[Content_Types].xml".to_owned(), TYPES.to_vec()),
        ("_rels/.rels".to_owned(), list(&root, b"")),
        (format!("{folder}/{main_name}.xml"), main.to_vec()),
        (format!("{folder}/second.xml"), next().to_vec()),
        (format!("{folder}/styles.xml"), next().to_vec()),
        (format!("{folder}/strings.xml"), next().to_vec()),
        (format!("{folder}/chart.xml"), next().to_vec()),
        (
            format!("{folder}/_rels/{main_name}.xml.rels"),
            list(&links.concat(), next()),
        ),
    ];
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts.iter().filter(|(_, bytes)| !bytes.is_empty()) {
        out.start_file(name.as_str(), stored).ok()?;
        out.write_all(bytes).ok()?;
    }
    Some(out.finish().ok()?.into_inner())
}

fuzz_target!(|data: &[u8]| {
    black_box(keep::transitional(data));
    black_box(keep::save(data, data.to_vec(), usize::MAX, &|bytes| {
        Some(bytes.to_vec())
    }));
    let Some((kind, rest)) = data.split_first() else {
        return;
    };
    let mut pieces = rest.split(|byte| *byte == 0);
    let mut next = || pieces.next().unwrap_or_default();
    let mut one = || package(*kind, &mut next);
    let (Some(original), Some(baseline), Some(edited)) = (one(), one(), one()) else {
        return;
    };
    let reopen = |bytes: &[u8]| {
        Some(if bytes == original {
            baseline.clone()
        } else {
            bytes.to_vec()
        })
    };
    let saved = keep::save(&original, edited, usize::MAX, &reopen);
    if saved.how == How::Untouched {
        assert_eq!(saved.bytes, original);
        assert!(saved.lost.is_empty());
    }
});
