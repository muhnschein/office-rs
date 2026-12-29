// SPDX-License-Identifier: LGPL-2.1-or-later
const COLUMNS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub expected: String,
}

pub fn read(text: &str) -> Result<Vec<Entry>, String> {
    let entries: Vec<Entry> = text.lines().enumerate().map(entry).collect::<Result<_, _>>()?;
    if entries.is_empty() {
        return Err("the manifest names no file".to_owned());
    }
    Ok(entries)
}

fn entry((at, line): (usize, &str)) -> Result<Entry, String> {
    let columns: Vec<&str> = line.split('\t').collect();
    match columns[..] {
        [name, expected, ..] if columns.len() == COLUMNS && !name.contains('/') => Ok(Entry {
            name: name.to_owned(),
            expected: expected.to_owned(),
        }),
        _ => Err(format!(
            "manifest line {}: want {COLUMNS} columns and a plain file name",
            at + 1
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_gives_name_and_expectation() {
        let entries =
            read("a.docx\tshown\tsum\tMIT\turl\ttext\nb.xlsx\tlocked\tsum\tMIT\turl\ttext\n").unwrap();
        let found: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.expected.as_str()))
            .collect();
        assert_eq!(found, [("a.docx", "shown"), ("b.xlsx", "locked")]);
    }

    #[test]
    fn a_line_it_cannot_read_is_named() {
        let good = "a.docx\tshown\tsum\tMIT\turl\ttext\n";
        for bad in ["b.docx\tshown", "", "../b.docx\tshown\tsum\tMIT\turl\ttext"] {
            let error = read(&format!("{good}{bad}\n")).unwrap_err();
            assert!(error.contains("line 2"), "{bad:?}: {error}");
        }
    }

    #[test]
    fn an_empty_manifest_is_an_error() {
        assert!(read("").is_err());
    }
}
