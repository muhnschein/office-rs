// SPDX-License-Identifier: LGPL-2.1-or-later
use gridcraft_engine::core::parse::{canonical_typed_input, parse_input_in};
use gridcraft_engine::core::region::{default_region, find, DateOrder, Grouping};
use gridcraft_engine::core::{number_to_text, CellRef, Region, Value};
use gridcraft_engine::display::edit_text;
use gridcraft_engine::model::{Sheet, Workbook};
use std::sync::{Mutex, PoisonError};

const HARD_SPACE: char = '\u{a0}';
const NO_LOCALE: &str = "C";
const NO_LCID: u16 = 0x1000;
const MOST_REGIONS: usize = 64;

static BUILT: Mutex<Vec<(Locale, &Region)>> = Mutex::new(Vec::new());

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
        let known = find(&self.tag);
        if let Some(region) = known.filter(|region| self.agrees_with(region)) {
            return region;
        }
        let otherwise = known.unwrap_or_else(default_region);
        if self.tag == NO_LOCALE {
            return otherwise;
        }
        let mut built = BUILT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, region)) = built.iter().find(|(locale, _)| locale == self) {
            return region;
        }
        if built.len() >= MOST_REGIONS {
            return otherwise;
        }
        let region = self
            .build()
            .map_or(otherwise, |region| Box::leak(Box::new(region)));
        built.push((self.clone(), region));
        region
    }

    fn agrees_with(&self, region: &Region) -> bool {
        let decimal = marks(self.decimal, char::default()).map(|(decimal, _)| decimal);
        let order = DateCode::of(&self.short_date).order();
        (self.decimal == char::default() || decimal == Some(region.decimal))
            && (self.short_date.is_empty() || order == Some(region.date_order))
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
            am_pm: names(&self.am_pm).unwrap_or_else(|| default_region().am_pm),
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
    let plain = date_without_closing_dot(text, book);
    let text = plain.as_deref().unwrap_or(text);
    canonical_typed_input(text, book.date_system, book.region).unwrap_or_else(|| text.to_owned())
}

pub fn typed_into(text: &str, book: &Workbook, sheet: usize, cell: CellRef) -> String {
    let keeps = book
        .sheet(sheet)
        .is_some_and(|sheet| keeps_text(book, sheet, cell));
    if keeps {
        text.to_owned()
    } else {
        typed(text, book)
    }
}

pub fn offered(book: &Workbook, sheet: &Sheet, at: CellRef) -> String {
    if let Some(percent) = percent(book, sheet, at) {
        return percent;
    }
    let text = edit_text(book, sheet, at);
    let is_text = sheet.cell(at).is_some_and(|cell| {
        cell.formula.is_none() && matches!(&cell.value, Value::Text(value) if value.as_ref() == text)
    });
    if !is_text || keeps_text(book, sheet, at) {
        return text;
    }
    let read = typed(&text, book);
    if read == text || read.strip_prefix('\'') == Some(text.as_str()) {
        text
    } else {
        format!("'{text}")
    }
}

fn percent(book: &Workbook, sheet: &Sheet, at: CellRef) -> Option<String> {
    let cell = sheet.cell(at).filter(|cell| cell.formula.is_none())?;
    let format = book.styles.get(cell.style).num_fmt.as_str();
    match &cell.value {
        Value::Number(number) if format.ends_with('%') => {
            let shown = number_to_text(number * 100.0).replace('.', &book.region.decimal.to_string());
            Some(shown + "%")
        }
        _ => None,
    }
}

pub fn keeps_text(book: &Workbook, sheet: &Sheet, cell: CellRef) -> bool {
    book.styles.get(sheet.style_id(cell)).num_fmt.as_str() == "@"
}

fn date_without_closing_dot(text: &str, book: &Workbook) -> Option<String> {
    let region = book.region;
    if !region.short_date.ends_with('.') {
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
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    let year = if region.date_order == DateOrder::Ymd {
        first
    } else {
        third
    };
    if year.len() != 4 {
        return None;
    }
    let plain = format!("{first}.{second}.{third}{rest}");
    let read = parse_input_in(&plain, book.date_system, region);
    let is_date =
        matches!(read.value, Value::Number(_)) && read.format.is_some_and(|code| code.contains('y'));
    is_date.then_some(plain)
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
    fn of(pattern: &str) -> Self {
        let pattern = readable(pattern);
        let mut date = Self::default();
        let mut quoted = false;
        let mut letters = pattern.chars().peekable();
        while let Some(letter) = letters.next() {
            match letter {
                '\'' if letters.next_if_eq(&'\'').is_some() => date.literal('\''),
                '\'' => quoted = !quoted,
                'd' | 'M' | 'y' if !quoted => {
                    let mut count = 1_usize;
                    while letters.next_if_eq(&letter).is_some() {
                        count = count.saturating_add(1);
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
            .find(|letter| matches!(letter, '-'..='/'))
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
    fn of(locale: &Locale) -> Self {
        let mut symbol = readable(&locale.currency).replace('"', "");
        if symbol.is_empty() {
            "\u{a4}".clone_into(&mut symbol);
        }
        let sample = readable(&locale.one_in_currency);
        let one = sample.replacen(&symbol, "", 1);
        Self {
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
        let Self { symbol, gap, .. } = self;
        if self.first {
            format!("\"{symbol}\"{gap}{number}")
        } else {
            format!("{number}{gap}\"{symbol}\"")
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
