// SPDX-License-Identifier: LGPL-2.1-or-later
use super::{desk, maps, Document};
use office_core::Link;
use office_engine::{Piece, Target, Title};
use qmetaobject::prelude::*;
use qttypes::{QVariantList, QVariantMap};

impl Document {
    pub(super) fn target(&mut self, name: i32, x: f64, y: f64, reach: f64) -> QVariantMap {
        let found = desk::view(self.number).and_then(|view| view.target(0, (x, y), reach));
        let Some((target, place)) = found else {
            return QVariantMap::default();
        };
        self.places.insert(name, place);
        match target {
            Target::Link(target) => link(&target),
            Target::Note { label, paragraphs } => note(label, &paragraphs),
        }
    }

    pub(super) fn bookmark(&mut self, name: i32, bookmark: QString) -> bool {
        let found = desk::view(self.number).and_then(|view| view.bookmark(&bookmark.to_string()));
        let is_there = found.is_some();
        if let Some(place) = found {
            self.places.insert(name, place);
        }
        is_there
    }

    pub(super) fn shownAt(&self, name: i32) -> QVariantList {
        let place = self.places.get(&name);
        let view = desk::view(self.number);
        place
            .zip(view)
            .map_or_else(QVariantList::default, |(place, view)| maps(&view.shown_at(place)))
    }

    pub(super) fn titles(&self) -> QVariantList {
        let title = |title: Title| -> QVariant {
            QVariantMap::from([
                ("text", string(title.text)),
                ("level", i32::from(title.level).into()),
                ("y", title.y.into()),
            ])
            .into()
        };
        let titles = desk::view(self.number).map_or_else(Vec::new, |view| view.titles());
        titles.into_iter().map(title).collect()
    }

    pub(super) fn titleAbove(&self, name: i32) -> QString {
        let place = self.places.get(&name);
        let view = desk::view(self.number);
        place
            .zip(view)
            .map_or_else(QString::default, |(place, view)| view.title_above(place).into())
    }
}

fn string(text: impl Into<QString>) -> QVariant {
    text.into().into()
}

fn link(link: &Link) -> QVariantMap {
    let named = |named: &Option<String>| ("named", string(named.clone().unwrap_or_default()));
    let address = |address: &String| ("address", string(address.clone()));
    let host = |host: &String| ("host", string(host.clone()));
    let kind = |kind: &str| ("kind", string(kind));
    match link {
        Link::Place(place) => QVariantMap::from([kind("place"), ("place", string(place.clone()))]),
        Link::Web {
            address: opened,
            host: site,
            named: words,
        } => QVariantMap::from([kind("web"), address(opened), host(site), named(words)]),
        Link::Mail {
            address: opened,
            to,
            cc,
            bcc,
            subject,
            named: words,
        } => QVariantMap::from([
            kind("mail"),
            address(opened),
            ("to", string(to.join(", "))),
            ("cc", string(cc.join(", "))),
            ("bcc", string(bcc.join(", "))),
            ("subject", string(subject.clone())),
            named(words),
        ]),
        Link::Hidden {
            address: opened,
            host: site,
            seems,
        } => QVariantMap::from([
            kind("hidden"),
            address(opened),
            host(site),
            ("seems", string(seems.clone().unwrap_or_default())),
        ]),
        Link::Unknown { address: opened } => QVariantMap::from([kind("unknown"), address(opened)]),
    }
}

fn note(label: String, paragraphs: &[Vec<Piece>]) -> QVariantMap {
    let (texts, links) = styled(paragraphs);
    let texts: QVariantList = texts.into_iter().map(string).collect();
    let links: QVariantList = links
        .into_iter()
        .map(|target| QVariant::from(link(target)))
        .collect();
    QVariantMap::from([
        ("kind", string("note")),
        ("label", string(label)),
        ("paragraphs", texts.into()),
        ("links", links.into()),
    ])
}

fn styled(paragraphs: &[Vec<Piece>]) -> (Vec<String>, Vec<&Link>) {
    let mut links = Vec::new();
    let mut texts = Vec::new();
    for pieces in paragraphs {
        let mut text = String::new();
        for piece in pieces {
            let words = escaped(&piece.words);
            if let Some(target) = &piece.link {
                text.push_str(&format!("<a href=\"{}\">{words}</a>", links.len()));
                links.push(target);
            } else {
                text.push_str(&words);
            }
        }
        texts.push(text);
    }
    (texts, links)
}

fn escaped(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '\u{b}' | '\n' => safe.push_str("<br>"),
            _ => safe.push(c),
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_of_a_note_is_never_read_as_markup() {
        let piece = |words: &str, link: Option<Link>| Piece {
            words: words.to_owned(),
            link,
        };
        let target = Link::read("https://x.example/", "");
        let paragraph = vec![
            piece("<b>a</b> & \"c\"\u{b}", None),
            piece("<a href=\"9\">", Some(target.clone())),
        ];
        let paragraphs = [paragraph, vec![piece("d", Some(target.clone()))]];
        let (texts, links) = styled(&paragraphs);
        assert_eq!(
            texts,
            [
                "&lt;b&gt;a&lt;/b&gt; &amp; \"c\"<br><a href=\"0\">&lt;a href=\"9\"&gt;</a>",
                "<a href=\"1\">d</a>"
            ]
        );
        assert_eq!(links, [&target, &target]);
    }
}
