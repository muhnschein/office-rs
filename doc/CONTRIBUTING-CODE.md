# Code conventions

What Alcedo is: `PROJECT.md`.

## Toolchain

- Rust **1.95** everywhere (`rust-toolchain.toml`); storytold engines need it too. 5.2 SDK target ships rustc 1.75, so RPM's binary is cross-built with host cargo against SDK's gcc, Qt, sysroot (`tools/ci/lift-sdk.sh`, `tools/ci/cross-build.sh`); `mb2` only packages it.
- `Cargo.lock` from current stable cargo honouring `.cargo/config.toml`'s `incompatible-rust-versions = "fallback"`: `cargo +stable update -p <crate>`.
- `deny.toml` (cargo-deny 0.20.2): no advisory or yanked crate, licences beyond MIT and Apache-2.0 named per crate, one version per crate, crates.io only, plus engines below and `netvfs-bridge-proto`. Banned by name: video decoders, symphonia, HTTP, TLS. Weekly (`scheduled.yml`): advisories again, clippy of newest stable Rust.
- RPM reproducible: same commit, same RPM, byte for byte. No build path, time or host reaches it; every input pinned. CI checks it in hand-started runs only (`VERIFYING.md`).

## Engines

- `engines/pins`: commit of craft-libs, wordcraft, gridcraft, deckcraft. `tools/engines.sh` (part of every `make` target that builds) checks them out into `engines/src`, applies `engines/patches/<engine>/*.patch` in name order. Not in git.
- One craft-libs for all three: `Cargo.toml` patches every craft-libs crate to our checkout. New craft crate in tree → add its line, else a second copy gets linked.
- Own patch: edit in `engines/src/<engine>`, `git add -N . && git diff > ../../patches/<engine>/NNNN-what.patch`, then `ENGINES_DISCARD=1 ./tools/engines.sh`. Without that variable script refuses to throw edits away.
- Patches today: deckcraft fits craft-libs' newer interface; video decoders, symphonia's sound decoders (AAC, MP3 and others; engines' own Opus and FLAC stay) and font downloads become optional and stay off; deckcraft's picture cache gets a limit we set; wordcraft lets go of a closed document's pictures; gridcraft keeps drawings as read (0002), results saved in a file (0003, 0008) and with their formula through edits (0009), gradient fills (0005), formatting inside a string (0006), draws table styles a file defines itself (0013), moves frozen panes with rows and columns added or deleted inside them (0014), lets a sheet's new name reach formulas in locked cells (0015), tells where zero lies in a data bar (0004), names months in the format's language (0007), takes `TODAY()` and `NOW()` from local time instead of UTC (0040); wordcraft lays web view out for a phone, reads the app's own fonts, sets letters without ligatures unless the file asks (as Word does); wordcraft and deckcraft draw letters Caladea lacks (Greek, Cyrillic) in Liberation Serif. `0050-stop-points` in each engine ends work nobody wants.
- Stop point: `stop::point()` unwinds the thread once nobody holds the job's `Wanted`. Belongs into loops over lines, cells, formulas, shapes, XML events. Never while a process-wide lock is held or inside a `LazyLock`: unwinding poisons them. `Job` that must survive closing → `Job::must_finish`.
- Borrowed patches, until an engine update brings them: storytold's open pull requests deckcraft 2828 (0010), 2830 (0011), 3339 (0012), 3204 (0013) and gridcraft 3700 (0010), 3994 (0011). Ours on top: deckcraft 0014 (names under columns), 0015 to 0018 and gridcraft 0012 (repairs: long names, many points, labels over slices, hidden axis, turned text, x values in labels). New pin → drop what it has; `crates/office-engine/tests/charts.rs` and tests in `sheet/objects.rs` tell whether charts still hold.
- Program limit 70 MB (`check-rpm.sh`). Release profile: small code, but speed for crates that draw, lay out, unpack.

## Rules

- Lints: one strict list in `Cargo.toml`, every crate says `[lints] workspace = true`. Rule in the way → `#[allow]` on the one function or item, or on the one file for `unsafe_code` and for tests; never on a crate (exception: `office-qt`, whose Qt macros want values taken by value). Tests may allow `unwrap_used`, `expect_used`, `panic`, `indexing_slicing`, `arithmetic_side_effects`, `print_*` per file.
- No `unwrap()`/`expect()`/`panic!`, `[i]`, `&text[a..b]`, plain `+ - *` on whole numbers outside tests. Value missing or out of range → existing refusal or an error; `saturating_` only where the capped number is still right. One `expect()` that cannot fire: message says why, `#[allow(clippy::expect_used)]` on its function.
- Between kinds of numbers: `office_core::numbers` (`whole`, `pixels`, `single`, `real`), no `as` that can lose something.
- `unsafe` only in files of `office-qt` and `harbour-alcedo` that talk to Qt, C or the system, with `// SAFETY:` line; `realfiles` compiles `office-qt`'s `heap.rs` to count memory as app does.
- Logic in `office-core`, `keep`, `servers`, without Qt: CI runs `cargo-mutants` on their changed lines (nextest profile `mutants` ends a hanging mutant early). New code ≥ 90 % line coverage (Sonar gates 80 %).
- Reader of file bytes → cargo-fuzz target in same PR. `open`: opens every format, writes odt again, paints first and last page, changes XML parts inside package. `recent`: stored list of recent files. `save`: feeds `keep` broken packages. `make fuzz` runs every target 60 s (`FUZZ_SECONDS`); one target longer: `./tools/ci/fuzz.sh SECONDS TARGET`. `tools/ci/fuzz.sh` pins nightly and `cargo-fuzz`; no sanitizer and same checks as app's release build; whole-program linking off (needs over 15 GB with fuzzing hooks). CI (`fuzz.yml`): twice a week 30 min per target; found inputs = artifact `fuzz-reproducers`.
- Real files: `make realfiles` fetches public files named in `tests/realfiles/manifest.tsv` (name, expected result, sha256, source's licence, URL, what it shows; files never in git), opens and paints each in own process like app, with app's fonts (installed package's, else `third_party/fonts`), exits 1 when one differs. `shown` = painted without crash, hole or refusal; says nothing about looks (a sheet's grid alone counts): look at pictures in `target/realfiles/pictures`. `make realfiles-phone` → same tool for phone (`prebuilt/realfiles`; artifact `realfiles-aarch64` of a hand-started CI run): on phone `realfiles all manifest.tsv FILES PICTURES`. New file: pinned-commit URL, no names with contact details, no private letters.
- Sonar: cognitive complexity ≤ 15, no duplicated blocks, no commented-out code, no TODO. CI fails on any open issue or hotspot (`tools/ci/sonar-issues.py`).
- CodeQL scans shipped code: no `crates/*/tests`, no `third_party`. `rust/access-invalid-pointer` is our copy (`.github/codeql/rust-queries`): silent on `#[derive(QObject)]` signal offsets; its query test runs in same job.
- RPM ships notices of every linked crate, Rust's library and our fonts (`tools/third_party_notices.py`, `licenses/crates.txt` in package). App shows same file: About, "Third-party software" (`office_core::notices` reads it). Format changes → both sides, else page is empty; target test `tst_about.qml` notices. Crate without licence text → its repository's text goes into `licenses/<repository>.txt`, else build fails.
- Rulesets require jobs "CI passed" and "SonarQube passed" (`tools/ci/passed.sh`): red unless every job they need is green or skipped for a named reason. On draft neither exists, so draft can't merge: skipped job of same name would count as passed, hence other name there. New job → add to `needs` there. Fork PR can't scan, so "SonarQube passed" stays red on it.
- Actions pinned to commit, version in trailing comment. `zizmor` audits workflows.
- SPDX line 1 of every source file (line 2 after a shebang). `third_party/` keeps own licences; `PATCH.md` beside each says origin and changes.

## Layout

```
crates/office-core           no Qt, no engine: kinds, limits, tiles, drawing queue, recent files, drafts
crates/keep                  saves an edit into the original file, engine-free
crates/office-engine         engines behind one interface: open, view, paint, change, save
crates/office-qt             qmetaobject types, start-up, --qml-check
crates/office-qt/tests/keyboard  test only: QML type that sends key and input method events
crates/harbour-alcedo        binary (exported C main)
crates/stop                  ends work nobody wants any more; engines call it
crates/servers               netvfs client: lists, fetches, replaces only what is unchanged; no Qt, no engine
crates/realfiles             opens the real-files set; not shipped
qml/                         pages/, home/ (start page: large file, grid, selecting), icons/, document/ (bodies of a document page, gap), files/ (sharing, name and folder of a file), cover/
engines/                     pins, patches; src/ is fetched
fuzz/                        cargo-fuzz targets
tests/documents              made-up files the tests open
tests/realfiles              manifest of real public files
tests/qml/host               QML tests without Silica (make check)
tests/qml                    QML tests on SDK target (make check-rpm)
```

`harbour-alcedo --qml-check FILE...` loads QML files, exits 1 on any warning that comes from or names a file of ours. Warnings from Silica's own files = notes only (pages load without a window here). A `tst_*.qml` must also set root `reachedEnd: true` once all its checks ran; check waits 20 s for it (`OFFICE_QML_CHECK_SECONDS`; a page test that comes near it is split).
