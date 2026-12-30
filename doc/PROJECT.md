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
- Text: wordcraft's `Web` view, one long page as wide as the screen. Our patches there: pictures and tables shrink to the column, floating pictures and text boxes stay at their paragraph and push text aside; box made narrower gets taller; picture meant to lie behind text stays behind it. Sheets: own drawing (`office-engine/src/sheet`), gridcraft has none; shapes and pictures on them: deckcraft's; text squeezed up to 7 % before it counts as too wide, because Excel's letters are that much narrower. Slides: deckcraft's.
- Sheets show numbers, dates, month names in phone's region (`Locale`, read from `QLocale::system()`; engine's own region when it knows tag, else built from Qt's values). Input: `region::typed_into` turns what was typed into American form `cell.set` wants. File keeps canonical values and codes.
- Opening a sheet trusts results saved in file, as Excel does. Calculated on opening: formulas without saved result, clock and other volatile ones, what reads either; everything when file asks (`fullCalcOnLoad`). Formula needing another workbook or a macro keeps saved result.
- Zoom: `zoom` changes with fingers; tiles stay at zoom they were drawn at, stretched, until drawn anew (`office_core::layers`). Drawn anew once fingers lift, or earlier when pinch went far. Old layer goes when new one covers window: never white between.
- Pinch: `Fingers` watches window's touches. Second finger down → takes both from everything below, so no tap, hold, scroll or back swipe. QML's own `PinchArea` doesn't start once a Flickable has first finger. `PinchZoom.qml` keeps point under fingers in place.
- Text zoom: page only stretched while fingers are down; on release text is laid out anew at new size, still picture stays until new layout is painted whole. Words held and place under fingers are found again by document position (`Document.mark`, `marked`). Until `PageView` says `whole`, marks and handles stay hidden and open gap stays where old picture has it. Picture as wide as screen can't grow. Largest size also bound by wordcraft: no page narrower than 144 points.
- Sheets 0.4 to 3 times plain size, slides screen width to 5 times.
- Row numbers, column letters: `LineNames` makes texts for smallest zoom ahead, few per tick after opening; pinch only moves and scales those in sight. Making texts during pinch, or moving ones out of sight, costs frames.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its cells' font size, but not for merged cells or larger letters inside a string (gridcraft's rule): large title there can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: frozen panes, right-to-left order of columns (Hebrew, Arabic text in such a sheet starts left, else it would be cut), borders slanting with turned headings, justified text, equations, ink, pictures inside cells, icon rules only Excel 2010 and later know.

## Fonts

Line and page breaks need fonts as wide as Microsoft's; those can't be shipped. Engines swap in look-alikes by name:

| Asked for | Drawn with | From |
|---|---|---|
| Calibri | Carlito | our package, `third_party/fonts` |
| Cambria | Caladea 1.002 (2013); newer 1.001 has other widths. Greek, Cyrillic: Liberation Serif | our package; Sailfish |
| Arial, Times New Roman, Courier New | Liberation Sans, Serif, Mono | Sailfish (`sailfish-fonts`) |
| Aptos (Office default since 2023) | Inter in text and sheets, Liberation Sans in slides; other widths, no free look-alike known | wordcraft; Sailfish |
| Unknown sans-serif | Carlito | our package |

`office_engine::add_fonts` names our folder to both font lookups (wordcraft's for text and sheets, craft-libs' for slides) before first use; font file is read when a document needs its family. `tests/qml/tst_fonts.qml` measures all five on SDK target.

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

Crash inside an engine → caught, document counts as damaged.

Closing a document ends its work: opening, layout, recalculation, drawing stop at next stop point (`crates/stop`), memory is freed. A save, and every change queued before it, still runs to its end; changes queued after it are dropped. No stop point inside vello (one tile already being filled: many large blurred shadows can take seconds), picture decoding, unpacking; within one paragraph of tens of thousands of words, some steps run to their end (a fraction of a second).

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
