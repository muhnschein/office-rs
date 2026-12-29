# Touch editing trial: conclusion and numbers, 29 December 2026

**Yes for plain typing, selecting and formulas, in portrait with an English keyboard.**
Not shown on a phone: keyboards with word prediction, which send a word as unfinished
("composed") text while it is typed, and saving.

The "gap" is the opening in the page that holds the tools. A "tile" is one of the
pictures the page is drawn from. The engines are wordcraft (text) and gridcraft (sheet).

Tried on the OnePlus 6 and the MEDION E4504 (slow, about 1 GB of memory), both on
Sailfish OS 5.2.0.22, with the real on-screen keyboard (English, no word prediction),
taps made by the test tool, commit ca8ca89, portrait. No crash.

## What works on the phone

- Placing the caret by tapping, dragging it by a handle, holding a word, dragging
  both handles, also past each other, and scrolling with a handle at the edge.
- Typing, Backspace into a word, Enter, Undo, Redo, the keyboard's paste button, typing
  over a selection. 20 letters at 20 per second all arrived, in order, also in a
  document of about 110 pages.
- The page slides up with the keyboard and the caret's line stays visible.
- In a sheet: a gap below the cell with the formula and its live result, our own
  number pad, tapping cells to put them into the formula, changing to the Sailfish
  keyboard for letters.

Once, on the first tap after long flicking in the long document, the caret landed about
150 px below the finger. The likely cause was found afterwards in the SDK image: the page
scrolled to where the caret had been before the tap.

## Time from key to screen

Milliseconds, median and worst of 31 keys, typed one at a time. The clock runs from the
app getting the key to the finished frame. Spell check and autocorrect are off, and the
long document has only headings and plain paragraphs.
"Layout" is part of the engine's work.

| Phone, document, place | layout | screen | worst screen |
|---|---|---|---|
| OnePlus 6, 2 pages, start | 6 | 51 | 66 |
| OnePlus 6, 2 pages, middle | 6 | 58 | 78 |
| OnePlus 6, about 110 pages, start | 42 | 94 | 129 |
| OnePlus 6, about 110 pages, middle | 59 | 113 | 155 |
| E4504, 2 pages, start | 6 | 47 | 61 |
| E4504, 2 pages, middle | 6 | 62 | 73 |
| E4504, about 110 pages, start | 112 | 153 | 172 |
| E4504, about 110 pages, middle | 110 | 170 | 182 |

At 10 letters per second in the long document on the E4504 nothing is lost, but the
text shows 250 to 280 ms late, 360 at worst.

## What the app must do

1. Run the engine on its own thread. Keep a copy of the caret's paragraph on the
   interface side, because the keyboard asks for that text and waits for the answer.
2. Number every step sent to the engine: keys, taps, undo, formatting. After a tap or a
   command, hold keys back until its answer is there. The same goes for the formula
   field, with our number pad and with the Sailfish keyboard, which writes into the field
   by itself: without it, what was typed right after tapping another cell went into the
   old one. Show a live result only if it belongs to the text that stands there now.
3. Publish caret, selection, composed word and the number of the last step together with
   the layout, in one unchanging view. Never scroll to a caret from a view that is older
   than the last tap.
4. Resolve a tap in the view that was on screen, not in the engine's newest one. With
   slow layout the lines may have moved in between. The trial doesn't do this yet.
5. Write composed text into the document as normal text and underline it on top. Refuse
   a composed replacement that doesn't match the text, and reset the keyboard. This
   can't be checked for finished text, which doesn't say what it replaces.
6. Let Backspace take one code point, as Qt and the keyboard count.
7. Draw a tile from the items near it. The renderer goes through the whole page
   otherwise, and in the wrapped view the document is one page.
8. Use a Silica text field for the formula, with its own keyboard switched off
   (`KeepFocus`), and keep the focus in it between two cells: losing and regaining it at
   once clears the selection.
9. Name the sheet and the cell in every cell edit. Keep a refused formula open and show
   the whole message.
10. Don't trust `clicked` in a flickable that can't move that way: a swipe down at the
    top of the sheet arrives as a tap. Compare with where the finger came down.
11. Show the number pad only after the keyboard has gone, and scroll back to the cell.
12. In a text, don't show the gap and the keyboard together: on the E4504 only 3 to 4
    lines would be left. A "Type" button in the gap closes it and opens the keyboard over
    the selection. In a sheet the formula field stays in the gap above either keyboard.
13. Notice when the engine thread dies. Otherwise keys wait for ever without a word.

## Open

- Composed words with the real keyboard, other layouts and scripts, landscape, a real
  finger, long sessions, documents over 110 pages, saving on the phone.
- Swiping back with a half-typed formula drops it without asking. The app has to ask or
  keep it.
- On the E4504 an empty band of 88 px sits above the keyboard, also on an almost empty
  Silica page made for comparison.
- Pasted text loses its formatting.

After the phone run the trial got corrections for points 2 (formula field), 3 (scrolling)
and 8 to 11. They were checked against the real Silica in the SDK image.
