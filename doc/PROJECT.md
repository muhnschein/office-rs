# office-rs

*Office suite for Sailfish OS, aimed at Jolla's Harbour store.*

## What this is

- One app for text documents, spreadsheets, presentations: view first, edit next.
- Engines: [wordcraft](https://github.com/storytold/wordcraft), [gridcraft](https://github.com/storytold/gridcraft), [deckcraft](https://github.com/storytold/deckcraft). Silica UI on top.
- Feature reference: [FjordOffice](https://github.com/fsilye/harbour-fjordoffice). AGPL: no code from it.

Today: skeleton. Picks a file, names its kind, shows nothing of it.

## Platform

- Sailfish OS 5.2+, aarch64, Qt 5.6, Silica.
- Harbour validator is authority; CI runs it on every RPM. Rules design leans on:
  - Files only under `/usr/bin/harbour-office-rs`, `/usr/share/harbour-office-rs/`, desktop file, icons.
  - Links only libraries on Harbour's list; `tools/ci/check-rpm.sh` names those in use. No RPATH. Rest static Rust.
  - QML imports only from Harbour's allowed list; own module `OfficeRs`.
  - `X-Nemo-Application-Type=silica-qt5`: booster loads binary, looks up `main` in dynamic symbols; `crates/harbour-office-rs/build.rs` exports it.
  - TLS segment aligned to 128: libhybris uses first thread-local slots of an executable.

## Saving

- Engines write whole file anew from their own model: what model does not know is gone, even far from edit. So app never stores an engine's save as is.
- `keep::save(original, edited, room, reopen)`: `original` = bytes as first opened (stays so over repeated saves), `room` = bytes of memory `keep` may take, `reopen` = open in engine and save again. Difference between `reopen(original)` and `edited` = person's edit; only that goes into `original`. Result must open in engine as same document as `edited`.
- `Saved.how`, best first: `Untouched`, `Woven` (letters, runs, cells), `Coarse` (whole changed paragraphs), `PartsReplaced` (changed parts anew), `EngineOnly`. `Saved.lost` names what is missing in result, for a warning before saving over original.
- Digital signatures go on any edit, reported as lost. Calculation order (`calcChain`) goes on any sheet edit; office programs rebuild it.
- Strict OOXML file: open and keep `keep::transitional(bytes)`; strict original is never woven.
- Encrypted or damaged original, or part too large for `room`: `EngineOnly`, loss kind `Unknown`. Memory taken: about 14 times XML of largest part.
- Loss kind `Formatting`: something replaced as a whole held more than engine knows; not counted, not named closer.
- Newer colour rules (`x14`) follow old rule they extend. Ones without old rule, and sparklines, whose cells moved go and are reported.
- Not kept in step when rows or columns move: cell places inside `ignoredErrors`, `scenarios`, `customSheetViews`, `cellWatches`.

## Sandbox

| Permission | Why |
|---|---|
| `Documents`, `Downloads` | user's files |
| `RemovableMedia` | files on SD card, USB drive |

Not requested: `Internet`, `UserDirs`, `MediaIndexing`.
