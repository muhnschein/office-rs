// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::recent::Stamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{ErrorKind, Result, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::{Duration, SystemTime};

const FOLDER: &str = "drafts";
const SOURCE: &str = "source.json";
const ORIGINAL: &str = "original";
const EDITED: &str = "edited";
const SAVING: &str = "saving";
const FAILED: &str = "failed";
const END_OF_FIRST_LINE: u8 = b'\n';
const LOCK: &str = "lock";
const HALF_WRITTEN: &str = "new";
const HALF_GONE: &str = "gone";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub path: String,
    pub stamp: Stamp,
    pub print: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loss {
    pub kind: Cow<'static, str>,
    pub count: usize,
}

impl Loss {
    #[must_use]
    pub fn new(kind: &'static str, count: usize) -> Self {
        let kind = kind.into();
        Self { kind, count }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Losses {
    pub lost: Vec<Loss>,
    pub accepted: Vec<Loss>,
}

#[derive(Serialize, Deserialize)]
struct FirstLine {
    #[serde(flatten)]
    losses: Losses,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    steps: Vec<Value>,
}

impl FirstLine {
    fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut line = serde_json::to_vec(self)?;
        line.push(END_OF_FIRST_LINE);
        Ok(line)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub source: Source,
    pub original: Vec<u8>,
    pub edited: Vec<u8>,
    pub losses: Losses,
    pub steps: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    folder: PathBuf,
}

impl Draft {
    #[must_use]
    pub fn exists(&self) -> bool {
        self.folder.is_dir()
    }

    fn read_edited(&self) -> Result<(FirstLine, Vec<u8>)> {
        let mut edited = fs::read(self.folder.join(EDITED))?;
        let ends = |byte: &u8| *byte == END_OF_FIRST_LINE;
        let end = edited.iter().position(ends).ok_or(ErrorKind::InvalidData)?;
        let noted: Vec<u8> = edited.drain(..=end).collect();
        Ok((serde_json::from_slice(&noted)?, edited))
    }

    pub fn read(&self) -> Result<Kept> {
        let (FirstLine { losses, steps }, edited) = self.read_edited()?;
        Ok(Kept {
            source: self.source()?,
            original: fs::read(self.folder.join(ORIGINAL))?,
            edited,
            losses,
            steps,
        })
    }

    pub fn write(&self, source: &Source, original: &[u8], edited: &[u8], losses: &Losses) -> Result<()> {
        self.write_with_steps(source, original, edited, losses, &[])
    }

    pub fn write_with_steps(
        &self,
        source: &Source,
        original: &[u8],
        edited: &[u8],
        losses: &Losses,
        steps: &[Value],
    ) -> Result<()> {
        let first = FirstLine {
            losses: losses.clone(),
            steps: steps.to_vec(),
        };
        let edited = [&first.to_bytes()?, edited];
        if self.source().is_ok_and(|kept| kept == *source) {
            return self.replace_edited(&edited);
        }
        self.discard()?;
        let new = self.folder.with_extension(HALF_WRITTEN);
        remove(&new)?;
        clean_up(&new, self.create(&new, source, original, &edited))
    }

    pub fn add_steps(&self, steps: &[Value]) -> Result<()> {
        let (mut first, edited) = self.read_edited()?;
        first.steps = steps.to_vec();
        self.replace_edited(&[&first.to_bytes()?, &edited])
    }

    pub fn give_up_steps(&self) -> Result<()> {
        self.replace(FAILED, &[])
    }

    #[must_use]
    pub fn has_given_up_steps(&self) -> bool {
        self.folder.join(FAILED).exists()
    }

    pub fn size(&self) -> Result<u64> {
        Ok(fs::metadata(self.folder.join(EDITED))?.len())
    }

    fn replace_edited(&self, bytes: &[&[u8]]) -> Result<()> {
        for mark in [SAVING, FAILED] {
            remove(&self.folder.join(mark))?;
        }
        self.replace(EDITED, bytes)
    }

    fn replace(&self, name: &str, bytes: &[&[u8]]) -> Result<()> {
        let new = self.folder.join(name).with_extension(HALF_WRITTEN);
        clean_up(&new, put(&new, bytes, &self.folder.join(name)))
    }

    fn create(&self, new: &Path, source: &Source, original: &[u8], edited: &[&[u8]]) -> Result<()> {
        DirBuilder::new().recursive(true).mode(0o700).create(new)?;
        write(&new.join(SOURCE), &[&serde_json::to_vec(source)?])?;
        write(&new.join(ORIGINAL), &[original])?;
        write(&new.join(EDITED), edited)?;
        sync_folder(&new.join(EDITED))?;
        fs::rename(new, &self.folder)?;
        sync_folder(&self.folder)
    }

    pub fn announce(&self, print: u64) -> Result<()> {
        if !self.exists() {
            return Ok(());
        }
        self.replace(SAVING, &[&serde_json::to_vec(&print)?])
    }

    #[must_use]
    pub fn announced(&self) -> Option<u64> {
        serde_json::from_slice(&fs::read(self.folder.join(SAVING)).ok()?).ok()
    }

    pub fn discard(&self) -> Result<()> {
        if !self.exists() {
            return Ok(());
        }
        let gone = self.folder.with_extension(HALF_GONE);
        remove(&gone)?;
        fs::rename(&self.folder, &gone)?;
        sync_folder(&self.folder)?;
        remove(&gone)
    }

    fn source(&self) -> Result<Source> {
        Ok(serde_json::from_slice(&fs::read(self.folder.join(SOURCE))?)?)
    }

    fn written(&self) -> Result<SystemTime> {
        fs::metadata(self.folder.join(EDITED))?.modified()
    }
}

fn put(new: &Path, bytes: &[&[u8]], place: &Path) -> Result<()> {
    write(new, bytes)?;
    fs::rename(new, place)?;
    sync_folder(place)
}

fn write(path: &Path, bytes: &[&[u8]]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    for part in bytes {
        file.write_all(part)?;
    }
    file.sync_all()
}

fn sync_folder(inside: &Path) -> Result<()> {
    inside
        .parent()
        .map_or(Ok(()), |folder| File::open(folder)?.sync_all())
}

fn clean_up(new: &Path, done: Result<()>) -> Result<()> {
    if done.is_err() {
        remove(new)?;
    }
    done
}

fn remove(path: &Path) -> Result<()> {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match removed {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

#[must_use]
pub fn wait_for_the_app_before(data: &Path, within: Duration) -> Option<File> {
    DirBuilder::new().recursive(true).mode(0o700).create(data).ok()?;
    let lock = File::create(data.join(LOCK)).ok()?;
    let (tell, locked) = channel();
    std::thread::spawn(move || {
        if lock.lock().is_ok() {
            tell.send(lock).unwrap_or_default();
        }
    });
    locked.recv_timeout(within).ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unsaved {
    pub path: String,
    pub stamp: Stamp,
    pub written: Duration,
}

#[derive(Debug, Default)]
pub struct Drafts {
    folder: Option<PathBuf>,
    known: Vec<(String, Draft)>,
    last_number: u128,
}

impl Drafts {
    #[must_use]
    #[allow(clippy::print_stderr)]
    pub fn load(data: Option<&Path>) -> (Self, Vec<Unsaved>) {
        let folder = data.map(|data| data.join(FOLDER));
        let inside = folder.as_ref().and_then(|folder| fs::read_dir(folder).ok());
        let mut found = Vec::new();
        for entry in inside.into_iter().flatten().flatten() {
            let folder = entry.path();
            if folder.extension().is_none() {
                found.extend(find(Draft { folder }));
            } else if remove(&folder).is_err() {
                eprintln!("what is left of a draft could not be removed");
            }
        }
        found.sort_by_key(|(unsaved, _)| std::cmp::Reverse(unsaved.written));
        let known = found
            .iter()
            .map(|(unsaved, draft)| (unsaved.path.clone(), draft.clone()))
            .collect();
        let drafts = Self {
            folder,
            known,
            last_number: 0,
        };
        (drafts, found.into_iter().map(|(unsaved, _)| unsaved).collect())
    }

    #[must_use]
    pub fn has(&self, path: &str) -> bool {
        self.find(path).is_some()
    }

    #[must_use]
    pub fn find(&self, path: &str) -> Option<&Draft> {
        let (_, draft) = self.known.iter().find(|(known, _)| known == path)?;
        Some(draft)
    }

    pub fn place(&mut self, path: &str) -> Option<Draft> {
        if let Some(draft) = self.find(path) {
            return Some(draft.clone());
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        self.last_number = now
            .map_or(0, |now| now.as_nanos())
            .max(self.last_number.saturating_add(1));
        let folder = self.folder.as_ref()?.join(self.last_number.to_string());
        Some(Draft { folder })
    }

    pub fn note(&mut self, path: &str, draft: &Draft) -> bool {
        let was_known = self.has(path);
        self.known.retain(|(known, _)| known != path);
        if draft.exists() {
            self.known.push((path.to_owned(), draft.clone()));
        }
        self.has(path) != was_known
    }

    pub fn discard(&mut self, path: &str) -> Result<()> {
        while let Some(at) = self.known.iter().position(|(known, _)| known == path) {
            self.known.get(at).map_or(Ok(()), |(_, draft)| draft.discard())?;
            self.known.remove(at);
        }
        Ok(())
    }
}

#[allow(clippy::print_stderr)]
fn find(draft: Draft) -> Option<(Unsaved, Draft)> {
    let (Ok(source), Ok(written)) = (draft.source(), draft.written()) else {
        eprintln!("a draft could not be read");
        return None;
    };
    let unsaved = Unsaved {
        path: source.path,
        stamp: source.stamp,
        written: written.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default(),
    };
    Some((unsaved, draft))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const HANG: Duration = Duration::from_mins(2);

    fn source(path: &str) -> Source {
        Source {
            path: path.to_owned(),
            print: 7,
            ..Source::default()
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_folder_that_is_gone_cannot_be_written_to_disk() {
        let folder = tempfile::tempdir().unwrap();
        sync_folder(&folder.path().join("draft")).unwrap();
        assert!(sync_folder(&folder.path().join("gone/draft")).is_err());
    }

    #[test]
    fn a_draft_is_found_again_after_a_restart_until_it_is_discarded() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, unsaved) = Drafts::load(Some(data.path()));
        assert_eq!(unsaved, []);
        let losses = Losses {
            lost: vec![Loss::new("a\nb", 2)],
            accepted: vec![Loss::new("notes", 1)],
        };
        let draft = drafts.place("/a.docx").unwrap();
        assert!(!draft.exists() && draft.read().is_err());
        draft
            .write(&source("/a.docx"), b"original", b"first", &Losses::default())
            .unwrap();
        draft
            .write(&source("/a.docx"), b"ignored", b"second", &losses)
            .unwrap();
        assert!(!drafts.has("/a.docx"));
        drafts.note("/a.docx", &draft);
        assert!(drafts.has("/a.docx"));

        let (mut again, unsaved) = Drafts::load(Some(data.path()));
        assert_eq!(unsaved.len(), 1);
        assert_eq!(
            (unsaved[0].path.as_str(), unsaved[0].stamp),
            ("/a.docx", Stamp::default())
        );
        assert!(unsaved[0].written > Duration::from_secs(1_700_000_000));
        let found = again.place("/a.docx").unwrap();
        assert_eq!(found, draft);
        let kept = Kept {
            source: source("/a.docx"),
            original: b"original".to_vec(),
            edited: b"second".to_vec(),
            losses,
            steps: Vec::new(),
        };
        assert_eq!(found.read().unwrap(), kept);
        again.discard("/b.docx").unwrap();
        again.discard("/a.docx").unwrap();
        assert!(!again.has("/a.docx") && !found.exists());
        assert_eq!(names(&data.path().join(FOLDER)), [""; 0]);
        assert_eq!(Drafts::load(Some(data.path())).1, []);
    }

    #[test]
    fn steps_are_added_to_a_draft_until_new_content_has_them() {
        let data = tempfile::tempdir().unwrap();
        let draft = Drafts::load(Some(data.path())).0.place("/a").unwrap();
        let steps = [Value::from("a\nb"), Value::from(2)];
        assert!(draft.add_steps(&steps).is_err() && !draft.exists());
        assert!(draft.give_up_steps().is_err() && !draft.has_given_up_steps());
        let losses = Losses {
            lost: vec![Loss::new("notes", 1)],
            accepted: Vec::new(),
        };
        draft
            .write_with_steps(&source("/a"), b"before", b"1\n2", &losses, &steps[..1])
            .unwrap();
        assert_eq!(draft.read().unwrap().steps, steps[..1]);
        draft.announce(9).unwrap();
        draft.give_up_steps().unwrap();
        assert!(draft.has_given_up_steps());
        draft.add_steps(&steps).unwrap();
        let kept = fs::metadata(draft.folder.join(EDITED)).unwrap().len();
        assert_eq!((draft.size().unwrap(), kept > 1), (kept, true));
        assert!(!draft.has_given_up_steps());
        let kept = Kept {
            source: source("/a"),
            original: b"before".to_vec(),
            edited: b"1\n2".to_vec(),
            losses,
            steps: steps.to_vec(),
        };
        assert_eq!((draft.read().unwrap(), draft.announced()), (kept, None));
        draft.write(&source("/a"), b"", b"3", &Losses::default()).unwrap();
        assert_eq!(draft.read().unwrap().steps, [Value::Null; 0]);
    }

    #[test]
    fn two_new_drafts_never_share_a_place() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, _) = Drafts::load(Some(data.path()));
        drafts.last_number = u128::MAX / 2;
        let places = [drafts.place("/a"), drafts.place("/b"), drafts.place("/a")];
        assert!(places[0] != places[1] && places[1] != places[2] && places[0] != places[2]);
        assert_eq!(Drafts::default().place("/a"), None);
    }

    #[test]
    fn a_later_draft_of_the_same_file_takes_the_place_of_the_first() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, _) = Drafts::load(Some(data.path()));
        let first = drafts.place("/a").unwrap();
        first.write(&source("/a"), b"", b"1", &Losses::default()).unwrap();
        assert!(drafts.note("/a", &first));
        assert!(!drafts.note("/a", &first));
        assert_eq!(drafts.known.len(), 1);
        first.discard().unwrap();
        first.discard().unwrap();
        assert!(drafts.note("/a", &first));
        assert!(!drafts.note("/a", &first));
        assert!(!drafts.has("/a"));
    }

    #[test]
    fn the_newest_draft_comes_first() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, _) = Drafts::load(Some(data.path()));
        for (path, day) in [("/old", 1), ("/new", 3), ("/middle", 2)] {
            let draft = drafts.place(path).unwrap();
            draft.write(&source(path), b"", b"", &Losses::default()).unwrap();
            let edited = File::open(draft.folder.join(EDITED)).unwrap();
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(86400 * day);
            edited.set_modified(time).unwrap();
        }
        let paths = Drafts::load(Some(data.path()))
            .1
            .into_iter()
            .map(|unsaved| unsaved.path);
        assert_eq!(paths.collect::<Vec<_>>(), ["/new", "/middle", "/old"]);
    }

    #[test]
    fn what_a_crash_left_half_done_is_swept_away_and_whole_drafts_stay() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join(FOLDER);
        for name in ["1.new", "2.gone", "3"] {
            fs::create_dir_all(folder.join(name)).unwrap();
            fs::write(folder.join(name).join(EDITED), "x").unwrap();
        }
        let draft = Draft {
            folder: folder.join("4"),
        };
        draft.write(&source("/a"), b"", b"", &Losses::default()).unwrap();
        fs::write(folder.join("4/edited.new"), "half").unwrap();
        let (_, unsaved) = Drafts::load(Some(data.path()));
        assert_eq!(unsaved.len(), 1);
        assert_eq!(names(&folder), ["3", "4"]);
        assert!(remove(&folder.join("4/edited/inside a file")).is_err());
        draft
            .write(&source("/a"), b"", b"whole", &Losses::default())
            .unwrap();
        assert_eq!(draft.read().unwrap().edited, b"whole");
        assert_eq!(names(&folder.join("4")), [EDITED, ORIGINAL, SOURCE]);
    }

    #[test]
    fn a_draft_that_can_not_be_written_leaves_the_one_before() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, _) = Drafts::load(Some(data.path()));
        let draft = drafts.place("/a").unwrap();
        fs::write(data.path().join(FOLDER), "in the way").unwrap();
        assert!(draft.write(&source("/a"), b"", b"", &Losses::default()).is_err());
        fs::remove_file(data.path().join(FOLDER)).unwrap();
        draft
            .write(&source("/a"), b"", b"before", &Losses::default())
            .unwrap();
        let edited = draft.folder.join(EDITED);
        fs::rename(&edited, data.path().join("aside")).unwrap();
        fs::create_dir_all(edited.join("in the way")).unwrap();
        assert!(draft
            .write(&source("/a"), b"", b"after", &Losses::default())
            .is_err());
        assert_eq!(names(&draft.folder), [EDITED, ORIGINAL, SOURCE]);
        fs::remove_dir_all(&edited).unwrap();
        fs::rename(data.path().join("aside"), &edited).unwrap();
        fs::create_dir(draft.folder.join("edited.new")).unwrap();
        assert!(draft
            .write(&source("/a"), b"", b"after", &Losses::default())
            .is_err());
        assert_eq!(draft.read().unwrap().edited, b"before");
    }

    #[test]
    fn a_draft_of_a_file_saved_since_begins_anew() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, _) = Drafts::load(Some(data.path()));
        let draft = drafts.place("/a").unwrap();
        draft.announce(5).unwrap();
        assert!(!draft.exists());
        draft
            .write(&source("/a"), b"first", b"", &Losses::default())
            .unwrap();
        assert_eq!(draft.announced(), None);
        draft.announce(5).unwrap();
        draft.announce(u64::MAX).unwrap();
        assert_eq!(draft.announced(), Some(u64::MAX));
        assert_eq!(names(&draft.folder), [EDITED, ORIGINAL, SAVING, SOURCE]);
        let source = Source {
            print: 8,
            ..source("/a")
        };
        draft
            .write(&source, b"second", b"after", &Losses::default())
            .unwrap();
        let kept = Kept {
            source,
            original: b"second".to_vec(),
            edited: b"after".to_vec(),
            losses: Losses::default(),
            steps: Vec::new(),
        };
        assert_eq!(draft.read().unwrap(), kept);
        assert_eq!(draft.announced(), None);
    }

    #[test]
    fn all_drafts_of_a_file_go_together() {
        let data = tempfile::tempdir().unwrap();
        for _ in 0..2 {
            let (mut drafts, _) = Drafts::load(Some(data.path()));
            drafts.known.clear();
            drafts
                .place("/a")
                .unwrap()
                .write(&source("/a"), b"", b"", &Losses::default())
                .unwrap();
        }
        let (mut drafts, unsaved) = Drafts::load(Some(data.path()));
        assert_eq!(unsaved.len(), 2);
        drafts.discard("/a").unwrap();
        assert!(!drafts.has("/a"));
        assert_eq!(Drafts::load(Some(data.path())).1, []);
    }

    #[test]
    fn the_app_waits_until_the_one_before_is_done() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        let before = wait_for_the_app_before(&data, HANG).unwrap();
        assert!(wait_for_the_app_before(&data, Duration::ZERO).is_none());
        let next = std::thread::spawn(move || wait_for_the_app_before(&data, HANG).is_some());
        drop(before);
        assert!(next.join().unwrap());
    }

    #[test]
    fn only_the_user_can_read_a_draft() {
        let data = tempfile::tempdir().unwrap();
        let (mut drafts, _) = Drafts::load(Some(data.path()));
        let draft = drafts.place("/a").unwrap();
        draft.write(&source("/a"), b"", b"", &Losses::default()).unwrap();
        draft
            .write(&source("/a"), b"", b"again", &Losses::default())
            .unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&data.path().join(FOLDER)), 0o700);
        assert_eq!(mode(&draft.folder), 0o700);
        for name in [SOURCE, ORIGINAL, EDITED] {
            assert_eq!(mode(&draft.folder.join(name)), 0o600, "{name}");
        }
    }
}
