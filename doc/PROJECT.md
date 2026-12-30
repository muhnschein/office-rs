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
- Title above slides stays put; only slides scroll.
- Slide on the full screen (`SlidePage`, opened by a tap): one `Paper` per slide, `zoom` that fits it, neighbours painted ahead by `PagedView`. Upright it shows the speaker's notes below, turned only the slide. Hidden slides are left out, unless tapped themselves; numbers stay those of the file. Display stays on while it is in front (`Nemo.KeepAlive`). Notes come from deckcraft as plain paragraphs: no bullets, numbering, bold or links; equations in linear form, as `1/2`.
- Zoom: `zoom` changes with fingers; tiles stay at zoom they were drawn at, stretched, until drawn anew (`office_core::layers`). Drawn anew once fingers lift, or earlier when pinch went far. Old layer goes when new one covers window: never white between.
- Pinch: `Fingers` watches window's touches. Second finger down → takes both from everything below, so no tap, hold, scroll or back swipe. QML's own `PinchArea` doesn't start once a Flickable has first finger. `PinchZoom.qml` keeps point under fingers in place.
- Text zoom: page only stretched while fingers are down; on release text is laid out anew at new size, still picture stays until new layout is painted whole. Words held and place under fingers are found again by document position (`Document.mark`, `marked`). Until `PageView` says `whole`, marks and handles stay hidden and open gap stays where old picture has it. Picture as wide as screen can't grow. Largest size also bound by wordcraft: no page narrower than 144 points.
- Sheets 0.4 to 3 times plain size, slides screen width to 5 times.
- Row numbers, column letters: `LineNames` makes texts for smallest zoom ahead, few per tick after opening; pinch only moves and scales those in sight. `PinchZoom.stepping`: size and place change one after the other, so names look only once both are set; else far rows are made for a wrong place twice per step. Making texts during pinch, or moving ones out of sight, costs frames.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its text's size, but not for merged cells (gridcraft's rule): large title in a merged cell can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: frozen panes, right-to-left order, icon sets, dashed borders (drawn solid), equations, ink, pictures inside cells.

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
| Notes of a slide | 20,000 characters | rest left out |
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

## Saving

- Engines write whole file anew from their own model: what model does not know is gone, even far from edit. So app never stores an engine's save as is.
- `keep::save(original, edited, room, reopen)`: `original` = bytes as first opened (stays so over repeated saves), `room` = bytes of memory `keep` may take, `reopen` = open in engine and save again. Difference between `reopen(original)` and `edited` = person's edit; only that goes into `original`. Result must open in engine as same document as `edited`.
- `Saved.how`, best first: `Untouched`, `Woven` (letters, runs, cells), `Coarse` (whole changed paragraphs), `PartsReplaced` (changed parts anew), `EngineOnly`. `Saved.lost` names what is missing in result, for a warning before saving over original.
- Old copies of what file shows go on any edit, not reported: preview picture, titles and link list in `docProps/app.xml`, texts in `sharedStrings.xml` no cell shows any more (entry stays, empty, so numbers of others hold). Office programs write them anew. Else deleted words stay readable in file.
- Digital signatures go on any edit, reported as lost. Calculation order (`calcChain`) goes on any edit of a sheet or of sheet list, hidden name of a filter whose range changed goes too; office programs rebuild both.
- Strict OOXML file: open and keep `keep::transitional(bytes)`; strict original is never woven. `None` for other files and for more than 128 MB of XML.
- Encrypted or damaged original, or part too large for `room`: `EngineOnly`. Loss kind `Unknown`: some part or links could not be read, so more may be gone than named. Memory taken: about 14 times XML of largest part, more for a single huge paragraph; one over 512 KB is replaced as a whole.
- Loss kind `Formatting`: something replaced as a whole held more than engine knows; not counted, not named closer.
- Newer colour rules (`x14`) follow old rule they extend. Ones without old rule, and sparklines, whose cells moved go and are reported.
- Only docx, xlsx, pptx (and their macro and template forms). Other kinds go around `keep`.
- `lost` counts what is gone, minus what person's edit removed. Chart sheet dropped by gridcraft (sheet renamed, cells moved) counts as lost chart.

Known gaps, sheets:

- Not kept in step when rows or columns move: cell places inside `ignoredErrors`, `scenarios`, `customSheetViews`, `cellWatches`, sort order inside tables.
- Sort order and link without target whose cells moved go; only link is reported.
- Moved cell whose look or text gridcraft cannot tell from another's keeps what gridcraft knows: named style, quote prefix, text runs may go. `vm` and stored results of functions gridcraft lacks always go.
- Chart that person changes is gridcraft's from then on, and so is one with title from a cell or `c15` ranges once its sheet is renamed or its cells move (`Formatting`).
- Chart whose sheet is renamed or cells move keeps its original look and follows. Other changes to it in same session (legend, axis titles, colours) are lost, not reported; new title or chart type is noticed.
- Pivot table keeps its own copy of source cells, with old values, until refreshed, as in Excel.
- Pivot chart: places gridcraft does not read keep old sheet name or cells (`Formatting`).
- Rows and columns removed with their values in one session: move can go unnoticed, what gridcraft does not know keeps old places.

Known gaps, text and slides:

- Duplicated slide: copy lacks what deckcraft does not know; original keeps it.
- New slide in exact place of a deleted one takes over its transition and animations.
- Slide with ActiveX controls: changing a shape replaces slide, controls go (reported). SmartArt slide: deleting or duplicating shapes can end in `PartsReplaced` or `EngineOnly`.
- Drawing changed while its paragraph moves, old VML WordArt: written anew (`Formatting`).
- Paragraph moved and changed in one session can lose text looks wordcraft does not know; not reported.
- Many floating shapes: wordcraft renumbers `relativeHeight` of all; some edits end in `EngineOnly`.

## Sandbox

| Permission | Why |
|---|---|
| `Documents`, `Downloads` | user's files |
| `RemovableMedia` | files on SD card, USB drive |

Not requested: `Internet` (engines' download code isn't even built in), `UserDirs`, `MediaIndexing`.
