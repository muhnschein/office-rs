// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Alcedo 1.0

Column {
    id: fields

    property string folder: StandardPaths.documents
    property string extension
    property string wanted
    property string suggested
    property bool begun
    readonly property bool typed: name !== suggested
    readonly property alias name: nameField.text
    readonly property string problem: Files.problem(folder, name, extension)
    readonly property string folderProblem: Files.folderProblem(folder)
    readonly property bool usable: problem.length === 0 && folderProblem.length === 0

    signal done()

    function words() {
        switch (problem) {
        case "taken":
            //% "A file with this name already exists"
            return qsTrId("office-name-taken")
        case "too-long":
            //% "This name is too long"
            return qsTrId("office-name-too-long")
        case "unusable":
            //% "This name can't be used"
            return qsTrId("office-name-unusable")
        default:
            //% "Name"
            return qsTrId("office-name")
        }
    }

    function folderWords() {
        switch (folderProblem) {
        case "":
            return ""
        case "passing":
            //% "Alcedo can only keep files in Documents, in Downloads and on memory cards"
            return qsTrId("office-folder-passing")
        default:
            //% "This folder can't be changed"
            return qsTrId("office-folder-read-only")
        }
    }

    function suggest() {
        if (typed)
            return
        suggested = Files.freeName(folder, wanted, extension)
        nameField.text = suggested
        nameField.selectAll()
        selectAgain.restart()
    }

    function path() {
        return Files.pathOf(folder, name, extension)
    }

    function begin() {
        if (begun)
            return
        begun = true
        nameField.forceActiveFocus()
        nameField.selectAll()
    }

    onFolderChanged: suggest()
    onExtensionChanged: suggest()
    onWantedChanged: suggest()
    Component.onCompleted: suggest()

    TextField {
        id: nameField

        objectName: "name"
        width: parent.width
        errorHighlight: fields.problem.length > 0 && fields.problem !== "empty"
        label: fields.words()
        placeholderText: qsTrId("office-name")
        inputMethodHints: Qt.ImhNoPredictiveText
        focusOutBehavior: FocusBehavior.KeepFocus
        EnterKey.enabled: fields.usable
        EnterKey.iconSource: "image://theme/icon-m-enter-accept"
        EnterKey.onClicked: fields.done()
    }
    ValueButton {
        objectName: "folder"
        //% "Folder"
        label: qsTrId("office-folder")
        value: fields.folder.split("/").pop()
        description: fields.folderWords()
        descriptionColor: Theme.errorColor
        onClicked: {
            nameField.focus = false
            pageStack.push(folderPicker)
        }
    }

    Timer {
        id: selectAgain

        interval: 10
        onTriggered: if (!fields.typed) nameField.selectAll()
    }

    Component {
        id: folderPicker

        FolderPickerPage {
            allowedOrientations: Orientation.All
            showSystemFiles: false
            //% "Select"
            dialogTitle: qsTrId("office-folder-select")
            onSelectedPathChanged: if (selectedPath) fields.folder = selectedPath
        }
    }
}
