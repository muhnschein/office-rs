// SPDX-License-Identifier: LGPL-2.1-or-later
use percent_encoding::percent_decode_str;
use std::borrow::Cow;
use url::Url;

const LONGEST_ADDRESS: usize = 8192;
const LONGEST_WORDS: usize = 2000;
const SITE_ENDINGS: [&str; 14] = [
    "com", "org", "net", "edu", "gov", "mil", "int", "info", "biz", "app", "dev", "shop", "online", "example",
];
const FILE_ENDINGS: [&str; 14] = [
    "js", "ts", "py", "rs", "md", "sh", "cs", "ps", "db", "go", "gz", "hs", "kt", "vb",
];
const PRODUCTS: [&str; 3] = ["asp.net", "vb.net", "ado.net"];
const FOREIGN_ENDINGS: [&str; 28] = [
    "рф",
    "рус",
    "москва",
    "сайт",
    "онлайн",
    "дети",
    "орг",
    "ком",
    "укр",
    "бел",
    "срб",
    "мкд",
    "мон",
    "қаз",
    "бг",
    "ею",
    "ελ",
    "ευ",
    "中国",
    "中國",
    "香港",
    "台湾",
    "台灣",
    "한국",
    "ไทย",
    "भारत",
    "ישראל",
    "السعودية",
];
const LOOKALIKES: [(char, char); 17] = [
    ('а', 'a'),
    ('в', 'b'),
    ('с', 'c'),
    ('ԁ', 'd'),
    ('е', 'e'),
    ('ɡ', 'g'),
    ('һ', 'h'),
    ('і', 'i'),
    ('ј', 'j'),
    ('м', 'm'),
    ('ո', 'n'),
    ('о', 'o'),
    ('ο', 'o'),
    ('р', 'p'),
    ('ѕ', 's'),
    ('т', 't'),
    ('ν', 'v'),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Place(String),
    Web {
        address: String,
        host: String,
        named: Option<String>,
    },
    Mail {
        address: String,
        recipients: Vec<String>,
        subject: String,
        named: Option<String>,
    },
    Hidden {
        address: String,
        host: String,
        seems: Option<String>,
    },
    Unknown {
        address: String,
    },
}

impl Link {
    pub fn read(target: &str, words: &str) -> Link {
        let target = target.trim();
        if let Some(place) = target.strip_prefix('#') {
            return Link::Place(place.to_owned());
        }
        let known = (target.len() <= LONGEST_ADDRESS)
            .then(|| Url::parse(target).ok())
            .flatten()
            .and_then(|url| match url.scheme() {
                "http" | "https" => web(&url, words),
                "mailto" => mail(&url, words),
                _ => None,
            });
        known.unwrap_or_else(|| Link::Unknown {
            address: shown(target.chars().take(LONGEST_WORDS)),
        })
    }
}

fn web(url: &Url, words: &str) -> Option<Link> {
    let host = url.host_str().filter(|host| !host.is_empty())?.to_owned();
    let address = url.as_str().to_owned();
    if !url.username().is_empty() || url.password().is_some() {
        let name = decoded(url.username());
        return Some(Link::Hidden {
            address,
            host,
            seems: name.contains('.').then(|| shown(name.chars())),
        });
    }
    let named = names_in(words).find(|name| !leads_to(name.host(), &host));
    Some(Link::Web {
        address,
        host,
        named: named.map(Name::into_text),
    })
}

fn mail(url: &Url, words: &str) -> Option<Link> {
    let mut recipients = addresses(url.path())?;
    let mut subject = String::new();
    let mut fields: Vec<(String, &str)> = Vec::new();
    for field in url.query().unwrap_or_default().split('&') {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        let name = name.to_ascii_lowercase();
        let again = || fields.iter().any(|(other, _)| *other == name);
        match name.as_str() {
            "to" | "cc" | "bcc" => recipients.extend(addresses(value)?),
            "subject" if !again() => subject = decoded(value).into_owned(),
            "body" if !again() => {}
            _ => continue,
        }
        fields.push((name, value));
    }
    if recipients.is_empty() || subject.chars().any(|c| c.is_control() || turns(c)) {
        return None;
    }
    let known = |name: &Name| match name {
        Name::Mail(address) => recipients.iter().any(|other| other.eq_ignore_ascii_case(address)),
        Name::Site(site) => recipients.iter().any(|other| leads_to(site, domain(other))),
    };
    let named = names_in(words).find(|name| !known(name));
    let mut address = format!("mailto:{}", url.path());
    for (at, (name, value)) in fields.iter().enumerate() {
        address.push(if at == 0 { '?' } else { '&' });
        address.push_str(&format!("{name}={value}"));
    }
    Some(Link::Mail {
        address,
        named: named.map(Name::into_text),
        recipients,
        subject,
    })
}

fn addresses(list: &str) -> Option<Vec<String>> {
    let each = list.split(',').map(decoded);
    let filled = each.filter(|one| !one.trim().is_empty());
    filled.map(|one| address(one.trim())).collect()
}

fn address(text: &str) -> Option<String> {
    let (user, host) = text.split_once('@')?;
    let strange = |c: char| c.is_whitespace() || is_unseen(c) || "\"<>".contains(c);
    if user.is_empty() || host.contains('@') || text.chars().any(strange) {
        return None;
    }
    Some(format!("{user}@{}", host_of(&format!("http://{host}/"))?))
}

fn decoded(text: &str) -> Cow<'_, str> {
    percent_decode_str(text).decode_utf8_lossy()
}

fn domain(address: &str) -> &str {
    address.rsplit('@').next().unwrap_or(address)
}

fn leads_to(name: &str, host: &str) -> bool {
    let bare = |host: &str| {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        host.strip_prefix("www.").map_or(host.clone(), str::to_owned)
    };
    let (name, host) = (bare(name), bare(host));
    host.strip_suffix(&name)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

enum Name {
    Site(String),
    Mail(String),
}

impl Name {
    fn host(&self) -> &str {
        match self {
            Name::Site(host) => host,
            Name::Mail(address) => domain(address),
        }
    }

    fn into_text(self) -> String {
        match self {
            Name::Site(text) | Name::Mail(text) => text,
        }
    }

    fn of(word: &str) -> Option<Name> {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let small = word.to_lowercase();
        if small.starts_with("http://") || small.starts_with("https://") {
            return host_of(word).map(Name::Site);
        }
        let start = word.split(['/', '?', '#', ':']).next()?;
        if let Some((user, host)) = start.rsplit_once('@') {
            let host = host_of(&format!("http://{host}"))?;
            return host.contains('.').then(|| Name::Mail(format!("{user}@{host}")));
        }
        let (before, ending) = start.rsplit_once('.')?;
        let site = small.starts_with("www.")
            || !next_sentence(before, ending) && !PRODUCTS.contains(&small.as_str()) && ends_a_site(ending);
        site.then(|| host_of(&format!("http://{start}")).map(Name::Site))?
    }
}

fn next_sentence(before: &str, ending: &str) -> bool {
    let word = before.rsplit('.').next().unwrap_or(before);
    ending.chars().count() == 2
        && ending.starts_with(char::is_uppercase)
        && ending.ends_with(char::is_lowercase)
        && word.starts_with(char::is_lowercase)
}

fn ends_a_site(ending: &str) -> bool {
    let ending = ending.to_lowercase();
    if FOREIGN_ENDINGS.contains(&ending.as_str()) {
        return true;
    }
    let latin = |c: char| {
        LOOKALIKES
            .iter()
            .find(|(like, _)| *like == c)
            .map_or(c, |(_, latin)| *latin)
    };
    let plain: String = ending.chars().map(latin).collect();
    let country = plain.len() == 2 && plain.chars().all(|c| c.is_ascii_alphabetic());
    SITE_ENDINGS.contains(&plain.as_str())
        || country && !FILE_ENDINGS.contains(&plain.as_str())
        || ending.chars().any(|c| c.is_ascii_alphabetic()) && !ending.is_ascii()
}

fn host_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    url.host_str().map(str::to_owned)
}

fn names_in(words: &str) -> impl Iterator<Item = Name> {
    let seen = words
        .chars()
        .filter(|c| c.is_whitespace() || !is_unseen(*c) && !adds_nothing(*c));
    let seen: Vec<char> = seen.take(LONGEST_WORDS).collect();
    let mut plain = String::new();
    for (at, c) in seen.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|before| seen.get(before));
        let beside = [before, seen.get(at + 1)];
        let latin = |c: Option<&char>| c.is_some_and(char::is_ascii_alphanumeric);
        if before
            .is_some_and(|before| unspaced(*before) && latin(Some(c)) || latin(Some(before)) && unspaced(*c))
        {
            plain.push(' ');
        }
        plain.push(match c {
            '．' | '․' | '﹒' => '.',
            '。' | '｡' if beside.into_iter().all(latin) => '.',
            '。' | '｡' | '‘' | '’' | '\'' | '–' | '—' | ',' | ';' | '|' => ' ',
            _ => *c,
        });
    }
    if words.chars().any(turns) {
        let turned: String = plain.chars().rev().collect();
        plain.push(' ');
        plain.push_str(&turned);
    }
    let names: Vec<Name> = plain.split_whitespace().filter_map(Name::of).collect();
    names.into_iter()
}

fn unspaced(c: char) -> bool {
    matches!(c, '\u{e00}'..='\u{e7f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')
}

fn turns(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn adds_nothing(c: char) -> bool {
    matches!(
        c,
        '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}'
    )
}

fn is_unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

fn shown(text: impl Iterator<Item = char>) -> String {
    let seen = |c: char| {
        if is_unseen(c) {
            char::REPLACEMENT_CHARACTER
        } else {
            c
        }
    };
    text.map(seen).collect()
}

#[cfg(test)]
mod tests;
