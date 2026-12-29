// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{whole, Document, OUT_OF_MEMORY};
use office_engine::{Job, Loss, SaveProblem};
use qmetaobject::prelude::*;
use qttypes::{QVariantList, QVariantMap};

impl Document {
    pub(super) fn save(&mut self) {
        self.start_saving(false);
    }

    pub(super) fn saveOver(&mut self) {
        self.start_saving(true);
    }

    fn start_saving(&mut self, over_changes: bool) {
        let save = Job::Save { over_changes };
        if !self.saving && self.engine.as_ref().is_some_and(|engine| engine.send(save)) {
            self.saving = true;
            self.savingChanged();
        }
    }

    pub(super) fn end_saving(&mut self, outcome: Result<Vec<Loss>, SaveProblem>) {
        self.saving = false;
        self.savingChanged();
        match outcome {
            Ok(lost) => self.saved(QString::default(), losses(&lost)),
            Err(problem) => self.saved(problem.name().into(), QVariantList::default()),
        }
    }

    pub(super) fn give_up_saving(&mut self) {
        self.edited = false;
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
