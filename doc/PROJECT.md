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

## Sandbox

| Permission | Why |
|---|---|
| `Documents`, `Downloads` | user's files |
| `RemovableMedia` | files on SD card, USB drive |

Not requested: `Internet`, `UserDirs`, `MediaIndexing`.
