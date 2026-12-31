# Alcedo

*Office suite for Sailfish OS, aimed at Jolla's Harbour store.*

## What this is

- One app for text documents, spreadsheets, presentations: view first, edit next.
- Engines: [wordcraft](https://github.com/storytold/wordcraft), [gridcraft](https://github.com/storytold/gridcraft), [deckcraft](https://github.com/storytold/deckcraft). Silica UI on top.
- Feature reference: [FjordOffice](https://github.com/fsilye/harbour-fjordoffice). AGPL: no code from it.

Today: opens files below, shows them, copies words and cells; edits and saves .docx, .odt, .xlsx, .pptx.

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

- `Format::saved_as` decides: file never saved in another format unasked. So only files saved as themselves can be changed; in others a change is refused (`other format`), text and slides pages say so with first letter or slide tool, sheet page with first tap (`Document.isFixed`), which there shows what the cell holds. Selecting and copying work in all.
- No own OpenDocument converter: engines are getting theirs. Check their newest code before adding here.
- .odt: `craft-odf` remembers original markup, wordcraft drops it between open and save. `office-engine/src/opendocument.rs` reads it again from the original bytes at save, so untouched parts keep it. Result is opened again: body words lost → wordcraft's plain save; lost there too → save refused. Lost pictures, notes, text boxes, headers, or things the engine never read are counted, page asks before it writes (loss kind `parts`). `keep` knows only docx, xlsx, pptx, so .odt goes around it. Room to open the file once more is checked before saving.
- Failure reason comes from engine's error text, file name taken out first.
- Content beats extension in engines: .ods named .xlsx opens as values only, so it is never saved.
- .ods, .csv hold no column widths we can read: columns widened to content of first 1000 rows, up to 240 units.
- `Note`: one line under page header when file holds something not shown.

## How a file gets on screen

- `Document` (QML type, `office-qt`) starts one engine thread per file (`office_engine::Engine`). Only that thread touches the engine's session: opens, lays out, recalculates, saves.
- After each job it publishes a `View`: finished layout or workbook, never changed again, rising `revision`. Interface asks the last `View` for sizes, words, cells; never waits for the engine.
- `PageView` (QML item, as large as the visible part) cuts the page into 512 px tiles. Two drawing threads (`Painter`) paint wanted tiles from the `View`, nearest first. Old tile stays until its replacement arrives.
- Gap (tools open in the page): `PageView` moves tiles below `gapAt` down by `gapHeight` itself; nothing is painted again.
- Text: wordcraft's `Web` view, one long page as wide as the screen. Our patches there: pictures and tables shrink to the column, floating pictures and text boxes stay at their paragraph and push text aside; box made narrower gets taller; picture meant to lie behind text stays behind it; table whose longest words don't fit beside each other gets smaller letters and margins (down to 35 %, needed for ten columns on 480 px phone), so words and numbers stay whole; one word over 110 points wide may break instead. Indents take at most half the column, tab stops are drawn together into it, a table row of exact height grows to its text, drop cap in the margin moves into the text, footnotes then endnotes stand below the last line. Sheets: own drawing (`office-engine/src/sheet`), gridcraft has none; shapes and pictures on them: deckcraft's; text squeezed up to 7 % before it counts as too wide, because Excel's letters are that much narrower. Slides: deckcraft's.
- Sheets show numbers, dates, month names in phone's region (`Locale`, read from `QLocale::system()`; engine's own region when it knows tag, else built from Qt's values). Input: `region::typed_into` turns what was typed into American form `cell.set` wants. File keeps canonical values and codes.
- Opening a sheet trusts results saved in file, as Excel does. Calculated on opening: formulas without saved result, clock and other volatile ones, what reads either; everything when file asks (`fullCalcOnLoad`). Formula needing another workbook or a macro keeps saved result.
- Title above slides stays put; only slides scroll.
- Slide on the full screen (`SlidePage`, opened by a tap): one `Paper` per slide, `zoom` that fits it, neighbours painted ahead by `PagedView`. Upright it shows the speaker's notes below, turned only the slide. Hidden slides are left out, unless tapped themselves; numbers stay those of the file. Display stays on while it is in front (`Nemo.KeepAlive`). Notes come from deckcraft as plain paragraphs: no bullets, numbering, bold or links; equations in linear form, as `1/2`.
- Zoom: `zoom` changes with fingers; tiles stay at zoom they were drawn at, stretched, until drawn anew (`office_core::layers`). Drawn anew once fingers lift, or earlier when pinch went far. Old layer goes when new one covers window: never white between.
- Pinch: `Fingers` watches window's touches. Second finger down → takes both from everything below, so no tap, hold, scroll or back swipe. QML's own `PinchArea` doesn't start once a Flickable has first finger. Touches arrive faster than frames, and no queue behind them is shortened by Qt for an event filter: `Fingers` tells only newest place, once per frame (`afterAnimating`). Each one told alone → slow phone falls behind, picture stands still. `PinchZoom.qml` keeps point under fingers in place.
- Text zoom: page only stretched while fingers are down; on release text is laid out anew at new size, still picture stays until new layout is painted whole. Words held and place under fingers are found again by document position (`Document.mark`, `marked`). Until `PageView` says `whole`, marks and handles stay hidden and open gap stays where old picture has it. Picture as wide as screen can't grow, nor can letters of a table made smaller to fit; turned phone helps both. Largest size also bound by wordcraft: no page narrower than 144 points.
- Sheets 0.4 to 3 times plain size, slides screen width to 5 times.
- Row numbers, column letters: `LineNames` makes texts for smallest zoom ahead, few per tick after opening; pinch only moves and scales those in sight. `PinchZoom.stepping`: size and place change one after the other, so names look only once both are set; else far rows are made for a wrong place twice per step. Making texts during pinch, or moving ones out of sight, costs frames.
- Frozen panes: up to three more `Paper`s (rows, columns, corner; `FrozenPanes.qml`) beside the grid's, own `LineNames`; none loaded while sheet has none. Grid's paper starts where they end: Silica dims parts one by one under an open menu, overlap would shine through. They don't look ahead the way they never scroll (`stillAcross`, `stillDown`). Gone while a cell is open or selected, so gap, frames, handles know one paper only.
- Hidden frozen part rests: `PageView.resting` = no tile wishes, no painting; `Rest.qml` keeps last zoom, place, revision. Wakes when a finger touches the sheet, shows and takes touches once `PageView.filled`.
- Tap in frozen part → grid goes back to its start that way, cell stays where it was. Finger's place decides, not cell's start: merged cell can reach over the edge.
- Direction that takes over 60 % of the room isn't frozen until zoomed out; freezing one that large is refused before the step. Rows, columns added or deleted inside frozen part move its end (gridcraft patch 0014). Count from row 1, column A: file frozen while scrolled (rows above can't be reached in Excel) shows its first rows instead.
- Page units: points for text and slides, 1/96 inch for sheets. `zoom` = pixels per unit.

Row without saved height grows with its cells' font size, but not for merged cells or larger letters inside a string (gridcraft's rule): large title there can be cut off. Excel saves heights; files made by other programs often don't.

Sheets don't show yet: right-to-left order of columns (Hebrew, Arabic text in such a sheet starts left, else it would be cut), borders slanting with turned headings, justified text, equations, ink, pictures inside cells, icon rules only Excel 2010 and later know.

## Contents, links, notes

- `Document.target(name, x, y, reach)` = link or note mark under finger. Note marks count as large as a fingertip, links barely larger than their words. `name` = number under which place is remembered (`Document.mark`, `bookmark`, `shownAt`); 0 belongs to zoom.
- Tap order while reading: link or note mark, then "close gap", then typing. While writing (keyboard open) or with words selected, tap only sets caret.
- Note opens in the same gap as tools (`tale` in `TextBody.qml`); its text is QML's, not a tile. One gap at a time. Gap taller than page never pushes its own line off.
- Link inside document jumps there; gap below target offers way back to exact place left. Target gone → notice.
- `office_core::Link` decides what a link is; only place that does. Web and mail open, only after question page (`LinkDialog.qml`), which shows real host in ASCII. Mail: To large, Cc and Bcc below; "Copy address" takes To only, else pasting would show hidden recipients to all. Words naming another address → warning; judged after folding look-alike letter forms (NFKC), by link's own words and by whole run of letters around it, so address split over two links or by hidden text counts too. Known endings only (short list, country codes that are no common file ending), else every abbreviation would warn. Words naming parent domain of real host → no warning. `user@host` in a web address hides its site → not opened. Every other kind (files, phone numbers, scripts) → not opened. Address opened = address shown, rebuilt by `url` crate; of a mail link only recipients, first subject, first text survive; recipient without exactly one `@`, or with signs a mail app may read differently → not opened.
- Contents page is attached to the right, as in Lautta. Headings = paragraphs with outline level, own number in front, entries of a printed table of contents left out. Read again each time page comes into sight. Start page, cover and contents page name the same heading: last one no further than `Document.headroom` below the top line, as a chosen heading lands a little below it. Deleted and hidden words stay out of contents, notes and judged link words.

## Opening from other apps

- Desktop file: `MimeType` = exactly the kinds we open (test in `kind.rs`); `X-DBusActivatable=true` = Lipstick calls our service instead of starting the program; `ExecDBus` = Sailjail writes the D-Bus service file, so that call also starts the app. Files on the command line are not read.
- `-prestart` in `ExecDBus`: started by a call → window stays hidden until call says what to show, else empty start page flashes before the document. Started from command line → shown at once.
- `X-Maemo-*`: `xdg-open` and `Qt.openUrlExternally` in other apps go through libcontentaction, which knows neither `X-DBusActivatable` nor our `Open`; with these keys it calls `openFiles` of same service. Lipstick prefers them too: file and icon tap both arrive as `openFiles`, icon with an empty list (seen on 5.2.0.22). `Open` and `Activate` stay for callers that follow the standard.
- `qml/AppService.qml` owns `io.github.muhnschein.alcedo` (name = `OrganizationName.ApplicationName`, else sandbox refuses it; test in `reach.rs`).
- Share sheet of other apps: `X-Share-Methods=files`, offered for the same kinds (same test); `ShareProvider` in the window takes the file, then same way as `Open`. It must be on the bus before the name is, else a share that starts Alcedo finds nobody: so `AppService` is created last.
- Window goes back to start page without animation, start page opens the file: one place that opens files, for picker and other apps. File that is open already only comes to the front, place kept; one that failed, or whose size or time changed since it was read, is opened again. Several files at once: first one.
- Page stack busy → file waits until it is not; a later file replaces a waiting one.
- Open document has unsaved changes → file waits until their draft is written, then opens. Draft can't be written → same question as on leaving; file waits for the answer. Save, Discard → file opens. Back to the document → file is forgotten, else it would open whenever the document is left. Save under way → file waits until it ended, else "Discard" would come after the write. Changes lost for want of memory meanwhile → file is forgotten, page says what happened.
- Sandbox shows only Documents, Downloads (also Android's), memory cards. Lautta and others can hand over a file from elsewhere: page says why it can't be opened (`office-core/src/reach.rs`, same list as `Permissions`).

## Search

- Same bar for all three kinds (`SearchBar.qml`), at bottom of `DocumentPage`; body ends above it. Two states: typing (field, count, switches), stepping (word, place, up, down, cross).
- `View::search(&Query) -> Found` reads a finished `View`, so it waits for no edit and holds none up. Runs on thread of its own per query (`Finder`, `office-qt/src/finder.rs`); newer query or closed bar ends it at next stop point. Reopened bar keeps old word, searches it only once asked (Enter, keyboard gone). New `revision` → searched again, place kept.
- Matching: craft-libs' `craft_text::find`, literal. `office_core::search::Letters` first makes curly quotes, no-break spaces plain and leaves soft hyphens out; hits lead back to places in document.
- `Hit` = page, areas in page units, or note plus paragraph. Order: text, then its notes; sheet by sheet, row by row; each slide, then its notes. First hit = first one from top of screen on; wraps. At most 10,000 hits, then "of more than".
- Sheets: cell found by what it shows, not by its formula: "5831" doesn't find 5,831.00. Hidden rows, columns, sheets left out. "Whole cell" instead of "Whole words".
- Slides: tables, groups, SmartArt too (its shapes are locked, not skipped). Hidden slides count.
- Marks lie over tiles (`SearchMarks.qml`), only near the screen, neighbours joined into one; tiles aren't painted again. All light marks of a page = one drawn item (`HitMarks`, `hit_marks.rs`): one item per mark froze pinching for seconds. Current hit: `SolidHit.qml`, a shader that redraws that piece of `Paper` in highlight colour, its letters black or white. Sheets: one set per frozen part (`SheetMarks.qml`). Notes: words marked in their rich text (`Finder.noteTexts()`).
- Page follows hit when keyboard or rotation changes its room, until finger scrolls or picks another sheet, title or link (`atHit`). After a picked title or link the next step starts from there (`Finder.goOnFrom`).
- Search open and too little room for title plus three rows (keyboard on a small screen, phone turned) → title, note, list of sheets give way (`NotedHeader.folded`). Without that the document's height goes negative and draws over the bar.
- Hit in a note opens note's gap, in slide notes a gap below slide with plain notes; shuts when search goes on.
- Searching and writing exclude each other: typing, marking words, holding slide closes bar; opening bar takes typed cell over first, stays shut when that has a mistake.
- Words held while reading: Copy, Search, Share.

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
- Selection's tools open in gap below last selected line; keyboard and gap never together. Gap = right at line's lower end, else tips of next line show. Handles: move only once finger moved `startDragDistance`, so touch or pinch starting there leaves tools open; finger's offset kept, line above finger; drag to edge scrolls, once finger itself moved that way and only while it is down. Passage stays in the text it began in (`View.reach`): past a note's edge it reaches as far as that text goes.
- Reading until a tap in text; again once keyboard was swiped away. Held word then offers Copy, Search, Share only. Hold while writing keeps all tools. Hold on empty line = tap. Tap on caret's handle = all tools at caret (Paste, format of next letters, empty table row), caret stays in sight without keyboard; second tap = keyboard again. Handle's touch area is larger than its knob: tap beside knob goes to text below.
- Tools without words carry name for screen readers. Rarer ones on page "More"; any choice there goes straight back to text, gap still open.
- Own signs: `qml/icons`, 32 units wide, outline 1 unit, so as thick as Sailfish's at medium size (needs Qt's SVG plugin, in RPM's `Requires`). Theme's sign where one fits; its clipboard already means Copy, so Paste has its own.
- Font list: document's font first, then Word's usual ones and all of phone. Not installed → says so; engine draws with nearest one.
- Protected document: engine refuses change (`answered`) → keyboard closes, one notice per tap or hold.
- Style = whole paragraph, also with part of it held. Engine alone would give held words linked character style.
- App comes back from Home → `KeyTarget` gets active focus again → keyboard shown, as Jolla's Notes.
- Title and Undo/Redo stand still above text, so pull-down menu is in reach everywhere.
- Pull-down menu hangs in a Flickable around whole page (`pulley`) in texts, sheets, slides: from grid or text alone, its last entries fall off a small turned screen. Finger on `NumberPad` stops it (`touched`), else sliding over keys pulls it.
- `WideFlick` scrolled sideways: Qt keeps even a straight pull once it may scroll both ways. So `Fingers.led` tells way of a single finger before any view hears of it, `steer()` leaves a pull at the top to the menu. From a `MouseArea` it comes one move late, a fast pull is lost.

Sheets:

- gridcraft recalculates inside every change, up to seconds in a slow sheet. So second thread, "sketch" (`office-engine/src/sketching.rs`, `sheet/sketch.rs`), keeps copy of workbook that calculates nothing by itself: shows typed value at once, answers `Question`s (`News::Told`: result of half-typed formula). Real view replaces sketch when done.
- All news of a sheet pass sketch thread; it numbers `revision`, puts steps not yet in real view back on top. Panic there, or half of heap limit in use → empty sketch that answers nothing until next real view; waiting steps are kept.
- Rows moved, sort, paste, undo, redo can't be sketched: page takes no taps until answered (`blockedBy`), busy sign after 0.6 s.
- Steps not taken together: ten quick entries in a slow sheet = ten recalculations, save waits for them.
- Tap = type, hold = select. Typing: `FormulaField` in gap below row, own `NumberPad` (beside sheet in landscape), Sailfish keyboard behind "abc". Selecting: `SheetTools` in gap, rarer ones on `SheetMorePage`.
- Formulas typed and shown American way (dot, comma between values); plain numbers, dates in phone's region. Tapped cell goes into formula when caret stands where a value may (`office_core::formula::point`), replaces reference under caret. Other sheets' cells: only by typing.
- `commit()` takes typed text over, or refuses and names mistake. Save, undo, other cell, other sheet all go through it. Text not taken over yet counts as unsaved.
- Copied text (`News::CellsCopied`) comes from document thread, so results in it are right even in a slow sheet; written in phone's region, because paste reads it that way. Page remembers it: same text back from clipboard → `pasteOwn`, engine pastes its own copy with formulas and formats. Something newer on clipboard → late text dropped (`OwnCopy.qml`). App in background can't see clipboard change, so text waits there until app is back. Over 2 million cells: text ends after 2000 rows, 1000 columns.
- Cell with a format ending in `%`: offered as `12.5%`, because engine reads a bare 1 or more there as percent, less as fraction.
- Sheets added, renamed, deleted on `SheetsPage` (pull-down menu; `Change::Sheets`). Each is one undo step, so no remorse timer. `SheetBody.follow()` knows sheets by `pageId` (gridcraft's `SheetUid`): stays on sheet shown when others come or go, opens one that is new or back. It runs before anything else reads new `revision`, else scroll place is lost. New sheet gets `sheetId` no sheet had since opening: `keep` pairs sheets by name and number, would weave leftovers of a deleted one into it. `ComboBox` only offers sheets, never holds the choice: Silica resets its index when items change.
- Changes go through `gridcraft`'s own commands (`sheet/edit.rs`). Protected cell → refused.
- Sort from one held cell: whole block of cells around it, but title merged across columns, and all rows from first sum at end on, stay; held below that sum → whole block, as the engine does (`sheet/sorting.rs`); heading is the engine's guess. Several cells held → exactly those rows, in those columns.

Slides:

- Tap = full screen. Hold = slide is held: word under finger selected, tools open in gap below slide's number, other slides dimmed. Slide held beside its text → tools for slide only. Typing starts from pencil; then tap moves caret, also into another box. New slide → typing starts by itself in its title, one moment after page is back in front: until then PageStack takes focus back, and keyboard with it. Tap beside text, on another slide, or while gap is open → nothing held. `Document.slide` = held slide: page, frame of text box, empty boxes, own background.
- Number of slide items depends on screen, never on window height or slide count: any change of a Repeater's number builds all anew, white for a moment.
- Gap = whole number of slides (`motion.cut`), so rotation and pinch need nothing. Gap open exactly while a slide is held and nobody types. Slide and tools taller than window (turned phone, zoomed) → tools stand at window's bottom edge, over the slide, until scrolled to their place. Phone turned while a word is held → word scrolls back into sight above tools.
- Hint "Tap a slide for full screen. Hold it for tools.": first three decks, or until a slide was tapped or held. Scrolling hides it for this deck. Count lives in dconf, `/apps/harbour-alcedo/hints/slides` (Silica's `FirstTimeUseCounter`).
- Our code asks deckcraft-text itself for lines of one text box (`slides/frame.rs`): engine's hit test knows no groups. Same text box, same field values as drawing (slide number, date), or caret stands beside letters; stored and drawn length of a field differ (`slides/fields.rs`).
- Not editable: slide number, date of slide; locked and hidden shapes; charts, SmartArt (drawn from its fallback shapes, engine would lose the change). Text in groups and table cells is. Field in a selection goes in or out whole.
- Bold, colour, size picked at a bare caret: engine has nowhere to keep that, so `slides/worn.rs` does, until next tap; letters typed after get it, in same undo step.
- "Automatic" text colour = theme's first text colour, as PowerPoint writes it.
- Autocorrect, smart quotes, automatic lists of deckcraft are off: phone's keyboard does that.
- New slide: engine's choice of layout; layout without box for text → "Title and Content". Only slide can't be deleted.
- Undo history: 1/16 of heap limit, oldest steps go first, newest always stays. Engine's own count misses tables, charts, list styles: `slides/cost.rs` adds them.
- A tap or drag carries slides as finger saw them (`SlideSpot.seen`), is moved to the place in newest text.
- Only changed slide is drawn again: `View.page_revision`.

## New files

- `Files` (QML singleton) + `office_core::names`: which names work, next free one, making blank file on thread of its own. Checked while typing; checked again by `create_new` when made, so nothing is ever replaced. Name whose file is gone but whose draft still waits counts as taken: else old draft would open on top of new file.
- Folder in memory only (`statfs` says tmpfs) → refused: sandbox puts empty home around whitelisted folders and drops it when app closes. Seen on phone, 5.2: home tmpfs, Documents and Downloads ext4.
- Written like a save: whole into `.alcedo-saving`, synced, then name reserved and renamed over. App waits for it on closing, as for a save (5 s at most).
- "Create" writes file at once, into Documents unless other folder picked. Blank file = engine's own model written by engine: docx, xlsx, pptx. No templates.
- Paper (A4, Letter; texts and sheets) and language (texts and slides) from phone's region. Font Calibri in all three (Office has it, we ship look-alike); engines would name Inter, which neither has.
- New text opens with keyboard up (`DocumentPage.fresh`). From then on file like any other.

## Cover

- `qml/cover/CoverPage.qml`: document open and ready → its page at the place of reading, name, section, page or slide number; else kingfisher and app name (`qml/icons/alcedo.svg`, one colour, tinted by ambience).
- Page is drawn only while cover is in sight (`status`), and given up after: no work and no tiles in the foreground.
- Loader deletes the cover's page later than Silica deletes a closed document: `clear()` takes the document away first, else its bindings read a dead object.
- Unsaved changes → last line says so; page number moves up, section gives way to it.
- Room for three lines of text is always kept, so the picture never changes size when the page number arrives.
- Our text view is one long page, so page number needs a second layout, as printed (`office-engine/src/printed.rs`). Done on engine thread when cover shows, kept until text changes (`View.counted`), then counted again if cover still shows. Until it is there: no number. Sheets have none. Takes about as long and as much memory as opening: left out when heap has no room for as much again as is in use, and a crash in it costs only the number.
- A repeated header row of a table has the same place on every page: a page starts at its first line that no page before it had.
- Blank page before a chapter that must start on an odd page counts, but no place in the text is on it.
- `printedPages` has its own signal: on `changed` the text view would take it for a new layout and move.

## Recent files

- `Document.remember(page, x, y)` puts the file on top of the list with its place; called when it opens, when its page is left, when app goes to background. File that doesn't open is not listed.
- Place in text = paragraph and letter in the middle of the top line (a big first letter at the margin spans many lines), so it holds at another width. Sheets, slides: page number plus distance in page units. Sheet is looked up by name first: tabs may have been added or hidden. While changes are unsaved, a sheet's name is noted only if the file or the list has it already; otherwise number alone, and list says "Continue reading". File got shorter since → last line before it, or last sheet or slide. Same mechanism (`keep`, `kept`) holds the place when phone turns. Place is noted when the turn starts: page then changes height and width one after the other, and Flickable may cut the scroll place in between. Same place is used for every further turn until reader scrolls, else each turn would lose up to a line. Scroll = any move that isn't the position cut short at the end. Open gap that was in sight is brought back into sight only if turning pushed it out whole; one out of sight never pulls the page. At the very top nothing but "top" is kept, so the title stays in sight.
- `RecentFiles` (`office-core`) keeps newest 50, and all with a draft, in `recent.json` in app's data folder (`~/.local/share/io.github.muhnschein/alcedo`, readable by user only). New file replaces old one in one step; damaged entry costs only itself; list cut short keeps its whole entries. List that can't be read is left alone until "Clear list".
- Holds paths, times, heading or sheet name. Never leaves the phone, never logged. "Remove from list" and "Clear list" rewrite the file at once; when that fails, entries stay in sight and page says so.
- Page picture and heading per file; discarded words must not stay in the list. So with unsaved changes both are taken only once the draft that goes with them is written: "Discard changes" drops both, list first: if it can't be written, draft stays too and page says so. Sheets: only names already in the saved file are listed, so those stay. `Document.picture(page, x, y, width)` paints what was on screen, 1080 × 1080, on a thread of its own when the file's page is left or app goes to background. JPEG in `pictures/` of the data folder, readable by user only. Written on interface thread, only if file is still listed: picture finished after "Clear list" is dropped. Every save of the list and every start removes pictures no entry names (list that can't be read: nothing is touched). Closing the document doesn't end it. One picture at a time; newer request for a file replaces older one. None with less than 64 MiB left under the heap limit: it's not worth stopping the app for. Each picture gets a new name, else QML would show the old one from its cache.
- `Recent` (QML singleton) follows that list one event-loop turn later: Silica can call back into it while a row goes. `latest` = newest file, shown large; `unsaved` = other files with a draft, above the grid; model rows = the rest, shown as grid. Also holds the selection. File opened → grid starts anew at its top, also when the file before stays unsaved and only leaves the rows; file removed → place stays.
- Selecting works as in Lautta: hold, drag for a range, tap to add or take away. Range counts the large file as place 0, then those with a draft, then grid rows. Bar shows only what works for all selected files: no "Share" with a missing one.
- Touches of the grid go to one area behind all tiles, fixed to the view. A tile can't take them: `GridView` culls it once scrolled out, and Qt 5.6 delivers no touch to a culled item, so a drag that scrolls would never end.
- `Stamp` = size and change time of the file, taken before it is read, kept with its entry. Other stamp now → file was replaced or edited elsewhere: no picture, line says "Changed", no "Share" until opened again. "Share" looks at the disk once more before it hands files over. Save renews the stamp, in the view and in the entry.
- Phone turned: large file and grid are two halves below the title, only the grid scrolls; pull-down menu belongs to a Flickable around both. Grid must stay `StopAtBounds` for that, which Silica sets by itself on a view without a pull-down menu. Layout is swapped in the very moment the page has both its new sides (`settled`; sides change one after the other, and beside a camera cutout landscape is narrower than the screen is high): earlier, the grid places its rows by the old width until the next frame; later, the old layout shows while the page fades back in. Turned back: grid first goes to its row, then gets its menu, since Silica's menu sends a list that leaves its top during the turn back there.
- `qml/icons/*.svg`: need Qt's SVG plugin, so RPM requires `qt5-qtsvg-plugin-imageformat-svg`.
- Files are looked for when start page comes into sight, on a thread of its own: slow card or server can't hold up the interface. Missing under `/run/media/USER/CARD` with no such folder = card is out.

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
  - Files only under `/usr/bin/harbour-alcedo`, `/usr/share/harbour-alcedo/`, desktop file, icons.
  - Links only libraries on Harbour's list; `tools/ci/check-rpm.sh` names those in use. No RPATH. Rest static Rust.
  - QML imports only from Harbour's allowed list; own module `Alcedo`.
  - `X-Nemo-Application-Type=silica-qt5`: booster loads binary, looks up `main` in dynamic symbols; `crates/harbour-alcedo/build.rs` exports it.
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
- `Document.save()` = one job on engine thread (`Saver`), in order with steps: later keys wait, count as unsaved. Nothing writes into the file unasked; see Drafts.
- Writing (`disk.rs`): whole new file `.alcedo-saving` in same folder, synced, renamed over old one. Crash or full storage leaves old file whole; next save in that folder removes leftover. Mode bits kept where file system has them; owner, extended attributes, hard links not. Link followed, not replaced.
- File differs from what was read or last written (inode, date, length; then content) → `changed`, nothing written; `saveOver()` replaces it. File gone → written anew. Something else changing file between check and rename goes unnoticed.
- Save would lose something file on disk still has → `lossy` with list of losses, nothing written, page lists them and asks. Yes covers that list only: more or other losses → asked again. After a save, what it lost counts as known, so next save asks only about more. Compared by kind and count, not which one; `formatting` and `unknown` count once. File changed outside → nothing counts as known. What can't be named (`EngineOnly`, kind `Unknown`) = own line in list; no room to compare → only that line, signatures and macros, since person's own deletions would count as losses. File closed to writing → `read-only`, no question. `saveOver()` accepts whatever was asked since last `save()`, so `lossy` and `changed` can follow each other.
- Problems by name: `changed`, `lossy`, `read-only`, `full`, `unwritable`, `refused`, `memory`.
- Save while keys wait behind an unanswered tap (`Typing`) → goes to engine after them.
- Memory (`office_core::Room`) checked before each step, so engine thread never stops with edits in it. Saving plans with 3/4 of heap limit; rest for drawing and error. Estimates: unpacked XML and media of file, what first opening kept (counted on the engine thread alone: another document may be freed meanwhile), text written since; factors measured per kind (letters of long, short, empty, many-styled paragraphs, tables; sheets of numbers, words, formulas; slides of shapes, lines; photos in all three), rounded up.
- Engine's own write doesn't fit (needs 3 × media, about 5 × XML + 2 × model for text) → `memory`, document stays open. That fits but opening again doesn't → `EngineOnly`, so `lossy`. Photos in one letter: woven up to 1/16 to 1/13 of heap limit, writable up to 1/8 to 1/7 (engine holds each photo in next power of two).
- `unsaved`: compared with last saved state, so undo back to it clears it.
- Leaving page with unsaved changes asks nothing: draft is written, file is listed as "Not saved yet". Only if draft can't be written (storage full) → back on first page, question on top of it: Save, Discard, or back to text with edits kept; page object lives until answered. No way back while save runs.
- Cell still being typed: page takes the value over (`DocumentPage.takeOver`) and writes the draft again once start page is in sight, when app goes to background or closes; in the last two the cell stays open, value is only lent (`Change::Lend`, `sheet/loan.rs`), as it is before sharing and copying: the cross takes it back (`Change::TakeBack`), as does leaving without the formula. Lent = open undo group of gridcraft, one at a time: rolled back it leaves sheet, Undo and Redo as before; entered, saved or followed by another change it stays, as one step. Engine thread does it in order of jobs, so save or draft right after the cross has the old value. Formula with a mistake can't be taken → on leaving, question: leave without it, or back to it; draft stays. In background it is left as it is, lost only if app is killed.
- App closed from home screen: no question, app waits up to 5 s for draft or save under way. Sheet that calculates longer than that: draft holds the steps not done yet, next opening does them again. Crash or lost memory: draft as of last pause in typing. Save cut off: old file or new one, never half.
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

### Copies and sharing

- `Document.saveCopy(path)` = job on engine thread like a save, finishes after closing. Never replaces a file (`taken`); name file system refuses → `name`. Same kind of file as original.
- No changes, file as it was read → byte copy. Else original bytes with changes woven in, as a save would; copy would lose something file on disk still has → `lossy`, same question as for save, before anything is written; `saveCopyOver(path)` accepts it. Copy never changes what counts as known for original.
- Copy keeps format of original. File that only opens (`doc`, `ods`, `csv`…) → always its own bytes, also when file is gone since.
- Original untouched. Once copy is on disk, engine drops original's draft and writes none until next change: changes live in copy only, also when app is closed at that moment. App then shows copy instead, undo ends there. Reading place goes along.
- "Save a copy" also answers "Replace the file?".
- Share gives other app file on disk, nothing else. Unsaved changes → question: save first, or share without them. Engine reads file on disk again first (`checkFile()`), whole: content no longer what was read → not shared, notice. Size and date alone would let same-size replacement with same date through. Other app reads file after that; change in between goes unnoticed.

### Drafts

- Draft = folder `drafts/<number>/` in app's data folder, readable by user only: `source.json` (path of the file, its stamp and fingerprint), `original` (bytes `keep` works from), `edited` (first line: what is lost so far and which losses user agreed to, steps still to be done on top, as JSON; rest: engine's own output). Made whole under another name, then renamed; later writes replace only `edited`. Leftovers of a crash go at next start; start waits up to 6 s for an app just closed that still writes (`lock`).
- Engine thread writes it in a pause of 1 s, at the earliest 20 × length of last write after the first unwritten change (big documents don't spend the battery), at the latest a minute later without any pause; between two steps that wait in line if each takes 1 s or more (slow sheets), same rest; also on `Document.keepDraft()` (page left, app in background or closing). Job survives closing of the document, like a save. It goes to the engine at once, behind steps already sent, so a paste still being laid out is in it. Letters held back meanwhile (`Typing`) get another draft once the step is answered; app closed before that loses those letters only.
- Slow sheet: `keepDraft()` also asks sketch thread, which hears every step at once, to note steps engine hasn't done yet in first line of `edited` (`Keeper`, `office-engine/src/keeping.rs`). They stand on newest calculated content: draft, or file itself if there is none. Each later write of content takes its own steps out in same write. Noted are only typed values, fills, formats, clearing, up to first step that moves cells or pastes; none if undo or redo is among them: rest needs history or clipboard that is gone. Opening: `News::Resumed` hands them over, `Document` sends them again like fresh ones: values show at once, results follow. Document failed while steps were waiting → mark `failed` in draft: they aren't done again, content below them opens. Save while newer steps wait → draft made anew: saved file, those steps on top.
- Gone after saving, after undo back to saved state, after "Discard changes". "Clear list" and the limit of 50 leave files with a draft alone.
- Opening a file with a draft opens the draft: unsaved from the start, no undo from before. Saving then goes through `keep` with the draft's `original`; result has the same content as if saved at once (.odt: names a few more fonts; .pptx: other numbers for shapes of new slides). Needs `reopen` twice: engines settle some files only in second round.
- Before a save, fingerprint of the new file is noted in the draft (`saving`): app killed between writing file and removing draft → next opening sees file is the newer one, drops draft.
- odt from a draft: kept markup and new losses are measured against text of the draft, losses noted there are added. Else markup would be looked for at places of the original.
- Draft can't be written → notice, once until the next save, once page is in sight again. No page picture then.
- File changed by something else since the draft → notice on opening, `changed` on saving. File gone → written anew. Draft that can't be opened → page says so; file itself opens after discarding.
- Folders are the truth: list takes files with a draft from there, also ones `recent.json` lost.
- Start page: files with a draft under "Not saved yet". "Save" there opens and saves one after the other; one that would need a question stays a draft, notice says so.

## Servers

`crates/servers`: opens and saves files on servers through user's own netvfs (`org.netvfs.Bridge1`, D-Bus over socket in app's data folder). Not joined with app yet.

- App never sees passwords, never goes online, takes only id and name of a server: bridge does the rest, app hands it open files. No netvfs → `Trouble::NoNetvfs`, app works as without it.
- One `Bridge` per piece of work, dropped after it: bridge ends itself 30 s after its last client. Calls block: never from interface thread. Request without answer → given up after 2 minutes; after `Stop`, 10 s.
- `fetch`: version before and after must be equal, else fetched anew, three times at most. So `Known` belongs to very bytes on screen.
- `save` goes only over the version in `Known`; bridge compares (feature `replace-if-unchanged`). Someone else's change or deletion → `Changed`, `Deleted`, nothing written. Nextcloud compares and replaces in one step; elsewhere a change in last few requests before the end is lost. Change that leaves etag, date and size as they were is not seen.
- `OnlyAsCopy`: server can't replace in one step or tells no version, file is a link, or bridge too old. Plain write into the file never happens: cut halfway, it damages the file.
- `Unclear`: answer got lost or work didn't stop in time; new content may be there or come later. `Known` keeps digests of such tries and of last save; one of them found on server counts as ours, not as someone else's. So `save` may simply be called again, also over next `Bridge`. Successful save forgets older ones: old version someone brings back is theirs.
- `create` writes hidden `.saving-<random>.partial` beside target, checks its size, renames without replacing: nobody sees half a file. FTPS has no such rename: bridge looks first, file that appears right then is replaced. Lost answer to rename → file there with our content counts as ours, else `Unclear`.
- Bridge1 promises no compatibility: `netvfs-bridge-proto` pinned by commit in `Cargo.toml`; release with matching netvfs. Its fake bridge stands in for netvfs in tests.

## Sandbox

| Permission | Why |
|---|---|
| `Documents`, `Downloads` | user's files |
| `RemovableMedia` | files on SD card, USB drive |

Writable by sailjail-permissions 1.1.22 (folders whitelisted, nothing read-only); not tried on phone.
Cards: FAT and exFAT rename over old file, keep no mode bits, dates to 2 s (FAT; hence content check). Card mounted read-only → `read-only`; pulled out → `unwritable`.

Not requested: `Internet` (engines' download code isn't even built in), `UserDirs`, `MediaIndexing`.
