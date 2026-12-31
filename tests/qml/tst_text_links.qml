// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    steps: [
        { until: opened, check: openNote },
        { until: gapOpen, check: noteShown },
        { until: gapShut, check: openNoteAgain },
        { until: gapOpen, check: tapBesideNote },
        { until: gapShut, check: openNoteAgain },
        { until: gapOpen, check: undoWithNote },
        { until: gapShut, check: openSecondNote },
        { until: gapOpen, check: secondNoteShown },
        { until: gapOpen, check: swapNotes },
        { until: gapOpen, check: notesSwapped },
        { until: dialogShown, check: webLinkFromNote },
        { until: backOnPage, check: pressOpenInNote },
        { until: dialogShown, check: pressedLinkAsks },
        { until: backOnPage, check: noteStaysOpen }
    ]

    function openNote() {
        Find.same(file.titleAbove(1), "", "heading above a place nobody marked")
        tap("note1")
    }

    function noteShown() {
        Find.same(body.writing, false, "writing after a tap on a note")
        Find.same(Find.named(body, "noteLabel").text, "1", "number of the note")
        Find.same(Find.named(body, "noteText").text.indexOf("Saha Virtanen asks 14.50 € a metre"), 0, "start of the note")
        Find.same(Find.named(body, "noteText").text.indexOf("tax &amp; delivery to the &lt;slipway&gt;") > 0, true, "signs in the note")
        Find.same(Find.named(body, "readingTools").visible, false, "tools for words beside a note")
        Find.same(body.taleAreas.length, 1, "marks on the note's number")
        var bottom = (body.taleAreas[0].y + body.taleAreas[0].height) * body.zoom
        Find.same(motion.at >= bottom && motion.at < bottom + Theme.paddingLarge, true, "gap right below the note's line")
        Find.same(Find.named(body, "noteButtons").visible, true, "buttons for the note's only link")
        Clipboard.text = ""
        Find.named(body, "noteCopy").clicked(null)
        Find.same(Clipboard.text, "https://www.saha-virtanen.example/prices", "copied link")
        copyMailInNote()
        tap("note1")
    }

    function copyMailInNote() {
        var note = body.shownTale
        body.shownTale = { kind: "note", links: [{ kind: "mail", address: "mailto:a@b.example?bcc=c@d.example", to: "a@b.example", bcc: "c@d.example" }] }
        Find.named(body, "noteCopy").clicked(null)
        Find.same(Clipboard.text, "a@b.example", "copied address of a mail link in a note")
        body.shownTale = { kind: "note", links: [{ kind: "mail", address: "mailto:?bcc=c@d.example", to: "", bcc: "c@d.example" }] }
        Find.same(Find.named(body, "noteCopy").visible, false, "button to copy a hidden recipient from a note")
        body.shownTale = note
    }

    function tapBesideNote() {
        body.tap(40 * body.zoom, 30 * body.zoom)
        Find.same(motion.open, false, "gap after a tap beside")
        Find.same(body.writing, false, "writing after a tap that shut the note")
    }

    function undoWithNote() {
        Find.named(body, "strip").used(0)
        Find.same(body.tale, null, "note after Undo")
        Find.same(motion.open, false, "gap after Undo")
    }

    function openSecondNote() {
        tap("note2")
    }

    function secondNoteShown() {
        Find.same(Find.named(body, "noteButtons").visible, false, "buttons for a note without a link")
        tap("note1")
        motion.arrive()
        Find.same(Find.named(body, "noteLabel").text, "1", "first note after the second")
    }

    function swapNotes() {
        tap("note2")
        Find.same(Find.named(body, "noteLabel").text, "1", "note while its gap shuts")
    }

    function notesSwapped() {
        Find.same(Find.named(body, "noteLabel").text, "2", "note in the new gap")
        tap("note1")
        motion.arrive()
        Find.same(Find.named(body, "noteLabel").text, "1", "note back in its gap")
        body.front = true
        Find.named(body, "flick").contentY = motion.at - 200
        Find.same(Find.named(body, "spotlight").shown, true, "everything but the note and its number dimmed")
        Find.named(body, "noteText").linkActivated("0")
    }

    function webLinkFromNote() {
        Find.same(words("linkTarget"), "www.saha-virtanen.example", "site of the note's link")
        Find.same(words("linkDetails"), "https://www.saha-virtanen.example/prices", "address of the note's link")
        Find.same(words("linkWarning"), "", "warning for a plain link")
        Find.same(words("linkKinds"), "", "refusal of a plain link")
        Find.same(current.canAccept, true, "a plain link can be opened")
        Clipboard.text = ""
        Find.named(current, "linkCopy").clicked(null)
        Find.same(Clipboard.text, "https://www.saha-virtanen.example/prices", "link copied on its page")
    }

    function pressOpenInNote() {
        Find.named(body, "noteOpen").clicked(null)
    }

    function pressedLinkAsks() {
        Find.same(words("linkTarget"), "www.saha-virtanen.example", "site of the note's only link")
        current.reject()
    }

    function noteStaysOpen() {
        Find.same(motion.open, true, "note after its link's page")
    }
}
