// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{whole, Document, OUT_OF_MEMORY, READY};
use crate::{desk, recent};
use office_core::drafts::Draft;
use office_engine::{Accepted, Engine, Job, Loss, SaveProblem};
use qmetaobject::prelude::*;
use qttypes::{QVariantList, QVariantMap};
use std::path::{Path, PathBuf};

impl Document {
    pub(super) fn save(&mut self) {
        self.start_saving(Accepted::default());
    }

    pub(super) fn saveOver(&mut self) {
        self.start_saving(self.accepted.clone());
    }

    fn start_saving(&mut self, accepted: Accepted) {
        if self.saving || self.engine.is_none() {
            return;
        }
        self.accepted = accepted;
        self.saving = true;
        self.held_save = true;
        self.send_held();
        self.savingChanged();
    }

    pub(super) fn saveCopy(&mut self, path: QString) {
        self.start_copying(path, Accepted::default());
    }

    pub(super) fn saveCopyOver(&mut self, path: QString) {
        self.start_copying(path, self.accepted.clone());
    }

    fn start_copying(&mut self, path: QString, accepted: Accepted) {
        if self.saving || self.engine.is_none() {
            return;
        }
        self.accepted = accepted;
        self.saving = true;
        self.held_copy = Some(PathBuf::from(path.to_string()));
        self.send_held();
        self.savingChanged();
    }

    pub(super) fn checkFile(&mut self) {
        if self.checking {
            return;
        }
        let sent = |engine: &Engine| engine.send(Job::CheckFile);
        self.checking = self.engine.as_ref().is_some_and(sent);
        self.savingChanged();
    }

    pub(super) fn end_checking(&mut self, as_read: bool) {
        self.checking = false;
        self.savingChanged();
        self.checked(as_read);
    }

    pub(super) fn keepDraft(&mut self) {
        let ready = self.engine.is_some() && self.status.to_string() == READY;
        if !ready || !(self.isUnsaved() || self.has_draft()) {
            return;
        }
        self.drafting = true;
        self.drafted = false;
        self.ask_for_draft();
        self.held_draft = self.typing.borrow().is_holding_back();
        self.savingChanged();
    }

    pub(super) fn send_held(&mut self) {
        let Some(engine) = self.engine.as_ref().filter(|_| !self.isMoving()) else {
            return;
        };
        if std::mem::take(&mut self.held_save) {
            engine.send(Job::Save(self.accepted.clone()));
        }
        if let Some(path) = self.held_copy.take() {
            engine.send(Job::SaveCopy(path, self.accepted.clone()));
        }
        if std::mem::take(&mut self.held_draft) {
            self.ask_for_draft();
        }
    }

    fn ask_for_draft(&mut self) {
        if let Some(engine) = &self.engine {
            engine.send(Job::KeepDraft);
            self.drafts_asked = self.drafts_asked.saturating_add(1);
        }
    }

    pub(super) fn has_draft(&self) -> bool {
        self.draft.as_ref().is_some_and(Draft::exists)
    }

    pub(super) fn end_draft(&mut self, kept: bool, asked: bool) {
        self.note_draft();
        self.draft_failed = !kept;
        if asked {
            self.drafts_asked = self.drafts_asked.saturating_sub(1);
            self.drafting = self.held_draft || self.drafts_asked > 0;
            self.drafted = kept && !self.drafting;
            let name = self.held_name.take_if(|_| !self.drafting);
            if let Some(name) = name.filter(|_| kept) {
                recent::name_place(&self.path.to_string(), name);
            }
            let held = self.held_picture.take_if(|_| !self.drafting);
            if let Some((page, x, y, width)) = held.filter(|_| kept) {
                self.picture(page, x, y, width);
            }
            self.savingChanged();
        }
        if !kept && !self.told_undrafted {
            self.told_undrafted = true;
            self.undrafted();
        }
    }

    pub(super) fn note_draft(&self) {
        if let Some(draft) = &self.draft {
            recent::note_draft(&self.path.to_string(), draft);
        }
    }

    pub(super) fn end_saving(&mut self, outcome: Result<(), SaveProblem>) {
        self.saving = false;
        self.savingChanged();
        match outcome {
            Ok(()) => {
                self.told_undrafted = false;
                self.note_draft();
                let stamp = desk::view(self.number).and_then(|view| view.stamp);
                recent::renew(&self.path.to_string(), stamp);
                self.saved(QString::default(), QVariantList::default());
            }
            Err(problem) => {
                let (name, lost) = self.note_problem(problem);
                self.saved(name, lost);
            }
        }
    }

    pub(super) fn end_copying(&mut self, path: &Path, outcome: Result<(), SaveProblem>) {
        self.saving = false;
        self.savingChanged();
        let path = QString::from(path.to_string_lossy().as_ref());
        let (problem, lost) = outcome
            .err()
            .map_or_else(Default::default, |problem| self.note_problem(problem));
        self.copied(path, problem, lost);
    }

    fn note_problem(&mut self, problem: SaveProblem) -> (QString, QVariantList) {
        let lost = match &problem {
            SaveProblem::Lossy(lost) => losses(lost),
            _ => QVariantList::default(),
        };
        let name = problem.name().into();
        self.accepted = std::mem::take(&mut self.accepted).and(problem);
        (name, lost)
    }

    pub(super) fn give_up_saving(&mut self) {
        self.edited = false;
        self.held_save = false;
        self.held_copy = None;
        self.held_draft = false;
        self.held_picture = None;
        self.held_name = None;
        self.drafts_asked = 0;
        self.drafting = false;
        self.checking = false;
        self.tell_unsaved();
        self.savingChanged();
        if self.saving {
            self.saving = false;
            self.savingChanged();
            self.saved(OUT_OF_MEMORY.into(), QVariantList::default());
        }
    }

    pub(super) fn isUnsaved(&self) -> bool {
        self.edited || self.isWorking()
    }

    pub(super) fn tell_unsaved(&self) {
        let unsaved = self.isUnsaved();
        if self.told_unsaved.replace(unsaved) != unsaved {
            self.savingChanged();
        }
    }
}

fn losses(lost: &[Loss]) -> QVariantList {
    let entry = |loss: &Loss| -> QVariant {
        QVariantMap::from([
            ("kind", QVariant::from(QString::from(&*loss.kind))),
            ("count", whole(loss.count).into()),
        ])
        .into()
    };
    lost.iter().map(entry).collect()
}
