// SPDX-License-Identifier: LGPL-2.1-or-later
use percent_encoding::percent_decode_str;
use std::borrow::Cow;
use std::str::Chars;
use unicode_normalization::UnicodeNormalization;
use url::Url;

const LONGEST_ADDRESS: usize = 8192;
const LONGEST_SHOWN: usize = 2000;
pub const RIGHT_TO_LEFT: char = '\u{202e}';
const SITE_ENDINGS: [&str; 21] = [
    "com", "org", "net", "edu", "gov", "mil", "int", "info", "biz", "app", "dev", "shop", "online",
    "example", "bank", "xyz", "site", "store", "cloud", "club", "live",
];
const COUNTRIES: &str = "ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd be bf bg bh bi bj bm bn bo br bs \
    bt bw by bz ca cc cd cf cg ch ci ck cl cm cn co cr cu cv cw cx cy cz de dj dk dm do dz ec ee eg er es et eu fi fj \
    fk fm fo fr ga gd ge gf gg gh gi gl gm gn gp gq gr gs gt gu gw gy hk hm hn hr ht hu id ie il im in io iq ir is it \
    je jm jo jp ke kg kh ki km kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma mc me mg mh mk ml mm mn mo mp mq \
    mr ms mt mu mv mw mx my mz na nc ne nf ng ni nl no np nr nu nz om pa pe pf pg ph pk pl pm pn pr pt pw qa re ro ru \
    rw sa sb sc sd se sg si sk sl sm sn so sr ss st su sv sx sy sz tc td tf tg th tj tk tl tm tn to tr tt tv tw tz ua \
    ug uk us uy uz va vc ve vg vi vn vu wf ws ye yt za zm zw";
const PRODUCTS: [&str; 3] = ["asp.net", "vb.net", "ado.net"];
const FOREIGN_ENDINGS: [&str; 20] = [
    "рф",
    "укр",
    "бел",
    "срб",
    "мкд",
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
        to: Vec<String>,
        cc: Vec<String>,
        bcc: Vec<String>,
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
    #[must_use]
    pub fn read(target: &str, words: &str) -> Self {
        let target = target.trim();
        if let Some(place) = target.strip_prefix('#') {
            return Self::Place(place.to_owned());
        }
        let known = (target.len() <= LONGEST_ADDRESS)
            .then(|| Url::parse(target).ok())
            .flatten()
            .and_then(|url| match url.scheme() {
                "http" | "https" => web(&url, words),
                "mailto" => mail(&url, words),
                _ => None,
            });
        known.unwrap_or_else(|| Self::Unknown {
            address: shown(target.chars().take(LONGEST_SHOWN)),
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
    let named = names_in(words)
        .into_iter()
        .find(|name| !leads_to(name.host(), &host));
    Some(Link::Web {
        address,
        host,
        named: named.map(Name::into_text),
    })
}

fn mail(url: &Url, words: &str) -> Option<Link> {
    let mut to = addresses(url.path())?;
    let (mut cc, mut bcc) = (Vec::new(), Vec::new());
    let mut subject = String::new();
    let mut fields: Vec<(String, &str)> = Vec::new();
    for field in url.query().unwrap_or_default().split('&') {
        let (name, value) = field.split_once('=').unwrap_or((field, ""));
        let name = name.to_ascii_lowercase();
        let again = || fields.iter().any(|(other, _)| *other == name);
        match name.as_str() {
            "to" => to.extend(addresses(value)?),
            "cc" => cc.extend(addresses(value)?),
            "bcc" => bcc.extend(addresses(value)?),
            "subject" if !again() => subject = decoded(value).into_owned(),
            "body" if !again() => {}
            _ => continue,
        }
        fields.push((name, value));
    }
    let everyone = || to.iter().chain(&cc).chain(&bcc);
    if everyone().next().is_none() || subject.chars().any(breaks_a_line) {
        return None;
    }
    let known = |name: &Name| match name {
        Name::Mail(address) => everyone().any(|other| other.eq_ignore_ascii_case(address)),
        Name::Site(site) => everyone().any(|other| leads_to(site, domain(other))),
    };
    let named = names_in(words).into_iter().find(|name| !known(name));
    let mut address = format!("mailto:{}", url.path());
    for (at, (name, value)) in fields.iter().enumerate() {
        address.push(if at == 0 { '?' } else { '&' });
        address.extend([name.as_str(), "=", value]);
    }
    Some(Link::Mail {
        address,
        named: named.map(Name::into_text),
        to,
        cc,
        bcc,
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
    let strange = |c: char| c.is_whitespace() || is_unseen(c) || "\"<>%＠﹫".contains(c);
    if user.is_empty() || text.chars().any(strange) || host.contains(['@', '/', '\\', '?', '#', ':']) {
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
        host.strip_prefix("www.").unwrap_or(&host).to_owned()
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
            Self::Site(host) => host,
            Self::Mail(address) => domain(address),
        }
    }

    fn into_text(self) -> String {
        match self {
            Self::Site(text) | Self::Mail(text) => text,
        }
    }

    fn mailbox(user: &str, host: &str, mut after: Chars) -> Option<Self> {
        let mut user = user.trim_start_matches('.');
        while let Some(first) = user.chars().next().filter(|c| !c.is_alphanumeric()) {
            let closed = after.next() == Some(if first == '{' { '}' } else { first });
            if !closed && !"'`".contains(first) {
                break;
            }
            user = user.strip_prefix(first)?;
        }
        let host = host_of(&format!("http://{host}"))?;
        (host.contains('.') && !user.is_empty()).then(|| Self::Mail(format!("{user}@{host}")))
    }

    fn of(token: &str, after_scheme: bool, alone: bool) -> Option<Self> {
        let token = token.trim_matches(|c: char| !c.is_alphanumeric());
        let site = |host: &str| host_of(&format!("http://{host}")).map(Name::Site);
        let small = token.to_lowercase();
        if after_scheme && !small.is_empty() || small.starts_with("www.") {
            return site(token);
        }
        let (before, ending) = token.rsplit_once('.')?;
        if PRODUCTS.contains(&small.as_str()) || !alone && next_sentence(before, ending) {
            return None;
        }
        if ends_a_site(ending) {
            return site(token);
        }
        let (ending, _) = ending.split_once('-')?;
        ends_a_site(ending).then(|| site(&format!("{before}.{ending}")))?
    }
}

fn next_sentence(before: &str, ending: &str) -> bool {
    let word = before.rsplit('.').next().unwrap_or(before);
    let one_letter = word.chars().count() == 1;
    ending.starts_with(char::is_uppercase)
        && ending.ends_with(char::is_lowercase)
        && (word.starts_with(char::is_lowercase) || one_letter)
}

fn ends_a_site(ending: &str) -> bool {
    let ending = ending.to_lowercase();
    let latin = |c: char| {
        LOOKALIKES
            .iter()
            .find(|(like, _)| *like == c)
            .map_or(c, |(_, latin)| *latin)
    };
    let plain: String = ending.chars().map(latin).collect();
    let known = |endings: &[&str]| endings.contains(&plain.as_str());
    let country = COUNTRIES.split(' ').any(|country| country == plain);
    country
        || known(&SITE_ENDINGS)
        || FOREIGN_ENDINGS.contains(&ending.as_str())
        || ending.starts_with("xn--")
}

fn host_of(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    url.host_str().map(str::to_owned)
}

fn names_in(words: &str) -> Vec<Name> {
    let seen = words
        .chars()
        .filter(|c| c.is_whitespace() || !is_unseen(*c) && !adds_nothing(*c));
    let mut plain = spaced(&seen.nfkc().collect::<Vec<char>>());
    if words.contains(RIGHT_TO_LEFT) {
        let turned: String = plain.chars().rev().collect();
        plain.push(' ');
        plain.push_str(&turned);
    }
    let alone = plain.split_whitespace().nth(1).is_none();
    plain
        .split_whitespace()
        .flat_map(|word| names_of(word, alone))
        .collect()
}

fn names_of(word: &str, alone: bool) -> Vec<Name> {
    let mut names = Vec::new();
    let mut after_scheme = false;
    let ends_it = |c: char| !in_a_name(c);
    let (mut at, mut mailbox_from) = (0_usize, 0);
    for piece in word.split_inclusive(ends_it) {
        let from = at;
        at = from.saturating_add(piece.len());
        let token = piece.trim_end_matches(ends_it);
        let end = piece.chars().next_back().filter(|c| ends_it(*c));
        if token.is_empty() {
            if !end.is_some_and(in_a_mailbox) {
                mailbox_from = at;
            }
            continue;
        }
        if end == Some(':')
            && ["http", "https"]
                .iter()
                .any(|scheme| token.eq_ignore_ascii_case(scheme))
        {
            after_scheme = true;
            continue;
        }
        if after_scheme {
            mailbox_from = from;
        }
        let mailbox = token.rsplit_once('@').and_then(|(user, host)| {
            let host = host.trim_end_matches(|c: char| !c.is_alphanumeric());
            let (before, rest) = word.split_at_checked(from.saturating_add(user.len()))?;
            let after = rest.strip_prefix('@')?.strip_prefix(host)?.chars();
            Name::mailbox(before.get(mailbox_from..)?, host, after)
        });
        let name = mailbox.or_else(|| Name::of(token, after_scheme, alone));
        after_scheme = false;
        if name.is_some() || !end.is_some_and(in_a_mailbox) {
            mailbox_from = at;
        }
        if let Some(name) = name {
            names.push(name);
            if matches!(end, Some('/' | '?' | '#' | ':')) {
                break;
            }
        }
    }
    names
}

fn spaced(letters: &[char]) -> String {
    let mut plain = String::new();
    let latin = |c: Option<&char>| c.is_some_and(char::is_ascii_alphanumeric);
    for (at, c) in letters.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|before| letters.get(before));
        let after = at.checked_add(1).and_then(|after| letters.get(after));
        let new_script =
            |before: &char| unspaced(*before) && latin(Some(c)) || latin(Some(before)) && unspaced(*c);
        let dots = *c == '.' && before == Some(&'.');
        if dots || before.is_some_and(new_script) {
            plain.push(' ');
        }
        plain.push(match c {
            '。' if latin(before) && latin(after) => '.',
            _ => *c,
        });
    }
    plain
}

fn in_a_name(c: char) -> bool {
    c.is_alphanumeric() || ".-_@+".contains(c)
}

fn in_a_mailbox(c: char) -> bool {
    in_a_name(c) || "!#$%&'*/=?^`{|}~".contains(c)
}

#[must_use]
pub fn goes_on_in_a_name(c: char) -> bool {
    let dot = "．｡。․﹒＠".contains(c);
    in_a_name(c) && !unspaced(c) || dot || !c.is_whitespace() && (is_unseen(c) || adds_nothing(c))
}

fn adds_nothing(c: char) -> bool {
    matches!(
        c,
        '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}'
    )
}

fn unspaced(c: char) -> bool {
    matches!(c, '\u{e00}'..='\u{e7f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}')
}

fn breaks_a_line(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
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
