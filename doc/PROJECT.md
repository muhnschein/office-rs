# Kirjo

*Office suite for Sailfish OS, aimed at Jolla's Harbour store.*

## What this is

- One app for text documents, spreadsheets, presentations: view first, edit next.
- Engines: [wordcraft](https://github.com/storytold/wordcraft), [gridcraft](https://github.com/storytold/gridcraft), [deckcraft](https://github.com/storytold/deckcraft). Silica UI on top.
- Feature reference: [FjordOffice](https://github.com/fsilye/harbour-fjordoffice). AGPL: no code from it.

Today: opens files below, shows them, copies words and cells. No editing in UI yet; engine side already takes cell changes and saves.

## File formats

| Opens | Saves as | Limits |
|---|---|---|
| .docx, .xlsx, .pptx | itself | what engines don't know is lost |
| .odt | .odt | see below |
| .ods | not at all | gridcraft reads values only: no formulas, formatting, hidden state. View only, page says so |
| .doc, .rtf, .txt | .docx | |
| .xls | .xlsx | charts, pictures, comments, conditional formatting not read; page says so |
| .csv | .xlsx | every field stays text as written: gridcraft reads dates and numbers the American way until a region is set |
| .ppt | .pptx | |
| .odp | not opened | deckcraft can't read it; page says so |

- `Format::saved_as` decides: file never saved in another format unasked, `Saved.format` names it.
- No own OpenDocument converter: engines are getting theirs. Check their newest code before adding here.
- .odt: `craft-odf` remembers original markup, wordcraft drops it between open and save. `office-engine/src/opendocument.rs` reads it again from the original bytes at save, so untouched parts keep it. Result is opened again: body words lost → wordcraft's plain save; lost there too → save refused. Lost pictures, notes, text boxes, headers, or things the engine never read are counted in `Saved.missing`: saving UI must tell the user.
- Failure reason comes from engine's error text, file name taken out first.
- Content beats extension in engines: .ods named .xlsx opens as values only, so it is never saved.
- .ods, .csv hold no column widths we can read: columns widened to content of first 1000 rows, up to 240 units.
- `Note`: one line under page header when file holds something not shown.

## How a file gets on screen

- `Document` (QML type, `office-qt`) starts one engine thread per file (`office_engine::Engine`). Only that thread touches the engine's session: opens, lays out, recalculates, saves.
- After each job it publishes a `View`: finished layout or workbook, never changed again, rising `revision`. Interface asks the last `View` for sizes, words, cells; never waits for the engine.
- `PageView` (QML item, as large as the visible part) cuts the page into 512 px tiles. Two drawing threads (`Painter`) paint wanted tiles from the `View`, nearest first. Old tile stays until its replacement arrives.
- Gap (tools open in the page): `PageView` moves tiles below `gapAt` down by `gapHeight` itself; nothing is painted again.
- Text: wordcraft's `Web` view, one long page as wide as the screen. Our patches there: pictures and tables shrink to the column, floating pictures and text boxes stay at their paragraph and push text aside; box made narrower gets taller; picture meant to lie behind text stays behind it. Sheets: own drawing (`office-engine/src/sheet`), gridcraft has none. Slides: deckcraft's.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its text's size, but not for merged cells (gridcraft's rule): large title in a merged cell can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: frozen panes, right-to-left order, icon sets, dashed borders (drawn solid), equations, ink, pictures inside cells.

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

Crash inside an engine → caught, document counts as damaged. Closing a document doesn't interrupt a job under way; engines have no way to stop one. Its thread drops to lowest priority instead, so next file opens at full speed.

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
