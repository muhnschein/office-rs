// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Dialog {
    id: dialog

    property Document document: Document { }
    property int sheet
    readonly property string before: document.pageName(sheet)
    readonly property string problem: document.sheetNameProblem(sheet, field.text)
    readonly property int longest: 31

    signal renamed(string name)

    function hint() {
        switch (problem) {
        case "taken":
            //% "Another sheet has this name"
            return qsTrId("office-sheets-taken")
        case "refused":
            //% "This name can't be used. Names can't contain : \\ / ? * [ ] or start or end with '"
            return qsTrId("office-sheets-refused")
        default:
            return ""
        }
    }

    allowedOrientations: Orientation.All
    canAccept: problem === ""
    onAccepted: {
        var name = field.text.trim()
        if (name !== before)
            renamed(name)
    }

    Column {
        width: parent.width

        DialogHeader {
            dialog: dialog
            acceptText: qsTrId("office-sheets-rename")
        }
        OfferedField {
            id: field

            objectName: "name"
            width: parent.width
            focus: true
            maximumLength: dialog.longest
            //% "Sheet name"
            label: qsTrId("office-sheets-name")
            text: dialog.before
            errorHighlight: dialog.hint() !== ""
            description: dialog.hint()
            EnterKey.enabled: dialog.canAccept
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: dialog.accept()
            Component.onCompleted: offer()
        }
    }
}
