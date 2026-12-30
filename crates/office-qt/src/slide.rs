// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::document::{map, whole};
use office_engine::{Blank, OnSlide, SlideStep};
use qmetaobject::prelude::*;
use qttypes::{QVariantList, QVariantMap};

pub fn step(name: &str, value: String) -> Option<SlideStep> {
    Some(match name {
        "new" => SlideStep::New,
        "duplicate" => SlideStep::Duplicate,
        "hide" => SlideStep::Hide,
        "delete" => SlideStep::Delete,
        "move" => SlideStep::Move(value.parse().ok()?),
        "background" => SlideStep::Background(value),
        "type" => SlideStep::Type,
        "leave" => SlideStep::Leave,
        _ => return None,
    })
}

pub fn on_slide(slide: &OnSlide) -> QVariantMap {
    let mut shown = QVariantMap::from([
        ("page", QVariant::from(whole(slide.page))),
        ("revision", whole(slide.revision).into()),
        ("held", slide.held.into()),
        ("hidden", slide.hidden.into()),
        ("background", QString::from(slide.background.as_str()).into()),
        ("backgroundKind", QString::from(slide.background_kind).into()),
        ("blanks", blanks(&slide.blanks).into()),
    ]);
    if let Some(frame) = &slide.frame {
        shown.insert("frame".into(), map(frame).into());
    }
    shown
}

fn blanks(blanks: &[Blank]) -> QVariantList {
    let blank = |blank: &Blank| -> QVariant {
        QVariantMap::from([
            ("kind", QVariant::from(QString::from(blank.kind))),
            ("area", map(&blank.area).into()),
        ])
        .into()
    };
    blanks.iter().map(blank).collect()
}
