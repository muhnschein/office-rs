// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::drafts::{Draft, Drafts, Unsaved};
use crate::kind::DocumentKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, DirBuilder, Metadata, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const MOST_FILES: usize = 50;
const CUTS: usize = 200;
const FOLDER: &str = "io.github.muhnschein/alcedo";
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    bytes: u64,
    changed: u64,
}

impl Stamp {
    #[must_use]
    pub fn of(about: &Metadata) -> Self {
        let since = |time: SystemTime| time.duration_since(SystemTime::UNIX_EPOCH).ok();
        let changed = about.modified().ok().and_then(since).unwrap_or_default();
        Self {
            bytes: about.len(),
            changed: u64::try_from(changed.as_nanos()).unwrap_or(u64::MAX),
        }
    }

    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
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
    #[serde(default)]
    pub stamp: Option<Stamp>,
}

impl RecentFile {
    #[must_use]
    pub fn presence(&self, found: &Found) -> Presence {
        match (self.stamp, found.stamp) {
            (Some(then), Some(now)) if then != now => Presence::Changed,
            _ => found.presence,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presence {
    #[default]
    Here,
    Changed,
    Gone,
    CardOut,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Found {
    presence: Presence,
    stamp: Option<Stamp>,
}

impl Found {
    pub fn at(path: &Path) -> Self {
        let about = fs::metadata(path);
        let presence = match &about {
            Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                Presence::of_missing(path, Path::new(CARDS))
            }
            _ => Presence::Here,
        };
        let stamp = about.ok().as_ref().map(Stamp::of);
        Self { presence, stamp }
    }
}

impl Presence {
    #[must_use]
    pub fn of(path: &Path) -> Self {
        Found::at(path).presence
    }

    fn of_missing(path: &Path, cards: &Path) -> Self {
        let Ok(inside) = path.strip_prefix(cards) else {
            return Self::Gone;
        };
        let card: PathBuf = inside.components().take(2).collect();
        if cards.join(card).is_dir() {
            Self::Gone
        } else {
            Self::CardOut
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Changed => "changed",
            Self::Gone => "gone",
            Self::CardOut => "card-out",
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Folders {
    pub names: Vec<String>,
    pub on_card: bool,
}

impl Folders {
    #[must_use]
    pub fn of(file: &Path, home: Option<&Path>) -> Self {
        let folder = file.parent().unwrap_or(file);
        let from_home = home.and_then(|home| folder.strip_prefix(home).ok());
        let from_cards = folder.strip_prefix(CARDS).ok();
        let on_card = from_home.is_none() && from_cards.is_some();
        let shown = from_home.or(from_cards).unwrap_or(folder).iter();
        let names = shown
            .skip(if on_card { 2 } else { 0 })
            .filter(|name| *name != "/");
        Self {
            names: names.map(|name| name.to_string_lossy().into_owned()).collect(),
            on_card,
        }
    }
}

#[must_use]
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
    unreadable: bool,
    drafts: Drafts,
}

impl RecentFiles {
    pub fn load(folder: Option<PathBuf>) -> Self {
        let bytes = folder.as_ref().map(|folder| fs::read(folder.join(FILE)));
        let unreadable = matches!(&bytes, Some(Err(error)) if error.kind() != ErrorKind::NotFound);
        let (drafts, unsaved) = Drafts::load(folder.as_deref());
        let bytes = bytes.and_then(Result::ok).unwrap_or_default();
        let mut files = parse(&bytes, |path| drafts.has(path));
        add_missing(&mut files, unsaved);
        let recent = Self {
            folder,
            files,
            unreadable,
            drafts,
        };
        recent.sweep();
        recent
    }

    #[must_use]
    pub fn files(&self) -> &[RecentFile] {
        &self.files
    }

    #[must_use]
    pub fn find(&self, path: &str) -> Option<&RecentFile> {
        self.files.iter().find(|file| file.path == path)
    }

    pub fn remember(&mut self, mut file: RecentFile) {
        let old = self.find(&file.path).filter(|old| old.stamp == file.stamp);
        file.picture = old.map_or(0, |old| old.picture);
        self.files.retain(|other| other.path != file.path);
        self.files.insert(0, file);
        let mut place = 0..;
        let drafts = &self.drafts;
        self.files
            .retain(|file| place.next() < Some(MOST_FILES) || drafts.has(&file.path));
        self.save();
    }

    #[must_use]
    pub fn is_unsaved(&self, path: &str) -> bool {
        self.drafts.has(path)
    }

    pub fn draft_place(&mut self, path: &str) -> Option<Draft> {
        self.drafts.place(path)
    }

    pub fn note_draft(&mut self, path: &str, draft: &Draft) -> bool {
        self.drafts.note(path, draft)
    }

    pub fn renew(&mut self, path: &str, stamp: Option<Stamp>) {
        if let Some(file) = self.files.iter_mut().find(|file| file.path == path) {
            file.stamp = stamp;
            self.save();
        }
    }

    pub fn name_place(&mut self, path: &str, name: String) {
        if let Some(file) = self.files.iter_mut().find(|file| file.path == path) {
            file.spot.name = name;
            self.save();
        }
    }

    #[allow(clippy::print_stderr)]
    pub fn discard_draft(&mut self, path: &str) -> bool {
        let mut before = self.files.clone();
        if let Some(file) = self.files.iter_mut().find(|file| file.path == path) {
            file.picture = 0;
            if DocumentKind::of_file_name(path) != Some(DocumentKind::Sheet) {
                file.spot.name.clear();
            }
        }
        if !self.save() {
            self.files = before;
            return false;
        }
        if self.drafts.discard(path).is_err() {
            eprintln!("a draft could not be removed");
            if let Some(file) = before.iter_mut().find(|file| file.path == path) {
                file.picture = 0;
            }
            self.files = before;
            self.save();
            return false;
        }
        true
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

    #[must_use]
    pub fn picture(&self, file: &RecentFile) -> Option<PathBuf> {
        let pictures = self.pictures().filter(|_| file.picture > 0)?;
        Some(pictures.join(picture_name(file.picture)))
    }

    fn pictures(&self) -> Option<PathBuf> {
        let folder = self.folder.as_ref().filter(|_| !self.unreadable)?;
        Some(folder.join(PICTURES))
    }

    pub fn forget(&mut self, paths: &[String]) -> bool {
        self.keep_only(|file| !paths.contains(&file.path))
    }

    pub fn clear(&mut self) -> bool {
        let unreadable = std::mem::take(&mut self.unreadable);
        let done = self.keep_only(|_| false);
        self.unreadable = unreadable && !done;
        done
    }

    fn keep_only(&mut self, keep: impl Fn(&RecentFile) -> bool) -> bool {
        let all = self.files.clone();
        let drafts = &self.drafts;
        self.files.retain(|file| keep(file) || drafts.has(&file.path));
        let saved = self.save();
        if !saved {
            self.files = all;
        }
        saved
    }

    #[allow(clippy::print_stderr)]
    fn save(&self) -> bool {
        let Some(folder) = self.folder.as_ref().filter(|_| !self.unreadable) else {
            return true;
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
        done.is_ok()
    }

    #[allow(clippy::print_stderr)]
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
    #[must_use]
    pub fn between(old: &[RecentFile], new: &[RecentFile]) -> Self {
        let mut left = new.iter().peekable();
        let mut removed = Vec::new();
        for (at, file) in old.iter().enumerate() {
            if left.next_if(|next| next.path == file.path).is_none() {
                removed.push(at);
            }
        }
        if left.next().is_some() {
            return Self::Other;
        }
        Self::Removed(removed)
    }
}

fn picture_name(number: u64) -> String {
    format!("{number}.jpg")
}

#[allow(clippy::print_stderr)]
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

fn add_missing(files: &mut Vec<RecentFile>, unsaved: Vec<Unsaved>) {
    for draft in unsaved {
        if !files.iter().any(|file| file.path == draft.path) {
            files.push(RecentFile {
                path: draft.path,
                seen: draft.written.as_secs(),
                stamp: Some(draft.stamp),
                ..RecentFile::default()
            });
        }
    }
}

pub fn parse(bytes: &[u8], is_unsaved: impl Fn(&str) -> bool) -> Vec<RecentFile> {
    let mut files: Vec<RecentFile> = Vec::new();
    for file in entries(bytes)
        .into_iter()
        .filter_map(|file| serde_json::from_value::<RecentFile>(file).ok())
    {
        let fits = files.len() < MOST_FILES || is_unsaved(&file.path);
        if fits && !files.iter().any(|other| other.path == file.path) {
            files.push(file);
        }
    }
    files
}

fn entries(bytes: &[u8]) -> Vec<Value> {
    let places = bytes.iter().enumerate().rev();
    let ends = places.filter(|(_, byte)| **byte == b'}').map(|(at, _)| at);
    let cut = |end: usize| serde_json::from_slice(&[bytes.get(..=end)?, b"]"].concat()).ok();
    serde_json::from_slice(bytes)
        .ok()
        .or_else(|| ends.take(CUTS).find_map(cut))
        .unwrap_or_default()
}

#[must_use]
pub fn to_json(files: &[RecentFile]) -> String {
    serde_json::to_string(files).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drafts::{Losses, Source};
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
        let on_disk = || fs::read_to_string(folder.path().join(FILE)).unwrap();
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
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn only_the_user_can_read_the_list() {
        let home = tempfile::tempdir().unwrap();
        let folder = data_folder(None, Some(home.path().to_owned())).unwrap();
        RecentFiles::load(Some(folder.clone())).remember(file("/a", 1));
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder), 0o700);
        assert_eq!(mode(&folder.join(FILE)), 0o600);
    }

    #[test]
    fn a_list_that_can_not_be_saved_still_works() {
        let folder = tempfile::tempdir().unwrap();
        let taken = folder.path().join("taken");
        fs::write(&taken, "").unwrap();
        let mut recent = RecentFiles::load(Some(taken));
        recent.remember(file("/a", 1));
        assert_eq!(paths(recent.files()), ["/a"]);
    }

    #[test]
    fn a_list_that_can_not_be_read_is_left_alone_with_its_pictures() {
        let folder = tempfile::tempdir().unwrap();
        let list = folder.path().join(FILE);
        fs::create_dir(&list).unwrap();
        fs::create_dir(folder.path().join(PICTURES)).unwrap();
        fs::write(folder.path().join(PICTURES).join("5.jpg"), "picture").unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert_eq!(paths(recent.files()), ["/a"]);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
        assert!(!recent.clear());
        assert_eq!(paths(recent.files()), ["/a"]);
        assert!(!recent.put_picture("/a", 6, b"picture"));
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
        fs::remove_dir(&list).unwrap();
        assert!(recent.clear());
        assert_eq!(on_disk(folder.path()), [""; 0]);
        recent.remember(file("/b", 1));
        assert!(fs::read_to_string(&list).unwrap().contains("/b"));
    }

    #[test]
    fn a_list_cut_short_keeps_its_whole_entries() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        for number in 1..=3 {
            let name = format!("/{number} }}.docx");
            recent.remember(RecentFile {
                stamp: Some(Stamp::default()),
                ..file(&name, 1)
            });
            assert!(recent.put_picture(&name, number, b"picture"));
        }
        let text = to_json(recent.files());
        let list = folder.path().join(FILE);
        for (kept, last) in [
            (3, text.len() - 1),
            (2, text.len() - 2),
            (2, text.rfind("}.docx").unwrap() + 3),
        ] {
            fs::write(&list, &text.as_bytes()[..last]).unwrap();
            let again = RecentFiles::load(Some(folder.path().to_owned()));
            assert_eq!(again.files(), &recent.files()[..kept], "{last}");
            assert_eq!(on_disk(folder.path()).len(), kept, "{last}");
        }
    }

    #[test]
    fn a_removal_that_can_not_be_saved_is_taken_back() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert!(recent.put_picture("/a", 5, b"picture"));
        recent.remember(file("/b", 2));
        let blocker = folder.path().join("recent.json.new");
        fs::create_dir(&blocker).unwrap();
        assert!(!recent.forget(&["/a".to_owned()]));
        assert_eq!(paths(recent.files()), ["/b", "/a"]);
        let again = RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(again.files(), recent.files());
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
        fs::remove_dir(&blocker).unwrap();
        assert!(recent.forget(&["/a".to_owned()]));
        let again = RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(paths(again.files()), ["/b"]);
        assert_eq!(on_disk(folder.path()), [""; 0]);
    }

    #[test]
    fn a_file_replaced_since_it_was_opened_is_told_from_the_same_one() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.docx");
        fs::write(&path, "public").unwrap();
        let day = |days: u64| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(86400 * days);
        let touch = |days| {
            let file = OpenOptions::new().write(true).open(&path).unwrap();
            file.set_modified(day(days)).unwrap();
        };
        touch(9);
        let stamp = Some(Stamp::of(&fs::metadata(&path).unwrap()));
        let opened = RecentFile {
            stamp,
            ..file("/a.docx", 1)
        };
        assert_eq!(opened.presence(&Found::at(&path)), Presence::Here);
        touch(10);
        assert_eq!(opened.presence(&Found::at(&path)), Presence::Changed);
        assert_eq!(file("/a.docx", 1).presence(&Found::at(&path)), Presence::Here);
        fs::write(&path, "private").unwrap();
        touch(9);
        assert_eq!(opened.presence(&Found::at(&path)), Presence::Changed);
        fs::remove_file(&path).unwrap();
        assert_eq!(opened.presence(&Found::at(&path)), Presence::Gone);
    }

    #[test]
    fn a_picture_of_an_older_version_is_dropped_when_the_file_is_opened() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        let version = |bytes| RecentFile {
            stamp: Some(Stamp { bytes, changed: 1 }),
            ..file("/a", 1)
        };
        recent.remember(version(1));
        assert!(recent.put_picture("/a", 5, b"picture"));
        recent.remember(version(1));
        assert_eq!(recent.files()[0].picture, 5);
        recent.remember(version(2));
        assert_eq!(recent.files()[0].picture, 0);
        assert_eq!(on_disk(folder.path()), [""; 0]);
    }

    #[test]
    fn a_file_saved_from_the_app_keeps_its_picture() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert!(recent.put_picture("/a", 5, b"picture"));
        let stamp = Some(Stamp { bytes: 3, changed: 4 });
        recent.renew("/a", stamp);
        recent.renew("/b", None);
        assert_eq!(stamp.map(|stamp| stamp.bytes()), Some(3));
        let again = RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(paths(again.files()), ["/a"]);
        assert_eq!((again.files()[0].stamp, again.files()[0].picture), (stamp, 5));
    }

    #[test]
    fn a_damaged_entry_costs_only_itself() {
        let text = br#"[{"path":"/a"},{"seen":3},{"path":"/b","spot":{"y":null}},7,
            {"path":"/c","seen":3,"later":true,"spot":{"y":2.5,"later":1}},{"path":"/a","seen":9}]"#;
        let files = parse(text, |_| false);
        assert_eq!(paths(&files), ["/a", "/c"]);
        assert_eq!((files[0].seen, files[1].seen, files[1].spot.y), (0, 3, 2.5));
        for text in [&b""[..], b"[", b"{}", b"\xff"] {
            assert_eq!(parse(text, |_| false), []);
        }
        let many: Vec<RecentFile> = (0..=MOST_FILES).map(|n| file(&n.to_string(), 1)).collect();
        assert_eq!(parse(to_json(&many).as_bytes(), |_| false), many[..MOST_FILES]);
        let unsaved = many[MOST_FILES].path.clone();
        assert_eq!(parse(to_json(&many).as_bytes(), |path| path == unsaved), many);
    }

    #[test]
    fn the_list_lies_in_the_apps_own_data_folder() {
        let some = |path: &str| Some(PathBuf::from(path));
        let default = some("/home/u/.local/share/io.github.muhnschein/alcedo");
        assert_eq!(data_folder(None, some("/home/u")), default);
        assert_eq!(data_folder(some("data"), some("/home/u")), default);
        assert_eq!(
            data_folder(some("/data"), some("/home/u")),
            some("/data/io.github.muhnschein/alcedo")
        );
        assert_eq!(data_folder(None, None), None);
    }

    #[test]
    fn the_data_folder_is_the_one_the_sandbox_opens() {
        let desktop = include_str!("../../../harbour-alcedo.desktop");
        let value = |key: &str| desktop.lines().find_map(|line| line.strip_prefix(key)).unwrap();
        let folder = format!("{}/{}", value("OrganizationName="), value("ApplicationName="));
        assert_eq!(folder, FOLDER);
    }

    #[test]
    fn folders_are_told_from_home_or_from_the_card() {
        let home = Some(Path::new("/home/u"));
        let shown = |path: &str| {
            let folders = Folders::of(Path::new(path), home);
            (folders.on_card, folders.names.join("/"))
        };
        let told = |on_card: bool, names: &str| (on_card, names.to_owned());
        assert_eq!(shown("/home/u/a.docx"), told(false, ""));
        assert_eq!(
            shown("/home/u/Documents/Club/a.docx"),
            told(false, "Documents/Club")
        );
        assert_eq!(shown("/home/ulla/a.docx"), told(false, "home/ulla"));
        assert_eq!(shown("/run/media/u/1234-ABCD/a.docx"), told(true, ""));
        assert_eq!(shown("/run/media/u/1234-ABCD/Club/a.docx"), told(true, "Club"));
        assert_eq!(shown("/opt/files/a.docx"), told(false, "opt/files"));
        assert_eq!(
            Folders::of(Path::new("/home/u/a.docx"), None).names,
            ["home", "u"]
        );
    }

    #[test]
    fn a_missing_file_is_told_from_a_missing_card() {
        let cards = tempfile::tempdir().unwrap();
        fs::create_dir_all(cards.path().join("user/in")).unwrap();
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
        fs::write(&path, "").unwrap();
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
        let Ok(entries) = fs::read_dir(folder.join(PICTURES)) else {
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
        assert_eq!(fs::read(&picture).unwrap(), b"second");
        assert_eq!(on_disk(folder.path()), ["8.jpg"]);
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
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
        fs::write(folder.path().join(PICTURES).join("6.jpg.new"), "half").unwrap();
        RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);
        fs::remove_file(folder.path().join(FILE)).unwrap();
        RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(on_disk(folder.path()), [""; 0]);
    }

    fn put_draft(recent: &mut RecentFiles, path: &str) {
        let draft = recent.draft_place(path).unwrap();
        let source = Source {
            path: path.to_owned(),
            ..Source::default()
        };
        draft
            .write(&source, b"original", b"edited", &Losses::default())
            .unwrap();
        recent.note_draft(path, &draft);
    }

    #[test]
    fn unsaved_files_stay_in_the_list_until_their_draft_is_gone() {
        let folder = tempfile::tempdir().unwrap();
        let load = || RecentFiles::load(Some(folder.path().to_owned()));
        let mut recent = load();
        recent.remember(file("/draft", 1));
        put_draft(&mut recent, "/draft");
        assert!(recent.put_picture("/draft", 5, b"picture"));
        recent.name_place("/draft", "New heading".to_owned());
        for number in 0..=MOST_FILES {
            recent.remember(file(&format!("/{number}"), 1));
        }
        assert_eq!(recent.files().len(), MOST_FILES + 1);
        assert_eq!(recent.files()[MOST_FILES].path, "/draft");
        assert_eq!(load().files(), recent.files());
        assert!(recent.forget(&["/draft".to_owned(), "/1".to_owned()]));
        assert_eq!(recent.files().len(), MOST_FILES);
        assert!(recent.clear());
        assert_eq!(paths(recent.files()), ["/draft"]);
        assert_eq!(recent.files()[0].picture, 5);
        assert_eq!(recent.files()[0].spot.name, "New heading");
        assert!(recent.is_unsaved("/draft"));

        assert!(recent.discard_draft("/draft"));
        assert!(!recent.is_unsaved("/draft"));
        assert_eq!(recent.files()[0].picture, 0);
        assert_eq!(load().files()[0].spot.name, "");
        assert_eq!(on_disk(folder.path()), [""; 0]);
        recent.clear();
        assert_eq!(load().files(), []);
    }

    #[test]
    fn a_discarded_sheet_is_found_again_by_its_name() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        for (path, left) in [("/budget.xlsx", "Rows"), ("/letter.docx", "")] {
            recent.remember(file(path, 1));
            recent.name_place(path, "Rows".to_owned());
            put_draft(&mut recent, path);
            assert!(recent.discard_draft(path));
            assert_eq!(recent.files()[0].spot.name, left);
        }
    }

    #[test]
    fn a_draft_missing_from_the_list_comes_back() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        put_draft(&mut recent, "/lost");
        put_draft(&mut recent, "/listed");
        recent.remember(file("/listed", 9));
        let again = RecentFiles::load(Some(folder.path().to_owned()));
        assert_eq!(paths(again.files()), ["/listed", "/lost"]);
        assert_eq!(again.files()[0].seen, 9);
        assert!(again.files()[1].seen > 1_700_000_000);
        assert_eq!(again.files()[1].stamp, Some(Stamp::default()));
    }

    #[test]
    fn a_draft_that_can_not_be_removed_stays_unsaved() {
        let folder = tempfile::tempdir().unwrap();
        let load = || RecentFiles::load(Some(folder.path().to_owned()));
        let mut recent = load();
        recent.remember(file("/a", 1));
        put_draft(&mut recent, "/a");
        assert!(recent.put_picture("/a", 5, b"picture"));
        recent.name_place("/a", "New heading".to_owned());
        let drafts = folder.path().join("drafts");
        let draft = fs::read_dir(&drafts).unwrap().next().unwrap().unwrap().path();
        let too_long_to_rename = drafts.join("9".repeat(252));
        fs::rename(&draft, &too_long_to_rename).unwrap();
        let mut recent = load();
        assert!(!recent.discard_draft("/a"));
        assert!(recent.is_unsaved("/a"));
        assert_eq!(recent.files()[0].picture, 0);
        assert_eq!(load().files()[0].spot.name, "New heading");
        fs::rename(&too_long_to_rename, &draft).unwrap();
        assert!(load().discard_draft("/a"));
    }

    #[test]
    fn a_draft_stays_when_its_heading_can_not_be_taken_off_the_list() {
        let folder = tempfile::tempdir().unwrap();
        let load = || RecentFiles::load(Some(folder.path().to_owned()));
        let mut recent = load();
        recent.remember(file("/a", 1));
        put_draft(&mut recent, "/a");
        assert!(recent.put_picture("/a", 5, b"picture"));
        recent.name_place("/a", "Private heading".to_owned());
        let blocker = folder.path().join("recent.json.new");
        fs::create_dir(&blocker).unwrap();
        assert!(!recent.discard_draft("/a"));
        assert!(recent.is_unsaved("/a"));
        assert_eq!(recent.files(), load().files());
        assert_eq!(recent.files()[0].picture, 5);
        assert_eq!(on_disk(folder.path()), ["5.jpg"]);

        fs::remove_dir(&blocker).unwrap();
        assert!(recent.discard_draft("/a"));
        assert!(!load().is_unsaved("/a"));
        assert_eq!(load().files()[0].spot.name, "");
    }

    #[test]
    fn a_failed_write_leaves_nothing_behind_and_costs_no_picture() {
        let folder = tempfile::tempdir().unwrap();
        let mut recent = RecentFiles::load(Some(folder.path().to_owned()));
        recent.remember(file("/a", 1));
        assert!(recent.put_picture("/a", 5, b"picture"));
        fs::create_dir(folder.path().join(PICTURES).join("6.jpg")).unwrap();
        assert!(!recent.put_picture("/a", 6, b"blocked"));
        assert_eq!(on_disk(folder.path()), ["5.jpg", "6.jpg"]);
        fs::remove_dir(folder.path().join(PICTURES).join("6.jpg")).unwrap();
        let blocker = folder.path().join("recent.json.new");
        fs::create_dir(&blocker).unwrap();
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
        let names = [
            Presence::Here,
            Presence::Changed,
            Presence::Gone,
            Presence::CardOut,
        ]
        .map(Presence::name);
        assert_eq!(names, ["here", "changed", "gone", "card-out"]);
    }
}
