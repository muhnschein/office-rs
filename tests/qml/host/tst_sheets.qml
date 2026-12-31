// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Alcedo 1.0

QtObject {
    id: root

    property bool reachedEnd
    property var ids: []

    property Document budget: Document {
        path: Qt.resolvedUrl("../../documents/budget.xlsx").toString().replace("file://", "")
        layoutWidth: 400
        onStatusChanged: {
            if (status !== "ready" || lastStep > 0 || working)
                return
            root.ids = root.allIds()
            root.same(root.names(), "Budget,Rows", "sheets of the file")
            root.same(pageId(2) + pageId(-1), "", "id of a sheet that is not there")
            root.same(sheetNameProblem(0, "Budget"), "", "problem of the own name")
            root.same(sheetNameProblem(0, "rows"), "taken", "problem of the name of another sheet")
            root.same(sheetNameProblem(0, "a/b"), "refused", "problem of a name with a slash")
            root.same(sheetNameProblem(0, ""), "blank", "problem of no name")
            root.same(changeSheets(0, "add", ""), 1, "number of the first step")
            root.same(changeSheets(1, "rename", "Notes"), 2, "number of the second step")
        }
        onAnswered: {
            root.same(problem, "", "problem of step " + step)
            if (step === 1)
                return
            root.same(root.names(), "Budget,Notes,Rows", "sheets after both steps")
            var now = root.allIds()
            root.same([now[0], now[2]].join(), root.ids.join(), "ids of the sheets that were there")
            root.same(root.ids.indexOf(now[1]), -1, "place of the new sheet among the old ones")
            root.reachedEnd = true
        }
    }

    function all(what) {
        var found = []
        for (var page = 0; page < budget.pageCount; ++page)
            found.push(what(page))
        return found
    }

    function names() {
        return all(budget.pageName).join()
    }

    function allIds() {
        return all(budget.pageId)
    }

    function same(found, wanted, what) {
        if (found !== wanted)
            console.error("FAILED: " + what + " is " + found + ", not " + wanted)
    }
}
