# Kirjo

*Office suite for Sailfish OS, aimed at Jolla's Harbour store.*

## What this is

- One app for text documents, spreadsheets, presentations: view first, edit next.
- Engines: [wordcraft](https://github.com/storytold/wordcraft), [gridcraft](https://github.com/storytold/gridcraft), [deckcraft](https://github.com/storytold/deckcraft). Silica UI on top.
- Feature reference: [FjordOffice](https://github.com/fsilye/harbour-fjordoffice). AGPL: no code from it.

Today: opens .docx, .xlsx, .pptx, shows them, copies words and cells; edits and saves .docx and .pptx. No cell editing in UI yet; engine side already takes cell changes and saves.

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
- Row numbers, column letters: `LineNames` makes texts for smallest zoom ahead, few per tick after opening; pinch only moves and scales those in sight. Making texts during pinch, or moving ones out of sight, costs frames.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its text's size, but not for merged cells (gridcraft's rule): large title in a merged cell can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: frozen panes, right-to-left order, icon sets, dashed borders (drawn solid), equations, ink, pictures inside cells.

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
- Selection's tools open in gap below last selected line; keyboard and gap never together. Gap = right at line's lower end, else tips of next line show. Handles: move only once finger moved `startDragDistance`, so touch or pinch starting there leaves tools open; finger's offset kept, line above finger; drag to edge scrolls, once finger itself moved that way and only while it is down.
- Reading until a tap in text; again once keyboard was swiped away. Held word then offers Copy and Share only. Hold while writing keeps all tools. Hold on empty line = tap. Tap on caret's handle = all tools at caret (Paste, format of next letters, empty table row), caret stays in sight without keyboard; second tap = keyboard again. Handle's touch area is larger than its knob: tap beside knob goes to text below.
- Tools without words carry name for screen readers. Rarer ones on page "More"; any choice there goes straight back to text, gap still open.
- Own signs: `qml/icons`, 32 units wide, outline 1 unit, so as thick as Sailfish's at medium size (needs Qt's SVG plugin, in RPM's `Requires`). Theme's sign where one fits; its clipboard already means Copy, so Paste has its own.
- Font list: document's font first, then Word's usual ones and all of phone. Not installed → says so; engine draws with nearest one.
- Protected document: engine refuses change (`answered`) → keyboard closes, one notice per tap or hold.
- Style = whole paragraph, also with part of it held. Engine alone would give held words linked character style.
- App comes back from Home → `KeyTarget` gets active focus again → keyboard shown, as Jolla's Notes.
- Title and Undo/Redo stand still above text, so pull-down menu is in reach everywhere.

Slides:

- Tap = full screen. Hold = slide is held: word under finger selected, tools open in gap below slide's number, other slides dimmed. Slide held beside its text → tools for slide only. Typing starts from pencil; then tap moves caret, also into another box. New slide → typing starts by itself in its title, one moment after page is back in front: until then PageStack takes focus back, and keyboard with it. Tap beside text, on another slide, or while gap is open → nothing held. `Document.slide` = held slide: page, frame of text box, empty boxes, own background.
- Number of slide items depends on screen, never on window height or slide count: any change of a Repeater's number builds all anew, white for a moment.
- Gap = whole number of slides (`motion.cut`), so rotation and pinch need nothing. Gap open exactly while a slide is held and nobody types. Slide and tools taller than window (turned phone, zoomed) → tools stand at window's bottom edge, over the slide, until scrolled to their place. Phone turned while a word is held → word scrolls back into sight above tools.
- Hint "Tap a slide for full screen. Hold it for tools.": first three decks, or until a slide was tapped or held. Scrolling hides it for this deck. Count lives in dconf, `/apps/harbour-kirjo/hints/slides` (Silica's `FirstTimeUseCounter`).
- Our code asks deckcraft-text itself for lines of one text box (`slides/frame.rs`): engine's hit test knows no groups. Same text box, same field values as drawing (slide number, date), or caret stands beside letters; stored and drawn length of a field differ (`slides/fields.rs`).
- Not editable: slide number, date of slide; locked and hidden shapes; charts, SmartArt (drawn from its fallback shapes, engine would lose the change). Text in groups and table cells is. Field in a selection goes in or out whole.
- Bold, colour, size picked at a bare caret: engine has nowhere to keep that, so `slides/worn.rs` does, until next tap; letters typed after get it, in same undo step.
- "Automatic" text colour = theme's first text colour, as PowerPoint writes it.
- Autocorrect, smart quotes, automatic lists of deckcraft are off: phone's keyboard does that.
- New slide: engine's choice of layout; layout without box for text → "Title and Content". Only slide can't be deleted.
- Undo history: 1/16 of heap limit, oldest steps go first, newest always stays. Engine's own count misses tables, charts, list styles: `slides/cost.rs` adds them.
- A tap or drag carries slides as finger saw them (`SlideSpot.seen`), is moved to the place in newest text.
- Only changed slide is drawn again: `View.page_revision`.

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
- Save would lose something file on disk still has → `lossy` with list of losses, nothing written, page lists them and asks. Yes covers that list only: more or other losses → asked again. After a save, what it lost counts as known, so next save asks only about more. Compared by kind and count, not which one; `formatting` and `unknown` count once. File changed outside → nothing counts as known. What can't be named (`EngineOnly`, kind `Unknown`) = own line in list; no room to compare → only that line, signatures and macros, since person's own deletions would count as losses. File closed to writing → `read-only`, no question. `saveOver()` accepts whatever was asked since last `save()`, so `lossy` and `changed` can follow each other.
- Problems by name: `changed`, `lossy`, `read-only`, `full`, `unwritable`, `refused`, `memory`.
- Save while keys wait behind an unanswered tap (`Typing`) → goes to engine after them.
- Memory (`office_core::Room`) checked before each step, so engine thread never stops with edits in it. Saving plans with 3/4 of heap limit; rest for drawing and error. Estimates: unpacked XML and media of file, what first opening kept, text written since; factors measured per kind (letters of long, short, empty, many-styled paragraphs, tables; sheets of numbers, words, formulas; slides of shapes, lines; photos in all three), rounded up.
- Engine's own write doesn't fit (needs 3 × media, about 5 × XML + 2 × model for text) → `memory`, document stays open. That fits but opening again doesn't → `EngineOnly`, so `lossy`. Photos in one letter: woven up to 1/16 to 1/13 of heap limit, writable up to 1/8 to 1/7 (engine holds each photo in next power of two).
- `unsaved`: compared with last saved state, so undo back to it clears it.
- Leaving page with unsaved changes → back on first page, question on top of it: Save, Discard, or back to text with edits kept; page object lives until answered. No way back while save runs.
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
