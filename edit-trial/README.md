# Touch editing trial

A throwaway app to find out whether a text document and a sheet can be edited
by touch on Sailfish OS with the wordcraft and gridcraft engines and the
Sailfish keyboard. It is not part of the product and not meant to be merged.

- `src/shadow.rs`: the interface's own copy of the caret's paragraph, which
  answers the keyboard at once while the engine works.
- `src/word.rs`, `src/sheet.rs`: the engines on their own threads, publishing
  unchanging views.
- `cpp/app.cpp`: the item that draws tiles, cuts them at the gap and talks to
  the keyboard.
- `bed/`: touches and keyboard messages against the real Silica without a
  phone: `python3 make-samples.py`, `./cross.sh SDK --features bed`,
  `bed/run.sh text jetty.docx`.
