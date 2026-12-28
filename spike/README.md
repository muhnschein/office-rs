# Engine feasibility test

Throwaway app that opens a docx, an xlsx and a pptx with the wordcraft,
gridcraft and deckcraft engines on Sailfish OS, and prints how long each step
took and how much memory it needed. It is not part of the product.

- `python3 make-samples.py` writes the test documents to `samples/`.
- `cross.sh SDK --features sailfish` builds it against a lifted SDK
  (lautta's `tools/ci/lift-sdk.sh`); `PROFILE=small` optimises for size.
- `harbour-officespike --bench FILE [--pages N] [--width PX] [--out DIR]`
  measures one document. Without `--bench` it starts the app.
- `align.sh DIR` makes a copy in `DIR/spike` in which all three engines use one
  revision of craft-libs (d525cf0) instead of three. deckcraft needs the small
  patch beside it for that.
