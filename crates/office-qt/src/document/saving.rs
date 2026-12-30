// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{whole, Document, OUT_OF_MEMORY};
use office_engine::{Accepted, Job, Loss, SaveProblem};
use qmetaobject::prelude::*;
use qttypes::{QVariantList, QVariantMap};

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
        self.send_held_save();
        self.savingChanged();
    }

    pub(super) fn send_held_save(&mut self) {
        if self.held_save && !self.isMoving() {
            self.held_save = false;
            if let Some(engine) = &self.engine {
                engine.send(Job::Save(self.accepted.clone()));
            }
        }
    }

    pub(super) fn end_saving(&mut self, outcome: Result<(), SaveProblem>) {
        self.saving = false;
        self.savingChanged();
        match outcome {
            Ok(()) => self.saved(QString::default(), QVariantList::default()),
            Err(problem) => {
                let lost = match &problem {
                    SaveProblem::Lossy(lost) => losses(lost),
                    _ => QVariantList::default(),
                };
                let name = problem.name().into();
                self.accepted = std::mem::take(&mut self.accepted).and(problem);
                self.saved(name, lost);
            }
        }
    }

    pub(super) fn give_up_saving(&mut self) {
        self.edited = false;
        self.held_save = false;
        self.tell_unsaved();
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
            ("kind", QVariant::from(QString::from(loss.kind))),
            ("count", whole(loss.count).into()),
        ])
        .into()
    };
    lost.iter().map(entry).collect()
}
