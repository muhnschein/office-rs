# AGENTS.md

How to work on Alcedo. What it is: `README.md`, `doc/PROJECT.md`. Read `doc/CONTRIBUTING-CODE.md` before first change. User's words in chat beat this file.

## Ground rules

- Don't know how to proceed → say "I don't know", stop, ask. Mark guesses as guesses. Unknown beats confident wrong.
- Bugs: find root cause, state it. Symptom fix ≠ fix.
- Measure twice, cut once. YAGNI: fight scope creep; meet user's intent minimally, realistically. No gold-plating, no unasked refactors.
- Rule here fights task → say so loudly, get user's sign-off before breaking it.
- Options → lay them out, recommend one with reasons. Implement nothing until user clearly picks.
- FjordOffice (AGPL) = feature reference only. Never copy its code: ours is LGPL-2.1-or-later.

## Done means

In this order; later step only once earlier ones hold:

1. Change implemented.
2. Tests added for it (regression test per bug).
3. Tests proven to bite: each fails with change reverted or mutated. Report how; name what headless tests can't prove.
4. `make check` green locally; on draft PR, job "Format, lint, host tests" green. Draft runs nothing else.
5. Device: have CI build RPM of branch (`gh api -X POST repos/muhnschein/office-rs/actions/workflows/ci.yml/dispatches -f ref=BRANCH -F 'inputs[package_only]=true'`), run it on test phone (see "Device tests"); give user the `harbour-alcedo-aarch64` artifact link of that run and the evidence.
6. With RPM: outline briefly what merging this PR risks and how you mitigated it.
7. Mark ready → all checks run, again on every later push. All green: CI (host checks, mutants on changed lines, cargo-deny, RPM), SonarQube (quality gate, new-code coverage, zero open issues or hotspots), CodeQL.

PR opens as draft on first push. Mark ready for review only once steps 1–6 hold and their evidence is posted (visual: project thread; text: PR body). More work turns up → back to draft: machines are shared by all PRs.

No phone run when change can't show on phone: docs, CI, build scripts (RPM contents unchanged), tests only. Steps 5–6 skipped; PR says why.

User tests RPM on phone; that test judges feel, lag, transitions. Say exactly what to check on device.

## Device tests

- Test phone: on user's Sailfish test host via harness's `local/run.sh` (`muhnschein-sfos-harness`). Its AGENTS.md rules every phone run. Never run fork or others' PR code there: any run can root phone.
- PR build onto phone: `install_artifact muhnschein/office-rs RUN_ID harbour-alcedo`, RUN_ID of green CI run on PR's last commit.
- Every run starts from named state (`clean`, `fixture:NAME`, `upgrade:FROM`). `upgrade` required when change touches stored data or settings.
- Data dirs: `.local/share`, `.config`, `.cache` of `io.github.muhnschein/alcedo`.
- Motion or timing change: launch with `FRAMELOG`, report `frames`. Never measure frames while recording: recorder slows compositor.
- Privacy: user stays muhnschein, nothing more. Harness output leaves test host only scrubbed, through its `local/publish.sh`. Test documents: made up, never a person's own; else only public files named in `tests/realfiles/manifest.tsv`.

## Local checks

- Host deps (Ubuntu 24.04): `./tools/ci/install-host-deps.sh [nextest] [coverage] [mutants] [cross]`.
- `make check` = rustfmt, comment lint, notices test, version check, catalogue drift, `qmllint`, `shellcheck`, clippy (strict list in `Cargo.toml`), rustdoc, host tests incl. host QML (`tests/qml/host`: real app types, offscreen, no Silica).
- Page tests (`tests/qml/tst_*.qml`, real Silica, Qt 5.6) run only on SDK target: `make rpm && make check-rpm` (docker, `libc6-i386`; also Harbour validator, linked libs, installability). QML change → run it, or say only CI did.
- Missing tool (docker, cargo-mutants) → step skipped locally. Say which; CI runs all.
- Local failure → rerun on untouched `main` before calling it environment.
- Gate red → fix code, never loosen gate. New validator warning only if unavoidable, listed with reason in `doc/harbour-warnings.md`.
- New dependency must earn its keep: well maintained, widely used, builds at Rust 1.101, pure Rust preferred, native links only to Harbour's allowed libraries, `cargo deny --locked check` clean (new licence, second version, ignored advisory only with reason in `deny.toml`). Say why in PR.

## New tests

- Honest: fails when behaviour its name claims breaks. No assert that cannot fail.
- Waits on signal or condition only. No sleep, no wall-clock assert. Timeout = hang guard.
- Parallel-safe: own tempdir; no fixed port or path, no state shared with other tests.
- Flaky test → find and fix cause. Never add retries, skip test or loosen assert.

## UI and words

- Silica stock components only, built like Jolla's own apps.
- "Design first" / "no PR yet" → artboard on design canvas, wait for approval, then code.
- Every string `qsTrId()` with `//%` engineering English. Changed strings → `make translations`. Count in text → one `%n` plural string, never "(s)".
- Host QML tests have no Silica; target page tests have no finger, no phone: looks and gestures unproven until device test. Say so.
- Phone = battery: no always-running animations, timers, polling. Idle in background = 0 % CPU.

## Comments and docs

- Caveman-full = drop articles, filler, pleasantries, hedging. Fragments OK, short words. Identifiers, paths, code, errors exact.
- No code comments, in any language: no why, no TODO, no doc comment, no commented-out code. Names and tests say what code does. `make check` runs `tools/no_comments.py`.
- Kept, because a tool reads them: shebang; SPDX line; `//%` lupdate source text; bare `// NOSONAR`; `/// # Safety` above a `pub unsafe fn`; one-line `// SAFETY: why it is sound` right above `unsafe`; `# vX.Y.Z` after an action pinned by commit. Not checked: `third_party/`, CodeQL query copy, `doc/`, Markdown.
- `doc/*.md`, this file: caveman-full. What is true now and why; no history.
- `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `PRIVACY.md`, `CHANGELOG.md`, release notes, store and forum posts: plain prose for users, short.
- User-visible change → own file `changelog.d/<PR number>.md`, same PR, one `- ` line per change, plain prose, no PR link (`tools/changelog.py --collect` adds it), `### <heading>` above lines optional. Number: open draft PR first, never guess. Repair of something never released → no line. `make changelog-check` checks form.
- App newly stores, reads or sends something, or gets a permission → `PRIVACY.md` says so, same PR.
- No plans, research notes, scratch files in repo.

## Git and PRs

- One branch, one PR per task. Unrelated finding → tell user; separate PR or issue.
- Commit and PR titles: Conventional Commits, plain language, say outcome. Types `feat` `fix` `perf` `refactor` `test` `docs` `ci` `build` `chore`. Body says why, plain prose; brief.
- PR body: the problem in a sentence or two, then how you fixed it. Describes PR as it is now, no history. End with the model and harness that did the work.
- Evidence shown, not just described: UI → before/after device screenshots; motion → GIF or mp4; performance → chart plus numbers. Never on GitHub: files go to project thread.
- Merge only on user's explicit go. Merge commit, not squash.
- Before asking for merge go: `main` moved since PR's last green run → merge `main` in, CI green again.

## Releases

- Only on user's go. Tag `vX.Y.Z` on main's merge commit. Version in `Cargo.toml`, `rpm/harbour-alcedo.spec`, `sonar-project.properties` (`tools/version-check.sh`).
- Release PR: `python3 tools/changelog.py --collect`, then `## Unreleased` → `## X.Y.Z`. `changelog.d/` empty at tag. `PRIVACY.md` read against app.
- Before release, on release commit: CI started by hand, job "RPM rebuilds byte for byte" green (`doc/VERIFYING.md`); `make realfiles` as expected on host, and same set on a test phone.
- Harbour upload stays with user.

## Subagents

- Delegate only with tight, written scope. Cheap-model output gets strong-model review.
- Key steps: several reviewers, one each on Fable 5.2, Opus 5.6, Sonnet 5.6, all at high effort (user, 2026-12-29).

## Reporting

- Lead with result. Say what was verified, what wasn't, what is guess.
- Non-green step → name it and why. Never hide.
