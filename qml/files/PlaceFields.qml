// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Kirjo 1.0

Column {
    id: fields

    property string folder: StandardPaths.documents
    property string extension
    property string wanted
    property string suggested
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
            //% "Kirjo can only keep files in Documents, in Downloads and on memory cards"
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
    }

    function path() {
        return Files.pathOf(folder, name, extension)
    }

    function edit() {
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
        onClicked: pageStack.push(folderPicker)
    }

    Component {
        id: folderPicker

        FolderPickerPage {
            allowedOrientations: Orientation.All
            showSystemFiles: false
            onSelectedPathChanged: if (selectedPath) fields.folder = selectedPath
        }
    }
}
