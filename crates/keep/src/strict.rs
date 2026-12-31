// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::package::{extension, Changes, Package};
use crate::Error;

const STRICT: &str = "http://purl.oclc.org/ooxml/";
const USUAL: &str = "http://schemas.openxmlformats.org/";
const THUMBNAIL: &str = "relationships/metadata/thumbnail";
const MOST: usize = 134_217_728;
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
        renamed.unwrap_or_else(|| rest.to_owned())
    )
}

fn loosened(text: &str) -> String {
    let mut pieces = text.split(STRICT);
    let mut out = pieces.next().unwrap_or("").replace(" conformance=\"strict\"", "");
    for piece in pieces {
        let end = piece.find(['"', '\'', '<', ' ']);
        let (path, rest) = end.map_or((piece, ""), |end| piece.split_at(end));
        out.push_str(&usual(path));
        out.push_str(&rest.replace(" conformance=\"strict\"", ""));
    }
    out
}

pub fn is_strict(package: &Package) -> bool {
    package.rels("").iter().any(|r| r.kind.starts_with(STRICT))
}

pub fn loosen(bytes: &[u8]) -> Result<Option<Vec<u8>>, Error> {
    loosen_within(bytes, MOST)
}

fn loosen_within(bytes: &[u8], most: usize) -> Result<Option<Vec<u8>>, Error> {
    let package = Package::open(bytes, most)?;
    if !is_strict(&package) {
        return Ok(None);
    }
    let mut changes = Changes::default();
    let texts = || {
        let all = package.names();
        all.filter(|p| matches!(extension(p), "xml" | "rels"))
    };
    let sizes = texts().filter_map(|part| package.print(part));
    if sizes.fold(0, |all: u64, (_, size)| all.saturating_add(size)) > most as u64 {
        return Err(Error::TooLarge);
    }
    for part in texts() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::tests::zipped;

    #[test]
    fn a_strict_file_is_rewritten_only_within_the_limit() {
        let kind = format!("{STRICT}officeDocument/relationships/officeDocument");
        let links = format!(
            "<Relationships><Relationship Id=\"a\" Type=\"{kind}\" Target=\"a.xml\"/></Relationships>"
        );
        let (types, body) = ("<Types/>", " ".repeat(500) + "<a/>");
        let bytes = zipped(&[
            ("[Content_Types].xml", types),
            ("_rels/.rels", &links),
            ("a.xml", &body),
            ("picture.png", &body),
        ]);
        let size = types.len() + links.len() + body.len();
        assert!(matches!(loosen_within(&bytes, size), Ok(Some(_))));
        assert_eq!(loosen_within(&bytes, size - 1), Err(Error::TooLarge));
    }
}
