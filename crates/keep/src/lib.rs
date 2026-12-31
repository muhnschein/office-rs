// SPDX-License-Identifier: LGPL-2.1-or-later
mod align;
mod book;
mod carry;
mod cells;
mod charts;
mod check;
mod follow;
mod ids;
mod inline;
mod losses;
mod order;
mod package;
mod parts;
mod sense;
mod strict;
mod tabs;
mod weave;
mod xml;

pub use losses::{Kind, Loss};
use package::Package;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Error {
    NotAPackage,
    Malformed,
    TooLarge,
    Conflict,
    Write,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Untouched,
    Woven,
    Coarse,
    PartsReplaced,
    EngineOnly,
}

#[derive(Debug)]
pub struct Saved {
    pub bytes: Vec<u8>,
    pub how: How,
    pub lost: Vec<Loss>,
}

#[must_use]
pub fn transitional(strict: &[u8]) -> Option<Vec<u8>> {
    strict::loosen(strict).ok().flatten()
}

#[must_use]
pub fn highest_sheet_id(book: &[u8]) -> u32 {
    let package = Package::open(book, usize::MAX);
    package.map_or(0, |package| tabs::highest_number(&package))
}

pub type Reopen<'a> = &'a dyn Fn(&[u8]) -> Option<Vec<u8>>;

const TREES: usize = 4;

pub fn save(original: &[u8], edited: Vec<u8>, room: usize, reopen: Reopen) -> Saved {
    let most = room / TREES;
    let baseline = reopen(original);
    let kept = baseline
        .as_deref()
        .and_then(|baseline| keep(original, baseline, &edited, most, reopen).ok());
    let (bytes, how, rough) = kept
        .flatten()
        .unwrap_or_else(|| (up_to_date(&edited, most), How::EngineOnly, true));
    let lost = losses::lost(original, baseline.as_deref(), &edited, &bytes, how, rough, most);
    Saved { bytes, how, lost }
}

fn up_to_date(edited: &[u8], most: usize) -> Vec<u8> {
    let cleaned = Package::open(edited, most).and_then(|package| parts::up_to_date(&package));
    cleaned.unwrap_or_else(|_| edited.to_vec())
}

fn keep(
    original: &[u8],
    baseline: &[u8],
    edited: &[u8],
    most: usize,
    reopen: Reopen,
) -> Result<Option<(Vec<u8>, How, bool)>, Error> {
    let (o, b, n) = (
        Package::open(original, most)?,
        Package::open(baseline, most)?,
        Package::open(edited, most)?,
    );
    if strict::is_strict(&o) {
        return Err(Error::Conflict);
    }
    let mut normal = None;
    for how in [How::Woven, How::Coarse, How::PartsReplaced] {
        let carry::Carried { bytes, rough } = match carry::carry(&o, &b, &n, how) {
            Ok(Some(carried)) => carried,
            Ok(None) if check::same(baseline, edited, most) => {
                return Ok(Some((original.to_vec(), How::Untouched, false)))
            }
            _ => continue,
        };
        if check::doubles_slides(original, &bytes, most) {
            continue;
        }
        let Some(seen) = reopen(&bytes) else { continue };
        if check::same(&seen, edited, most) {
            return Ok(Some((bytes, how, rough)));
        }
        let normal = normal.get_or_insert_with(|| reopen(edited));
        if normal
            .as_deref()
            .is_some_and(|normal| check::same(&seen, normal, most))
        {
            return Ok(Some((bytes, how, rough)));
        }
    }
    Ok(None)
}
