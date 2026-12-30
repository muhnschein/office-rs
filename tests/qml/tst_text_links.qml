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
        { until: gapOpen, check: narrowThePage },
        { until: laidOutAgain, check: gapFollowsNarrowPage },
        { until: laidOutAgain, check: openNoteAgain },
        { until: gapOpen, check: lowThePage },
        { until: gapOpen, check: lineStaysAboveTallNote },
        { until: gapOpen, check: swapNotes },
        { until: gapOpen, check: notesSwapped },
        { until: dialogShown, check: webLinkFromNote },
        { until: backOnPage, check: pressOpenInNote },
        { until: dialogShown, check: pressedLinkAsks },
        { until: backOnPage, check: openOddLink },
        { until: dialogShown, check: oddLinkWarns },
        { until: backOnPage, check: openHiddenLink },
        { until: dialogShown, check: hiddenLinkIsRefused },
        { until: backOnPage, check: openFileLink },
        { until: dialogShown, check: fileLinkIsRefused },
        { until: backOnPage, check: openMailLink },
        { until: dialogShown, check: mailLinkAsks }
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
        tap("note1")
    }

    function tapBesideNote() {
        body.tap(40 * body.zoom, 30 * body.zoom)
        Find.same(motion.open, false, "gap after a tap beside")
        Find.same(body.writing, false, "writing after a tap that shut the note")
    }

    function undoWithNote() {
        Find.named(body, "strip").used()
        Find.same(body.tale, null, "note after Undo")
        Find.same(motion.open, false, "gap after Undo")
    }

    function openSecondNote() {
        tap("note2")
    }

    function narrowThePage() {
        Find.same(Find.named(body, "noteButtons").visible, false, "buttons for a note without a link")
        page.width = 300
    }

    function gapFollowsNarrowPage() {
        Find.same(motion.open, true, "gap after the page became narrower")
        Find.same(motion.size, motion.fullSize, "height of the gap after the page became narrower")
        Find.same(Math.abs(motion.at - body.gapPlace()) < 1, true, "gap below the note's line on the narrower page")
        body.forgetAtOnce()
        page.width = 540
    }

    function lowThePage() {
        page.width = 540
        body.forgetAtOnce()
        page.height = 260
        flick.contentY = 0
        tap("note1")
    }

    function lineStaysAboveTallNote() {
        var top = body.taleAreas[0].y * body.zoom - flick.contentY
        Find.same(motion.fullSize > flick.height, true, "note taller than the page")
        Find.same(top >= 0 && motion.at - flick.contentY <= flick.height, true, "line of a note taller than the page")
        page.height = 960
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

    function openOddLink() {
        Find.same(motion.open, true, "note after its link's page")
        tap("odd")
    }

    function oddLinkWarns() {
        var warning = Find.named(current, "linkWarning")
        Find.same(words("linkTarget"), "larch-offers.example", "real site of an odd link")
        Find.same(words("linkWarning"), "The words in the text name another address: www.saha-virtanen.example", "warning")
        Find.same(isColor(warning.color, Theme.presenceColor(Theme.PresenceAway)), true, "colour of the warning")
        Find.same(current.canAccept, true, "an odd link can be opened")
        current.reject()
    }

    function openHiddenLink() {
        tap("hidden")
    }

    function hiddenLinkIsRefused() {
        var warning = Find.named(current, "linkWarning")
        Find.same(words("linkQuestion"), "Kirjo can't open this link", "words for a hidden site")
        Find.same(words("linkTarget"), "", "large site of a hidden link")
        Find.same(words("linkWarning"), "It only looks like www.saha-virtanen.example. The real site comes after the @: larch-offers.example", "hidden site")
        Find.same(isColor(warning.color, Theme.errorColor), true, "colour of a refusal")
        Find.same(current.canAccept, false, "a hidden link can be opened")
        current.reject()
    }

    function openFileLink() {
        tap("unknown")
    }

    function fileLinkIsRefused() {
        Find.same(words("linkDetails"), "file:///C:/Users/Jonas/prices.xlsx", "address of a file")
        Find.same(words("linkKinds"), "Kirjo only opens web and mail links.", "refusal of a file")
        Find.same(words("linkWarning"), "", "warning for a file")
        Find.same(current.canAccept, false, "a file can be opened")
        current.reject()
    }

    function openMailLink() {
        tap("mail")
    }

    function mailLinkAsks() {
        Find.same(words("linkQuestion"), "Do you want to write to this address?", "words for mail")
        Find.same(words("linkTarget"), "aino@lakeside-sailing.example", "who the mail goes to")
        Find.same(words("linkDetails"), "Subject: East berths", "subject of the mail")
        Clipboard.text = ""
        Find.named(current, "linkCopy").clicked(null)
        Find.same(Clipboard.text, "aino@lakeside-sailing.example", "copied address")
    }
}
