// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::session::Failure;
use office_core::drafts::{Loss, Source};
use office_core::recent::{self, Presence};
use std::ffi::OsStr;
use std::fs::{self, File, Metadata, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

const DRAFT: &str = ".alcedo-saving";
const OWNER_ONLY: u32 = 0o600;
const AS_USUAL: u32 = 0o666;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveProblem {
    Changed,
    Lossy(Vec<Loss>),
    Memory,
    ReadOnly,
    Full,
    Unwritable,
    Refused,
    Taken,
    Name,
}

impl SaveProblem {
    pub fn name(&self) -> &'static str {
        match self {
            SaveProblem::Changed => "changed",
            SaveProblem::Lossy(_) => "lossy",
            SaveProblem::Memory => "memory",
            SaveProblem::ReadOnly => "read-only",
            SaveProblem::Full => "full",
            SaveProblem::Unwritable => "unwritable",
            SaveProblem::Refused => "refused",
            SaveProblem::Taken => "taken",
            SaveProblem::Name => "name",
        }
    }
}

impl From<io::Error> for SaveProblem {
    fn from(error: io::Error) -> SaveProblem {
        match error.kind() {
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => SaveProblem::ReadOnly,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => SaveProblem::Full,
            _ => SaveProblem::Unwritable,
        }
    }
}

struct Stamp {
    inode: u64,
    modified: Option<SystemTime>,
    length: u64,
    print: u64,
    listed: recent::Stamp,
}

impl Stamp {
    fn new(about: &Metadata, bytes: &[u8]) -> Stamp {
        Stamp {
            inode: about.ino(),
            modified: about.modified().ok(),
            length: bytes.len() as u64,
            print: print(bytes),
            listed: recent::Stamp::of(about),
        }
    }

    fn fits(&self, about: &Metadata) -> bool {
        self.inode == about.ino() && self.modified == about.modified().ok() && self.length == about.len()
    }
}

struct Print(u64);

impl Print {
    fn new() -> Print {
        Print(0xcbf2_9ce4_8422_2325)
    }
}

impl Write for Print {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 = bytes.iter().fold(self.0, |print, byte| {
            (print ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn print(bytes: &[u8]) -> u64 {
    let mut print = Print::new();
    print.write_all(bytes).unwrap_or_default();
    print.0
}

fn print_of_file(path: &Path) -> io::Result<u64> {
    if !fs::metadata(path)?.is_file() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut print = Print::new();
    io::copy(&mut File::open(path)?, &mut print)?;
    Ok(print.0)
}

pub(crate) struct OnDisk {
    path: PathBuf,
    stamp: Stamp,
}

impl OnDisk {
    pub fn read(path: &Path, most: u64) -> Result<(OnDisk, Vec<u8>), Failure> {
        let path = path.canonicalize().map_err(|_| absence(path))?;
        let (about, bytes) = read(&path, most)?;
        let stamp = Stamp::new(&about, &bytes);
        Ok((OnDisk { path, stamp }, bytes))
    }

    pub fn of_draft(source: &Source) -> OnDisk {
        let path = PathBuf::from(&source.path);
        OnDisk {
            path: path.canonicalize().unwrap_or(path),
            stamp: Stamp {
                inode: 0,
                modified: None,
                length: source.stamp.bytes(),
                print: source.print,
                listed: source.stamp,
            },
        }
    }

    pub fn source(&self, path: String) -> Source {
        Source {
            path,
            stamp: self.stamp.listed,
            print: self.stamp.print,
        }
    }

    pub fn stamp(&self) -> recent::Stamp {
        self.stamp.listed
    }

    pub fn is_writable(&self) -> Result<(), SaveProblem> {
        writable(&self.path, folder_of(&self.path)?).map(|_| ())
    }

    pub fn write(&mut self, bytes: &[u8], over_changes: bool) -> Result<(), SaveProblem> {
        let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = folder_of(&self.path)?;
        let permissions = writable(&self.path, folder)?;
        let draft = Draft::write(folder.join(DRAFT), permissions, |file| file.write_all(bytes))?;
        if !over_changes && self.is_changed() {
            return Err(SaveProblem::Changed);
        }
        self.stamp = Stamp::new(&draft.become_file(&self.path)?, bytes);
        sync(folder);
        Ok(())
    }

    pub fn copy_to(&self, path: &Path) -> Result<(), SaveProblem> {
        create(path, |file| {
            io::copy(&mut File::open(&self.path)?, file)?;
            Ok(())
        })
    }

    pub fn has_content(&self, bytes: &[u8]) -> bool {
        print(bytes) == self.stamp.print
    }

    pub fn is_as_read(&self) -> bool {
        self.is_as_read_at(&self.path)
    }

    pub fn is_as_read_at(&self, path: &Path) -> bool {
        print_of_file(path).is_ok_and(|print| print == self.stamp.print)
    }

    pub fn is_changed(&self) -> bool {
        match fs::metadata(&self.path) {
            Ok(about) if self.stamp.fits(&about) => false,
            Ok(about) if self.stamp.length != about.len() => true,
            Ok(_) => read(&self.path, self.stamp.length)
                .map_or(true, |(_, bytes)| print(&bytes) != self.stamp.print),
            Err(error) => error.kind() != ErrorKind::NotFound,
        }
    }
}

pub(crate) fn create(path: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> Result<(), SaveProblem> {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = path.parent().ok_or(SaveProblem::Unwritable)?;
    check_folder(folder)?;
    if path.symlink_metadata().is_ok() {
        return Err(SaveProblem::Taken);
    }
    let draft = Draft::write(folder.join(DRAFT), None, fill)?;
    let place = OpenOptions::new().write(true).create_new(true).open(path);
    place.map_err(name_problem)?;
    if let Err(error) = draft.become_file(path) {
        fs::remove_file(path).unwrap_or_default();
        return Err(error.into());
    }
    sync(folder);
    Ok(())
}

fn name_problem(error: io::Error) -> SaveProblem {
    match error.kind() {
        ErrorKind::AlreadyExists => SaveProblem::Taken,
        ErrorKind::InvalidInput | ErrorKind::InvalidFilename => SaveProblem::Name,
        _ => error.into(),
    }
}

fn sync(folder: &Path) {
    if let Ok(folder) = File::open(folder) {
        folder.sync_all().unwrap_or_default();
    }
}

fn absence(path: &Path) -> Failure {
    match Presence::of(path) {
        Presence::Here | Presence::Changed => Failure::Unreadable,
        Presence::Gone => Failure::Missing,
        Presence::CardOut => Failure::CardOut,
    }
}

fn read(path: &Path, most: u64) -> Result<(Metadata, Vec<u8>), Failure> {
    let unreadable = |_| Failure::Unreadable;
    if !fs::metadata(path).map_err(unreadable)?.is_file() {
        return Err(Failure::Unreadable);
    }
    let file = File::open(path).map_err(unreadable)?;
    let about = file.metadata().map_err(unreadable)?;
    if about.len() > most {
        return Err(Failure::TooLarge);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(about.len()).unwrap_or(0));
    file.take(most + 1).read_to_end(&mut bytes).map_err(unreadable)?;
    if bytes.len() as u64 > most {
        return Err(Failure::TooLarge);
    }
    Ok((about, bytes))
}

fn folder_of(path: &Path) -> Result<&Path, SaveProblem> {
    path.parent().ok_or(SaveProblem::Unwritable)
}

fn writable(path: &Path, folder: &Path) -> Result<Option<Permissions>, SaveProblem> {
    check_folder(folder)?;
    let about = match fs::metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        about => about?,
    };
    if !about.is_file() {
        return Err(SaveProblem::Unwritable);
    }
    if about.permissions().readonly() {
        return Err(SaveProblem::ReadOnly);
    }
    OpenOptions::new().write(true).open(path)?;
    Ok(Some(about.permissions()))
}

fn check_folder(folder: &Path) -> Result<(), SaveProblem> {
    if fs::metadata(folder)?.permissions().readonly() {
        return Err(SaveProblem::ReadOnly);
    }
    Ok(())
}

struct Draft {
    path: PathBuf,
    file: File,
    renamed: bool,
}

impl Draft {
    fn write(
        path: PathBuf,
        permissions: Option<Permissions>,
        fill: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> Result<Draft, SaveProblem> {
        match fs::remove_file(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        let mode = if permissions.is_some() {
            OWNER_ONLY
        } else {
            AS_USUAL
        };
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&path)?;
        let mut draft = Draft {
            path,
            file,
            renamed: false,
        };
        fill(&mut draft.file)?;
        if let Some(permissions) = permissions {
            draft.file.set_permissions(permissions).unwrap_or_default();
        }
        draft.file.sync_all()?;
        Ok(draft)
    }

    fn become_file(mut self, path: &Path) -> io::Result<Metadata> {
        let about = self.file.metadata()?;
        fs::rename(&self.path, path)?;
        self.renamed = true;
        Ok(about)
    }
}

impl Drop for Draft {
    fn drop(&mut self) {
        if !self.renamed {
            fs::remove_file(&self.path).unwrap_or_default();
        }
    }
}

pub(crate) fn name(path: &Path) -> String {
    path.file_name()
        .map(OsStr::to_string_lossy)
        .unwrap_or_default()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_trouble_with_the_disk_has_its_name() {
        for (code, name) in [
            (1, "read-only"),
            (13, "read-only"),
            (30, "read-only"),
            (28, "full"),
            (122, "full"),
            (5, "unwritable"),
        ] {
            let problem = SaveProblem::from(io::Error::from_raw_os_error(code));
            assert_eq!(problem.name(), name, "{code}");
        }
        for (problem, name) in [
            (SaveProblem::Changed, "changed"),
            (SaveProblem::Lossy(Vec::new()), "lossy"),
            (SaveProblem::Memory, "memory"),
            (SaveProblem::Refused, "refused"),
            (SaveProblem::Taken, "taken"),
            (SaveProblem::Name, "name"),
        ] {
            assert_eq!(problem.name(), name);
        }
    }

    #[test]
    fn a_file_is_read_up_to_the_limit() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("five");
        std::fs::write(&path, b"12345").unwrap();
        assert_eq!(read(&path, 5).unwrap().1, b"12345");
        assert_eq!(read(&path, 4).err(), Some(Failure::TooLarge));
    }

    #[test]
    fn a_file_longer_than_it_says_is_refused_too() {
        let path = Path::new("/proc/self/status");
        assert_eq!(std::fs::metadata(path).unwrap().len(), 0);
        assert_eq!(read(path, 10).err(), Some(Failure::TooLarge));
        assert!(read(path, 1 << 20).unwrap().1.len() > 10);
    }

    #[test]
    fn a_file_that_appears_while_another_is_written_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.docx");
        let outcome = create(&path, |file| {
            fs::write(&path, "theirs")?;
            file.write_all(b"ours")
        });
        assert_eq!(outcome, Err(SaveProblem::Taken));
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_file_that_cannot_be_written_whole_is_not_there_at_all() {
        let folder = tempfile::tempdir().unwrap();
        let outcome = create(&folder.path().join("a.docx"), |file| {
            file.write_all(b"half")?;
            Err(ErrorKind::StorageFull.into())
        });
        assert_eq!(outcome, Err(SaveProblem::Full));
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
    }
}
