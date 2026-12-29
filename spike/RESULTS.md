# Results on the phone, 29 December 2026

Package built from commit 6d94ae9. Median of 3 runs, small build, pages 1 to 5.
"Key" is typing one character and laying the document out again.

| Phone | Document | Open | Draw a page | Key | Save | Peak memory |
|---|---|---|---|---|---|---|
| OnePlus 6 | docx, 5 pages | 102 ms | 8 ms | 3 ms | 22 ms | 69 MiB |
| OnePlus 6 | docx, 94 pages | 685 ms | 8 ms | 66 ms | 94 ms | 110 MiB |
| OnePlus 6 | xlsx, 400 rows | 23 ms | 25 ms | | 11 ms | 57 MiB |
| OnePlus 6 | xlsx, 50,000 rows | 2.96 s | 95 ms | | 1.03 s | 240 MiB |
| OnePlus 6 | pptx, 20 slides | 23 ms | 8 ms | | 15 ms | 52 MiB |
| MEDION E4504 | docx, 5 pages | 667 ms | 82 ms | 18 ms | 141 ms | 65 MiB |
| MEDION E4504 | docx, 94 pages | 5.31 s | 88 ms | 368 ms | 679 ms | 113 MiB |
| MEDION E4504 | xlsx, 400 rows | 163 ms | 79 ms | | 68 ms | 42 MiB |
| MEDION E4504 | xlsx, 50,000 rows | 18.3 s | 296 ms | | 6.97 s | 240 MiB |
| MEDION E4504 | pptx, 20 slides | 141 ms | 33 ms | | 96 ms | 46 MiB |

Pages are 1080 pixels wide on the OnePlus 6 and 480 on the E4504 (about 1 GB of
memory, processor held at 793 MHz by the phone's own settings).

- **Speed build:** `release` instead of `small` opens the 94-page docx 4 % faster
  on both phones and the 50,000-row sheet 10 % (OnePlus 6) and 14 % (E4504)
  faster. The program grows from 51.5 MB to 86.7 MB. `small` always ran first.
- **App in its sandbox** (Sailjail, no Internet permission): opened every document
  tried there, no denials found. The 50,000-row sheet was not opened in the app.
- **Scrolling on the OnePlus 6:** 59 to 61 frames per second, longest gap 34 ms.
  Pages are drawn in the background and are white until then; how often that shows
  in a fast flick was not measured.
- **App memory on the OnePlus 6:** 139 MiB at most after four documents.

## What causes the weak spots

- **Typing in long documents:** wordcraft keeps each paragraph's lines but places
  every page again for each key. On a desktop 98 % of the time goes there, 41 % into
  working out paragraph styles again. Laying out off the interface thread hides it;
  the cure is a change in wordcraft.
- **The spelling check** takes about 20 % of opening the 94-page document (desktop)
  and draws blue lines under repeated words. A viewer switches it off:
  `session.view.proofing = false`.
- **Page breaks depend on fonts.** The test documents ask for Calibri. With Carlito
  installed wordcraft and LibreOffice both make 93 pages; the phones have no
  Carlito and get 94.
- **Pages drawn twice** came from this app's QML, as did the tour that never
  started. Both are changed here but not tried again on a phone.
- The narrow text in the arrows on the "Route map" slide is the test slide's fault:
  LibreOffice draws it the same way.
