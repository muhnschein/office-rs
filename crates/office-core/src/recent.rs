// SPDX-License-Identifier: LGPL-2.1-or-later
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const MOST_FILES: usize = 50;
const FOLDER: &str = "io.github.muhnschein/kirjo";
const FILE: &str = "recent.json";
const CARDS: &str = "/run/media";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub page: usize,
    pub x: f64,
    pub y: f64,
    pub paragraph: Vec<u32>,
    pub letter: usize,
    pub name: String,
    pub pages: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RecentFile {
    pub path: String,
    #[serde(default)]
    pub seen: u64,
    #[serde(default)]
    pub spot: Spot,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presence {
    #[default]
    Here,
    Gone,
    CardOut,
}

impl Presence {
    pub fn of(path: &Path) -> Presence {
        match fs::metadata(path) {
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Presence::of_missing(path, Path::new(CARDS))
            }
            _ => Presence::Here,
        }
    }

    fn of_missing(path: &Path, cards: &Path) -> Presence {
        let Ok(inside) = path.strip_prefix(cards) else {
            return Presence::Gone;
        };
        let card: PathBuf = inside.components().take(2).collect();
        if cards.join(card).is_dir() {
            Presence::Gone
        } else {
            Presence::CardOut
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Presence::Here => "here",
            Presence::Gone => "gone",
            Presence::CardOut => "card-out",
        }
    }
}

pub fn data_folder(data_home: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    data_home
        .filter(|folder| folder.is_absolute())
        .or_else(|| home.map(|home| home.join(".local/share")))
        .map(|folder| folder.join(FOLDER))
}

#[derive(Debug, Default)]
pub struct RecentFiles {
    folder: Option<PathBuf>,
    files: Vec<RecentFile>,
}

impl RecentFiles {
    pub fn load(folder: Option<PathBuf>) -> RecentFiles {
        let bytes = folder.as_ref().map(|folder| fs::read(folder.join(FILE)));
        match bytes {
            Some(Ok(bytes)) => RecentFiles {
                folder,
                files: parse(&bytes),
            },
            Some(Err(error)) if error.kind() != ErrorKind::NotFound => RecentFiles::default(),
            _ => RecentFiles {
                folder,
                files: Vec::new(),
            },
        }
    }

    pub fn files(&self) -> &[RecentFile] {
        &self.files
    }

    pub fn find(&self, path: &str) -> Option<&RecentFile> {
        self.files.iter().find(|file| file.path == path)
    }

    pub fn remember(&mut self, file: RecentFile) {
        self.files.retain(|other| other.path != file.path);
        self.files.insert(0, file);
        self.files.truncate(MOST_FILES);
        self.save();
    }

    pub fn forget(&mut self, path: &str) -> Option<usize> {
        let at = self.files.iter().position(|file| file.path == path)?;
        self.files.remove(at);
        self.save();
        Some(at)
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.save();
    }

    fn save(&self) {
        if let Some(folder) = &self.folder {
            let written = write(folder, &to_json(&self.files));
            if written.is_err() {
                eprintln!("recent files could not be saved");
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difference {
    Updated,
    Removed(usize),
    Other,
}

impl Difference {
    pub fn between(old: &[RecentFile], new: &[RecentFile]) -> Difference {
        let same = |a: &[RecentFile], b: &[RecentFile]| {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.path == b.path)
        };
        if same(old, new) {
            return Difference::Updated;
        }
        let at = old.iter().zip(new).take_while(|(a, b)| a.path == b.path).count();
        let rest = old.get(at + 1..).unwrap_or_default();
        if same(rest, &new[at..]) {
            Difference::Removed(at)
        } else {
            Difference::Other
        }
    }
}

fn write(folder: &Path, text: &str) -> std::io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    let new = folder.join("recent.json.new");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&new)?;
    file.write_all(text.as_bytes())?;
    fs::rename(new, folder.join(FILE))
}

pub fn parse(bytes: &[u8]) -> Vec<RecentFile> {
    let list: Vec<Value> = serde_json::from_slice(bytes).unwrap_or_default();
    let mut files: Vec<RecentFile> = Vec::new();
    for file in list
        .into_iter()
        .filter_map(|file| serde_json::from_value::<RecentFile>(file).ok())
    {
        if files.len() < MOST_FILES && !files.iter().any(|other| other.path == file.path) {
            files.push(file);
        }
    }
    files
}

pub fn to_json(files: &[RecentFile]) -> String {
    serde_json::to_string(files).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn file(path: &str, seen: u64) -> RecentFile {
        RecentFile {
            path: path.to_owned(),
            seen,
            spot: Spot::default(),
        }
    }

    fn paths(files: &[RecentFile]) -> Vec<&str> {
        files.iter().map(|file| file.path.as_str()).collect()
    }

    #[test]
    fn the_list_and_the_place_survive_a_restart() {
        let home = tempfile::tempdir().unwrap();
        let folder = data_folder(None, Some(home.path().to_owned()));
        let mut recent = RecentFiles::load(folder.clone());
        assert_eq!(recent.files(), []);
        let spot = Spot {
            page: 2,
            x: 1.5,
            y: -7.25,
            paragraph: vec![4, 0, 1],
            letter: 9,
            name: "Why \"now\"\n".to_owned(),
            pages: 5,
        };
        recent.remember(file("/a.docx", 1));
        recent.remember(RecentFile {
            spot: spot.clone(),
            ..file("/b c.xlsx", 2)
        });
        let again = RecentFiles::load(folder);
        assert_eq!(again.files(), recent.files());
        assert_eq!(again.find("/b c.xlsx").unwrap().spot, spot);
        assert_eq!(again.find("/c.docx"), None);
    }

    #[test]
    fn a_file_seen_again_moves_to_the_front_and_the_oldest_leave() {
        let mut recent = RecentFiles::default();
        for name in ["/a", "/b", "/a"] {
            recent.remember(file(name, 1));
        }
        assert_eq!(paths(recent.files()), ["/a", "/b"]);
        for number in 0..MOST_FILES {
            recent.remember(file(&format!("/{number}"), 1));
        }
        assert_eq!(recent.files().len(), MOST_FILES);
        assert_eq!(recent.files()[0].path, format!("/{}", MOST_FILES - 1));
        assert_eq!(recent.files()[MOST_FILES - 1].path, "/0");
    }

    #[test]
    fn forgotten_files_leave_the_disk_too() {
        let folder = tempfile::tempdir().unwrap();
        let on_disk = || std::fs::read_to_string(folder.path().join(FILE)).unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        for name in ["/a", "/b", "/c"] {
            recent.remember(file(name, 1));
        }
        assert_eq!(recent.forget("/b"), Some(1));
        assert_eq!(recent.forget("/b"), None);
        assert_eq!(paths(recent.files()), ["/c", "/a"]);
        assert!(!on_disk().contains("/b"));
        recent.clear();
        assert_eq!(recent.files(), []);
        assert_eq!(on_disk(), "[]");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn only_the_user_can_read_the_list() {
        let home = tempfile::tempdir().unwrap();
        let folder = data_folder(None, Some(home.path().to_owned())).unwrap();
        RecentFiles::load(Some(folder.clone())).remember(file("/a", 1));
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(&folder.join(FILE)), 0o600);
    }

    #[test]
    fn a_list_that_can_not_be_saved_still_works() {
        let folder = tempfile::tempdir().unwrap();
        let taken = folder.path().join("taken");
        std::fs::write(&taken, "").unwrap();
        let mut recent = RecentFiles::load(Some(taken));
        recent.remember(file("/a", 1));
        assert_eq!(paths(recent.files()), ["/a"]);
    }

    #[test]
    fn a_list_that_can_not_be_read_is_not_overwritten() {
        let folder = tempfile::tempdir().unwrap();
        let list = folder.path().join(FILE);
        std::fs::create_dir(&list).unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert_eq!(paths(recent.files()), ["/a"]);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_entry_costs_only_itself() {
        let text = br#"[{"path":"/a"},{"seen":3},{"path":"/b","spot":{"y":null}},7,
            {"path":"/c","seen":3,"later":true,"spot":{"y":2.5,"later":1}},{"path":"/a","seen":9}]"#;
        let files = parse(text);
        assert_eq!(paths(&files), ["/a", "/c"]);
        assert_eq!((files[0].seen, files[1].seen, files[1].spot.y), (0, 3, 2.5));
        for text in [&b""[..], b"[", b"{}", b"\xff"] {
            assert_eq!(parse(text), []);
        }
        let many: Vec<RecentFile> = (0..=MOST_FILES).map(|n| file(&n.to_string(), 1)).collect();
        assert_eq!(parse(to_json(&many).as_bytes()), many[..MOST_FILES]);
    }

    #[test]
    fn the_list_lies_in_the_apps_own_data_folder() {
        let some = |path: &str| Some(PathBuf::from(path));
        let default = some("/home/u/.local/share/io.github.muhnschein/kirjo");
        assert_eq!(data_folder(None, some("/home/u")), default);
        assert_eq!(data_folder(some("data"), some("/home/u")), default);
        assert_eq!(
            data_folder(some("/data"), some("/home/u")),
            some("/data/io.github.muhnschein/kirjo")
        );
        assert_eq!(data_folder(None, None), None);
    }

    #[test]
    fn the_data_folder_is_the_one_the_sandbox_opens() {
        let desktop = include_str!("../../../harbour-kirjo.desktop");
        let value = |key: &str| desktop.lines().find_map(|line| line.strip_prefix(key)).unwrap();
        let folder = format!("{}/{}", value("OrganizationName="), value("ApplicationName="));
        assert_eq!(folder, FOLDER);
    }

    #[test]
    fn a_missing_file_is_told_from_a_missing_card() {
        let cards = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(cards.path().join("user/in")).unwrap();
        let missing = |path: &str| Presence::of_missing(&cards.path().join(path), cards.path());
        assert_eq!(missing("user/in/a.docx"), Presence::Gone);
        assert_eq!(missing("user/in/deep/a.docx"), Presence::Gone);
        assert_eq!(missing("user/out/a.docx"), Presence::CardOut);
        assert_eq!(missing("user/out/deep/a.docx"), Presence::CardOut);
        let elsewhere = Presence::of_missing(Path::new("/home/a.docx"), cards.path());
        assert_eq!(elsewhere, Presence::Gone);
    }

    #[test]
    fn a_file_is_looked_for_on_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.docx");
        assert_eq!(Presence::of(&path), Presence::Gone);
        std::fs::write(&path, "").unwrap();
        assert_eq!(Presence::of(&path), Presence::Here);
        assert_eq!(Presence::of(&path.join("b.docx")), Presence::Gone);
        let card = Path::new("/run/media/nobody/no-such-card/a.docx");
        assert_eq!(Presence::of(card), Presence::CardOut);
    }

    #[test]
    fn one_removed_file_is_told_from_a_new_order() {
        let list = |names: &str| -> Vec<RecentFile> {
            names.chars().map(|name| file(&name.to_string(), 1)).collect()
        };
        for (old, new, wanted) in [
            ("abc", "abc", Difference::Updated),
            ("", "", Difference::Updated),
            ("abc", "bc", Difference::Removed(0)),
            ("abc", "ac", Difference::Removed(1)),
            ("abc", "ab", Difference::Removed(2)),
            ("a", "", Difference::Removed(0)),
            ("abc", "c", Difference::Other),
            ("abc", "cab", Difference::Other),
            ("abc", "cb", Difference::Other),
            ("ab", "abc", Difference::Other),
            ("", "a", Difference::Other),
        ] {
            let found = Difference::between(&list(old), &list(new));
            assert_eq!(found, wanted, "{old} {new}");
        }
    }

    #[test]
    fn a_file_that_can_not_be_looked_at_is_not_called_missing() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("circle.docx");
        std::os::unix::fs::symlink(&path, &path).unwrap();
        assert_eq!(Presence::of(&path), Presence::Here);
    }

    #[test]
    fn names_shown_to_qml_stay_the_same() {
        let names = [Presence::Here, Presence::Gone, Presence::CardOut].map(Presence::name);
        assert_eq!(names, ["here", "gone", "card-out"]);
    }
}
