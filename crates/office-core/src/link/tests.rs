// SPDX-License-Identifier: LGPL-2.1-or-later
use super::*;

fn web(target: &str, words: &str) -> (String, String, Option<String>) {
    match Link::read(target, words) {
        Link::Web { address, host, named } => (address, host, named),
        other => panic!("{target}: {other:?}"),
    }
}

fn named(target: &str, words: &str) -> Option<String> {
    match Link::read(target, words) {
        Link::Web { named, .. } | Link::Mail { named, .. } => named,
        other => panic!("{target}: {other:?}"),
    }
}

fn unknown(target: &str) -> String {
    match Link::read(target, "") {
        Link::Unknown { address } => address,
        other => panic!("{target}: {other:?}"),
    }
}

#[test]
fn a_web_link_shows_the_site_it_opens() {
    for (target, address, host) in [
        (
            "https://www.saha.example/larch?lang=en#top",
            "https://www.saha.example/larch?lang=en#top",
            "www.saha.example",
        ),
        (" HTTP://SAHA.example ", "http://saha.example/", "saha.example"),
        (
            "https:\\\\saha.example\\a",
            "https://saha.example/a",
            "saha.example",
        ),
        ("https:////saha.example/", "https://saha.example/", "saha.example"),
        (
            "https://saha.example\t.evil.example/",
            "https://saha.example.evil.example/",
            "saha.example.evil.example",
        ),
        (
            "https://p\u{430}ypal.com/",
            "https://xn--pypal-4ve.com/",
            "xn--pypal-4ve.com",
        ),
        (
            "https://saha.example:8080/",
            "https://saha.example:8080/",
            "saha.example",
        ),
        ("http://0x7f.1/", "http://127.0.0.1/", "127.0.0.1"),
        (
            "https://saha.example/\u{202e}cod",
            "https://saha.example/%E2%80%AEcod",
            "saha.example",
        ),
        ("https://@saha.example/", "https://saha.example/", "saha.example"),
    ] {
        assert_eq!(
            web(target, ""),
            (address.to_owned(), host.to_owned(), None),
            "{target}"
        );
    }
}

#[test]
fn an_address_that_hides_its_site_is_told_apart() {
    let hidden = |address: &str, seems: Option<&str>| Link::Hidden {
        address: address.to_owned(),
        host: "evil.example".to_owned(),
        seems: seems.map(str::to_owned),
    };
    for (target, seems) in [
        ("https://www.bank.example@evil.example/", Some("www.bank.example")),
        (
            "https://www%2Ebank.example:1@evil.example/",
            Some("www.bank.example"),
        ),
        ("https://user:password@evil.example/", None),
        ("https://:password@evil.example/", None),
        (
            "https://bank.example%0A@evil.example/",
            Some("bank.example\u{fffd}"),
        ),
    ] {
        assert_eq!(Link::read(target, ""), hidden(target, seems), "{target}");
    }
}

#[test]
fn only_web_and_mail_links_are_known() {
    for target in [
        "file:///C:/Users/Jonas/prices.xlsx",
        "javascript:alert(1)",
        "tel:123",
        "sailfish://x",
        "prices.xlsx",
        "//evil.example/x",
        "https://",
        "https://exa mple.com/",
        "https://saha.example:99999/",
        "mailto:",
        "mailto:?subject=Hello",
        "mailto:a@b.example%0ABcc:c@d.example",
        "mailto:a@b.example?subject=Hi%0D%0ABcc:c@d.example",
        "",
    ] {
        assert_eq!(unknown(target), target);
    }
    assert_eq!(unknown("file:///a\u{202e}b\n"), "file:///a\u{fffd}b");
    let long = format!("https://saha.example/{}", "a".repeat(LONGEST_ADDRESS));
    assert_eq!(unknown(&long), long.split_at(LONGEST_SHOWN).0);
    let fits = long.split_at(LONGEST_ADDRESS).0;
    assert_eq!(web(fits, "").0, fits);
}

#[test]
fn a_place_in_the_document_is_its_name() {
    assert_eq!(Link::read(" #_Toc12", "Costs"), Link::Place("_Toc12".to_owned()));
}

#[test]
fn a_mail_link_keeps_open_and_hidden_recipients_apart_and_leaves_out_what_is_not_asked() {
    let link = Link::read(
        "MAILTO:aino@lake.example,%20b%2Cc@d.example?Subject=East%20berths+1&cc=eve@evil.example&bcc=x@y.example&to=z@y.example&body=a%0Ab&attach=/etc/passwd&x",
        "",
    );
    let to = ["aino@lake.example", "b,c@d.example", "z@y.example"];
    assert_eq!(
        link,
        Link::Mail {
            address: "mailto:aino@lake.example,%20b%2Cc@d.example?subject=East%20berths+1&cc=eve@evil.example&bcc=x@y.example&to=z@y.example&body=a%0Ab".to_owned(),
            to: to.map(str::to_owned).to_vec(),
            cc: vec!["eve@evil.example".to_owned()],
            bcc: vec!["x@y.example".to_owned()],
            subject: "East berths+1".to_owned(),
            named: None,
        }
    );
    let Link::Mail { address, subject, .. } = Link::read("mailto:a@b.example?attach=x", "") else {
        panic!("not a mail link");
    };
    assert_eq!((address.as_str(), subject.as_str()), ("mailto:a@b.example", ""));
    let hidden = Link::read("mailto:?bcc=x@y.example", "");
    assert!(
        matches!(&hidden, Link::Mail { to, cc, bcc, .. } if to.is_empty() && cc.is_empty() && bcc == &["x@y.example"]),
        "{hidden:?}"
    );
}

#[test]
fn words_that_name_another_site_are_told() {
    let target = "https://offers.example/saha";
    for (words, name) in [
        ("www.saha.example", "www.saha.example"),
        ("see https://Saha.example/prices.", "saha.example"),
        ("HTTP://saha.fi", "saha.fi"),
        ("(saha.example)", "saha.example"),
        ("saha.example/prices:1", "saha.example"),
        ("saha.fi", "saha.fi"),
        ("sa\u{200b}ha\u{ad}.example", "saha.example"),
        ("saha．example", "saha.example"),
        ("info@saha.example", "info@saha.example"),
        ("offers.example or saha.example", "saha.example"),
        ("shop.offers.example", "shop.offers.example"),
        ("p\u{430}ypal.com", "xn--pypal-4ve.com"),
        ("пример.рф", "xn--e1afmkfd.xn--p1ai"),
        ("www.saha.museum", "www.saha.museum"),
        ("saha\u{2024}example", "saha.example"),
        ("saha\u{3164}.example", "saha.example"),
        ("saha.f\u{fe0f}i", "saha.fi"),
        ("saha\u{fe52}example", "saha.example"),
        ("saha。example", "saha.example"),
        ("sa\u{e0041}ha.example\u{fe0f}", "saha.example"),
        ("\u{202e}elpmaxe.ahas\u{202c}", "saha.example"),
        ("saha.c\u{43e}m", "saha.xn--cm-fmc"),
        ("saha.\u{441}\u{43e}\u{43c}", "saha.xn--l1adi"),
        ("Saha’s saha.example’s", "saha.example"),
        ("offers.example–saha.example", "saha.example"),
        ("Website:www.saha.example", "www.saha.example"),
        ("官网：saha.example", "saha.example"),
        ("see:https://saha.museum/a", "saha.museum"),
        ("https:/saha.example", "saha.example"),
        ("more…saha.example", "saha.example"),
        ("login/saha.example", "saha.example"),
        ("saha.example(login)", "saha.example"),
        ("saha.example\\login", "saha.example"),
        ("saha.example-login", "saha.example"),
        ("info＠saha.example", "info@saha.example"),
        ("ｓａｈａ．ｅｘａｍｐｌｅ", "saha.example"),
        ("𝘀𝗮𝗵𝗮.𝗳𝗶", "saha.fi"),
        ("saha.xn--p1ai", "saha.xn--p1ai"),
        ("saha.Fi", "saha.fi"),
        ("dnb.bank", "dnb.bank"),
        ("詳細はsaha.exampleを", "saha.example"),
        ("SAHA.FI", "saha.fi"),
        ("Saha.Fi", "saha.fi"),
    ] {
        assert_eq!(named(target, words).as_deref(), Some(name), "{words}");
    }
}

#[test]
fn other_words_are_no_reason_to_warn() {
    let target = "https://www.offers.example/saha";
    for words in [
        "",
        "price list",
        "詳細はoffers.exampleを",
        "offers.example’s",
        "これです。それは",
        "価格。中国",
        "www.offers.example。詳しく",
        "Конец.Начало",
        "ends here.It goes on",
        "archive.tar.gz",
        "main.go",
        "ASP.NET",
        "offers.example,other",
        "offers.example/saha.fi",
        "https://offers.example:80/?q=saha.fi",
        "offers.example（公式）",
        "offers.example、他",
        "3.März",
        "am 3.März",
        "loppui.Tämä",
        "A.Müller",
        "of A.Is",
        "г.Москва",
        "см.сайт",
        "chapter.ii",
        "ASP.NET/MVC",
        "\u{2066}offers.example\u{2069}",
        "offers.example",
        "WWW.Offers.Example.",
        "https://offers.example/other",
        "info@offers.example",
        "prices.xlsx",
        "Node.js",
        "version 1.25",
        "e.g. this",
        "Dr.Smith",
        "...",
        "a@b",
        "3.50",
        "www",
        "www.",
    ] {
        assert_eq!(named(target, words), None, "{words}");
    }
}

#[test]
fn words_that_name_another_mail_address_are_told() {
    let target = "mailto:Eve@evil.example?cc=aino@lake.example&bcc=x@y.example";
    for words in [
        "eve@evil.example",
        "aino@LAKE.example",
        "www.evil.example",
        "lake.example",
        "x@y.example",
        "Write to us",
    ] {
        assert_eq!(named(target, words), None, "{words}");
    }
    for words in ["anna@evil.example", "bank.example"] {
        assert_eq!(named(target, words).as_deref(), Some(words));
    }
}

#[test]
fn a_mailbox_is_compared_whole() {
    for (words, address, part) in [
        (
            "o'connor@lake.example",
            "o'connor@lake.example",
            "connor@lake.example",
        ),
        ("_team@lake.example", "_team@lake.example", "team@lake.example"),
        (
            "(-team-@lake.example)",
            "-team-@lake.example",
            "team@lake.example",
        ),
        ("a/b@lake.example", "a/b@lake.example", "b@lake.example"),
        ("{ops}!x@lake.example", "{ops}!x@lake.example", "x@lake.example"),
        (
            "Mail:d'arc@lake.example,",
            "d'arc@lake.example",
            "arc@lake.example",
        ),
    ] {
        let to = |address: &str| format!("mailto:{}", address.replace('/', "%2F"));
        assert_eq!(named(&to(address), words), None, "{words}");
        assert_eq!(named(&to(part), words).as_deref(), Some(address), "{words}");
    }
}

#[test]
fn signs_around_a_mail_address_are_not_part_of_it() {
    for words in [
        "'aino@lake.example'",
        "'aino@lake.example,",
        "**aino@lake.example**",
        "_aino@lake.example_",
        "{aino@lake.example}",
        "/aino@lake.example/",
        "...aino@lake.example.",
        "aino@lake.example's",
        "https:aino@lake.example",
        "at'www.lake.example'aino@lake.example",
    ] {
        assert_eq!(named("mailto:aino@lake.example", words), None, "{words}");
    }
    for words in ["'aino@lake.example'", "{aino@lake.example}"] {
        let name = named("mailto:eve@evil.example", words);
        assert_eq!(name.as_deref(), Some("aino@lake.example"), "{words}");
    }
    for words in ["@lake.example", "'@lake.example"] {
        let name = named("mailto:eve@evil.example", words);
        assert_eq!(name.as_deref(), Some("lake.example"), "{words}");
    }
    for words in [
        "o'eve@evil",
        "'@evil.example",
        "https://evil.example/o'aino@lake.example",
    ] {
        assert_eq!(named("mailto:eve@evil.example", words), None, "{words}");
    }
}

#[test]
fn a_name_behind_many_other_letters_is_still_read() {
    for before in ["\u{200b}", " ", "-", ".", "a ", "あ"] {
        let words = before.repeat(30_000) + "saha.example";
        let found = named("https://evil.example/", &words);
        assert_eq!(found.as_deref(), Some("saha.example"), "{before:?}");
    }
}

#[test]
fn a_part_of_the_named_site_is_that_site() {
    assert_eq!(named("https://en.lake.example/", "lake.example"), None);
    assert_eq!(
        named("https://evillake.example/", "lake.example").as_deref(),
        Some("lake.example")
    );
    assert_eq!(named("mailto:a@post.lake.example", "lake.example"), None);
}

#[test]
fn a_mail_address_is_shown_as_the_letters_it_goes_to() {
    let mail = |target: &str| match Link::read(target, "info@bücher.example") {
        Link::Mail {
            address,
            to,
            subject,
            named,
            ..
        } => (address, to.join(" "), subject, named),
        other => panic!("{target}: {other:?}"),
    };
    let (_, to, _, named) = mail("mailto:info@b%C3%BCcher.example");
    assert_eq!((to.as_str(), named), ("info@xn--bcher-kva.example", None));
    let (address, _, subject, _) = mail("mailto:a@b.example?subject=One&body=x&Subject=Two&body=y");
    assert_eq!(
        (address.as_str(), subject.as_str()),
        ("mailto:a@b.example?subject=One&body=x", "One")
    );
    assert_eq!(
        mail("mailto:a@b.example?subject=%E2%9D%A4%EF%B8%8F").2,
        "❤\u{fe0f}"
    );
}

#[test]
fn a_mail_link_with_strange_addresses_is_not_opened() {
    for target in [
        "mailto:a@b.example@c.example",
        "mailto:a",
        "mailto:@b.example",
        "mailto:%22a%20b%22@c.example",
        "mailto:a%20eve@b.example",
        "mailto:%22a%22@b.example",
        "mailto:a%E2%80%8B@b.example",
        "mailto:a@b.example?cc=eve",
        "mailto:a@b.example%23.evil.example",
        "mailto:a@b.example/.evil.example",
        "mailto:a@b.example%3F.evil.example",
        "mailto:a@b.example%5Cevil.example",
        "mailto:a@b.example:25",
        "mailto:a@b%252Eexample",
        "mailto:a@b.example?cc=a@b.example%2Fevil.example",
        "mailto:a%EF%BC%A0b.example.x@evil.example",
        "mailto:a@b.example?subject=a%E2%80%A8b",
        "mailto:a@b.example?subject=%E2%80%AEa",
    ] {
        assert_eq!(unknown(target), target);
    }
}

#[test]
fn a_name_goes_on_until_a_sign_that_no_address_has() {
    for c in ['a', '7', 'ä', '\u{440}', '.', '-', '@', '．', '。', '\u{200b}'] {
        assert!(goes_on_in_a_name(c), "{c:?}");
    }
    for c in [' ', '\n', '\u{2028}', ',', ':', '/', '(', '」', 'の'] {
        assert!(!goes_on_in_a_name(c), "{c:?}");
    }
}
