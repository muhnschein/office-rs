# Engine test: conclusion and numbers, 29 December 2026

**Go on with wordcraft, gridcraft and deckcraft for a viewer. Decide about editing
after a trial of touch editing (caret, selection, keyboard) and of saving.**
Two independent reviews came to the same verdict.

Medians of 3 runs, size-optimised build of commit a205f51 with all three engines
and their editing commands, in milliseconds. "Edit" is one typed character or one
changed cell, with the new layout or recalculation, plus drawing the page.
Files marked * were generated for this test, the others are Apache POI test data.

| Document | OnePlus 6: open | edit | memory | E4504: open | edit | memory |
|---|---|---|---|---|---|---|
| docx, 5 pages * | 69 | 13 | 66 MiB | 396 | 31 | 58 MiB |
| docx, 20 pages | 119 | 15 | 66 MiB | 678 | 49 | 58 MiB |
| docx, 52 pages | 434 | 33 | 81 MiB | 2427 | 107 | 82 MiB |
| docx, 94 pages * | 585 | 77 | 106 MiB | 3692 | 344 | 106 MiB |
| docx, 178 pages | 3451 | 290 | 264 MiB | 18696 | 1182 | 272 MiB |
| xlsx, 400 rows * | 25 | 27 | 58 MiB | 142 | 86 | 43 MiB |
| xlsx, budget-sized (51585) | 184 | 10 | 80 MiB | 1058 | 30 | 82 MiB |
| xlsx, many lookups | 6086 | 4789 | 106 MiB | 31666 | 25794 | 106 MiB |
| xlsx, 2.9 MB | 1855 | 23 | 301 MiB | 12053 | 54 | 301 MiB |
| xlsx, 50,000 rows * | 3006 | 1128 | 241 MiB | 14570 | 3243 | 242 MiB |
| pptx, 20 slides * | 24 | 5 | 55 MiB | 127 | 14 | 48 MiB |
| pptx, 16 slides | 127 | 45 | 75 MiB | 658 | 59 | 74 MiB |
| pptx, 48 slides | 132 | 52 | 66 MiB | 739 | 42 | 66 MiB |
| pptx, 28 slides, 2 MB | 1035 | 26 | 183 MiB | 4976 | 53 | 184 MiB |

Pages are 1080 pixels wide on the OnePlus 6 and 480 on the MEDION E4504 (a slow
phone with about 1 GB of memory). First draws take 5 to 94 ms (median) on the
OnePlus 6 and up to 265 ms on the E4504, whose slowest single draw was 355 ms.

## In the app, inside the Sailjail sandbox

- Opens documents on both phones; no denials and no missing fonts found. Only
  documents from the package were opened there, none from the phone's own folders.
- 59 to 60 frames per second on the OnePlus 6 while scrolling, longest gap 36 ms. No
  white pages in 8 hard flicks through the 94-page document. Not measured on the E4504.
- 255 MiB at most, with the 50,000-row sheet open.

## Size

| Build | Program | Package with samples |
|---|---|---|
| As the engines come, for speed, without slide editing | 82 MB | |
| For size, one shared library copy, without slide editing | 51.5 MB | 21 MB |
| The same with slide editing | 56.7 MB | 23 MB |
| For speed, one shared library copy, with slide editing | 96.3 MB | 31 MB |

The app skeleton allows 25 MB, a limit taken from lautta. Harbour's validator
passed an earlier package, and no size limit was found in Harbour's FAQ. The speed
build opens long files only 4 to 14 % faster.

## What an app on these engines must do itself

- **Open, lay out and recalculate off the interface thread.** wordcraft places every
  page again for each key; gridcraft recalculates formulas when it opens a file.
- **Draw the sheet.** gridcraft has no drawing outside its desktop interface.
  `src/grid.rs` still lacks floating pictures and shapes, rows past about 10,000,
  and a view that isn't cut into pages.
- **Limit time, memory and text length for hostile files.** One workbook took over
  13 GB until this app capped the text it draws per cell; now it takes 71 MiB.
- **Zoom.** Not tried here. A full page on a 480 pixel screen is too small to read.
- **Ship fonts with Calibri's widths (Carlito), or accept other page breaks.** Without
  it the 94-page document has 93 pages, as in LibreOffice.
- **Switch off the spelling check in a viewer.** It takes about 20 % of opening the
  94-page document on a desktop and paints blue lines.

## Saving loses content

531 of the 581 POI files were saved and opened again on a desktop. 523 look the same
on their first three pages to the same engine, but parts are missing from the files:
embedded objects in 11 presentations (40 down to 12 in all), charts in 6 workbooks (37
down to 31), macros in 1 presentation. Whether each was needed was not checked. Until
that is solved, editing should save a copy and say what is lost.

Of the 581 files, 533 open, 47 are refused as damaged, malformed, locked or over a
limit, and none crashed the engines.

## Upkeep and licences

- The engines are 12 weeks old, change daily and call themselves 50 to 60 % ready. They
  stay pinned; security fixes have to be carried over by hand.
- One shared copy of craft-libs needs a 9-line patch to deckcraft (`align.sh`).
- MIT or Apache, plus symphonia (MPL-2.0) and embedded fonts (OFL, Ubuntu licence).
- **Video decoders:** with slide editing linked, the program contains deckcraft's H.264,
  HEVC, VP9 and AV1 decoders (desktop build, same source). Without it, it does not.
  H.264 and HEVC are covered by patents, and deckcraft has no switch to leave them out.
  This needs a small patch before a release.
