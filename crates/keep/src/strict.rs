// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::package::{Changes, Package};
use crate::Error;

const STRICT: &str = "http://purl.oclc.org/ooxml/";
const USUAL: &str = "http://schemas.openxmlformats.org/";
const THUMBNAIL: &str = "relationships/metadata/thumbnail";
const RENAMED: &[(&str, &str)] = &[
    ("extendedProperties", "extended-properties"),
    ("customProperties", "custom-properties"),
];

fn usual(path: &str) -> String {
    if path.ends_with(THUMBNAIL) {
        return format!("{USUAL}package/2006/{THUMBNAIL}");
    }
    let (family, rest) = path.split_once('/').unwrap_or((path, ""));
    let renamed = RENAMED
        .iter()
        .find_map(|(old, new)| Some(format!("{}{new}", rest.strip_suffix(old)?)));
    format!(
        "{USUAL}{family}/2006/{}",
        renamed.unwrap_or_else(|| rest.to_string())
    )
}

fn loosened(text: &str) -> String {
    let mut pieces = text.split(STRICT);
    let mut out = pieces.next().unwrap_or("").replace(" conformance=\"strict\"", "");
    for piece in pieces {
        let end = piece.find(['"', '\'', '<', ' ']).unwrap_or(piece.len());
        out.push_str(&usual(&piece[..end]));
        out.push_str(&piece[end..].replace(" conformance=\"strict\"", ""));
    }
    out
}

pub fn is_strict(package: &Package) -> bool {
    package.rels("").iter().any(|r| r.kind.starts_with(STRICT))
}

pub fn loosen(bytes: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    let package = Package::open(bytes, usize::MAX)?;
    if !is_strict(&package) {
        return Ok(None);
    }
    let mut changes = Changes::default();
    for part in package
        .names()
        .filter(|p| p.ends_with(".xml") || p.ends_with(".rels"))
    {
        let bytes = package.read(part)?;
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        if text.contains(STRICT) {
            changes.parts.insert(part.clone(), loosened(text).into_bytes());
        }
    }
    package.rewrite(changes).map(Some)
}
