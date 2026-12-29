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
const PICTURES: &str = "pictures";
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
    #[serde(default)]
    pub picture: u64,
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
            Some(Ok(bytes)) => {
                let files = parse(&bytes);
                let recent = RecentFiles { folder, files };
                recent.sweep();
                recent
            }
            Some(Err(error)) if error.kind() != ErrorKind::NotFound => RecentFiles::default(),
            _ => {
                let files = Vec::new();
                let recent = RecentFiles { folder, files };
                recent.sweep();
                recent
            }
        }
    }

    pub fn files(&self) -> &[RecentFile] {
        &self.files
    }

    pub fn find(&self, path: &str) -> Option<&RecentFile> {
        self.files.iter().find(|file| file.path == path)
    }

    pub fn remember(&mut self, mut file: RecentFile) {
        file.picture = self.find(&file.path).map_or(0, |old| old.picture);
        self.files.retain(|other| other.path != file.path);
        self.files.insert(0, file);
        self.files.truncate(MOST_FILES);
        self.save();
    }

    pub fn put_picture(&mut self, path: &str, number: u64, jpeg: &[u8]) -> bool {
        let pictures = self.pictures();
        let file = self.files.iter_mut().find(|file| file.path == path);
        let (Some(pictures), Some(file)) = (pictures, file) else {
            return false;
        };
        let written = write(&pictures, &picture_name(number), jpeg);
        if written.is_ok() {
            file.picture = number;
            self.save();
        }
        written.is_ok()
    }

    pub fn picture(&self, file: &RecentFile) -> Option<PathBuf> {
        let pictures = self.pictures().filter(|_| file.picture > 0)?;
        Some(pictures.join(picture_name(file.picture)))
    }

    fn pictures(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|folder| folder.join(PICTURES))
    }

    pub fn forget(&mut self, paths: &[String]) {
        self.files.retain(|file| !paths.contains(&file.path));
        self.save();
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.save();
    }

    fn save(&self) {
        let Some(folder) = &self.folder else {
            return;
        };
        let mut done = write(folder, FILE, to_json(&self.files).as_bytes());
        if done.is_err() && self.files.is_empty() {
            done = fs::remove_file(folder.join(FILE));
        }
        if done.is_ok() {
            self.sweep();
        } else {
            eprintln!("recent files could not be saved");
        }
    }

    fn sweep(&self) {
        let found = self.pictures().and_then(|pictures| fs::read_dir(pictures).ok());
        let kept: Vec<PathBuf> = self.files.iter().filter_map(|file| self.picture(file)).collect();
        for entry in found.into_iter().flatten().flatten() {
            if !kept.contains(&entry.path()) && fs::remove_file(entry.path()).is_err() {
                eprintln!("a picture of a recent file could not be removed");
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    Removed(Vec<usize>),
    Other,
}

impl Difference {
    pub fn between(old: &[RecentFile], new: &[RecentFile]) -> Difference {
        let mut left = new.iter().peekable();
        let mut removed = Vec::new();
        for (at, file) in old.iter().enumerate() {
            if left.next_if(|next| next.path == file.path).is_none() {
                removed.push(at);
            }
        }
        if left.next().is_some() {
            return Difference::Other;
        }
        Difference::Removed(removed)
    }
}

fn picture_name(number: u64) -> String {
    format!("{number}.jpg")
}

fn write(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
    let new = folder.join(format!("{name}.new"));
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&new)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| fs::rename(&new, folder.join(name)));
    if written.is_err() && fs::remove_file(new).is_err() {
        eprintln!("a half-written file could not be removed");
    }
    written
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
            ..RecentFile::default()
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
        recent.forget(&["/b".to_owned(), "/never".to_owned()]);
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
    fn a_list_that_can_not_be_read_is_left_alone_with_its_pictures() {
        let folder = tempfile::tempdir().unwrap();
        let list = folder.path().join(FILE);
        std::fs::create_dir(&list).unwrap();
        std::fs::create_dir(folder.path().join(PICTURES)).unwrap();
        std::fs::write(folder.path().join(PICTURES).join("5.jpg"), "picture").unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert_eq!(paths(recent.files()), ["/a"]);
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 2);
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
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
    fn removed_files_are_told_from_a_new_order() {
        let list = |names: &str| -> Vec<RecentFile> {
            names.chars().map(|name| file(&name.to_string(), 1)).collect()
        };
        for (old, new, wanted) in [
            ("abc", "abc", Some(vec![])),
            ("", "", Some(vec![])),
            ("abc", "bc", Some(vec![0])),
            ("abc", "ac", Some(vec![1])),
            ("abcde", "bd", Some(vec![0, 2, 4])),
            ("ab", "", Some(vec![0, 1])),
            ("abc", "cab", None),
            ("abc", "cb", None),
            ("ab", "abc", None),
            ("", "a", None),
        ] {
            let found = Difference::between(&list(old), &list(new));
            assert_eq!(
                found,
                wanted.map_or(Difference::Other, Difference::Removed),
                "{old} {new}"
            );
        }
    }

    fn on_disk(folder: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(folder.join(PICTURES)) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_picture_stays_with_its_file_and_only_the_user_can_read_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert_eq!(recent.picture(&recent.files()[0]), None);
        assert!(recent.put_picture("/a", 7, b"first"));
        assert!(recent.put_picture("/a", 8, b"second"));
        recent.remember(file("/b", 2));
        recent.remember(file("/a", 3));
        let again = RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!((again.files()[0].seen, again.files()[0].picture), (3, 8));
        let picture = again.picture(&again.files()[0]).unwrap();
        assert_eq!(std::fs::read(&picture).unwrap(), b"second");
        assert_eq!(on_disk(folder.path()), ["8.jpg"]);
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&picture), mode(picture.parent().unwrap())), (0o600, 0o700));
    }

    #[test]
    fn a_picture_leaves_the_disk_with_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        for number in 1..=4 {
            recent.remember(file(&format!("/{number}"), 1));
            assert!(recent.put_picture(&format!("/{number}"), number, b"picture"));
        }
        recent.forget(&["/2".to_owned(), "/3".to_owned()]);
        assert_eq!(on_disk(folder.path()), ["1.jpg", "4.jpg"]);
        assert!(!recent.put_picture("/2", 9, b"late"));
        for number in 0..MOST_FILES - 1 {
            recent.remember(file(&format!("/new/{number}"), 1));
        }
        assert_eq!(on_disk(folder.path()), ["4.jpg"]);
        recent.clear();
        assert_eq!(on_disk(folder.path()), [""; 0]);
        assert!(!recent.put_picture("/4", 10, b"late"));
        assert_eq!(on_disk(folder.path()), [""; 0]);
    }

    #[test]
    fn a_picture_nothing_names_is_swept_away_at_the_start() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert!(recent.put_picture("/a", 5, b"picture"));
        std::fs::write(folder.path().join(PICTURES).join("6.jpg.new"), "half").unwrap();
        RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
        std::fs::remove_file(folder.path().join(FILE)).unwrap();
        RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(on_disk(folder.path()), [""; 0]);
    }

    #[test]
    fn a_failed_write_leaves_nothing_behind_and_costs_no_picture() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert!(recent.put_picture("/a", 5, b"picture"));
        std::fs::create_dir(folder.path().join(PICTURES).join("6.jpg")).unwrap();
        assert!(!recent.put_picture("/a", 6, b"blocked"));
        assert_eq!(on_disk(folder.path()), ["5.jpg", "6.jpg"]);
        std::fs::remove_dir(folder.path().join(PICTURES).join("6.jpg")).unwrap();
        let blocker = folder.path().join("recent.json.new");
        std::fs::create_dir(&blocker).unwrap();
        assert!(recent.put_picture("/a", 7, b"newer"));
        assert_eq!(on_disk(folder.path()), ["5.jpg", "7.jpg"]);
        let again = RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(again.files()[0].picture, 5);
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
        recent.clear();
        assert!(!folder.path().join(FILE).exists());
        assert_eq!(on_disk(folder.path()), [""; 0]);
    }

    #[test]
    fn a_picture_without_a_folder_is_left_out() {
        let mut recent = RecentFiles::default();
        recent.remember(file("/a", 1));
        assert!(!recent.put_picture("/a", 5, b"picture"));
        assert_eq!(recent.files()[0].picture, 0);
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
