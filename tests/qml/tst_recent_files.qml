// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/home"
import "../../qml/home/FileText.js" as FileText
import "find.js" as Find

ApplicationWindow {
    id: window

    property bool reachedEnd
    property int step
    property var opened
    readonly property Item current: pageStack.currentPage
    readonly property string folder: Qt.resolvedUrl("../documents/").toString().replace("file://", "")
    readonly property var steps: [
        function() {
            if (!grid() || grid().count !== 2 || Recent.latest.presence !== "gone")
                return false
            Find.same(text(latest(), "name"), "Old letter.docx", "name of the latest file")
            Find.same(text(latest(), "description"), "File not found", "line of a file that is gone")
            Find.same(text(tile(0), "name"), "Club budget 2027.xlsx", "name of the first file in the grid")
            Find.same(text(tile(0), "description"), "Card not inserted", "line of a file on a card")
            Find.same(text(tile(1), "name"), "Spring.meeting.pptx", "name of the last file")
            Find.same(Find.named(tile(0), "largeSign").visible, true, "sign of a file without a picture")
            Find.same(title(), "Alcedo", "title")
            Find.same(latest().mapToItem(current, 0, 0).x + " " + latest().width, "0 " + current.width, "edges of the latest file")
            Find.same(Find.named(tile(0), "picture").mapToItem(current, 0, 0).x, 0, "start of the first picture in a row")
            Find.same(Find.helper(current, "sharing").urlOf("/a b/100 % #1?.docx"), "file:///a%20b/100%20%25%20%231%3F.docx", "address of a shared file")
            checkTimes()
            checkFolders()
            Find.same(Find.named(current, "empty").enabled, false, "hint of an empty list beside files")
            Find.same(Find.named(current, "clear").wanted, true, "menu entry to clear the list")
            tap(0)
            return true
        },
        function() {
            if (current.failed !== true)
                return false
            Find.same(Find.named(current, "problem").text, "This file is on a memory card that isn't inserted", "problem of a file on a card")
            pageStack.pop()
            return true
        },
        function() {
            if (!grid())
                return false
            Find.same(Recent.count, 3, "files after one that did not open")
            current.open(window.folder + "budget.xlsx", "budget.xlsx")
            return true
        },
        function() {
            if (!body())
                return false
            body().moveTo(1, 0, 300)
            opened = body().position()
            pageStack.pop()
            return true
        },
        function() {
            if (!grid() || Recent.count !== 4 || !shownPicture(latest()))
                return false
            Find.same(text(latest(), "name"), "budget.xlsx", "name of the newest file")
            Find.same(text(latest(), "description").indexOf("Continue at sheet “"), 0, "line of the newest file")
            checkLongPlaces()
            latest().clicked(null)
            return true
        },
        function() {
            if (!body())
                return false
            var at = body().position()
            Find.same(at.page + " " + Math.round(at.y), "1 300", "place after opening the file again")
            Find.same(Find.named(current, "tabs").currentIndex, 1, "sheet named after opening the file again")
            Find.same(Math.round(opened.y), 300, "place the file was left at")
            pageStack.pop()
            return true
        },
        function() {
            if (!grid())
                return false
            current.open(window.folder + "talk.pptx", "talk.pptx")
            return true
        },
        function() {
            if (!body())
                return false
            pageStack.pop()
            return true
        },
        function() {
            if (!grid() || Recent.count !== 5 || !shownPicture(tile(0)))
                return false
            Find.same(text(latest(), "description").indexOf("Continue at slide 1, today "), 0, "line of a talk")
            Find.same(text(tile(0), "name"), "budget.xlsx", "name of the file before")
            Find.same(Find.named(tile(0), "largeSign").visible, false, "large sign over a picture")
            Find.same(Find.named(tile(0), "smallSign").visible, true, "small sign on a picture")
            hold(0)
            Find.same(title(), "1 selected", "title after holding a file")
            Find.same(shares(), true, "share button for a file that is there")
            var over = latest().mapToItem(touch(), 9, 9)
            drag().move(touch(), over.x, over.y)
            Find.same(Recent.selectedPaths().map(nameOf).join(" "), "talk.pptx budget.xlsx", "files after dragging up")
            over = tile(1).mapToItem(touch(), 9, 9)
            drag().move(touch(), over.x, over.y)
            Find.same(Recent.selectedPaths().map(nameOf).join(" "), "budget.xlsx Old letter.docx", "files after dragging on")
            Find.same(shares(), false, "share button with a file that is gone")
            drag().letGo(touch())
            current.share()
            return true
        },
        function() {
            if (current.sharing)
                return false
            Find.same(Recent.selectedCount, 2, "files still selected when one can't be shared")
            var first = tile(0).mapToItem(touch(), 5, 5)
            var other = tile(1).mapToItem(touch(), 5, 5)
            touch().press(first.x, first.y)
            touch().tap(other.x, other.y)
            Find.same(Recent.selectedCount, 2, "files still selected when the finger lets go on another one")
            tap(1)
            current.share()
            tap(0)
            Find.same(title(), "Alcedo", "title with nothing selected")
            hold(0)
            drag().letGo(touch())
            latest().clicked(null)
            tap(0)
            return true
        },
        function() {
            if (current.sharing)
                return false
            Find.same(Recent.selectedPaths().map(nameOf).join(" "), "talk.pptx", "files still selected when they were chosen after the tap on share")
            Recent.unselect()
            latest().clicked(null)
            return true
        },
        function() {
            if (!body())
                return false
            pageStack.pop()
            return true
        },
        function() {
            if (!grid())
                return false
            drag().begin(latest(), 0, 5, 5)
            drag().letGo(latest())
            Find.named(current, "panel").open = false
            Find.same(Recent.selectedCount, 0, "selected files after pushing the bar away")
            drag().begin(latest(), 0, 5, 5)
            drag().letGo(latest())
            Find.same(Find.named(current, "panel").open, true, "bar after selecting again")
            tap(0)
            Find.same(Recent.selectedCount, 2, "selected files after holding one and tapping one")
            Find.named(current, "more").clicked(null)
            return true
        },
        function() {
            var row = Find.named(current, "remove")
            if (!row)
                return false
            Find.same(current.title, "2 selected", "title of the page with more actions")
            row.clicked(null)
            return true
        },
        function() {
            if (!grid() || !remorse())
                return false
            Find.same(remorse().text, "Removed 2 files from the list", "text before files are removed")
            Find.same(Recent.selectedCount + " " + Recent.count, "0 5", "files before they are removed")
            current.clear()
            Find.same(remorse().text, "Cleared the list", "text before the list is cleared")
            remorse().cancel()
            return true
        },
        function() {
            if (Recent.count !== 3)
                return false
            Find.same(text(latest(), "name"), "Old letter.docx", "latest file after two were removed")
            Recent.toggle(Recent.latest.path)
            current.allowedOrientations = Orientation.Landscape
            return true
        },
        function() {
            var half = latest()
            if (current.orientation !== Orientation.Landscape || !half || half.width > current.width / 2)
                return false
            var right = grid()
            Find.same(Recent.selectedCount, 1, "selected files after turning")
            Recent.unselect()
            Find.same(right.x, half.width, "start of the right half")
            Find.same(right.y + " " + right.height, half.y + " " + half.height, "top and height of both halves")
            Find.same(right.columns, 3, "files in a row")
            Find.same(right.indexAt(right.cellWidth * 1.5, tile(1).y + 5), 1, "second file in the row")
            hold(0)
            var over = half.mapToItem(touch(), 9, 9)
            drag().move(touch(), over.x, over.y)
            Find.same(Recent.selectedCount, 2, "files after dragging to the left half")
            drag().letGo(touch())
            drag().begin(half, 0, 5, half.height - 1)
            drag().move(half, 60, half.height - 1)
            Find.same(drag().moved + " " + drag().speed, "true 0", "scrolling the right half from the left one")
            drag().letGo(half)
            drag().begin(half, 0, 5, 5)
            drag().letGo(half)
            return true
        },
        function() {
            var panel = Find.named(current, "stop")
            if (panel.mapToItem(current, 0, panel.height).y > current.height + 0.5)
                return false
            var half = latest()
            Find.same(Math.round(half.mapToItem(current, 0, half.height).y), Math.round(panel.mapToItem(current, 0, 0).y), "end of the left half above the bar")
            panel.clicked(null)
            Find.same(Recent.selectedCount, 0, "files after stopping")
            Recent.clear()
            return true
        },
        function() {
            if (Recent.count > 0)
                return false
            Find.same(Find.named(current, "empty").enabled, true, "hint of an empty list")
            Find.same(Find.named(current, "clear").wanted, false, "menu entry to clear an empty list")
            Find.same(latest(), null, "latest file of an empty list")
            reachedEnd = true
            return true
        }
    ]

    function checkLongPlaces() {
        var now = new Date()
        var end = "”, " + FileText.longTime(now.getTime() / 1000, now)
        var line = Find.named(longest, "description")
        for (var letters = 1; letters < 80; ++letters) {
            var place = new Array(letters + 1).join("w")
            longest.file = { presence: "here", kind: "text", fileName: "a", place: place, seen: now.getTime() / 1000 }
            Find.same(line.text.slice(-end.length), end, "end of the line for a heading of " + letters + " letters")
            Find.same(line.lineCount <= 2 && !line.truncated, true, "words fit in two lines for a heading of " + letters + " letters")
        }
        var shown = line.text.split("w").length - 1
        Find.same(shown > 5 && shown < 79, true, "long heading cut short, " + line.text)
        longest.file = { presence: "here", kind: "sheet", fileName: "a", place: "Rows", seen: now.getTime() / 1000 }
        Find.same(line.text.indexOf("Continue at sheet “Rows”, "), 0, "short sheet name shown whole")
        var width = longest.width
        longest.width = 1.1 * line.implicitWidth
        Find.same(line.lineCount + " " + line.text.indexOf("Continue at sheet “Rows”, "), "2 0", "short sheet name shown whole on a small phone")
        longest.file = { presence: "here", kind: "sheet", fileName: "a", place: "Budget 2026", seen: now.getTime() / 1000 }
        longest.width = 0.7 * width
        Find.same(line.text.indexOf("Continue at sheet “Budget 2026”, ") + " " + line.truncated, "0 false", "sheet name shown whole in a narrow column (" + line.text + ")")
        longest.width = width
    }

    function checkTimes() {
        var now = new Date(2027, 2, 1, 0, 30)
        var line = function(year, month, day, hour) {
            var seen = new Date(year, month, day, hour, 15).getTime() / 1000
            var file = { path: "/a.docx", presence: "here", kind: "text", place: "100 %2", seen: seen }
            return FileText.shortLine(file, now) + " / " + FileText.longLine(file, now, file.place)
        }
        var today = line(2027, 2, 1, 0).split(" / ")
        Find.same(today[1], "Continue at “100 %2”, today " + today[0], "line of a file seen today")
        Find.same(line(2027, 1, 28, 23), "Yesterday / Continue at “100 %2”, yesterday", "line of a file seen an hour ago, before midnight")
        var changed = { presence: "changed", kind: "text", place: "", seen: 0 }
        Find.same(FileText.shortLine(changed, now) + " / " + FileText.longLine(changed, now, ""), "Changed / Changed since you opened it", "line of a replaced file")
        Find.same(FileText.isMissing(changed), false, "replaced file counts as missing")
        var older = line(2027, 1, 27, 12)
        Find.same(older.indexOf("esterday") < 0 && older.indexOf("2027") < 0, true, "line of a file seen this year, " + older)
        Find.same(line(2026, 11, 31, 12).split("2026").length, 3, "years in the line of a file seen last year")
        Find.same(FileText.longLine({ presence: "here", kind: "text", place: "", seen: now.getTime() / 1000 }, now, "").indexOf("Continue reading, today "), 0, "line of a text without a heading")
        Find.same(FileText.longLine({ presence: "here", kind: "sheet", place: "", seen: now.getTime() / 1000 }, now, "").indexOf("Continue reading, today "), 0, "line of a sheet without a name")
    }

    function checkFolders() {
        var home = StandardPaths.home
        var seen = new Date().getTime() / 1000
        var shown = [
            [home + "/Documents/a.docx", "Documents", "Documents"],
            [home + "/Documents/Club/2027/a.docx", "Documents \u203a Club \u203a 2027", "2027"],
            ["/run/media/someone/1234-ABCD/Club/a.docx", "Memory card \u203a Club", "Club"],
            ["/run/media/someone/1234-ABCD/a.docx", "Memory card", "Memory card"],
            ["/opt/files/a.docx", "opt \u203a files", "files"],
            [home + "/a.docx", "", FileText.shortTime(seen, new Date())]
        ]
        shown.forEach(function(row) {
            Find.same(FileText.folder(row[0]), row[1], "folder of " + row[0])
            Find.same(FileText.shortLine({ path: row[0], presence: "here", seen: seen }, new Date()), row[2], "short line of " + row[0])
        })
        longest.file = { path: home + "/Documents/Club/a.docx", presence: "here", fileName: "a", unsaved: true }
        Find.same(text(longest, "folder"), "Documents \u203a Club", "folder under the name")
        Find.same(Find.named(longest, "unsavedLine").visible, true, "mark of an unsaved file")
        var page = Find.named(longest, "picture").mapToItem(longest, longest.side, 0).x
        Find.same(Find.named(longest, "name").mapToItem(longest, 0, 0).x > page, true, "words beside the page")
        longest.half = true
        Find.same(Find.named(longest, "name").mapToItem(longest, 0, 0).y > longest.height / 2, true, "words below the page in half a screen")
        longest.half = false
    }

    function grid() {
        return Find.named(current, "recent")
    }

    function latest() {
        var item = Find.named(current, "latest")
        return item && item.visible ? item : null
    }

    function tile(at) {
        grid().currentIndex = at
        return grid().currentItem
    }

    function touch() {
        return Find.named(current, "touch")
    }

    function tap(at) {
        var under = tile(at).mapToItem(touch(), 5, 5)
        touch().press(under.x, under.y)
        touch().tap(under.x, under.y)
    }

    function hold(at) {
        var from = tile(at).mapToItem(touch(), 5, 5)
        drag().begin(touch(), at + 1, from.x, from.y)
    }

    function body() {
        var loader = Find.named(current, "body")
        return loader && loader.item
    }

    function drag() {
        return Find.named(current, "drag")
    }

    function shares() {
        return Find.named(current, "share").visible
    }

    function shownPicture(item) {
        return Find.named(item, "picture").status === Image.Ready
    }

    function title() {
        return Find.named(current, "title").title
    }

    function nameOf(path) {
        return path.split("/").pop()
    }

    function text(item, name) {
        var label = Find.named(item, name)
        return label.whole || label.text
    }

    function remorse() {
        for (var i = 0; i < current.children.length; ++i) {
            if (current.children[i].trigger && current.children[i].active)
                return current.children[i]
        }
        return null
    }

    LatestFile {
        id: longest

        width: 1800
        height: half ? width : implicitHeight
    }

    initialPage: Qt.resolvedUrl("../../qml/pages/HomePage.qml")

    Timer {
        interval: 20
        repeat: true
        running: !window.reachedEnd
        onTriggered: {
            if (window.current && !pageStack.busy && window.steps[window.step]())
                ++window.step
        }
    }
}
