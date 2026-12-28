import pathlib
import re
import sys

top = pathlib.Path(sys.argv[1])
libs = top / "craft-libs"
cargo = top / "spike" / "Cargo.toml"
lock = (top / "spike" / "Cargo.lock").read_text()
used = sorted(set(re.findall(
    r'name = "([^"]+)"\nversion = "[^"]+"\nsource = "git\+https://github.com/storytold/craft-libs', lock)))
where = {}
for manifest in libs.rglob("Cargo.toml"):
    found = re.search(r'^\[package\][^\[]*?^name = "([^"]+)"', manifest.read_text(), re.S | re.M)
    if found:
        where.setdefault(found.group(1), manifest.parent)
text = cargo.read_text()
text = text[:text.index("[patch.crates-io]")]
text = re.sub(r"^deckcraft-engine = .*$",
              f'deckcraft-engine = {{ path = "{top}/deckcraft/crates/engine", optional = true }}', text, flags=re.M)
line = lambda n: f'{n} = {{ path = "{where[n]}" }}\n'
text += "[patch.crates-io]\n" + "".join(line(n) for n in used if not n.startswith("craft"))
text += '\n[patch."https://github.com/storytold/craft-libs"]\n' + "".join(line(n) for n in used)
cargo.write_text(text)
