#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
import json
import pathlib
import re
import shutil
import subprocess
import sys

TARGET = "aarch64-unknown-linux-gnu"
LICENSE_FILE = re.compile(r"(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)", re.IGNORECASE)
HEADER = re.compile(r"\s*/\*(.*?Copyright.*?)\*/", re.DOTALL)


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def linked_crates():
    tree = run("cargo", "tree", "--locked", "--target", TARGET, "-p", "harbour-office-rs", "--features", "sailfish",
               "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}")
    return {tuple(line.split()[:2]) for line in tree.splitlines()}


def third_party(metadata, linked):
    ours = set(metadata["workspace_members"])
    return sorted((p for p in metadata["packages"] if p["id"] not in ours and (p["name"], "v" + p["version"]) in linked),
                  key=lambda p: (p["name"], p["version"]))


def license_texts(crate, license_name, apache):
    files = sorted(f for f in crate.iterdir() if f.is_file() and LICENSE_FILE.match(f.name))
    if files:
        return [f.read_text(encoding="utf-8").strip() for f in files]
    header = HEADER.match((crate / "src" / "lib.rs").read_text(encoding="utf-8"))
    if header:
        return [header.group(1).strip()]
    if "Apache-2.0" in license_name:
        return [apache]
    raise SystemExit(f"third_party_notices: no licence text in {crate.name}")


def notice(package, apache):
    crate = pathlib.Path(package["manifest_path"]).parent
    head = [f"== {package['name']} {package['version']}", f"Licence: {package['license']}",
            f"Source: {package['repository']}", f"Authors: {', '.join(package['authors'])}"]
    return "\n".join(head) + "\n\n" + "\n\n".join(license_texts(crate, package["license"], apache)) + "\n"


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    rust = pathlib.Path(run("rustc", "--print", "sysroot").strip()) / "share" / "doc" / "rust"
    apache = (rust / "licenses" / "Apache-2.0.txt").read_text(encoding="utf-8").strip()
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET))
    notices = [notice(p, apache) for p in third_party(metadata, linked_crates())]
    (out / "crates.txt").write_text("\n".join(notices), encoding="utf-8")
    shutil.copyfile(rust / "COPYRIGHT-library.html", out / "rust-library.html")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]))
