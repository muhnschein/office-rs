# Kirjo

*Office suite for Sailfish OS, aimed at Jolla's Harbour store.*

## What this is

- One app for text documents, spreadsheets, presentations: view first, edit next.
- Engines: [wordcraft](https://github.com/storytold/wordcraft), [gridcraft](https://github.com/storytold/gridcraft), [deckcraft](https://github.com/storytold/deckcraft). Silica UI on top.
- Feature reference: [FjordOffice](https://github.com/fsilye/harbour-fjordoffice). AGPL: no code from it.

Today: opens .docx, .xlsx, .pptx, shows them, copies words and cells; edits and saves .docx and .xlsx. No slide editing yet.

## How a file gets on screen

- `Document` (QML type, `office-qt`) starts one engine thread per file (`office_engine::Engine`). Only that thread touches the engine's session: opens, lays out, recalculates, saves.
- After each job it publishes a `View`: finished layout or workbook, never changed again, rising `revision`. Interface asks the last `View` for sizes, words, cells; never waits for the engine.
- `PageView` (QML item, as large as the visible part) cuts the page into 512 px tiles. Two drawing threads (`Painter`) paint wanted tiles from the `View`, nearest first. Old tile stays until its replacement arrives.
- Gap (tools open in the page): `PageView` moves tiles below `gapAt` down by `gapHeight` itself; nothing is painted again.
- Text: wordcraft's `Web` view, one long page as wide as the screen. Our patches there: pictures and tables shrink to the column, floating pictures and text boxes stay at their paragraph and push text aside; box made narrower gets taller; picture meant to lie behind text stays behind it. Sheets: own drawing (`office-engine/src/sheet`), gridcraft has none; shapes and pictures on them: deckcraft's; text squeezed up to 7 % before it counts as too wide, because Excel's letters are that much narrower. Slides: deckcraft's.
- Sheets show numbers, dates, month names in phone's region (`Locale`, read from `QLocale::system()`; engine's own region when it knows tag, else built from Qt's values). Input: `region::typed_into` turns what was typed into American form `cell.set` wants. File keeps canonical values and codes.
- Opening a sheet trusts results saved in file, as Excel does. Calculated on opening: formulas without saved result, clock and other volatile ones, what reads either; everything when file asks (`fullCalcOnLoad`). Formula needing another workbook or a macro keeps saved result.
- Title above slides stays put; only slides scroll.
- Slide on the full screen (`SlidePage`, opened by a tap): one `Paper` per slide, `zoom` that fits it, neighbours painted ahead by `PagedView`. Upright it shows the speaker's notes below, turned only the slide. Hidden slides are left out, unless tapped themselves; numbers stay those of the file. Display stays on while it is in front (`Nemo.KeepAlive`). Notes come from deckcraft as plain paragraphs: no bullets, numbering, bold or links; equations in linear form, as `1/2`.
- Zoom: `zoom` changes with fingers; tiles stay at zoom they were drawn at, stretched, until drawn anew (`office_core::layers`). Drawn anew once fingers lift, or earlier when pinch went far. Old layer goes when new one covers window: never white between.
- Pinch: `Fingers` watches window's touches. Second finger down → takes both from everything below, so no tap, hold, scroll or back swipe. QML's own `PinchArea` doesn't start once a Flickable has first finger. Touches arrive faster than frames, and no queue behind them is shortened by Qt for an event filter: `Fingers` tells only newest place, once per frame (`afterAnimating`). Each one told alone → slow phone falls behind, picture stands still. `PinchZoom.qml` keeps point under fingers in place.
- Text zoom: page only stretched while fingers are down; on release text is laid out anew at new size, still picture stays until new layout is painted whole. Words held and place under fingers are found again by document position (`Document.mark`, `marked`). Until `PageView` says `whole`, marks and handles stay hidden and open gap stays where old picture has it. Picture as wide as screen can't grow. Largest size also bound by wordcraft: no page narrower than 144 points.
- Sheets 0.4 to 3 times plain size, slides screen width to 5 times.
- Row numbers, column letters: `LineNames` makes texts for smallest zoom ahead, few per tick after opening; pinch only moves and scales those in sight. `PinchZoom.stepping`: size and place change one after the other, so names look only once both are set; else far rows are made for a wrong place twice per step. Making texts during pinch, or moving ones out of sight, costs frames.
- Frozen panes: up to three more `Paper`s (rows, columns, corner; `FrozenPanes.qml`) beside the grid's, own `LineNames`; none loaded while sheet has none. Grid's paper starts where they end: Silica dims parts one by one under an open menu, overlap would shine through. They don't look ahead the way they never scroll (`stillAcross`, `stillDown`). Gone while a cell is open or selected, so gap, frames, handles know one paper only.
- Hidden frozen part rests: `PageView.resting` = no tile wishes, no painting; `Rest.qml` keeps last zoom, place, revision. Wakes when a finger touches the sheet, shows and takes touches once `PageView.filled`.
- Tap in frozen part → grid goes back to its start that way, cell stays where it was. Finger's place decides, not cell's start: merged cell can reach over the edge.
- Direction that takes over 60 % of the room isn't frozen until zoomed out; freezing one that large is refused before the step. Rows, columns added or deleted inside frozen part move its end (gridcraft patch 0011). Count from row 1, column A: file frozen while scrolled (rows above can't be reached in Excel) shows its first rows instead.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its cells' font size, but not for merged cells or larger letters inside a string (gridcraft's rule): large title there can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: right-to-left order of columns (Hebrew, Arabic text in such a sheet starts left, else it would be cut), borders slanting with turned headings, justified text, equations, ink, pictures inside cells, icon rules only Excel 2010 and later know.

## Editing

Shared by text, sheets, slides:

- Interface numbers every change: `Job::Step(number, Change)`. Engine answers each number once (`News::Answered`), also refused ones; waiting steps are taken together, one `View` for all. `View.last_step` = newest step in it. No confirmation → interface knows its view is old.
- `View.revision` rises only when drawn content changed; caret and selection moves don't repaint tiles. QML: `changed` = revision, status, pages; `stepped` = every view.
- Undo, Redo = steps like others. Letters typed in one go = one undo step, each Backspace its own; tap ends it.
- `dragging` body → no swipe back.

Text:

- `KeyTarget` (QML item, `office-qt/src/keyboard.rs`) = input method's partner. Keyboard asks for text around caret synchronously, engine is on another thread: so `office_core::typing::Typing` keeps copy of caret's paragraph, applies keys to it at once, sends them on. UTF-16 units toward keyboard, code points toward engine.
- After tap or command, copy is old: keys wait there until engine answered. Composed word that lost its place → `lostWord`, keyboard starts anew.
- Word being composed is in the engine's text already, underlined in page.
- Selection's tools open in gap below last selected line; keyboard and gap never together. Handles: finger's offset kept, line above finger; drag to edge scrolls, once finger itself moved that way and only while it is down.
- Reading until a tap in text; again once keyboard was swiped away. Held word then offers Copy and Share only. Hold while writing keeps all tools. Hold on empty line = tap.
- Tools without words carry name for screen readers. Rarer ones on page "More"; any choice there goes straight back to text, gap still open.
- Own signs: `qml/icons`, 32 units wide, outline 1 unit, so as thick as Sailfish's at medium size (needs Qt's SVG plugin, in RPM's `Requires`). Theme's sign where one fits; its clipboard already means Copy, so Paste has its own.
- Font list: document's font first, then Word's usual ones and all of phone. Not installed → says so; engine draws with nearest one.
- Protected document: engine refuses change (`answered`) → keyboard closes, one notice per opening.
- Title and Undo/Redo stand still above text, so pull-down menu is in reach everywhere.

Sheets:

- gridcraft recalculates inside every change, up to seconds in a slow sheet. So second thread, "sketch" (`office-engine/src/sketching.rs`, `sheet/sketch.rs`), keeps copy of workbook that calculates nothing by itself: shows typed value at once, answers `Question`s (`News::Told`: result of half-typed formula). Real view replaces sketch when done.
- All news of a sheet pass sketch thread; it numbers `revision`, puts steps not yet in real view back on top. Panic there, or half of heap limit in use → empty sketch that answers nothing until next real view; waiting steps are kept.
- Rows moved, sort, paste, undo, redo can't be sketched: page takes no taps until answered (`blockedBy`), busy sign after 0.6 s.
- Steps not taken together: ten quick entries in a slow sheet = ten recalculations, save waits for them.
- Tap = type, hold = select. Typing: `FormulaField` in gap below row, own `NumberPad` (beside sheet in landscape), Sailfish keyboard behind "abc". Selecting: `SheetTools` in gap, rarer ones on `SheetMorePage`.
- Formulas typed and shown American way (dot, comma between values); plain numbers, dates in phone's region. Tapped cell goes into formula when caret stands where a value may (`office_core::formula::point`), replaces reference under caret. Other sheets' cells: only by typing.
- `commit()` takes typed text over, or refuses and names mistake. Save, undo, other cell, other sheet all go through it. Text not taken over yet counts as unsaved.
- Copied text (`News::Copied`) comes from document thread, so results in it are right even in a slow sheet; written in phone's region, because paste reads it that way. Page remembers it: same text back from clipboard → `pasteOwn`, engine pastes its own copy with formulas and formats.
- Cell with a format ending in `%`: offered as `12.5%`, because engine reads a bare 1 or more there as percent, less as fraction.
- Sheets added, renamed, deleted on `SheetsPage` (pull-down menu; `Change::Sheets`). Each is one undo step, so no remorse timer. `SheetBody.follow()` knows sheets by `pageId` (gridcraft's `SheetUid`): stays on sheet shown when others come or go, opens one that is new or back. It runs before anything else reads new `revision`, else scroll place is lost. New sheet gets `sheetId` no sheet had since opening: `keep` pairs sheets by name and number, would weave leftovers of a deleted one into it. `ComboBox` only offers sheets, never holds the choice: Silica resets its index when items change.
- Changes go through `gridcraft`'s own commands (`sheet/edit.rs`). Protected cell → refused.
- Sort from one held cell: whole block of cells around it, but title merged across columns, and all rows from first sum at end on, stay; held below that sum → whole block, as the engine does (`sheet/sorting.rs`); heading is the engine's guess. Several cells held → exactly those rows, in those columns.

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
| Heap | half of phone's memory, 256 MiB to 1.5 GiB | engine thread stops for good, page says document needs too much memory, or that changes since last save are lost; app stays, but opens nothing more until restarted |
| Heap, drawing | 7/8 of that | drawing thread stops for good; document with unsaved changes stays open, can be saved, notice says so; others close as above |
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
- `Document.save()` = one job on engine thread (`Saver`), in order with steps: later keys wait, count as unsaved. No autosave.
- Writing (`disk.rs`): whole new file `.kirjo-saving` in same folder, synced, renamed over old one. Crash or full storage leaves old file whole; next save in that folder removes leftover. Mode bits kept where file system has them; owner, extended attributes, hard links not. Link followed, not replaced.
- File differs from what was read or last written (inode, date, length; then content) → `changed`, nothing written; `saveOver()` replaces it. File gone → written anew. Something else changing file between check and rename goes unnoticed.
- Losses that can't be named (`EngineOnly`, or kind `Unknown`) → `lossy`, nothing written, page asks; `saveOver()` accepts whatever was asked since last `save()`, so `lossy` and `changed` can follow each other. Accepted once → not asked again for this document. Named losses told after saving.
- Problems by name: `changed`, `lossy`, `read-only`, `full`, `unwritable`, `refused`, `memory`.
- Save while keys wait behind an unanswered tap (`Typing`) → goes to engine after them.
- Memory (`office_core::Room`) checked before each step, so engine thread never stops with edits in it. Saving plans with 3/4 of heap limit; rest for drawing and error. Estimates: unpacked XML and media of file, what first opening kept, text written since; factors measured per kind (letters of long, short, empty, many-styled paragraphs, tables; sheets of numbers, words, formulas; slides of shapes, lines; photos in all three), rounded up.
- Engine's own write doesn't fit (needs 3 × media, about 5 × XML + 2 × model for text) → `memory`, document stays open. That fits but opening again doesn't → `EngineOnly`, so `lossy`. Photos in one letter: woven up to 1/16 to 1/13 of heap limit, writable up to 1/8 to 1/7 (engine holds each photo in next power of two).
- `unsaved`: compared with last saved state, so undo back to it clears it.
- Leaving page with unsaved changes → back on first page, question on top of it: Save, Discard, or back to text with edits kept; page object lives until answered. No way back while save runs. Losses → own page after saving, not repeated while same.
- App closed from home screen: no question, unsaved edits gone; file stays as last saved. Save under way: old file or new one, never half.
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

Writable by sailjail-permissions 1.1.22 (folders whitelisted, nothing read-only); not tried on phone.
Cards: FAT and exFAT rename over old file, keep no mode bits, dates to 2 s (FAT; hence content check). Card mounted read-only → `read-only`; pulled out → `unwritable`.

Not requested: `Internet` (engines' download code isn't even built in), `UserDirs`, `MediaIndexing`.
