# Kirjo

*Office suite for Sailfish OS, aimed at Jolla's Harbour store.*

## What this is

- One app for text documents, spreadsheets, presentations: view first, edit next.
- Engines: [wordcraft](https://github.com/storytold/wordcraft), [gridcraft](https://github.com/storytold/gridcraft), [deckcraft](https://github.com/storytold/deckcraft). Silica UI on top.
- Feature reference: [FjordOffice](https://github.com/fsilye/harbour-fjordoffice). AGPL: no code from it.

Today: opens .docx, .xlsx, .pptx, shows them, copies words and cells. No editing in UI yet; engine side already takes cell changes and saves.

## How a file gets on screen

- `Document` (QML type, `office-qt`) starts one engine thread per file (`office_engine::Engine`). Only that thread touches the engine's session: opens, lays out, recalculates, saves.
- After each job it publishes a `View`: finished layout or workbook, never changed again, rising `revision`. Interface asks the last `View` for sizes, words, cells; never waits for the engine.
- `PageView` (QML item, as large as the visible part) cuts the page into 512 px tiles. Two drawing threads (`Painter`) paint wanted tiles from the `View`, nearest first. Old tile stays until its replacement arrives.
- Gap (tools open in the page): `PageView` moves tiles below `gapAt` down by `gapHeight` itself; nothing is painted again.
- Text: wordcraft's `Web` view, one long page as wide as the screen. Our patches there: pictures and tables shrink to the column, floating pictures and text boxes stay at their paragraph and push text aside; box made narrower gets taller; picture meant to lie behind text stays behind it. Sheets: own drawing (`office-engine/src/sheet`), gridcraft has none. Slides: deckcraft's.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its text's size, but not for merged cells (gridcraft's rule): large title in a merged cell can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: frozen panes, right-to-left order, icon sets, dashed borders (drawn solid), equations, ink, pictures inside cells.

## Opening from other apps

- Desktop file: `MimeType` = exactly the kinds we open (test in `kind.rs`); `X-DBusActivatable=true` = Lipstick calls our service instead of starting the program; `ExecDBus` = Sailjail writes the D-Bus service file, so that call also starts the app. Files on the command line are not read.
- `-prestart` in `ExecDBus`: started by a call → window stays hidden until call says what to show, else empty start page flashes before the document. Started from command line → shown at once.
- `X-Maemo-*`: `xdg-open` and `Qt.openUrlExternally` in other apps go through libcontentaction, which knows neither `X-DBusActivatable` nor our `Open`; with these keys it calls `openFiles` of same service. Lipstick prefers them too: file and icon tap both arrive as `openFiles`, icon with an empty list (seen on 5.2.0.22). `Open` and `Activate` stay for callers that follow the standard.
- `qml/AppService.qml` owns `io.github.muhnschein.kirjo` (name = `OrganizationName.ApplicationName`, else sandbox refuses it; test in `reach.rs`).
- Share sheet of other apps: `X-Share-Methods=files`, offered for the same kinds (same test); `ShareProvider` in the window takes the file, then same way as `Open`. It must be on the bus before the name is, else a share that starts Kirjo finds nobody: so `AppService` is created last.
- Window goes back to start page without animation, start page opens the file: one place that opens files, for picker and other apps. File that is open already only comes to the front, place kept; one that failed, or whose size or time changed since it was read, is opened again. Several files at once: first one.
- Page stack busy → file waits until it is not; a later file replaces a waiting one.
- Sandbox shows only Documents, Downloads (also Android's), memory cards. Lautta and others can hand over a file from elsewhere: page says why it can't be opened (`office-core/src/reach.rs`, same list as `Permissions`).

## Limits

| What | Limit | Then |
|---|---|---|
| Heap | half of phone's memory, 256 MiB to 1.5 GiB | engine or drawing thread stops for good, document says so; app stays, but opens nothing more until restarted |
| Heap, any other thread | 1.5 × that | app ends; phone doesn't |
| File | quarter of heap limit; regular files only | refused before reading |
| Pictures of slides kept unpacked | quarter of heap limit, together | least recently drawn go; all go when document closes |
| One picture in a slide, unpacked | same | grey box instead; WMF and EMF drawings get fewer pixels |
| Pictures of text documents kept unpacked | 128 MiB for photos, 128 MiB for WMF and EMF drawings (engine's own) | least recently drawn go; all go when document closes |
| Text drawn per cell | 1024 characters | rest left out |
| Row or column in a sheet | at least 1 unit thick, unless hidden | thinner ones drawn 1 unit thick |

`TODAY()` and `NOW()` follow phone's time zone; after a change of zone or day, cells catch up at next recalculation.

Crash inside an engine → caught, document counts as damaged. Closing a document doesn't interrupt a job under way; engines have no way to stop one.

Text more than about 370,000 points down (thousands of pages): line crossing a tile edge can show a one-pixel step; engine places lines in 32-bit numbers.

## Platform

- Sailfish OS 5.2+, aarch64, Qt 5.6, Silica.
- Harbour validator is authority; CI runs it on every RPM. Rules design leans on:
  - Files only under `/usr/bin/harbour-kirjo`, `/usr/share/harbour-kirjo/`, desktop file, icons.
  - Links only libraries on Harbour's list; `tools/ci/check-rpm.sh` names those in use. No RPATH. Rest static Rust.
  - QML imports only from Harbour's allowed list; own module `Kirjo`.
  - `X-Nemo-Application-Type=silica-qt5`: booster loads binary, looks up `main` in dynamic symbols; `crates/harbour-kirjo/build.rs` exports it.
  - TLS segment aligned to 128: libhybris uses first thread-local slots of an executable.

## Sandbox

| Permission | Why |
|---|---|
| `Documents`, `Downloads` | user's files |
| `RemovableMedia` | files on SD card, USB drive |

Not requested: `Internet` (engines' download code isn't even built in), `UserDirs`, `MediaIndexing`.
