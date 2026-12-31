#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
import html.parser
import json
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "prebuilt" / "licenses"
FETCHED = ROOT / "licenses"
FONT_FOLDERS = ("fonts", "assets/fonts")
FONTS = ROOT / "third_party" / "fonts"
TARGET = "aarch64-unknown-linux-gnu"
LICENSE_FILE = re.compile(r"(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)", re.IGNORECASE)


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def linked_crates():
    tree = run("cargo", "tree", "--locked", "--target", TARGET, "-p", "harbour-alcedo", "--features", "sailfish",
               "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
    return {tuple(line.split()[:2]) for line in tree.splitlines()}


def third_party(metadata, linked):
    ours = set(metadata["workspace_members"])
    return sorted((p for p in metadata["packages"] if p["id"] not in ours and (p["name"], "v" + p["version"]) in linked),
                  key=lambda p: (p["name"], p["version"]))


def copyright_header(source):
    opening, _, rest = source.partition("/*")
    header, closing, _ = rest.partition("*/")
    return header.strip() if not opening.strip() and closing and "Copyright" in header else None


def license_files(folder):
    named = sorted(f for f in folder.iterdir() if f.is_file() and LICENSE_FILE.match(f.name))
    return named + sorted(f for fonts in FONT_FOLDERS for f in (folder / fonts).glob("*.txt"))


def fetched_license(repository):
    text = FETCHED / f"{(repository or '').rstrip('/').rpartition('/')[2]}.txt"
    return [text] if text.is_file() else []


def checkout_of(crate):
    return next((folder for folder in crate.parents if (folder / ".git" / "office-rs").is_file()), crate)


def license_texts(crate, license_name, repository, apache):
    files = license_files(crate) or fetched_license(repository) or license_files(checkout_of(crate))
    if files:
        return [f.read_text(encoding="utf-8").strip() for f in files]
    header = copyright_header((crate / "src" / "lib.rs").read_text(encoding="utf-8"))
    if header:
        return [header]
    if "Apache-2.0" in license_name:
        return [apache]
    raise SystemExit(f"third_party_notices: no licence text in {crate.name}")


class Texts:
    def __init__(self):
        self.numbers = {}

    def numbered(self, texts):
        return ", ".join(str(self.numbers.setdefault(text, len(self.numbers) + 1)) for text in texts)

    def printed(self):
        return [f"== Text {number}\n\n{text}\n" for text, number in self.numbers.items()]


class PageText(html.parser.HTMLParser):
    BLOCKS = {"p", "div", "h1", "h2", "h3", "ul", "li", "pre", "details", "summary"}

    def __init__(self, page):
        super().__init__()
        self.pieces = []
        self.hidden = False
        self.kept = False
        self.feed(page)
        self.close()

    def handle_starttag(self, tag, attrs):
        self.handle_tag(tag, True)

    def handle_endtag(self, tag):
        self.handle_tag(tag, False)

    def handle_tag(self, tag, opens):
        if tag == "head":
            self.hidden = opens
        if tag == "pre":
            self.kept = opens
        if tag in self.BLOCKS:
            self.pieces.append("\n\n")

    def handle_data(self, data):
        if not self.hidden:
            self.pieces.append(data if self.kept else re.sub(r"\s+", " ", data))

    def __str__(self):
        lines = "".join(self.pieces).splitlines()
        return re.sub(r"\n{3,}", "\n\n", "\n".join(line.rstrip() for line in lines)).strip()


def entry(name, version, licence, source, authors, numbers):
    return f"== {name} {version}\nLicence: {licence}\nSource: {source}\nAuthors: {authors}\nTexts: {numbers}\n"


def notice(package, apache, texts):
    crate = pathlib.Path(package["manifest_path"]).parent
    numbers = texts.numbered(license_texts(crate, package["license"], package["repository"], apache))
    return entry(package["name"], package["version"], package["license"], package["repository"],
                 ", ".join(package["authors"]), numbers)


def rust_library(rust, texts):
    page = str(PageText((rust / "COPYRIGHT-library.html").read_text(encoding="utf-8")))
    return entry("Rust standard library", run("rustc", "--version").split()[1], "MIT OR Apache-2.0",
                 "https://github.com/rust-lang/rust", "The Rust Project Developers", texts.numbered([page]))


def fonts(texts):
    caladea = ["Copyright 2012 Huerta Tipografia", (FONTS / "caladea" / "LICENSE.txt").read_text(encoding="utf-8").strip()]
    carlito = [(FONTS / "carlito" / "OFL.txt").read_text(encoding="utf-8").strip()]
    chromium = "https://commondatastorage.googleapis.com/chromeos-localmirror/distfiles/crosextrafonts-20130214.tar.gz"
    return [
        entry("Caladea", "1.002", "Apache-2.0", chromium, "Huerta Tipografia", texts.numbered(caladea)),
        entry("Carlito", "1.104", "OFL-1.1", "https://github.com/googlefonts/carlito", "The Carlito Project Authors",
              texts.numbered(carlito)),
    ]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    rust = pathlib.Path(run("rustc", "--print", "sysroot").strip()) / "share" / "doc" / "rust"
    apache = (rust / "licenses" / "Apache-2.0.txt").read_text(encoding="utf-8").strip()
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET))
    texts = Texts()
    notices = [rust_library(rust, texts)] + fonts(texts)
    notices += [notice(p, apache, texts) for p in third_party(metadata, linked_crates())]
    (OUT / "crates.txt").write_text("\n".join(notices + texts.printed()), encoding="utf-8")


if __name__ == "__main__":
    main()
