// SPDX-License-Identifier: LGPL-2.1-or-later
use percent_encoding::percent_decode_str;
use std::borrow::Cow;
use url::Url;

const LONGEST_ADDRESS: usize = 8192;
const LONGEST_WORDS: usize = 2000;
const MAIL_FIELDS: [&str; 5] = ["to", "cc", "bcc", "subject", "body"];
const SITE_ENDINGS: [&str; 14] = [
    "com", "org", "net", "edu", "gov", "mil", "int", "info", "biz", "app", "dev", "shop", "online", "example",
];
const FILE_ENDINGS: [&str; 9] = ["js", "ts", "py", "rs", "md", "sh", "cs", "ps", "db"];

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
    let named = names_in(words).find(|name| !same_site(name.host(), &host));
    Some(Link::Web {
        address,
        host,
        named: named.map(Name::into_text),
    })
}

fn mail(url: &Url, words: &str) -> Option<Link> {
    let mut recipients = addresses(url.path());
    let mut subject = String::new();
    let mut fields = Vec::new();
    for field in url.query().unwrap_or_default().split('&') {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        let name = name.to_ascii_lowercase();
        if !MAIL_FIELDS.contains(&name.as_str()) {
            continue;
        }
        match name.as_str() {
            "to" | "cc" | "bcc" => recipients.extend(addresses(value)),
            "subject" => subject = decoded(value).into_owned(),
            _ => {}
        }
        fields.push(format!("{name}={value}"));
    }
    let clean = |text: &String| !text.chars().any(is_unseen);
    if recipients.is_empty() || !recipients.iter().all(clean) || !clean(&subject) {
        return None;
    }
    let query = if fields.is_empty() { "" } else { "?" };
    let known = |name: &Name| match name {
        Name::Mail(address) => recipients.iter().any(|other| other.eq_ignore_ascii_case(address)),
        Name::Site(site) => recipients.iter().any(|other| same_site(site, domain(other))),
    };
    let named = names_in(words).find(|name| !known(name));
    Some(Link::Mail {
        address: format!("mailto:{}{query}{}", url.path(), fields.join("&")),
        named: named.map(Name::into_text),
        recipients,
        subject,
    })
}

fn addresses(list: &str) -> Vec<String> {
    let each = list.split(',').map(|one| decoded(one).trim().to_owned());
    each.filter(|one| !one.is_empty()).collect()
}

fn decoded(text: &str) -> Cow<'_, str> {
    percent_decode_str(text).decode_utf8_lossy()
}

fn domain(address: &str) -> &str {
    address.rsplit('@').next().unwrap_or(address)
}

fn same_site(one: &str, other: &str) -> bool {
    let bare = |host: &str| {
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        host.strip_prefix("www.").map_or(host.clone(), str::to_owned)
    };
    bare(one) == bare(other)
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
        let ending = start.rsplit_once('.')?.1.to_lowercase();
        let country = ending.chars().count() == 2 && ending.chars().all(char::is_alphabetic);
        let site = SITE_ENDINGS.contains(&ending.as_str())
            || country && !FILE_ENDINGS.contains(&ending.as_str())
            || !ending.is_ascii()
            || small.starts_with("www.");
        site.then(|| host_of(&format!("http://{start}")).map(Name::Site))?
    }
}

fn host_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    url.host_str().map(str::to_owned)
}

fn names_in(words: &str) -> impl Iterator<Item = Name> {
    let plain: String = words
        .chars()
        .take(LONGEST_WORDS)
        .filter(|c| !is_unseen(*c) || c.is_whitespace())
        .map(|c| {
            if matches!(c, '。' | '．' | '｡') {
                '.'
            } else {
                c
            }
        })
        .collect();
    let names: Vec<Name> = plain.split_whitespace().filter_map(Name::of).collect();
    names.into_iter()
}

fn is_unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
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
