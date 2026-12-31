// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::disk::print;
use crate::session::Change;
use office_core::drafts::{Draft, Loss, Losses, Source};
use serde_json::Value;
use std::fs;
use std::io::{ErrorKind, Result};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

const HEAP_PER_BYTE: u64 = 16;

type Steps = Vec<(u64, Change)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dropped {
    LikeTheFile,
    KeptInACopy,
}

#[derive(Clone, Copy)]
pub(crate) struct Heap {
    pub bytes: u64,
    pub used: fn() -> u64,
}

impl Heap {
    fn has_room_for(self, file: u64) -> bool {
        file.saturating_mul(HEAP_PER_BYTE) < self.bytes.saturating_sub((self.used)())
    }
}

struct Place {
    draft: Draft,
    heap: Heap,
    source: Source,
    accepted: Vec<Loss>,
    base: Option<u64>,
    made_of_file: bool,
    noted: Vec<u64>,
}

impl Place {
    fn is_ahead_of(&self, step: u64) -> bool {
        self.noted.last().is_some_and(|newest| *newest > step) && self.draft.exists()
    }

    fn note(&mut self, steps: &Steps) -> Result<()> {
        let numbers = numbers(steps);
        if numbers == self.noted {
            return Ok(());
        }
        if steps.is_empty() && self.made_of_file {
            self.draft.discard()?;
            self.made_of_file = false;
        } else if self.draft.exists() {
            self.room_for(self.draft.size()?)?;
            self.draft.add_steps(&to_values(steps)?)?;
        } else {
            self.start_with(&to_values(steps)?)?;
            self.made_of_file = true;
        }
        self.noted = numbers;
        Ok(())
    }

    fn start_with(&self, steps: &[Value]) -> Result<()> {
        self.room_for(fs::metadata(&self.source.path)?.len())?;
        let bytes = fs::read(&self.source.path)?;
        if print(&bytes) != self.source.print {
            return Err(ErrorKind::InvalidData.into());
        }
        let bytes = keep::transitional(&bytes).unwrap_or(bytes);
        let losses = Losses {
            lost: Vec::new(),
            accepted: self.accepted.clone(),
        };
        self.draft
            .write_with_steps(&self.source, &bytes, &bytes, &losses, steps)
    }

    fn room_for(&self, bytes: u64) -> Result<()> {
        let fits = self.heap.has_room_for(bytes);
        fits.then_some(()).ok_or_else(|| ErrorKind::OutOfMemory.into())
    }
}

fn numbers(steps: &Steps) -> Vec<u64> {
    steps.iter().map(|(number, _)| *number).collect()
}

fn to_values(steps: &Steps) -> Result<Vec<Value>> {
    let values: serde_json::Result<_> = steps.iter().map(|(_, step)| serde_json::to_value(step)).collect();
    Ok(values?)
}

pub(crate) fn from_values(steps: Vec<Value>) -> Vec<Change> {
    let changes: serde_json::Result<_> = steps.into_iter().map(serde_json::from_value).collect();
    changes.unwrap_or_default()
}

fn repeatable(steps: &[(u64, Change)]) -> Steps {
    let mut found = Steps::new();
    for (number, change) in steps {
        match change {
            Change::Undo | Change::Redo => return Steps::new(),
            Change::TakeBack => take_back(&mut found),
            change if change.is_only_a_copy() => {}
            change if change.keeps_places() => found.push((*number, change.clone())),
            _ => {
                let undone = |(_, change): &(u64, Change)| matches!(change, Change::Undo | Change::Redo);
                return if steps.iter().any(undone) {
                    Steps::new()
                } else {
                    found
                };
            }
        }
    }
    found
}

fn take_back(steps: &mut Steps) {
    let Some((_, Change::Lend { page, cell, .. })) = steps.last().cloned() else {
        return;
    };
    let is_this = |change: &Change| matches!(change, Change::Lend { page: on, cell: at, .. } if *on == page && *at == cell);
    while steps.last().is_some_and(|(_, change)| is_this(change)) {
        steps.pop();
    }
}

#[derive(Clone, Default)]
pub(crate) struct Keeper {
    place: Arc<Mutex<Option<Place>>>,
    heard: Arc<Mutex<Steps>>,
}

impl Keeper {
    fn place(&self) -> MutexGuard<'_, Option<Place>> {
        self.place.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn heard(&self) -> MutexGuard<'_, Steps> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn repeatable_after(&self, step: u64) -> Steps {
        let later: Steps = self
            .heard()
            .iter()
            .filter(|(number, _)| *number > step)
            .cloned()
            .collect();
        repeatable(&later)
    }

    fn forget_until(&self, step: u64) {
        self.heard().retain(|(number, _)| *number > step);
    }

    pub fn open(&self, draft: Draft, heap: Heap, source: Source, accepted: &[Loss], steps: &[Change]) {
        if !steps.is_empty() {
            *self.heard() = (1..).zip(steps.iter().cloned()).collect();
        }
        *self.place() = Some(Place {
            draft,
            heap,
            source,
            accepted: accepted.to_vec(),
            base: Some(0),
            made_of_file: false,
            noted: (1..).take(steps.len()).collect(),
        });
    }

    pub fn hear(&self, number: u64, change: &Change) {
        let mut heard = self.heard();
        if heard.last().is_none_or(|(newest, _)| number > *newest) {
            heard.push((number, change.clone()));
        }
    }

    pub fn note_steps(&self) {
        if let Some(place) = &mut *self.place() {
            if let Some(base) = place.base {
                place.note(&self.repeatable_after(base)).unwrap_or_default();
            }
        }
    }

    pub fn settle(&self, step: u64) {
        let mut held = self.place();
        let Some(place) = held.as_mut().filter(|place| place.base.is_some()) else {
            return;
        };
        self.forget_until(step);
        place.base = Some(step);
        if !place.noted.is_empty() {
            place.note(&self.repeatable_after(step)).unwrap_or_default();
        }
        drop(held);
    }

    pub fn write(&self, step: u64, source: Source, original: &[u8], edited: &[u8], losses: &Losses) -> bool {
        let mut held = self.place();
        let Some(place) = &mut *held else {
            return false;
        };
        let later = self.repeatable_after(step);
        let written = to_values(&later).and_then(|steps| {
            place
                .draft
                .write_with_steps(&source, original, edited, losses, &steps)
        });
        if written.is_ok() {
            self.forget_until(step);
            place.source = source;
            place.base = Some(step);
            place.made_of_file = false;
            place.noted = numbers(&later);
        }
        drop(held);
        written.is_ok()
    }

    pub fn announce(&self, step: u64, print: u64) {
        if let Some(place) = self.place().as_ref().filter(|place| !place.is_ahead_of(step)) {
            place.draft.announce(print).unwrap_or_default();
        }
    }

    pub fn drop_draft(&self, step: u64, source: Source, accepted: &[Loss], state: Dropped) -> bool {
        let mut held = self.place();
        let Some(place) = &mut *held else {
            return true;
        };
        place.source = source;
        accepted.clone_into(&mut place.accepted);
        let was_ahead = place.is_ahead_of(step);
        if place.draft.discard().is_err() {
            return false;
        }
        place.noted.clear();
        place.made_of_file = false;
        place.base = (state == Dropped::LikeTheFile).then_some(step);
        if place.base.is_some() {
            self.forget_until(step);
            if was_ahead {
                place.note(&self.repeatable_after(step)).unwrap_or_default();
            }
        }
        drop(held);
        true
    }
}

#[cfg(test)]
mod tests;
