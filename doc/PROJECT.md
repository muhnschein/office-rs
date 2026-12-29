# office-rs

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
- Zoom: `zoom` changes with fingers; tiles stay at zoom they were drawn at, stretched, until drawn anew (`office_core::layers`). Drawn anew once fingers lift, or earlier when pinch went far. Old layer goes when new one covers window: never white between.
- Pinch: `Fingers` watches window's touches. Second finger down → takes both from everything below, so no tap, hold, scroll or back swipe. QML's own `PinchArea` doesn't start once a Flickable has first finger. `PinchZoom.qml` keeps point under fingers in place.
- Text zoom: page only stretched while fingers are down; on release text is laid out anew at new size, still picture stays until new layout is painted whole. Words held and place under fingers are found again by document position (`Document.mark`, `marked`). Picture as wide as screen can't grow. Largest size also bound by wordcraft: no page narrower than 144 points.
- Sheets 0.4 to 3 times plain size, slides screen width to 5 times.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its cells' font size, but not for merged cells or larger letters inside a string (gridcraft's rule): large title there can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: frozen panes, right-to-left order of columns (Hebrew, Arabic text in such a sheet starts left, else it would be cut), borders slanting with turned headings, justified text, equations, ink, pictures inside cells, icon rules only Excel 2010 and later know.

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
- Selection's tools open in gap below last selected line; keyboard and gap never together. Handles: finger's offset kept, line above finger; drag to edge scrolls.
- Title and Undo/Redo stand still above text, so pull-down menu is in reach everywhere.

Sheets:

- gridcraft recalculates inside every change, up to seconds in a slow sheet. So second thread, "sketch" (`office-engine/src/sketching.rs`, `sheet/sketch.rs`), keeps copy of workbook that calculates nothing by itself: shows typed value at once, answers `Question`s (`News::Told`: result of half-typed formula, text to copy). Real view replaces sketch when done.
- All news of a sheet pass sketch thread; it numbers `revision`, puts steps not yet in real view back on top. Panic there → fresh sketch, real view shown.
- Rows moved, sort, paste, undo, redo can't be sketched: page takes no taps until answered (`blockedBy`), busy sign after 0.6 s.
- Steps not taken together: ten quick entries in a slow sheet = ten recalculations, save waits for them.
- Tap = type, hold = select. Typing: `FormulaField` in gap below row, own `NumberPad` (beside sheet in landscape), Sailfish keyboard behind "abc". Selecting: `SheetTools` in gap, rarer ones on `SheetMorePage`.
- Formulas typed and shown American way (dot, comma between values); plain numbers, dates in phone's region. Tapped cell goes into formula when caret stands where a value may (`office_core::formula::point`), replaces reference under caret. Other sheets' cells: only by typing.
- `commit()` takes typed text over, or refuses and names mistake. Save, undo, other cell, other sheet all go through it. Text not taken over yet counts as unsaved.
- Changes go through `gridcraft`'s own commands (`sheet/edit.rs`). Protected cell → refused.

## Limits

| What | Limit | Then |
|---|---|---|
| Heap | half of phone's memory, 256 MiB to 1.5 GiB | engine or drawing thread stops for good, document says so; app stays, but opens nothing more until restarted |
| Heap, any other thread | 1.5 × that | app ends; phone doesn't |
| File | quarter of heap limit; regular files only | refused before reading |
| Text drawn per cell | 1024 characters | rest left out |
| Row or column in a sheet | at least 1 unit thick, unless hidden | thinner ones drawn 1 unit thick |

Crash inside an engine → caught, document counts as damaged. Closing a document doesn't interrupt a job under way; engines have no way to stop one.

Text more than about 370,000 points down (thousands of pages): line crossing a tile edge can show a one-pixel step; engine places lines in 32-bit numbers.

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
- `Document.save()` = one job on engine thread (`Saver`), in order with steps: later keys wait, count as unsaved. No autosave.
- Writing (`disk.rs`): whole new file `.office-rs-saving` in same folder, synced, renamed over old one. Crash or full storage leaves old file whole; next save in that folder removes leftover. Mode bits kept where file system has them; owner, extended attributes, hard links not. Link followed, not replaced.
- File differs from what was read or last written (inode, date, length; then content) → `changed`, nothing written; `saveOver()` replaces it. File gone → written anew. Something else changing file between check and rename goes unnoticed.
- Problems by name: `changed`, `read-only`, `full`, `unwritable`, `refused`, `memory`.
- `room` = heap limit − heap in use − what opening file again takes (`office_core::Room`, estimated from file size and first opening). Too little even for opening again → `EngineOnly` with loss told, instead of engine thread stopped with edits in it.
- `unsaved`: compared with last saved state, so undo back to it clears it.
- Leaving page with unsaved changes → back on first page, question Save or Discard; page object lives until answered. No way back while save runs. Losses → own page after saving, not repeated while same.
- App closed from home screen: no question, unsaved edits gone; file stays as last saved. Save under way: old file or new one, never half.

## Sandbox

| Permission | Why |
|---|---|
| `Documents`, `Downloads` | user's files |
| `RemovableMedia` | files on SD card, USB drive |

Writable by sailjail-permissions 1.1.22 (folders whitelisted, nothing read-only); not tried on phone.
Cards: FAT and exFAT rename over old file, keep no mode bits, dates to 2 s (FAT; hence content check). Card mounted read-only → `read-only`; pulled out → `unwritable`.

Not requested: `Internet` (engines' download code isn't even built in), `UserDirs`, `MediaIndexing`.
