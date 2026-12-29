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
        self.assertEqual(notices.license_texts(self.crate, "MIT", "apache"), ["who", "mit text"])

    def test_copyright_header_stands_in_for_a_missing_file(self):
        self.library("/* Copyright (C) 2018 Someone\n\nPermission granted. */\nfn f() {}\n")
        self.assertEqual(notices.license_texts(self.crate, "MIT", "apache"),
                         ["Copyright (C) 2018 Someone\n\nPermission granted."])

    def test_only_a_leading_comment_with_a_copyright_counts(self):
        for text in ("fn f() {}\n/* Copyright Someone */\n", "/* About f */\nfn f() {}\n", "/* Copyright Someone"):
            self.assertIsNone(notices.copyright_header(text))

    def test_apache_text_only_where_the_licence_offers_it(self):
        self.assertEqual(notices.license_texts(self.crate, "MIT OR Apache-2.0", "apache"), ["apache"])
        with self.assertRaises(SystemExit):
            notices.license_texts(self.crate, "MIT", "apache")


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
