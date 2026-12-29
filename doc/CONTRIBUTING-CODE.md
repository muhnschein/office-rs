# Code conventions

What Kirjo is: `PROJECT.md`.

## Toolchain

- Rust **1.95** everywhere (`rust-toolchain.toml`); storytold engines need it too. 5.2 SDK target ships rustc 1.75, so RPM's binary is cross-built with host cargo against SDK's gcc, Qt, sysroot (`tools/ci/lift-sdk.sh`, `tools/ci/cross-build.sh`); `mb2` only packages it.
- `Cargo.lock` from current stable cargo honouring `.cargo/config.toml`'s `incompatible-rust-versions = "fallback"`: `cargo +stable update -p <crate>`.
- `deny.toml` (cargo-deny 0.20.2): no advisory or yanked crate, licences beyond MIT and Apache-2.0 named per crate, one version per crate, crates.io only, plus engines below. Banned by name: video decoders, symphonia, HTTP, TLS. Advisories again weekly (`scheduled.yml`).
- RPM meant to be reproducible: package dates from commit time, build paths mapped away, SDK image by digest, Rust and crates pinned. Rebuild-and-compare job not here yet; needed before first release.

## Engines

- `engines/pins`: commit of craft-libs, wordcraft, gridcraft, deckcraft. `tools/engines.sh` (part of every `make` target that builds) checks them out into `engines/src`, applies `engines/patches/<engine>/*.patch` in name order. Not in git.
- One craft-libs for all three: `Cargo.toml` patches every craft-libs crate to our checkout. New craft crate in tree → add its line, else a second copy gets linked.
- Own patch: edit in `engines/src/<engine>`, `git add -N . && git diff > ../../patches/<engine>/NNNN-what.patch`, then `ENGINES_DISCARD=1 ./tools/engines.sh`. Without that variable script refuses to throw edits away.
- Patches today: deckcraft fits craft-libs' newer interface; video decoders, symphonia's sound decoders (AAC, MP3 and others; engines' own Opus and FLAC stay) and font downloads become optional and stay off; deckcraft's picture cache gets a limit we set; wordcraft lets go of a closed document's pictures; gridcraft's `TODAY()` and `NOW()` use local time instead of UTC. `0050-stop-points` in each engine ends work nobody wants.
- Stop point: `stop::point()` unwinds the thread once nobody holds the job's `Wanted`. Belongs into loops over lines, cells, formulas, shapes, XML events. Never while a process-wide lock is held or inside a `LazyLock`: unwinding poisons them. `Job` that must survive closing → `Job::must_finish`.
- Program limit 70 MB (`check-rpm.sh`). Release profile: small code, but speed for crates that draw, lay out, unpack.

## Rules

- No `unwrap()`/`expect()`/`panic!` outside tests (clippy denies). One that cannot fire: `expect()` whose message says why, `#[allow(clippy::expect_used)]` on its function.
- `unsafe` only in `office-qt` and `harbour-kirjo`.
- Logic in `office-core`, without Qt: CI runs `cargo-mutants` on its changed lines. New code ≥ 90 % line coverage (Sonar gates 80 %).
- Reader of file bytes → cargo-fuzz target in same PR. `fuzz/fuzz_targets/open.rs` opens and paints all three kinds: `CARGO_PROFILE_RELEASE_LTO=off cargo +nightly fuzz run -s none open` (put `tests/documents` in its corpus first; whole-program linking needs over 15 GB with fuzzing hooks).
- Sonar: cognitive complexity ≤ 15, no duplicated blocks, no commented-out code, no TODO. CI fails on any open issue or hotspot (`tools/ci/sonar-issues.py`).
- CodeQL scans shipped code: no `crates/*/tests`, no `third_party`. `rust/access-invalid-pointer` is our copy (`.github/codeql/rust-queries`): silent on `#[derive(QObject)]` signal offsets; its query test runs in same job.
- RPM ships notices of every linked crate and Rust's library (`tools/third_party_notices.py`, `licenses/` in package). Crate without licence text → its repository's text goes into `licenses/<repository>.txt`, else build fails.
- Rulesets require jobs "CI passed" and "SonarQube passed" (`tools/ci/passed.sh`): red unless every job they need is green or skipped for a named reason. New job → add to `needs` there. Fork PR can't scan, so "SonarQube passed" stays red on it.
- Actions pinned to commit, version in trailing comment. `zizmor` audits workflows.
- SPDX line 1 of every source file (line 2 after a shebang). `third_party/` keeps own licences; `PATCH.md` beside each says origin and changes.

## Layout

```
crates/office-core           no Qt, no engine: kinds, limits, tiles, drawing queue
crates/office-engine         engines behind one interface: open, view, paint, change, save
crates/office-qt             qmetaobject types, start-up, --qml-check
crates/harbour-kirjo         binary (exported C main)
crates/stop                  ends work nobody wants any more; engines call it
qml/                         pages/, document/ (bodies of a document page, gap), cover/
engines/                     pins, patches; src/ is fetched
fuzz/                        cargo-fuzz target
tests/documents              made-up files the tests open
tests/qml/host               QML tests without Silica (make check)
tests/qml                    QML tests on SDK target (make check-rpm)
```

`harbour-kirjo --qml-check FILE...` loads QML files, exits 1 on any warning that comes from or names a file of ours. Warnings from Silica's own files = notes only (pages load without a window here). A `tst_*.qml` must also set root `reachedEnd: true` once all its checks ran; check waits 20 s for it (`OFFICE_QML_CHECK_SECONDS`).
