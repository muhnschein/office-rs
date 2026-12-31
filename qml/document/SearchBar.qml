// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

Item {
    id: bar

    property Finder finder: Finder { }
    property string kind
    property bool wide
    property bool open
    property bool away
    property var nameOf: function(page) { return "" }
    property var start: ({ page: 0, x: 0, y: 0 })
    property string count
    readonly property bool typing: field.activeFocus || field.text === ""
    readonly property string wholeName: kind === "sheet"
                                        //% "Whole cell"
                                        ? qsTrId("office-search-whole-cell")
                                        //% "Whole words"
                                        : qsTrId("office-search-whole-words")

    function begin(word, from) {
        start = from
        open = true
        if (word !== "") {
            field.text = word
            field.focus = false
            look()
        } else {
            field.selectAll()
            field.forceActiveFocus()
        }
    }

    function look() {
        if (open)
            finder.search(field.text, matchCase.checked, whole.checked, start.page, start.x, start.y)
    }

    function change() {
        var area = finder.count > 0 ? finder.hit.areas[0] : undefined
        if (finder.count > 0)
            start = { page: finder.hit.page, x: area ? area.x : 0, y: area ? area.y + area.height / 2 : 0 }
        field.forceActiveFocus()
    }

    function close() {
        finder.end()
        open = false
        field.focus = false
    }

    function tellCount() {
        if (finder.searching)
            return
        if (!finder.active || field.text.trim() === "")
            count = ""
        else if (finder.count === 0)
            //% "No matches"
            count = qsTrId("office-search-none")
        else if (finder.more)
            //% "%1 of %2+"
            count = qsTrId("office-search-place-more").arg(finder.at).arg(finder.count)
        else
            //% "%1 of %2"
            count = qsTrId("office-search-place").arg(finder.at).arg(finder.count)
    }

    function where() {
        if (finder.count > 0 && kind === "sheet")
            return nameOf(finder.hit.page)
        if (finder.count > 0 && kind === "slides")
            return finder.hit.inNote
                    //% "Slide %1, in the notes"
                    ? qsTrId("office-search-slide-notes").arg(finder.hit.page + 1)
                    //% "Slide %1"
                    : qsTrId("office-search-slide").arg(finder.hit.page + 1)
        if (finder.count > 0)
            return ""
        if (whole.checked)
            return kind === "sheet"
                    //% "Whole cell only"
                    ? qsTrId("office-search-only-cell")
                    //% "Whole words only"
                    : qsTrId("office-search-only-words")
        return matchCase.checked ? matchCase.text : ""
    }

    visible: open && !away
    height: open ? (typing ? field.height + (wide ? 0 : switches.height) : stepping.height) : 0
    onTypingChanged: {
        if (!typing && !finder.active)
            look()
    }

    Connections {
        target: bar.finder
        onChanged: bar.tellCount()
    }

    PanelBackground {
        anchors.fill: parent
    }
    TextField {
        id: field

        objectName: "searchField"
        width: bar.wide ? parent.width * 0.55 : parent.width
        opacity: bar.typing ? 1 : 0
        focusOutBehavior: FocusBehavior.KeepFocus
        inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
        placeholderText: qsTrId("office-document-search")
        label: bar.wide || bar.count === "" ? " " : bar.count
        labelVisible: !bar.wide
        EnterKey.iconSource: "image://theme/icon-m-search"
        EnterKey.enabled: text !== ""
        EnterKey.onClicked: focus = false
        onTextChanged: bar.look()

        leftItem: Icon {
            source: "image://theme/icon-m-search"
        }
        rightItem: Row {
            Label {
                objectName: "wideCount"
                anchors.verticalCenter: parent.verticalCenter
                visible: bar.wide
                rightPadding: Theme.paddingMedium
                font.pixelSize: Theme.fontSizeExtraSmall
                color: Theme.highlightColor
                text: bar.count
            }
            IconButton {
                objectName: field.text === "" ? "closeEmptySearch" : "clearSearch"
                icon.source: field.text === "" ? "image://theme/icon-m-cancel" : "image://theme/icon-m-clear"
                Accessible.role: Accessible.Button
                Accessible.name: field.text === "" ? closing.name
                                                   //% "Clear"
                                                   : qsTrId("office-search-clear")
                onClicked: {
                    if (field.text === "") {
                        bar.close()
                    } else {
                        field.text = ""
                        field.forceActiveFocus()
                    }
                }
            }
        }
    }
    Row {
        id: switches

        x: bar.wide ? field.width : 0
        y: bar.wide ? (field.height - height) / 2 : field.height
        width: parent.width - x
        visible: bar.typing

        TextSwitch {
            id: matchCase

            objectName: "matchCase"
            width: parent.width / 2
            rightMargin: 0
            //% "Match case"
            text: qsTrId("office-search-case")
            onCheckedChanged: bar.look()
        }
        TextSwitch {
            id: whole

            objectName: "whole"
            width: parent.width / 2
            rightMargin: 0
            text: bar.wholeName
            onCheckedChanged: bar.look()
        }
    }
    MouseArea {
        anchors.fill: parent
        visible: !bar.typing
    }
    Row {
        id: stepping

        objectName: "stepping"
        width: parent.width
        height: Math.max(Theme.itemSizeMedium, words.height + 2 * Theme.paddingSmall)
        visible: !bar.typing

        BackgroundItem {
            id: word

            objectName: "searchWord"
            width: parent.width - previous.width - next.width - closing.width - Theme.paddingMedium
            height: parent.height
            Accessible.role: Accessible.Button
            //% "Change the word"
            Accessible.name: qsTrId("office-search-change")
            onClicked: bar.change()

            Icon {
                id: sign

                visible: word.width > 5 * Theme.itemSizeSmall
                x: Theme.horizontalPageMargin
                anchors.verticalCenter: parent.verticalCenter
                source: "image://theme/icon-m-search"
                highlighted: word.highlighted
            }
            Column {
                id: words

                anchors {
                    left: sign.visible ? sign.right : parent.left
                    leftMargin: sign.visible ? Theme.paddingMedium : Theme.horizontalPageMargin
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                }

                Label {
                    width: parent.width
                    truncationMode: TruncationMode.Fade
                    textFormat: Text.PlainText
                    text: field.text
                }
                Grid {
                    id: status

                    readonly property string place: bar.open ? bar.where() : ""
                    readonly property bool inOneLine: counted.implicitWidth + joined.advanceWidth <= words.width

                    columns: inOneLine ? 2 : 1

                    Label {
                        id: counted

                        objectName: "searchCount"
                        width: Math.min(implicitWidth, words.width)
                        font.pixelSize: Theme.fontSizeExtraSmall
                        truncationMode: TruncationMode.Fade
                        color: Theme.secondaryColor
                        text: bar.count
                    }
                    Label {
                        objectName: "searchWhere"
                        width: Math.min(implicitWidth, words.width)
                        visible: text !== ""
                        font.pixelSize: Theme.fontSizeExtraSmall
                        truncationMode: TruncationMode.Fade
                        textFormat: Text.PlainText
                        color: Theme.highlightColor
                        text: status.place !== "" && status.inOneLine ? joined.text : status.place
                    }
                }
                TextMetrics {
                    id: joined

                    font {
                        family: Theme.fontFamily
                        pixelSize: Theme.fontSizeExtraSmall
                    }
                    text: status.place !== "" ? " \u00b7 " + status.place : ""
                }
            }
        }
        SearchStep {
            id: previous

            objectName: "previousHit"
            icon.source: "image://theme/icon-m-up"
            enabled: bar.finder.count > 0
            //% "Previous match"
            name: qsTrId("office-search-previous")
            onClicked: bar.finder.step(-1)
        }
        SearchStep {
            id: next

            objectName: "nextHit"
            icon.source: "image://theme/icon-m-down"
            enabled: bar.finder.count > 0
            //% "Next match"
            name: qsTrId("office-search-next")
            onClicked: bar.finder.step(1)
        }
        SearchStep {
            id: closing

            objectName: "closeSearch"
            icon.source: "image://theme/icon-m-cancel"
            //% "Close search"
            name: qsTrId("office-search-close")
            onClicked: bar.close()
        }
    }
}
