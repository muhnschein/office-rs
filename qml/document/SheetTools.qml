// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: tools

    property string first
    property string last
    property string number: "General"
    property bool filled
    property bool fixed
    property bool pasting
    property real columnWidth
    property string open
    //% "%1 to %2"
    readonly property string place: last === "" || last === first ? first : qsTrId("office-sheet-place").arg(first).arg(last)
    readonly property bool wide: width > Screen.width
    readonly property int columns: ({ number: wide ? 4 : 2, colour: 1, border: 3 })[open] || 1
    readonly property var choices: sets[open] || []
    readonly property real titleHeight: fixed ? 0 : Theme.itemSizeExtraSmall
    readonly property real choiceHeight: Theme.itemSizeExtraSmall
    readonly property real setHeight: ({ colour: swatchRow.height, columnWidth: slider.height })[open] || 0
    readonly property real fullHeight: titleHeight + (open === ""
                                                      ? actionRow.height + (fixed ? 0 : openers.height)
                                                      : setHeight + Math.ceil(choices.length / columns) * choiceHeight)
    readonly property var actions: [
        //% "Cut"
        { name: "cut", text: qsTrId("office-sheet-cut"), sign: "cut" },
        //% "Copy"
        { name: "copy", text: qsTrId("office-document-copy"), sign: "copy" },
        //% "Paste"
        { name: "paste", text: qsTrId("office-sheet-paste"), sign: "paste" },
        //% "Clear"
        { name: "clear", text: qsTrId("office-sheet-clear"), sign: "empty" },
        { name: "colour", text: titles.colour, sign: "color" }
    ]
    readonly property var titles: ({
        //% "Number"
        number: qsTrId("office-sheet-number"),
        //% "Fill colour"
        colour: qsTrId("office-sheet-colour"),
        //% "Border"
        border: qsTrId("office-sheet-border"),
        //% "Column width"
        columnWidth: qsTrId("office-sheet-column-width")
    })
    readonly property var sets: ({
        number: [
            //% "General"
            { name: "number", value: "General", text: qsTrId("office-sheet-number-general") },
            //% "Whole number"
            { name: "number", value: "0", text: qsTrId("office-sheet-number-whole") },
            //% "2 decimals"
            { name: "number", value: "0.00", text: qsTrId("office-sheet-number-decimals") },
            //% "Thousands"
            { name: "number", value: "#,##0.00", text: qsTrId("office-sheet-number-thousands") },
            //% "Percent"
            { name: "number", value: "0%", text: qsTrId("office-sheet-number-percent") },
            //% "Date"
            { name: "number", value: "m/d/yyyy", text: qsTrId("office-sheet-number-date") },
            //% "Text"
            { name: "number", value: "@", text: qsTrId("office-sheet-number-text") }
        ],
        colour: [
            //% "No colour"
            { name: "colour", value: "none", text: qsTrId("office-sheet-colour-none") }
        ],
        border: [
            //% "None"
            { name: "border", value: "none", text: qsTrId("office-sheet-border-none") },
            //% "All"
            { name: "border", value: "all", text: qsTrId("office-sheet-border-all") },
            //% "Outside"
            { name: "border", value: "outside", text: qsTrId("office-sheet-border-outside") }
        ]
    })

    signal tool(string name, string value)
    signal more

    function reset() {
        open = ""
    }

    function choose(name, value) {
        reset()
        tool(name, value)
    }

    function pick(name, value) {
        if (titles[name] !== undefined && value === "")
            open = name
        else
            choose(name, value)
    }

    function showWidth() {
        if (!slider.down)
            slider.value = columnWidth
    }

    function numberName(code) {
        var known = sets.number.filter(function(choice) { return choice.value === code })
        //% "Custom"
        return known.length > 0 ? known[0].text : qsTrId("office-sheet-number-custom")
    }

    width: parent ? parent.width : 0
    height: fullHeight
    onColumnWidthChanged: showWidth()
    onOpenChanged: showWidth()

    Label {
        objectName: "title"
        x: Theme.horizontalPageMargin
        width: back.x - x
        height: tools.titleHeight
        visible: height > 0
        verticalAlignment: Text.AlignVCenter
        truncationMode: TruncationMode.Fade
        color: Theme.highlightColor
        text: tools.open === "" ? tools.place : tools.titles[tools.open]
    }
    BackgroundItem {
        id: back

        objectName: "back"
        anchors.right: parent.right
        width: visible ? backText.implicitWidth + 2 * Theme.horizontalPageMargin : 0
        height: tools.titleHeight
        visible: tools.open !== ""
        onClicked: tools.reset()

        Label {
            id: backText

            anchors.centerIn: parent
            //% "Back"
            text: qsTrId("office-sheet-back")
        }
    }

    Row {
        id: actionRow

        y: tools.titleHeight
        x: Theme.paddingMedium
        visible: tools.open === ""

        Repeater {
            model: tools.actions.filter(function(action) { return !tools.fixed || action.name === "copy" })

            SignButton {
                objectName: modelData.name
                width: (tools.width - 2 * actionRow.x) / tools.actions.length
                enabled: modelData.name === "paste" ? tools.pasting
                                                    : tools.filled || modelData.name !== "copy" && modelData.name !== "cut"
                name: modelData.text
                sign: "../icons/" + modelData.sign + ".svg"
                onClicked: tools.pick(modelData.name, "")
            }
        }
    }
    Item {
        id: openers

        y: actionRow.y + actionRow.height
        width: parent.width
        height: Math.max(Theme.itemSizeSmall, numberTexts.height)
        visible: tools.open === "" && !tools.fixed

        BackgroundItem {
            id: numberOpener

            objectName: "open-number"
            width: parent.width * 0.42
            height: parent.height
            onClicked: tools.pick("number", "")

            Column {
                id: numberTexts

                x: Theme.horizontalPageMargin
                width: parent.width - x - Theme.paddingSmall
                anchors.verticalCenter: parent.verticalCenter

                Label {
                    width: parent.width
                    font.pixelSize: Theme.fontSizeExtraSmall
                    truncationMode: TruncationMode.Fade
                    color: numberOpener.highlighted ? Theme.highlightColor : Theme.secondaryColor
                    text: tools.titles.number
                }
                Label {
                    objectName: "look"
                    width: parent.width
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: Theme.fontSizeExtraSmall
                    truncationMode: TruncationMode.Fade
                    color: Theme.highlightColor
                    text: tools.numberName(tools.number)
                }
            }
        }
        BackgroundItem {
            objectName: "open-border"
            anchors.left: numberOpener.right
            width: moreOpener.x - x
            height: parent.height
            onClicked: tools.pick("border", "")

            Label {
                x: Theme.paddingSmall
                width: parent.width - 2 * x
                anchors.verticalCenter: parent.verticalCenter
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: Theme.fontSizeExtraSmall
                truncationMode: TruncationMode.Fade
                color: parent.highlighted ? Theme.highlightColor : Theme.primaryColor
                text: tools.titles.border
            }
        }
        BackgroundItem {
            id: moreOpener

            objectName: "open-more"
            anchors.right: parent.right
            width: moreText.implicitWidth + Theme.paddingLarge + Theme.horizontalPageMargin
            height: parent.height
            onClicked: tools.more()

            Label {
                id: moreText

                x: Theme.paddingLarge
                anchors.verticalCenter: parent.verticalCenter
                color: parent.highlighted ? Theme.highlightColor : Theme.primaryColor
                //% "More"
                text: qsTrId("office-sheet-more")
            }
        }
    }

    Row {
        id: swatchRow

        y: tools.titleHeight
        x: Theme.paddingMedium
        visible: tools.open === "colour"

        Repeater {
            id: swatches

            model: ["#FFF0A6", "#FFD9B0", "#FFC9CE", "#E3D0F7", "#C7E0FA", "#BDEBE6", "#CDEBB8", "#D9D9D9"]

            BackgroundItem {
                objectName: modelData
                width: (tools.width - 2 * Theme.paddingMedium) / swatches.count
                height: Theme.itemSizeExtraSmall
                onClicked: tools.choose("colour", modelData)

                Rectangle {
                    objectName: "swatch"
                    anchors.centerIn: parent
                    width: Theme.iconSizeSmallPlus
                    height: width
                    radius: Theme.paddingSmall / 2
                    color: modelData
                    border {
                        width: Math.max(1, Theme.paddingSmall / 6)
                        color: Theme.rgba(Theme.primaryColor, Theme.opacityLow)
                    }
                }
            }
        }
    }
    Slider {
        id: slider

        objectName: "slider"
        y: tools.titleHeight
        width: parent.width
        visible: tools.open === "columnWidth"
        minimumValue: 1
        maximumValue: Math.max(60, Math.ceil(tools.columnWidth))
        stepSize: 1
        //% "Characters"
        label: qsTrId("office-sheet-width-unit")
        valueText: Math.round(sliderValue)
        onReleased: if (value !== tools.columnWidth) tools.tool("columnWidth", value)
    }
    Grid {
        x: Theme.paddingMedium
        y: tools.titleHeight + tools.setHeight
        columns: tools.columns

        Repeater {
            model: tools.choices

            BackgroundItem {
                id: choice

                objectName: modelData.name + modelData.value
                width: (tools.width - 2 * Theme.paddingMedium) / tools.columns
                height: tools.choiceHeight
                onClicked: tools.choose(modelData.name, modelData.value)

                Label {
                    x: Theme.paddingSmall
                    width: parent.width - 2 * x
                    height: parent.height
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: Theme.fontSizeTiny
                    truncationMode: TruncationMode.Fade
                    color: choice.highlighted || tools.open === "number" && modelData.value === tools.number
                           ? Theme.highlightColor : Theme.primaryColor
                    text: modelData.text
                }
            }
        }
    }
}
