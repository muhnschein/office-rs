# Kirjo

[![Quality gate](https://sonarcloud.io/api/project_badges/measure?project=muhnschein_office-rs&metric=alert_status)](https://sonarcloud.io/summary/new_code?id=muhnschein_office-rs)

An office suite for Sailfish OS 5.2 and later, written in Rust with a Silica
interface. It is meant to open and edit text documents, spreadsheets and
presentations, built on [wordcraft](https://github.com/storytold/wordcraft),
[gridcraft](https://github.com/storytold/gridcraft) and
[deckcraft](https://github.com/storytold/deckcraft). *Kirjo* is Finnish for a
spectrum, a whole range of colours or things.

Work has just started. The app opens files from Microsoft Office (.docx,
.xlsx, .pptx, .doc, .xls, .ppt), LibreOffice (.odt, and the values of .ods), and
.rtf, .txt and .csv files, and you can copy words from texts and cells from
spreadsheets. You can edit and save .docx and .odt files; spreadsheets and
presentations come next. The start page lists the files you opened last and
takes you back to where you left them.

It works offline and collects nothing about you: see [PRIVACY.md](PRIVACY.md).

To build it or help, see [CONTRIBUTING.md](CONTRIBUTING.md).

Kirjo is free software under the
[GNU LGPL, version 2.1 or later](LICENSE). Code in `third_party/` keeps its own
licence.
