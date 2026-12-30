#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
import pathlib
import tempfile
import unittest

import third_party_notices as notices


class LicenseTexts(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.crate = pathlib.Path(folder.name)
        (self.crate / "src").mkdir()
        self.library("fn f() {}\n")

    def library(self, text):
        (self.crate / "src" / "lib.rs").write_text(text, encoding="utf-8")

    def test_every_licence_file_is_quoted(self):
        (self.crate / "LICENSE-MIT").write_text("mit text\n", encoding="utf-8")
        (self.crate / "COPYRIGHT").write_text("who\n", encoding="utf-8")
        (self.crate / "README.md").write_text("not this\n", encoding="utf-8")
        self.assertEqual(notices.license_texts(self.crate, "MIT", None, "apache"), ["who", "mit text"])

    def test_copyright_header_stands_in_for_a_missing_file(self):
        self.library("/* Copyright (C) 2018 Someone\n\nPermission granted. */\nfn f() {}\n")
        self.assertEqual(notices.license_texts(self.crate, "MIT", None, "apache"),
                         ["Copyright (C) 2018 Someone\n\nPermission granted."])

    def test_only_a_leading_comment_with_a_copyright_counts(self):
        for text in ("fn f() {}\n/* Copyright Someone */\n", "/* About f */\nfn f() {}\n", "/* Copyright Someone"):
            self.assertIsNone(notices.copyright_header(text))

    def test_apache_text_only_where_the_licence_offers_it(self):
        self.assertEqual(notices.license_texts(self.crate, "MIT OR Apache-2.0", None, "apache"), ["apache"])
        with self.assertRaises(SystemExit):
            notices.license_texts(self.crate, "MIT", None, "apache")

    def test_an_engine_crate_uses_its_checkouts_texts_and_font_licences(self):
        member = self.crate / "crates" / "layout"
        for folder in (member / "src", self.crate / ".git", self.crate / "assets" / "fonts"):
            folder.mkdir(parents=True)
        (member / "src" / "lib.rs").write_text("", encoding="utf-8")
        (self.crate / ".git" / "office-rs").touch()
        (self.crate / "LICENSE-MIT").write_text("engine text", encoding="utf-8")
        (self.crate / "assets" / "fonts" / "OFL-Inter.txt").write_text("font text", encoding="utf-8")
        self.assertEqual(notices.license_texts(member, "MIT", None, "apache"), ["engine text", "font text"])

    def test_a_crate_an_engine_carries_along_keeps_its_authors_text(self):
        (self.crate / ".git").mkdir()
        (self.crate / ".git" / "office-rs").touch()
        (self.crate / "LICENSE-MIT").write_text("engine text", encoding="utf-8")
        carried = self.crate / "vendor" / "krilla"
        carried.mkdir(parents=True)
        text, = notices.license_texts(carried, "MIT OR Apache-2.0", "https://github.com/LaurenzV/krilla", "apache")
        self.assertIn("Copyright (c) 2024 Laurenz Stampfl", text)

    def test_a_text_fetched_from_the_repository_fills_the_gap(self):
        text, = notices.license_texts(self.crate, "MIT", "https://github.com/iShape-Rust/iKeySort", "apache")
        self.assertTrue(text.startswith("MIT License\n\nCopyright (c) 2024 iShape-Rust"))


class Printed(unittest.TestCase):
    def test_a_text_two_crates_share_is_printed_once(self):
        texts = notices.Texts()
        self.assertEqual([texts.numbered(["a", "b"]), texts.numbered(["b"])], ["1, 2", "2"])
        self.assertEqual(texts.printed(), ["== Text 1\n\na\n", "== Text 2\n\nb\n"])

    def test_an_entry_reads_as_the_app_expects_it(self):
        self.assertEqual(notices.entry("atom", "1.0.0", "MIT", "https://example.org", "A. Person", "1, 2"),
                         "== atom 1.0.0\nLicence: MIT\nSource: https://example.org\nAuthors: A. Person\nTexts: 1, 2\n")


class Fonts(unittest.TestCase):
    def test_every_font_we_ship_is_named_with_its_licence(self):
        texts = notices.Texts()
        named = [entry.split()[1].lower() for entry in notices.fonts(texts)]
        self.assertEqual(named, sorted(folder.name for folder in notices.FONTS.iterdir() if folder.is_dir()))
        printed = "".join(texts.printed())
        for line in ("Copyright 2012 Huerta Tipografia", "Apache License", "Copyright 2013 The Carlito Project Authors",
                     "SIL OPEN FONT LICENSE Version 1.1"):
            self.assertIn(line, printed)


class Page(unittest.TestCase):
    def test_a_page_becomes_plain_paragraphs(self):
        page = """<html><head><title>Notices</title></head><body><h1>Rust</h1>
            <p><b>License:</b>
               MIT &amp; more</p><div><pre>Line one
  Line two</pre></div><ul><li>First</li><li>Second</li></ul>
            <details><summary>Crate</summary>Its text</details><div>One</div><div>Two</div></body></html>"""
        self.assertEqual(str(notices.PageText(page)).split("\n\n"),
                         ["Rust", "License: MIT & more", "Line one\n  Line two", "First", "Second",
                          "Crate", "Its text", "One", "Two"])


class Linked(unittest.TestCase):
    def test_only_linked_crates_of_others_are_named(self):
        packages = [{"id": i, "name": i, "version": "1.0.0"} for i in ("ours", "zlib", "build-tool", "atom")]
        metadata = {"workspace_members": ["ours"], "packages": packages}
        linked = {("ours", "v1.0.0"), ("zlib", "v1.0.0"), ("atom", "v1.0.0")}
        self.assertEqual([p["name"] for p in notices.third_party(metadata, linked)], ["atom", "zlib"])

    def test_the_app_names_its_qt_binding(self):
        linked = {name for name, _ in notices.linked_crates()}
        self.assertLessEqual({"qmetaobject", "qttypes"}, linked)
        self.assertNotIn("syn", linked)


if __name__ == "__main__":
    unittest.main()
