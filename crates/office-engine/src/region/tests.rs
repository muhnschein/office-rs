// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;
use gridcraft_engine::core::{DateSystem, Value};
use gridcraft_engine::numfmt::{format_value_in, NumberFormat};

const NINTH_OF_DECEMBER_AT_SIX: f64 = 46000.75;

fn list(names: &str) -> Vec<String> {
    names.split(' ').map(str::to_owned).collect()
}

pub fn known(tag: &str) -> Locale {
    Locale {
        tag: tag.to_owned(),
        ..Locale::default()
    }
}

pub fn finnish() -> Locale {
    Locale {
        tag: "fi_FI".to_owned(),
        decimal: ',',
        group: '\u{a0}',
        short_date: "d.M.yyyy".to_owned(),
        long_date: "dddd d. MMMM yyyy".to_owned(),
        time: "H.mm".to_owned(),
        months: list("tammikuu helmikuu maaliskuu huhtikuu toukokuu kesäkuu heinäkuu elokuu syyskuu lokakuu marraskuu joulukuu"),
        months_with_day: list("tammikuuta helmikuuta maaliskuuta huhtikuuta toukokuuta kesäkuuta heinäkuuta elokuuta syyskuuta lokakuuta marraskuuta joulukuuta"),
        short_months: list("tammi helmi maalis huhti touko kesä heinä elo syys loka marras joulu"),
        days_from_sunday: list("sunnuntai maanantai tiistai keskiviikko torstai perjantai lauantai"),
        short_days_from_sunday: list("su ma ti ke to pe la"),
        am_pm: ["ap.".to_owned(), "ip.".to_owned()],
        currency: "€".to_owned(),
        one_in_currency: "1,00\u{a0}€".to_owned(),
    }
}

pub fn swedish() -> Locale {
    let months =
        list("januari februari mars april maj juni juli augusti september oktober november december");
    Locale {
        tag: "sv_SE".to_owned(),
        short_date: "yyyy-MM-dd".to_owned(),
        long_date: "'den' d MMMM yyyy".to_owned(),
        time: "HH:mm".to_owned(),
        months_with_day: months.clone(),
        months,
        short_months: list("jan. feb. mars apr. maj juni juli aug. sep. okt. nov. dec."),
        days_from_sunday: list("söndag måndag tisdag onsdag torsdag fredag lördag"),
        short_days_from_sunday: list("sön mån tis ons tors fre lör"),
        am_pm: ["fm".to_owned(), "em".to_owned()],
        currency: "kr".to_owned(),
        one_in_currency: "1,00\u{a0}kr".to_owned(),
        ..finnish()
    }
}

pub fn hungarian() -> Locale {
    let months = list(
        "január február március április május június július augusztus szeptember október november december",
    );
    Locale {
        tag: "hu_HU".to_owned(),
        short_date: "yyyy. MM. dd.".to_owned(),
        long_date: "yyyy. MMMM d., dddd".to_owned(),
        time: "H:mm".to_owned(),
        months_with_day: months.clone(),
        months,
        short_months: list("jan. febr. márc. ápr. máj. jún. júl. aug. szept. okt. nov. dec."),
        days_from_sunday: list("vasárnap hétfő kedd szerda csütörtök péntek szombat"),
        short_days_from_sunday: list("V H K Sze Cs P Szo"),
        am_pm: ["de.".to_owned(), "du.".to_owned()],
        currency: "Ft".to_owned(),
        one_in_currency: "1,00 Ft".to_owned(),
        ..finnish()
    }
}

fn shown(number: f64, code: &str, locale: &Locale) -> String {
    let value = Value::Number(number);
    format_value_in(
        &value,
        &NumberFormat::parse(code),
        DateSystem::D1900,
        locale.region(),
    )
    .text
}

#[test]
fn a_phone_in_finnish_shows_finnish_numbers_and_dates() {
    let finnish = finnish();
    assert_eq!(
        shown(-1_234_567.5, "#,##0.00", &finnish),
        "-1\u{a0}234\u{a0}567,50"
    );
    assert_eq!(shown(NINTH_OF_DECEMBER_AT_SIX, "m/d/yyyy", &finnish), "9.12.2025");
    assert_eq!(
        shown(NINTH_OF_DECEMBER_AT_SIX, "m/d/yyyy h:mm", &finnish),
        "9.12.2025 18:00"
    );
    assert_eq!(
        shown(NINTH_OF_DECEMBER_AT_SIX, "[$-F800]dddd, mmmm dd, yyyy", &finnish),
        "tiistai 9. joulukuuta 2025"
    );
    assert_eq!(
        shown(NINTH_OF_DECEMBER_AT_SIX, "[$-F400]h:mm:ss AM/PM", &finnish),
        "18:00:00"
    );
    assert_eq!(
        shown(NINTH_OF_DECEMBER_AT_SIX, "mmmm yyyy", &finnish),
        "joulukuu 2025"
    );
    for code in ["[$-40B]d. mmmm\"ta \"yyyy", "d. mmmm yyyy"] {
        assert_eq!(
            shown(NINTH_OF_DECEMBER_AT_SIX, code, &finnish),
            "9. joulukuuta 2025"
        );
    }
}

#[test]
fn a_date_in_a_language_of_its_own_keeps_it() {
    let finnish = finnish();
    let cases = [
        ("[$-409]mmmm d, yyyy", "December 9, 2025"),
        ("[$-10409]dddd ddd mmm", "Tuesday Tue Dec"),
        ("[$-en-US]mmmmm h:mm AM/PM", "D 6:00 PM"),
        ("[$-419]d mmmm yyyy", "9 декабря 2025"),
        ("[$-407]hh:mm:ss.00", "18:00:00,00"),
        ("[$-409]m/d/yyyy", "12/9/2025"),
        ("[$-40B]mmmm", "joulukuu"),
        ("[$-1000]mmmm", "joulukuu"),
        ("[$-F800]mmmm", "tiistai 9. joulukuuta 2025"),
        ("[$€-407] mmmm", "€ Dezember"),
        ("[$-C09]d mmmm yyyy", "9 December 2025"),
        ("[$-1009]yyyy mmmm dd", "2025 December 09"),
        ("[$-9]mmmm", "December"),
        ("[$-C07]d. mmmm yyyy", "9. Dezember 2025"),
        ("[$-40A]mmmm", "diciembre"),
        ("[$-80A]mmmm", "diciembre"),
        ("[$-en-CA]mmmm", "December"),
        ("[$-de-AT]mmmm", "Dezember"),
        ("[$-de]mmmm", "Dezember"),
        ("[$-xx-YY]mmmm", "joulukuu"),
        ("[$-0]mmmm", "joulukuu"),
    ];
    for (code, expected) in cases {
        assert_eq!(
            shown(NINTH_OF_DECEMBER_AT_SIX, code, &finnish),
            expected,
            "{code}"
        );
    }
    let mixed = "[$-409]mmmm;[$-407]mmmm";
    assert_eq!(shown(NINTH_OF_DECEMBER_AT_SIX, mixed, &finnish), "December");
}

#[test]
fn a_region_the_engine_knows_is_used_as_it_is() {
    for tag in ["en_US", "de-DE", "ja_JP"] {
        let region = known(tag).region();
        assert_eq!(region.tag, tag.replace('_', "-"));
        assert!(std::ptr::eq(region, find(tag).unwrap()));
    }
}

#[test]
fn a_known_region_gives_way_where_the_phone_differs() {
    let british_with_hungarian_dates = Locale {
        tag: "en_GB".to_owned(),
        decimal: '.',
        group: ',',
        ..hungarian()
    };
    let region = british_with_hungarian_dates.region();
    assert_eq!((region.tag, region.decimal), ("en-GB", '.'));
    assert_eq!(region.date_order, DateOrder::Ymd);
    assert_eq!(region.short_date, "yyyy. mm. dd.");
    let american_with_commas = Locale {
        tag: "en_US".to_owned(),
        short_date: "M/d/yy".to_owned(),
        ..finnish()
    };
    assert_eq!(shown(1234.5, "#,##0.0", &american_with_commas), "1\u{a0}234,5");
    let british = Locale {
        decimal: '.',
        short_date: "dd/MM/yyyy".to_owned(),
        ..known("en_GB")
    };
    assert!(std::ptr::eq(british.region(), find("en-GB").unwrap()));
    let beyond_use = Locale {
        decimal: ',',
        ..known("de_CH")
    };
    assert!(std::ptr::eq(beyond_use.region(), find("de-CH").unwrap()));
}

#[test]
fn a_locale_is_turned_into_a_region_once() {
    let first = swedish().region();
    assert_eq!(first.tag, "sv-SE");
    assert!(std::ptr::eq(first, swedish().region()));
    assert!(!std::ptr::eq(first, finnish().region()));
}

#[test]
fn date_patterns_become_number_format_codes() {
    let cases = [
        ("d.M.yyyy", "d.m.yyyy", '.', DateOrder::Dmy),
        ("yyyy-MM-dd", "yyyy-mm-dd", '-', DateOrder::Ymd),
        ("M/d/yy", "m/d/yyyy", '/', DateOrder::Mdy),
        ("dd. MM. yyyy.", "dd. mm. yyyy.", '.', DateOrder::Dmy),
        ("d.MM.yy 'г'.", "d.mm.yyyy \"г\".", '.', DateOrder::Dmy),
        ("d\u{200f}/M\u{200f}/yyyy", "d/m/yyyy", '/', DateOrder::Dmy),
        (
            "dddd 'den' d. MMMM y",
            "dddd \"den\" d. mmmm yyyy",
            '.',
            DateOrder::Dmy,
        ),
        ("yyyy年M月d日", "yyyy\"年\"m\"月\"d\"日\"", '/', DateOrder::Ymd),
        ("d 'o''clock' M yyyy", "d \"o'clock\" m yyyy", '/', DateOrder::Dmy),
    ];
    for (pattern, code, separator, order) in cases {
        let date = DateCode::of(pattern);
        assert_eq!(date.code, code, "{pattern}");
        assert_eq!(date.separator(), separator, "{pattern}");
        assert_eq!(date.order(), Some(order), "{pattern}");
    }
}

#[test]
fn times_keep_the_phones_clock() {
    let cases = [
        ("H.mm", "h:mm", "h:mm"),
        ("HH 'h' mm", "hh:mm", "hh:mm"),
        ("h:mm AP", "h:mm AM/PM", "h:mm"),
        ("hh:mm ap", "hh:mm AM/PM", "hh:mm"),
        ("APh:mm", "AM/PM h:mm", "h:mm"),
    ];
    for (pattern, short, whole) in cases {
        let clock = clock(pattern);
        assert_eq!(
            (clock.short.as_str(), clock.of_a_whole_day),
            (short, whole),
            "{pattern}"
        );
    }
}

#[test]
fn money_stands_where_the_phone_puts_it() {
    let cases = [
        ("€", "1,00\u{a0}€", "#,##0.00 \"€\"", "#,##0 \"€\""),
        ("kr", "kr\u{a0}1,00", "\"kr\" #,##0.00", "\"kr\" #,##0"),
        ("₺", "₺1,00", "\"₺\"#,##0.00", "\"₺\"#,##0"),
        ("ISK", "1 ISK", "#,##0 \"ISK\"", "#,##0 \"ISK\""),
        ("kr.", "1,00 kr.", "#,##0.00 \"kr.\"", "#,##0 \"kr.\""),
        ("$ CA", "1,00$ CA", "#,##0.00\"$ CA\"", "#,##0\"$ CA\""),
    ];
    for (symbol, one, code, whole) in cases {
        let locale = Locale {
            currency: symbol.to_owned(),
            one_in_currency: one.to_owned(),
            ..finnish()
        };
        let region = locale.region();
        assert_eq!(
            (region.currency_format, region.currency_format_int),
            (code, whole),
            "{one}"
        );
        assert_eq!(region.currency, symbol);
    }
}

#[test]
fn groups_are_marked_the_way_the_engine_reads_them() {
    let cases = [
        ("pl_PL", '\u{202f}', "1\u{a0}234\u{a0}567,5"),
        ("da_DK", '.', "1.234.567,5"),
        ("gsw_LI", '\u{2019}', "1'234'567,5"),
        ("xx_XX", '\0', "1234567,5"),
        ("hi_IN", '.', "12.34.567,5"),
    ];
    for (tag, group, expected) in cases {
        let locale = Locale {
            tag: tag.to_owned(),
            group,
            ..finnish()
        };
        assert_eq!(shown(1_234_567.5, "#,##0.0", &locale), expected, "{tag}");
    }
    let arabic = Locale {
        tag: "ar_EG".to_owned(),
        decimal: '\u{66b}',
        group: '\u{66c}',
        ..finnish()
    };
    assert_eq!(shown(1_234_567.5, "#,##0.0", &arabic), "1,234,567.5");
}

#[test]
fn a_long_date_may_name_the_year_first() {
    let latvian = Locale {
        tag: "lv_LV".to_owned(),
        long_date: "dddd, yyyy. 'gada' d. MMMM".to_owned(),
        ..finnish()
    };
    assert_eq!(
        shown(NINTH_OF_DECEMBER_AT_SIX, "[$-F800]dddd", &latvian),
        "tiistai, 2025. gada 9. joulukuuta"
    );
}

#[test]
fn nonsense_falls_back_to_american_formats() {
    let nonsense = [
        Locale::default(),
        Locale {
            tag: "C".to_owned(),
            ..finnish()
        },
        Locale {
            group: ',',
            ..finnish()
        },
        Locale {
            decimal: '5',
            ..finnish()
        },
        Locale {
            months: vec![String::new(); 12],
            ..finnish()
        },
        Locale {
            short_days_from_sunday: list("su ma"),
            ..finnish()
        },
        Locale {
            short_date: "d.M.".to_owned(),
            ..finnish()
        },
        Locale {
            long_date: String::new(),
            ..finnish()
        },
    ];
    for locale in nonsense {
        assert_eq!(locale.region().tag, "en-US", "{locale:?}");
    }
}
