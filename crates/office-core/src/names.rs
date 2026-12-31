// SPDX-License-Identifier: LGPL-2.1-or-later
use std::path::{Path, PathBuf};

const LONGEST: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    Unusable,
    TooLong,
    Taken,
}

impl NameProblem {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Unusable => "unusable",
            Self::TooLong => "too-long",
            Self::Taken => "taken",
        }
    }
}

#[must_use]
pub fn file_name(typed: &str, extension: &str) -> String {
    let typed = typed.trim();
    let has_it = typed
        .rsplit_once('.')
        .is_some_and(|(stem, end)| !stem.is_empty() && end.eq_ignore_ascii_case(extension));
    if has_it {
        typed.to_owned()
    } else {
        format!("{typed}.{extension}")
    }
}

pub fn new_place(
    folder: &Path,
    typed: &str,
    extension: &str,
    has_draft: impl Fn(&Path) -> bool,
) -> Result<PathBuf, NameProblem> {
    let trimmed = typed.trim();
    if trimmed.is_empty() {
        return Err(NameProblem::Empty);
    }
    if trimmed.starts_with('.') || trimmed.contains(|letter: char| letter == '/' || letter.is_control()) {
        return Err(NameProblem::Unusable);
    }
    let name = file_name(typed, extension);
    if name.len() > LONGEST {
        return Err(NameProblem::TooLong);
    }
    let path = folder.join(name);
    if path.symlink_metadata().is_ok() || has_draft(&path) {
        return Err(NameProblem::Taken);
    }
    Ok(path)
}

pub fn free_name(folder: &Path, wanted: &str, extension: &str, has_draft: impl Fn(&Path) -> bool) -> String {
    let numbers = (2..1000).map(|number| format!(" {number}"));
    std::iter::once(String::new())
        .chain(numbers)
        .map(|end| fitted(wanted, &end, extension))
        .find(|name| new_place(folder, name, extension, &has_draft) != Err(NameProblem::Taken))
        .unwrap_or_default()
}

fn fitted(wanted: &str, end: &str, extension: &str) -> String {
    let room = LONGEST.saturating_sub(format!("{end}.{extension}").len());
    let (kept, _) = wanted.split_at(wanted.floor_char_boundary(room));
    format!("{}{end}", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gets_its_ending_once() {
        for (typed, name) in [
            ("Minutes", "Minutes.docx"),
            (" Minutes ", "Minutes.docx"),
            ("Minutes.docx", "Minutes.docx"),
            ("Minutes.DOCX", "Minutes.DOCX"),
            ("Minutes 14.1", "Minutes 14.1.docx"),
            ("docx", "docx.docx"),
            (".docx", ".docx.docx"),
        ] {
            assert_eq!(file_name(typed, "docx"), name, "{typed:?}");
        }
    }

    #[test]
    fn a_name_is_refused_for_what_is_wrong_with_it() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("Budget.xlsx"), "").unwrap();
        std::os::unix::fs::symlink("nowhere", folder.path().join("Gone.xlsx")).unwrap();
        let problem = |typed: &str| {
            new_place(folder.path(), typed, "xlsx", |_| false)
                .err()
                .map(NameProblem::name)
        };
        assert_eq!(problem(""), Some("empty"));
        assert_eq!(problem("  "), Some("empty"));
        for typed in ["a/b", "/", ".", "..", ".hidden", "two\nlines"] {
            assert_eq!(problem(typed), Some("unusable"), "{typed:?}");
        }
        assert_eq!(problem("Budget"), Some("taken"));
        assert_eq!(problem(" Budget.xlsx"), Some("taken"));
        assert_eq!(problem("Gone"), Some("taken"));
        assert_eq!(problem(&"é".repeat(125)), None);
        assert_eq!(problem(&"é".repeat(126)), Some("too-long"));
    }

    #[test]
    fn a_good_name_lies_in_the_folder() {
        let folder = Path::new("/nowhere/at/all");
        assert_eq!(
            new_place(folder, "Was ist das?", "pptx", |_| false),
            Ok(folder.join("Was ist das?.pptx"))
        );
    }

    #[test]
    fn a_suggested_name_is_one_that_is_free() {
        let folder = tempfile::tempdir().unwrap();
        let free = |extension: &str| free_name(folder.path(), "New", extension, |_| false);
        assert_eq!(free("docx"), "New");
        std::fs::write(folder.path().join("New.docx"), "").unwrap();
        assert_eq!(free("docx"), "New 2");
        std::fs::write(folder.path().join("New 2.docx"), "").unwrap();
        assert_eq!(free("docx"), "New 3");
        assert_eq!(free("xlsx"), "New");
    }

    #[test]
    fn a_name_with_a_draft_is_in_use_even_without_a_file() {
        let folder = Path::new("/nowhere/at/all");
        let has_draft = |path: &Path| path == folder.join("New.docx");
        assert_eq!(
            new_place(folder, "New", "docx", has_draft),
            Err(NameProblem::Taken)
        );
        assert_eq!(free_name(folder, "New", "docx", has_draft), "New 2");
    }

    #[test]
    fn a_suggested_name_is_never_too_long() {
        let folder = tempfile::tempdir().unwrap();
        let wanted = "é".repeat(200);
        let suggest = || free_name(folder.path(), &wanted, "docx", |_| false);
        assert_eq!(suggest(), "é".repeat(125));
        let place = new_place(folder.path(), &suggest(), "docx", |_| false).unwrap();
        std::fs::write(place, "").unwrap();
        assert_eq!(suggest(), format!("{} 2", "é".repeat(124)));
        assert_eq!(fitted(&format!("{} bc", "a".repeat(249)), "", "docx").len(), 249);
    }
}
