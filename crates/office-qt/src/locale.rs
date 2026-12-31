// SPDX-License-Identifier: LGPL-2.1-or-later
use cpp::cpp;
use office_engine::Locale;
use qmetaobject::prelude::*;
use std::ffi::c_int;

cpp! {{
    #include <QtCore/QLocale>
    #include <QtCore/QString>

    enum OfficeLocaleText { Tag, ShortDate, LongDate, Time, Am, Pm, Currency, One };
    enum OfficeLocaleNames { Months, MonthsWithDay, ShortMonths, Days, ShortDays };

    static QLocale officeLocale(const QString &name)
    {
        return name.isEmpty() ? QLocale::system() : QLocale(name);
    }

    static QString officeLocaleText(const QLocale &locale, int what)
    {
        switch (what) {
        case Tag: return locale.name();
        case ShortDate: return locale.dateFormat(QLocale::ShortFormat);
        case LongDate: return locale.dateFormat(QLocale::LongFormat);
        case Time: return locale.timeFormat(QLocale::ShortFormat);
        case Am: return locale.amText();
        case Pm: return locale.pmText();
        case Currency: return locale.currencySymbol();
        default: return locale.toCurrencyString(1.0);
        }
    }

    static QString officeLocaleName(const QLocale &locale, int what, int number)
    {
        const int day = number == 1 ? 7 : number - 1;
        switch (what) {
        case Months: return locale.standaloneMonthName(number);
        case MonthsWithDay: return locale.monthName(number);
        case ShortMonths: return locale.standaloneMonthName(number, QLocale::ShortFormat);
        case Days: return locale.standaloneDayName(day);
        default: return locale.standaloneDayName(day, QLocale::ShortFormat);
        }
    }
}}

#[derive(Clone, Copy)]
enum Text {
    Tag,
    ShortDate,
    LongDate,
    Time,
    Am,
    Pm,
    Currency,
    One,
}

#[derive(Clone, Copy)]
enum Names {
    Months,
    MonthsWithDay,
    ShortMonths,
    Days,
    ShortDays,
}

pub fn of_the_phone() -> Locale {
    read(&QString::default())
}

fn read(locale: &QString) -> Locale {
    let text = |what| text(locale, what);
    let names = |what, count| (1..=count).map(|number| name(locale, what, number)).collect();
    Locale {
        tag: text(Text::Tag),
        decimal: decimal(locale),
        group: group(locale),
        short_date: text(Text::ShortDate),
        long_date: text(Text::LongDate),
        time: text(Text::Time),
        months: names(Names::Months, 12),
        months_with_day: names(Names::MonthsWithDay, 12),
        short_months: names(Names::ShortMonths, 12),
        days_from_sunday: names(Names::Days, 7),
        short_days_from_sunday: names(Names::ShortDays, 7),
        am_pm: [text(Text::Am), text(Text::Pm)],
        currency: text(Text::Currency),
        one_in_currency: text(Text::One),
    }
}

fn text(locale: &QString, what: Text) -> String {
    let what = what as c_int;
    // SAFETY: the call only reads the borrowed `locale` and answers with a value of its own.
    cpp!(unsafe [locale as "const QString *", what as "int"] -> QString as "QString" {
        return officeLocaleText(officeLocale(*locale), what);
    })
    .to_string()
}

fn name(locale: &QString, what: Names, number: c_int) -> String {
    let what = what as c_int;
    // SAFETY: the call only reads the borrowed `locale` and answers with a value of its own.
    cpp!(unsafe [locale as "const QString *", what as "int", number as "int"] -> QString as "QString" {
        return officeLocaleName(officeLocale(*locale), what, number);
    })
    .to_string()
}

fn decimal(locale: &QString) -> char {
    // SAFETY: the call only reads the borrowed `locale` and answers with a value of its own.
    mark(cpp!(unsafe [locale as "const QString *"] -> u16 as "ushort" {
        return QChar(officeLocale(*locale).decimalPoint()).unicode();
    }))
}

fn group(locale: &QString) -> char {
    // SAFETY: the call only reads the borrowed `locale` and answers with a value of its own.
    mark(cpp!(unsafe [locale as "const QString *"] -> u16 as "ushort" {
        return QChar(officeLocale(*locale).groupSeparator()).unicode();
    }))
}

fn mark(unit: u16) -> char {
    char::from_u32(u32::from(unit)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn finnish_formats_come_from_qt() {
        let finnish = read(&"fi_FI".into());
        assert_eq!(finnish.tag, "fi_FI");
        assert_eq!((finnish.decimal, finnish.group), (',', '\u{a0}'));
        assert_eq!(finnish.short_date, "d.M.yyyy");
        assert_eq!(finnish.long_date, "dddd d. MMMM yyyy");
        assert_eq!(finnish.time, "H.mm");
        assert_eq!(finnish.months[11], "joulukuu");
        assert_eq!(finnish.months_with_day[11], "joulukuuta");
        assert_eq!(finnish.short_months[11], "joulu");
        assert_eq!(finnish.days_from_sunday[0], "sunnuntai");
        assert_eq!(finnish.days_from_sunday[6], "lauantai");
        assert_eq!(finnish.short_days_from_sunday[1], "ma");
        assert_eq!(finnish.am_pm, ["ap.", "ip."]);
        assert_eq!(finnish.currency, "€");
        assert!(finnish.one_in_currency.starts_with("1,00") && finnish.one_in_currency.ends_with('€'));
    }

    const ASKED: &str = "OFFICE_TELLS_ITS_LOCALE";
    const OF_THE_ENVIRONMENT: [&str; 7] = [
        "LANG",
        "LANGUAGE",
        "LC_ALL",
        "LC_NUMERIC",
        "LC_TIME",
        "LC_MONETARY",
        "LC_MESSAGES",
    ];

    fn told_by_a_phone_with(environment: &[(&str, &str)]) -> String {
        let mut phone = Command::new(std::env::current_exe().unwrap());
        phone.args([
            "--exact",
            "--nocapture",
            "locale::tests::a_phone_tells_its_locale",
        ]);
        for name in OF_THE_ENVIRONMENT {
            phone.env_remove(name);
        }
        phone.envs(environment.iter().copied()).env(ASKED, "1");
        String::from_utf8(phone.output().unwrap().stdout).unwrap()
    }

    #[test]
    fn a_phone_tells_its_locale() {
        let phone = of_the_phone();
        assert!(!phone.tag.is_empty());
        if std::env::var_os(ASKED).is_some() {
            println!("{phone:?}");
        }
    }

    #[test]
    fn the_phones_own_locale_is_the_one_from_its_environment() {
        let swedish = told_by_a_phone_with(&[("LC_ALL", "sv_SE.UTF-8")]);
        for part in ["tag: \"sv_SE\"", "short_date: \"yyyy-MM-dd\"", "\"måndag\""] {
            assert!(swedish.contains(part), "{part} is not in {swedish}");
        }
        let mixed = told_by_a_phone_with(&[("LANG", "en_GB.UTF-8"), ("LC_TIME", "fi_FI.UTF-8")]);
        for part in ["tag: \"en_GB\"", "decimal: '.'", "short_date: \"d.M.yyyy\""] {
            assert!(mixed.contains(part), "{part} is not in {mixed}");
        }
    }
}
