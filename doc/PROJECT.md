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
- Zoom: `zoom` changes with fingers; tiles stay at zoom they were drawn at, stretched, until drawn anew (`office_core::layers`). Drawn anew once fingers lift, or earlier when pinch went far. Old layer goes when new one covers window: never white between.
- Pinch: `Fingers` watches window's touches. Second finger down → takes both from everything below, so no tap, hold, scroll or back swipe. QML's own `PinchArea` doesn't start once a Flickable has first finger. `PinchZoom.qml` keeps point under fingers in place.
- Text zoom: page only stretched while fingers are down; on release text is laid out anew at new size, still picture stays until new layout is painted whole. Words held and place under fingers are found again by document position (`Document.mark`, `marked`). Until `PageView` says `whole`, marks and handles stay hidden and open gap stays where old picture has it. Picture as wide as screen can't grow. Largest size also bound by wordcraft: no page narrower than 144 points.
- Sheets 0.4 to 3 times plain size, slides screen width to 5 times.
- Row numbers, column letters: `LineNames` makes texts for smallest zoom ahead, few per tick after opening; pinch only moves and scales those in sight. Making texts during pinch, or moving ones out of sight, costs frames.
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

## Recent files

- `Document.remember(page, x, y)` puts the file on top of the list with its place; called when it opens, when its page is left, when app goes to background. File that doesn't open is not listed.
- Place in text = paragraph and letter in the middle of the top line (a big first letter at the margin spans many lines), so it holds at another width. Sheets, slides: page number plus distance in page units. Sheet is looked up by name first: tabs may have been added or hidden. File got shorter since → last line before it, or last sheet or slide. Same mechanism (`keep`, `kept`) holds the place when phone turns. Place is noted when the turn starts: page then changes height and width one after the other, and Flickable may cut the scroll place in between. At the very top nothing but "top" is kept, so the title stays in sight.
- `RecentFiles` (`office-core`) keeps newest 50 in `recent.json` in app's data folder (`~/.local/share/io.github.muhnschein/kirjo`, readable by user only). New file replaces old one in one step; damaged entry costs only itself; list cut short keeps its whole entries. List that can't be read is left alone until "Clear list".
- Holds paths, times, heading or sheet name. Never leaves the phone, never logged. "Remove from list" and "Clear list" rewrite the file at once; when that fails, entries stay in sight and page says so.
- Page picture per file: `Document.picture(page, x, y, width)` paints what was on screen, 1080 × 1080, on a thread of its own when the file's page is left or app goes to background. JPEG in `pictures/` of the data folder, readable by user only. Written on interface thread, only if file is still listed: picture finished after "Clear list" is dropped. Every save of the list and every start removes pictures no entry names (list that can't be read: nothing is touched). Closing the document doesn't end it. One picture at a time; newer request for a file replaces older one. None with less than 64 MiB left under the heap limit: it's not worth stopping the app for. Each picture gets a new name, else QML would show the old one from its cache.
- `Recent` (QML singleton) follows that list one event-loop turn later: Silica can call back into it while a row goes. `latest` = newest file, shown large; model rows = the others, shown as grid. Also holds the selection.
- Selecting works as in Lautta: hold, drag for a range, tap to add or take away. Range counts the large file as place 0, grid row N as place N + 1. Bar shows only what works for all selected files: no "Share" with a missing one.
- Touches of the grid go to one area behind all tiles, fixed to the view. A tile can't take them: `GridView` culls it once scrolled out, and Qt 5.6 delivers no touch to a culled item, so a drag that scrolls would never end.
- `Stamp` = size and change time of the file, taken before it is read, kept with its entry. Other stamp now → file was replaced or edited elsewhere: no picture, line says "Changed", no "Share" until opened again. "Share" looks at the disk once more before it hands files over. Saving from the app must renew the stamp.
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
