// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int done
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property Item current: pageStack.currentPage
    property Item page
    property Item body
    property Item motion
    property Item flick
    property QtObject file
    property var spots: ({})
    property real scrollBefore
    property real cutBefore
    readonly property var steps: [
        { until: opened, check: openNote },
        { until: gapOpen, check: noteShown },
        { until: gapShut, check: openNoteAgain },
        { until: gapOpen, check: tapBesideNote },
        { until: gapShut, check: openSecondNote },
        { until: gapOpen, check: narrowThePage },
        { until: laidOutAgain, check: gapFollowsNarrowPage },
        { until: laidOutAgain, check: openNoteAgain },
        { until: gapOpen, check: lowThePage },
        { until: gapOpen, check: lineStaysAboveTallNote },
        { until: gapOpen, check: swapNotes },
        { until: gapOpen, check: notesSwapped },
        { until: dialogShown, check: webLinkFromNote },
        { until: backOnPage, check: openOddLink },
        { until: dialogShown, check: oddLinkWarns },
        { until: backOnPage, check: openHiddenLink },
        { until: dialogShown, check: hiddenLinkIsRefused },
        { until: backOnPage, check: openFileLink },
        { until: dialogShown, check: fileLinkIsRefused },
        { until: backOnPage, check: openMailLink },
        { until: dialogShown, check: mailLinkAsks },
        { until: backOnPage, check: jump },
        { until: gapOpen, check: jumpArrived },
        { until: gapShut, check: jumpNowhere },
        { until: gapShut, check: openContents },
        { until: contentsShown, check: chooseTitle },
        { until: backOnPage, check: titleInView },
        { until: gapShut, check: tapText },
        { until: writing, check: tapLinkWhileWriting },
        { until: writing, check: stillWriting }
    ]

    function opened() {
        var found = current ? Find.named(current, "body") : null
        if (!found || !found.item || !found.item.document.writing || pageStack.busy)
            return false
        page = current
        body = found.item
        motion = Find.named(body, "motion")
        flick = Find.named(body, "flick")
        file = body.document
        findSpots()
        return true
    }

    function findSpots() {
        var found = {}
        for (var y = 2; y < file.pageHeight(0); y += 8) {
            for (var x = 4; x < file.pageWidth(0); x += 10) {
                var one = file.target(9, x, y, 4)
                var key = one.kind === "note" ? "note" + one.label : one.kind === "web" && one.named ? "odd" : one.kind
                if (key === "place")
                    key += one.place
                if (one.kind && !found[key])
                    found[key] = { x: x, y: y }
            }
        }
        spots = found
    }

    function tap(name) {
        if (!spots[name])
            console.error("FAILED: nothing found to tap for " + name)
        body.tap(spots[name].x * body.zoom, motion.toView(spots[name].y * body.zoom))
    }

    function gapOpen() {
        return motion.open && !motion.moving && motion.size === motion.fullSize
    }

    function gapShut() {
        return !motion.open && !motion.moving && motion.reserved === 0
    }

    function dialogShown() {
        return current !== page && !!Find.named(current, "linkQuestion") && !pageStack.busy
    }

    function backOnPage() {
        return current === page && !pageStack.busy
    }

    function contentsShown() {
        return current !== page && !!Find.named(current, "titles") && !pageStack.busy
    }

    function writing() {
        return body.writing && !file.moving && gapShut()
    }

    function laidOutAgain() {
        return Math.abs(file.pageWidth(0) - file.layoutWidth) < 1 && !body.waiting && !motion.moving
    }

    function words(name) {
        var found = Find.named(current, name)
        return found && found.visible ? found.text : ""
    }

    function isColor(one, other) {
        return String(one) === String(other)
    }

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

    function openNoteAgain() {
        Find.same(body.tale, null, "note once its gap is shut")
        Find.same(body.taleAreas.length, 0, "marks once the gap is shut")
        Find.same(body.shownTale, null, "note kept once its gap is shut")
        tap("note1")
    }

    function tapBesideNote() {
        body.tap(40 * body.zoom, 30 * body.zoom)
        Find.same(motion.open, false, "gap after a tap beside")
        Find.same(body.writing, false, "writing after a tap that shut the note")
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

    function jump() {
        flick.contentY = 60
        body.forgetAtOnce()
        scrollBefore = flick.contentY
        tap("placeCosts")
        Find.same(flick.contentY > scrollBefore + 300, true, "text scrolled by a jump")
    }

    function jumpArrived() {
        var heading = file.titles().filter(function(title) { return /Costs$/.test(title.text) })[0]
        var y = heading.y * body.zoom - flick.contentY
        Find.same(y >= 0 && y < flick.height / 3, true, "heading near the top after a jump")
        Find.same(motion.at > heading.y * body.zoom, true, "gap below the heading")
        Find.same(Find.named(body, "backWords").text, "Back", "words on the way back from above the first heading")
        Find.same(body.writing, false, "writing after a jump")
        Find.same(body.titleInView(body.titles()), 5, "current heading after a jump")
        Find.named(body, "tale").item.clicked(null)
        Find.same(Math.abs(flick.contentY - scrollBefore) < 2, true, "place after going back")
    }

    function jumpNowhere() {
        scrollBefore = flick.contentY
        tap("placeGone")
        Find.same(flick.contentY, scrollBefore, "place after a link to nowhere")
        Find.same(body.tale, null, "way back from nowhere")
    }

    function openContents() {
        Find.same(page.forwardNavigation, true, "swipe to the contents")
        pageStack.navigateForward()
    }

    function chooseTitle() {
        var titles = Find.named(current, "titles")
        Find.same(titles.count, 7, "headings")
        Find.same(current.titles[0].text, "1 Why now", "first heading")
        Find.same(current.current, -1, "current heading above the first one")
        Find.same(Find.named(titles, "noTitles").enabled, false, "words for a document without headings")
        current.chosen(3)
    }

    function titleInView() {
        var top = file.titles()[3].y * body.zoom - flick.contentY
        Find.same(top >= 0 && top <= Theme.itemSizeMedium, true, "chosen heading at the top")
        Find.same(body.titleInView(body.titles()), 3, "current heading after choosing it")
        Find.same(motion.open, false, "gap after choosing a heading")
    }

    function tapText() {
        flick.contentY = 0
        body.tap(20 * body.zoom, 20 * body.zoom)
    }

    function tapLinkWhileWriting() {
        tap("mail")
        tap("note1")
    }

    function stillWriting() {
        Find.same(current, page, "page after a tap on a link while writing")
        Find.same(body.tale, null, "note after a tap on its number while writing")
    }

    function look() {
        if (body && body.waiting)
            Find.named(body, "view").whole(body.revision)
        if (!steps[done].until() || steps[done].check() === false)
            return
        done += 1
        reachedEnd = done === steps.length
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/DocumentPage.qml")
    Component.onCompleted: {
        pageStack.currentPage.width = 540
        pageStack.currentPage.height = 960
        pageStack.currentPage.fileName = "guide.docx"
        pageStack.currentPage.path = folder + "guide.docx"
    }

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: window.look()
    }
}
