// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::document::whole;
use office_core::formula::{point, references};
use office_engine::{formula_problem, functions};
use qmetaobject::prelude::*;
use qmetaobject::QSingletonInit;
use qttypes::{QVariantList, QVariantMap};

#[derive(QObject, Default)]
pub struct Formula {
    base: qt_base_class!(trait QObject),
    problem: qt_method!(fn(&self, text: QString) -> QString),
    references: qt_method!(fn(&self, text: QString) -> QVariantList),
    point: qt_method!(fn(&self, text: QString, caret: i32, last: i32, name: QString) -> QVariantMap),
    functions: qt_method!(fn(&self) -> QVariantList),
}

impl QSingletonInit for Formula {
    fn init(&mut self) {}
}

#[allow(clippy::unused_self)]
impl Formula {
    fn problem(&self, text: QString) -> QString {
        formula_problem(&text.to_string()).unwrap_or_default().into()
    }

    fn references(&self, text: QString) -> QVariantList {
        let found = references(&text.to_string());
        let part = |part: office_core::formula::Reference| {
            QVariant::from(QVariantMap::from([
                ("start", QVariant::from(whole(part.start))),
                ("end", whole(part.end).into()),
                ("sheet", QString::from(part.sheet.unwrap_or_default()).into()),
                ("name", QString::from(part.name).into()),
                ("number", whole(part.number).into()),
            ]))
        };
        found.into_iter().map(part).collect()
    }

    fn point(&self, text: QString, caret: i32, last: i32, name: QString) -> QVariantMap {
        let caret = usize::try_from(caret).unwrap_or_default();
        let last = usize::try_from(last).ok();
        let pointed = point(&text.to_string(), caret, last, &name.to_string());
        pointed.map_or_else(QVariantMap::default, |pointed| {
            QVariantMap::from([
                ("text", QVariant::from(QString::from(pointed.text))),
                ("start", whole(pointed.start).into()),
                ("caret", whole(pointed.caret).into()),
            ])
        })
    }

    fn functions(&self) -> QVariantList {
        let entry = |(name, signature): (String, String)| {
            QVariant::from(QVariantMap::from([
                ("name", QVariant::from(QString::from(name))),
                ("signature", QString::from(signature).into()),
            ]))
        };
        functions().into_iter().map(entry).collect()
    }
}
