// SPDX-License-Identifier: LGPL-2.1-or-later
use gridcraft_engine::core::parse::canonical_typed_input;
use gridcraft_engine::core::region::{default_region, find, DateOrder, Grouping};
use gridcraft_engine::core::{CellRef, Region};
use gridcraft_engine::model::Workbook;
use std::sync::{Mutex, PoisonError};

const HARD_SPACE: char = '\u{a0}';
const NO_LOCALE: &str = "C";
const NO_LCID: u16 = 0x1000;
const MOST_REGIONS: usize = 64;

static BUILT: Mutex<Vec<(Locale, &'static Region)>> = Mutex::new(Vec::new());

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locale {
    pub tag: String,
    pub decimal: char,
    pub group: char,
    pub short_date: String,
    pub long_date: String,
    pub time: String,
    pub months: Vec<String>,
    pub months_with_day: Vec<String>,
    pub short_months: Vec<String>,
    pub days_from_sunday: Vec<String>,
    pub short_days_from_sunday: Vec<String>,
    pub am_pm: [String; 2],
    pub currency: String,
    pub one_in_currency: String,
}

impl Locale {
    pub(crate) fn region(&self) -> &'static Region {
        if let Some(known) = find(&self.tag) {
            return known;
        }
        if self.tag == NO_LOCALE {
            return default_region();
        }
        let mut built = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, region)) = built.iter().find(|(locale, _)| locale == self) {
            return region;
        }
        if built.len() >= MOST_REGIONS {
            return default_region();
        }
        let region = self
            .build()
            .map_or_else(default_region, |region| Box::leak(Box::new(region)));
        built.push((self.clone(), region));
        region
    }

    fn build(&self) -> Option<Region> {
        let (decimal, group) = marks(self.decimal, self.group)?;
        let short_date = DateCode::of(&self.short_date);
        let long_date = DateCode::of(&self.long_date);
        let order = short_date.order()?;
        if !long_date.is_whole() {
            return None;
        }
        let months = names::<12>(&self.months)?;
        let with_day = names::<12>(&self.months_with_day)?;
        let clock = clock(&self.time);
        let currency = Currency::of(self);
        Some(Region {
            tag: kept(self.tag.replace('_', "-")),
            name: kept(self.tag.replace('_', "-")),
            lcid: NO_LCID,
            decimal,
            group: group.unwrap_or(HARD_SPACE),
            grouping: self.grouping(group),
            date_order: order,
            date_sep: short_date.separator(),
            time_sep: ':',
            datetime: kept(format!("{} {}", short_date.code, clock.of_a_whole_day)),
            short_date: kept(short_date.code),
            long_date: kept(long_date.code),
            long_time: kept(clock.short.replace("mm", "mm:ss")),
            short_time: kept(clock.short),
            months,
            months_abbr: names(&self.short_months)?,
            months_genitive: (with_day != months).then_some(with_day),
            weekdays: names(&self.days_from_sunday)?,
            weekdays_abbr: names(&self.short_days_from_sunday)?,
            am_pm: names(&self.am_pm).unwrap_or(default_region().am_pm),
            currency_format: kept(currency.around("#,##0.00", "#,##0")),
            currency_format_int: kept(currency.around("#,##0", "#,##0")),
            currency: kept(currency.symbol),
        })
    }

    fn grouping(&self, group: Option<char>) -> Grouping {
        let land = self.tag.rsplit(['_', '-']).next().unwrap_or_default();
        match (group, land) {
            (None, _) => Grouping::None,
            (Some(_), "IN" | "BD" | "NP") => Grouping::Indian,
            (Some(_), _) => Grouping::Thousands,
        }
    }
}

pub fn typed(text: &str, book: &Workbook) -> String {
    let plain = without_closing_dot(text, book.region);
    let text = plain.as_deref().unwrap_or(text);
    canonical_typed_input(text, book.date_system, book.region).unwrap_or_else(|| text.to_owned())
}

pub fn typed_into(text: &str, book: &Workbook, sheet: usize, cell: CellRef) -> String {
    let keeps_text = book
        .sheet(sheet)
        .is_some_and(|sheet| book.styles.get(sheet.style_id(cell)).num_fmt.as_str() == "@");
    if keeps_text {
        text.to_owned()
    } else {
        typed(text, book)
    }
}

fn without_closing_dot(text: &str, region: &Region) -> Option<String> {
    if region.date_sep != '.' {
        return None;
    }
    let mut parts = text.splitn(4, '.');
    let mut number = || {
        let part = parts.next()?.trim();
        let digits = !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
        digits.then_some(part)
    };
    let (first, second, third) = (number()?, number()?, number()?);
    let rest = parts.next()?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| format!("{first}.{second}.{third}{rest}"))
}

fn marks(decimal: char, group: char) -> Option<(char, Option<char>)> {
    let decimal = match decimal {
        '.' | ',' => decimal,
        '\u{66b}' => '.',
        _ => return None,
    };
    let group = match group {
        ' ' | '\u{2009}' | '\u{202f}' | HARD_SPACE => Some(HARD_SPACE),
        '\'' | '\u{2019}' => Some('\''),
        '\u{66c}' => Some(','),
        '.' | ',' => Some(group),
        _ => None,
    };
    (group != Some(decimal)).then_some((decimal, group))
}

fn readable(text: &str) -> String {
    let unseen = |c: char| c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}');
    text.chars()
        .filter(|&c| !unseen(c))
        .collect::<String>()
        .trim()
        .to_owned()
}

fn kept(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn names<const N: usize>(names: &[String]) -> Option<[&'static str; N]> {
    let names: Vec<String> = names.iter().map(|name| readable(name)).collect();
    if names.len() != N || names.iter().any(String::is_empty) {
        return None;
    }
    let mut kept_names = [""; N];
    for (place, name) in kept_names.iter_mut().zip(names) {
        *place = kept(name);
    }
    Some(kept_names)
}

#[derive(Default)]
struct DateCode {
    code: String,
    fields: Vec<char>,
}

impl DateCode {
    fn of(pattern: &str) -> DateCode {
        let pattern = readable(pattern);
        let mut date = DateCode::default();
        let mut quoted = false;
        let mut letters = pattern.chars().peekable();
        while let Some(letter) = letters.next() {
            match letter {
                '\'' if letters.next_if_eq(&'\'').is_some() => date.literal('\''),
                '\'' => quoted = !quoted,
                'd' | 'M' | 'y' if !quoted => {
                    let mut count = 1;
                    while letters.next_if_eq(&letter).is_some() {
                        count += 1;
                    }
                    date.field(letter, count);
                }
                _ => date.literal(letter),
            }
        }
        date
    }

    fn field(&mut self, letter: char, count: usize) {
        let field = letter.to_ascii_lowercase();
        let count = if field == 'y' { 4 } else { count.min(4) };
        self.code.extend(std::iter::repeat_n(field, count));
        let weekday = field == 'd' && count > 2;
        if !weekday {
            self.fields.push(field);
        }
    }

    fn literal(&mut self, letter: char) {
        match letter {
            ' ' | '.' | ',' | '-' | '/' => self.code.push(letter),
            '"' => {}
            _ => {
                if self.code.ends_with('"') {
                    self.code.pop();
                } else {
                    self.code.push('"');
                }
                self.code.push(letter);
                self.code.push('"');
            }
        }
    }

    fn is_whole(&self) -> bool {
        ['d', 'm', 'y'].iter().all(|field| self.fields.contains(field))
    }

    fn order(&self) -> Option<DateOrder> {
        match self.fields.as_slice() {
            ['d', 'm', 'y'] => Some(DateOrder::Dmy),
            ['m', 'd', 'y'] => Some(DateOrder::Mdy),
            ['y', 'm', 'd'] => Some(DateOrder::Ymd),
            _ => None,
        }
    }

    fn separator(&self) -> char {
        self.code
            .chars()
            .find(|letter| matches!(letter, '.' | '-' | '/'))
            .unwrap_or('/')
    }
}

struct Clock {
    short: String,
    of_a_whole_day: &'static str,
}

fn clock(pattern: &str) -> Clock {
    let half = pattern.find(['a', 'A']).filter(|_| !pattern.contains('H'));
    let hours = pattern.find(['h', 'H']).unwrap_or_default();
    let padded = pattern.contains("hh") || pattern.contains("HH");
    let of_a_whole_day = if padded { "hh:mm" } else { "h:mm" };
    let short = match half {
        Some(half) if half < hours => format!("AM/PM {of_a_whole_day}"),
        Some(_) => format!("{of_a_whole_day} AM/PM"),
        None => of_a_whole_day.to_owned(),
    };
    Clock {
        short,
        of_a_whole_day,
    }
}

struct Currency {
    symbol: String,
    first: bool,
    gap: &'static str,
    cents: bool,
}

impl Currency {
    fn of(locale: &Locale) -> Currency {
        let mut symbol = readable(&locale.currency).replace('"', "");
        if symbol.is_empty() {
            "\u{a4}".clone_into(&mut symbol);
        }
        let sample = readable(&locale.one_in_currency);
        let one = sample.replacen(&symbol, "", 1);
        Currency {
            first: sample.starts_with(&symbol),
            gap: if one.contains(char::is_whitespace) {
                " "
            } else {
                ""
            },
            cents: one.contains(locale.decimal) || one.trim().is_empty(),
            symbol,
        }
    }

    fn around(&self, with_cents: &str, whole: &str) -> String {
        let number = if self.cents { with_cents } else { whole };
        let Currency { symbol, gap, .. } = self;
        if self.first {
            format!("\"{symbol}\"{gap}{number}")
        } else {
            format!("{number}{gap}\"{symbol}\"")
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
