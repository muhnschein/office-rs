// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::bridge::{chance, is_whole, Stop, Talk, Unfinished};
use crate::place::Place;
use crate::trouble::Trouble;
use netvfs_bridge_proto::{ErrorName, Opts, OptsBuilder};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;

const TRIES: usize = 3;
const PIECE: usize = 65_536;
const GONE: &str = "deleted";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSaved {
    Changed,
    Deleted,
    OnlyAsCopy,
    Unclear(Trouble),
    Trouble(Trouble),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Version {
    pub etag: Vec<u8>,
    pub modified_ms: i64,
    pub size: i64,
}

impl Default for Version {
    fn default() -> Version {
        Version {
            etag: Vec::new(),
            modified_ms: -1,
            size: -1,
        }
    }
}

impl Version {
    fn is_like(&self, other: &Version) -> bool {
        (self.modified_ms, self.size) == (other.modified_ms, other.size)
    }

    pub fn without_etag(self) -> Version {
        Version {
            etag: Vec::new(),
            ..self
        }
    }

    fn is_enough(&self) -> bool {
        !self.etag.is_empty() || (self.modified_ms != -1 && self.size != -1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Print {
    size: u64,
    digest: [u8; 32],
}

pub(crate) fn print_of(file: &File) -> io::Result<Print> {
    let mut hasher = Sha256::new();
    let mut piece = vec![0; PIECE];
    let mut size = 0;
    loop {
        let read = file.read_at(&mut piece, size)?;
        if read == 0 {
            let digest = hasher.finalize().into();
            return Ok(Print { size, digest });
        }
        hasher.update(&piece[..read]);
        size += read as u64;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known {
    version: Version,
    sent: Vec<Print>,
}

impl Known {
    fn saved(version: Version, print: Print) -> Known {
        Known {
            version,
            sent: vec![print],
        }
    }
}

impl From<Version> for Known {
    fn from(version: Version) -> Known {
        Known {
            version,
            sent: Vec::new(),
        }
    }
}

enum Refusal {
    Changed,
    Deleted,
    Unclear(Trouble),
    Trouble(Trouble),
}

impl From<Unfinished> for Refusal {
    fn from(unfinished: Unfinished) -> Refusal {
        let changed = unfinished.error.error_name() == Some(ErrorName::TargetChanged);
        if changed && unfinished.detail() == Some(GONE) {
            Refusal::Deleted
        } else if changed {
            Refusal::Changed
        } else if unfinished.may_have_landed {
            Refusal::Unclear(unfinished.into())
        } else {
            Refusal::Trouble(unfinished.into())
        }
    }
}

impl Talk {
    pub async fn save(
        &mut self,
        place: &Place,
        from: &File,
        known: &mut Known,
        stop: &Stop,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), NotSaved> {
        if !self.replaces_only_unchanged || !known.version.is_enough() {
            return Err(NotSaved::OnlyAsCopy);
        }
        let print = print_of(from).map_err(|_| NotSaved::Trouble(Trouble::PhoneDisk))?;
        let mut unclear = None;
        for _ in 0..TRIES {
            match self.replace(place, from, &print, known, stop, progress).await {
                Ok(version) => {
                    *known = Known::saved(version, print);
                    return Ok(());
                }
                Err(Refusal::Changed) => {
                    let (version, there) = self.sent_before(place, known, stop).await?;
                    if there == print {
                        *known = Known::saved(version, print);
                        return Ok(());
                    }
                    known.version = version;
                }
                Err(Refusal::Deleted) => {
                    return Err(unclear.map_or(NotSaved::Deleted, NotSaved::Unclear));
                }
                Err(Refusal::Unclear(trouble)) => {
                    if !known.sent.contains(&print) {
                        known.sent.push(print);
                    }
                    if unclear.replace(trouble).is_some() || self.is_over || stop.is_wanted() {
                        return Err(NotSaved::Unclear(trouble));
                    }
                }
                Err(Refusal::Trouble(Trouble::Unsupported)) => {
                    return Err(unclear.map_or(NotSaved::OnlyAsCopy, NotSaved::Unclear));
                }
                Err(Refusal::Trouble(trouble)) => {
                    return Err(unclear.map_or(NotSaved::Trouble(trouble), NotSaved::Unclear));
                }
            }
        }
        Err(unclear.map_or(NotSaved::Changed, NotSaved::Unclear))
    }

    async fn replace(
        &mut self,
        place: &Place,
        from: &File,
        print: &Print,
        known: &Known,
        stop: &Stop,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<Version, Refusal> {
        let options = over(&known.version, print);
        let told = self.upload(place, from, &options, stop, progress).await?;
        Ok(Version::told(&told))
    }

    async fn sent_before(
        &mut self,
        place: &Place,
        known: &Known,
        stop: &Stop,
    ) -> Result<(Version, Print), NotSaved> {
        let most = known.sent.iter().map(|print| print.size).max();
        let most = most.ok_or(NotSaved::Changed)?;
        match self.print_there(place, most, stop).await {
            Ok(there) if known.sent.contains(&there.1) => Ok(there),
            Ok(_) | Err(Trouble::TooLarge) => Err(NotSaved::Changed),
            Err(Trouble::Missing) => Err(NotSaved::Deleted),
            Err(trouble) => Err(NotSaved::Unclear(trouble)),
        }
    }

    pub async fn create(
        &mut self,
        place: &Place,
        from: &File,
        stop: &Stop,
        progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<Known, NotSaved> {
        let print = print_of(from).map_err(|_| NotSaved::Trouble(Trouble::PhoneDisk))?;
        let part = place.beside(format!(".saving-{}.partial", chance()).as_bytes());
        let options = OptsBuilder::new()
            .str("disposition", "create")
            .int("size", whole(print.size))
            .build();
        let sent = self.upload(&part, from, &options, stop, progress).await;
        let sent = match sent {
            Ok(_) => self.checked(&part, &print, stop).await,
            Err(unfinished) => Err(unfinished.into()),
        };
        let placed = match sent {
            Ok(version) => self.put_in_place(&part, place, version).await,
            Err(trouble) => Err(NotSaved::Trouble(trouble)),
        };
        if placed.is_err() {
            self.clear_away(&part).await;
        }
        placed.map(|version| Known::saved(version, print))
    }

    pub async fn checked(&mut self, part: &Place, print: &Print, stop: &Stop) -> Result<Version, Trouble> {
        let version = self.version(part, stop).await?;
        if stop.is_wanted() {
            Err(Trouble::Stopped)
        } else if !is_whole(version.size, print.size) {
            Err(Trouble::Failed)
        } else {
            Ok(version)
        }
    }

    pub async fn put_in_place(
        &mut self,
        part: &Place,
        place: &Place,
        version: Version,
    ) -> Result<Version, NotSaved> {
        let renamed = self.rename(part, place).await;
        if let Err(trouble) = renamed {
            match self.version(part, &Stop::default()).await {
                Ok(_) => return Err(NotSaved::Trouble(trouble)),
                Err(Trouble::Missing) => {}
                Err(_) => return Err(NotSaved::Unclear(trouble)),
            }
        }
        let there = self.version(place, &Stop::default()).await;
        match (there, renamed) {
            (Ok(there), _) if there.is_like(&version) => Ok(there),
            (_, Ok(())) => Ok(version.without_etag()),
            (_, Err(trouble)) => Err(NotSaved::Unclear(trouble)),
        }
    }
}

fn over(version: &Version, print: &Print) -> Opts {
    OptsBuilder::new()
        .str("disposition", "truncate")
        .bytes("ifEtag", &version.etag)
        .int("ifMtimeMs", version.modified_ms)
        .int("ifSize", version.size)
        .int("size", whole(print.size))
        .build()
}

pub(crate) fn whole(size: u64) -> i64 {
    i64::try_from(size).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use netvfs_bridge_proto::{value_bytes, value_i64, value_str};
    use std::io::Write;

    #[test]
    fn all_that_is_known_of_the_version_goes_with_the_upload() {
        let version = Version {
            etag: b"etag".to_vec(),
            modified_ms: 5000,
            size: 7,
        };
        let mut file = tempfile::tempfile().unwrap();
        file.write_all(b"new").unwrap();
        let options = over(&version, &print_of(&file).unwrap());
        assert_eq!(value_str(&options["disposition"]).unwrap(), "truncate");
        assert_eq!(value_bytes(&options["ifEtag"]).unwrap(), b"etag");
        let numbers = ["ifMtimeMs", "ifSize", "size"].map(|key| value_i64(&options[key]));
        assert_eq!(numbers, [Some(5000), Some(7), Some(3)]);
    }

    #[test]
    fn a_version_needs_an_etag_or_a_date_with_a_size() {
        let version = |etag: &[u8], modified_ms, size| Version {
            etag: etag.to_vec(),
            modified_ms,
            size,
        };
        assert!(version(b"x", -1, -1).is_enough());
        assert!(version(b"", 0, 0).is_enough());
        assert!(!version(b"", 7, -1).is_enough());
        assert!(!version(b"", -1, 7).is_enough());
        assert!(!Version::default().is_enough());
    }

    #[test]
    fn a_server_that_tells_nothing_after_a_save_leaves_no_version() {
        assert_eq!(Version::told(&Default::default()), Version::default());
    }
}
