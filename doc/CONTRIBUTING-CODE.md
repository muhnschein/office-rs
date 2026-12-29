# Code conventions

What office-rs is: `PROJECT.md`.

## Toolchain

- Rust **1.95** everywhere (`rust-toolchain.toml`); storytold engines need it too. 5.2 SDK target ships rustc 1.75, so RPM's binary is cross-built with host cargo against SDK's gcc, Qt, sysroot (`tools/ci/lift-sdk.sh`, `tools/ci/cross-build.sh`); `mb2` only packages it.
- `Cargo.lock` from current stable cargo honouring `.cargo/config.toml`'s `incompatible-rust-versions = "fallback"`: `cargo +stable update -p <crate>`.
- `deny.toml` (cargo-deny 0.20.2): no advisory or yanked crate, licences beyond MIT and Apache-2.0 named per crate, one version per crate, crates.io only. Engine git dependencies → `allow-git`, pinned by `rev`. Advisories again weekly (`scheduled.yml`).
- RPM meant to be reproducible: package dates from commit time, build paths mapped away, SDK image by digest, Rust and crates pinned. Rebuild-and-compare job not here yet; needed before first release.

## Rules

- No `unwrap()`/`expect()`/`panic!` outside tests (clippy denies). One that cannot fire: `expect()` whose message says why, `#[allow(clippy::expect_used)]` on its function.
- `unsafe` only in `office-qt` and `harbour-office-rs`.
- Logic in `office-core`, `keep`, without Qt: CI runs `cargo-mutants` on their changed lines (nextest profile `mutants` ends a hanging mutant early). New code ≥ 90 % line coverage (Sonar gates 80 %).
- Reader of file bytes → cargo-fuzz target in same PR. `fuzz/`: own workspace, needs nightly and `cargo-fuzz`, `make fuzz` runs it 60 s. Not in CI.
- Sonar: cognitive complexity ≤ 15, no duplicated blocks, no commented-out code, no TODO. CI fails on any open issue or hotspot (`tools/ci/sonar-issues.py`).
- CodeQL scans shipped code: no `crates/*/tests`, no `third_party`. `rust/access-invalid-pointer` is our copy (`.github/codeql/rust-queries`): silent on `#[derive(QObject)]` signal offsets; its query test runs in same job.
- RPM ships notices of every linked crate and Rust's library (`tools/third_party_notices.py`, `licenses/` in package). Crate without licence text → build fails.
- Rulesets require jobs "CI passed" and "SonarQube passed" (`tools/ci/passed.sh`): red unless every job they need is green or skipped for a named reason. New job → add to `needs` there. Fork PR can't scan, so "SonarQube passed" stays red on it.
- Actions pinned to commit, version in trailing comment. `zizmor` audits workflows.
- SPDX line 1 of every source file (line 2 after a shebang). `third_party/` keeps own licences; `PATCH.md` beside each says origin and changes.

## Layout

```
crates/office-core           no Qt; what the app knows about documents
crates/keep                  saves an edit into the original file, engine-free
crates/office-qt             qmetaobject types, start-up, --qml-check
crates/harbour-office-rs     binary (exported C main)
fuzz/                        cargo-fuzz targets
qml/                         pages/, cover/
tests/qml/host               QML tests without Silica (make check)
tests/qml                    QML tests on SDK target (make check-rpm)
```

`harbour-office-rs --qml-check FILE...` loads QML files, exits 1 on any warning that comes from or names a file of ours. Warnings from Silica's own files = notes only (pages load without a window here). A `tst_*.qml` must also set root `reachedEnd: true` once all its checks ran; check waits 20 s for it (`OFFICE_QML_CHECK_SECONDS`).
