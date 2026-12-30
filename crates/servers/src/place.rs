// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::trouble::Trouble;
use netvfs_bridge_proto::access::{self, Level};
use netvfs_bridge_proto::{entry_kind, value_bytes, value_str, WireEntry, WireLocation};

const NEEDS_SIGN_IN: &str = "auth-failed";
const NEEDS_IDENTITY: &str = "server-identity-changed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaysToSave {
    InPlace,
    OnlyAsCopy,
    NotThere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub start: Vec<u8>,
    pub trouble: Option<Trouble>,
    level: Level,
}

impl Server {
    pub(crate) fn of(location: &WireLocation) -> Server {
        let text = |key: &str| location.info.get(key).and_then(|value| value_str(value));
        Server {
            id: location.id.clone(),
            name: location.name.clone(),
            start: location
                .info
                .get("path")
                .and_then(|value| value_bytes(value))
                .unwrap_or_default(),
            trouble: match text("attention").as_deref() {
                Some(NEEDS_SIGN_IN) => Some(Trouble::SignIn),
                Some(NEEDS_IDENTITY) => Some(Trouble::Identity),
                _ => None,
            },
            level: text(access::KEY)
                .and_then(|word| Level::parse(&word))
                .unwrap_or(Level::Read),
        }
    }

    pub fn shows_files(&self) -> bool {
        self.level.reads()
    }

    pub(crate) fn ways_to_save(&self, in_one_step: bool) -> WaysToSave {
        if self.level.changes() && in_one_step {
            WaysToSave::InPlace
        } else if self.level.adds() {
            WaysToSave::OnlyAsCopy
        } else {
            WaysToSave::NotThere
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub server: String,
    pub path: Vec<u8>,
}

impl Place {
    pub fn new(server: &str, path: &[u8]) -> Place {
        Place {
            server: server.to_owned(),
            path: path.to_vec(),
        }
    }

    pub fn inside(&self, name: &[u8]) -> Place {
        let between: &[u8] = if self.path.is_empty() || self.path.ends_with(b"/") {
            b""
        } else {
            b"/"
        };
        Place::new(&self.server, &[&self.path, between, name].concat())
    }

    pub(crate) fn beside(&self, name: &[u8]) -> Place {
        let folder = self
            .path
            .iter()
            .rposition(|byte| *byte == b'/')
            .map_or(0, |at| at + 1);
        Place::new(&self.server, &[&self.path[..folder], name].concat())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: Vec<u8>,
    pub is_folder: bool,
    pub size: Option<u64>,
    pub modified_ms: Option<i64>,
}

impl Item {
    pub(crate) fn of(entry: WireEntry) -> Option<Item> {
        let kind = match entry.kind {
            entry_kind::SYMLINK => entry.target_kind,
            kind => kind,
        };
        let is_folder = kind == entry_kind::DIRECTORY;
        let is_shown = is_folder || kind == entry_kind::FILE;
        is_shown.then(|| Item {
            is_folder,
            size: u64::try_from(entry.size).ok(),
            modified_ms: Some(entry.mtime_ms).filter(|time| *time != -1),
            name: entry.name,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_joined_as_the_server_counts_its_folders() {
        for (folder, joined) in [
            (&b""[..], &b"a.docx"[..]),
            (b"/", b"/a.docx"),
            (b"Club", b"Club/a.docx"),
            (b"/home/x", b"/home/x/a.docx"),
        ] {
            let place = Place::new("account:1", folder).inside(b"a.docx");
            assert_eq!(place, Place::new("account:1", joined));
            assert_eq!(place.beside(b"a.docx"), place);
        }
    }

    #[test]
    fn a_link_counts_as_what_it_leads_to_and_other_things_are_left_out() {
        let shown = |kind, target| {
            let mut entry = WireEntry::unknown(b"x", kind);
            entry.target_kind = target;
            Item::of(entry).map(|item| item.is_folder)
        };
        assert_eq!(shown(entry_kind::FILE, 0), Some(false));
        assert_eq!(shown(entry_kind::DIRECTORY, 0), Some(true));
        assert_eq!(shown(entry_kind::SYMLINK, entry_kind::FILE), Some(false));
        assert_eq!(shown(entry_kind::SYMLINK, entry_kind::DIRECTORY), Some(true));
        assert_eq!(shown(entry_kind::SYMLINK, entry_kind::UNKNOWN), None);
        assert_eq!(shown(entry_kind::SPECIAL, 0), None);
    }

    #[test]
    fn unknown_sizes_and_dates_stay_unknown() {
        let mut entry = WireEntry::unknown(b"x", entry_kind::FILE);
        let item = Item::of(entry.clone()).unwrap();
        assert_eq!((item.size, item.modified_ms), (None, None));
        (entry.size, entry.mtime_ms) = (0, -5000);
        let item = Item::of(entry).unwrap();
        assert_eq!((item.size, item.modified_ms), (Some(0), Some(-5000)));
    }
}
