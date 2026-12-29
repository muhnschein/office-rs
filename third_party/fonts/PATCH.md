# Carlito 1.104 and Caladea 1.002 (unchanged)

Stand-ins for Calibri and Cambria: letters and digits as wide as theirs,
lines as high. A few signs and accented letters differ, such as `$` in Caladea
Bold Italic and `ƒ` in Carlito. Caladea has no Greek and no Cyrillic; the
engines take those from Liberation Serif. Installed to `/usr/share/harbour-office-rs/fonts`.

- `carlito/`: SIL Open Font License 1.1, reserved name "Carlito" (a changed
  copy must take another name). From https://github.com/google/fonts,
  `ofl/carlito`, which took it from googlefonts/carlito at
  `a8d610ee6e4ae5079a09f46c43da006abb23f5bd`.
- `caladea/`: Apache-2.0, © 2012 Huerta Tipografia; `LICENSE.txt` is the
  plain Apache text, as the download has no licence file. From Chromium OS,
  https://commondatastorage.googleapis.com/chromeos-localmirror/distfiles/crosextrafonts-20130214.tar.gz
  (sha256 `c48d1c2fd613c9c06c959c34da7b8388059e2408d2bb19845dc3ed35f76e4d09`).
  Never update to 1.001 from Google Fonts, huertatipografica/Caladea or a
  Linux distribution: despite its newer date its letters are narrower than
  Cambria's (digit "1" 0.362 em instead of 0.554).

Not here: stand-ins for Arial, Times New Roman and Courier New. Liberation
Sans, Serif and Mono come with every Sailfish phone (package `sailfish-fonts`,
which `sailfishsilica-qt5` requires).

```
74eda4fc5ffba0d8dc4aa76d41499f5ab76168d9ed6141c6417064c6244db9b6  caladea/Caladea-Bold.ttf
f47a35ad6cd0efa9914d93f9d03c93e30c55da43674bccfabac73b3c0d522c01  caladea/Caladea-BoldItalic.ttf
9c968bf60ba1e851cdfea77c71e3540c57792f77482dd241acc29d1425569c4e  caladea/Caladea-Italic.ttf
d2f6cad33f191e65b68bd74e6d4f7708080a41b32db635866109df3090265d91  caladea/Caladea-Regular.ttf
bb5d20f79b82599ec72983597437373a80f2d2085fa91fc144fd74e876a594db  carlito/Carlito-Bold.ttf
b32928186c119599e03ca6a1ffc680fdcb7fac95772f4b95d989cf6cd3861517  carlito/Carlito-BoldItalic.ttf
0b019225e58d702bfedcbd35c21696769f8ee115cb6343f84c2f240312450d1c  carlito/Carlito-Italic.ttf
f6418f708baede9789daef5d458c0f53d2a888af9820e8062934e504fedc6595  carlito/Carlito-Regular.ttf
```
