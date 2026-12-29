// SPDX-License-Identifier: LGPL-2.1-or-later
use office_engine::{Align, Format, Look};
use qmetaobject::prelude::*;
use qttypes::{QVariantList, QVariantMap};

const ALIGNS: [(&str, Align); 4] = [
    ("left", Align::Left),
    ("center", Align::Center),
    ("right", Align::Right),
    ("justify", Align::Justify),
];

pub fn format(name: &str, value: String) -> Option<Format> {
    Some(match name {
        "bold" => Format::Bold,
        "italic" => Format::Italic,
        "underline" => Format::Underline,
        "bullets" => Format::Bullets,
        "color" => Format::Color(value),
        "style" => Format::Style(value),
        "size" => Format::Size(value.parse().ok()?),
        "font" => Format::Font(value),
        "align" => Format::Align(ALIGNS.iter().find(|(name, _)| *name == value)?.1),
        _ => return None,
    })
}

pub fn look(look: &Look) -> QVariantMap {
    let align = ALIGNS.iter().find(|(_, align)| Some(*align) == look.align);
    QVariantMap::from([
        ("bold", QVariant::from(look.bold)),
        ("italic", look.italic.into()),
        ("underline", look.underline.into()),
        ("bullets", look.bullets.into()),
        ("color", string(&look.color)),
        ("style", string(&look.style)),
        ("size", f64::from(look.size).into()),
        ("font", string(&look.font)),
        ("align", string(align.map_or("", |(name, _)| name))),
    ])
}

pub fn styles(styles: Vec<(String, String)>) -> QVariantList {
    let style = |(id, name): (String, String)| -> QVariant {
        QVariantMap::from([("id", string(&id)), ("name", string(&name))]).into()
    };
    styles.into_iter().map(style).collect()
}

fn string(text: &str) -> QVariant {
    QString::from(text).into()
}
