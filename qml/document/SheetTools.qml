// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Item {
    id: tools

    property string first
    property string last
    property string number: "General"
    property bool filled
    property bool pasting
    property string held
    property string open
    //% "%1 to %2"
    readonly property string place: last === "" || last === first ? first : qsTrId("office-sheet-place").arg(first).arg(last)
    readonly property bool wide: width > Screen.width
    readonly property int columns: ({ number: wide ? 4 : 2, colour: 1, border: 3, more: wide ? 4 : 2 })[open] || 1
    readonly property var choices: sets[open] || []
    readonly property real titleHeight: Theme.itemSizeExtraSmall
    readonly property real choiceHeight: Theme.itemSizeExtraSmall
    readonly property real swatchHeight: open === "colour" ? Theme.itemSizeExtraSmall : 0
    readonly property real fullHeight: titleHeight + (open === ""
                                                      ? Theme.itemSizeMedium + Theme.itemSizeSmall
                                                      : swatchHeight + Math.ceil(choices.length / columns) * choiceHeight)
    readonly property var actions: [
        //% "Copy"
        { name: "copy", text: qsTrId("office-document-copy"), icon: "",
          bright: "M13.5 11.5H22.5A1 1 0 0 1 23.5 12.5V23.5A1 1 0 0 1 22.5 24.5H13.5A1 1 0 0 1 12.5 23.5V12.5A1 1 0 0 1 13.5 11.5Z",
          dim: "M10.5 20.5H9.5A1 1 0 0 1 8.5 19.5V8.5A1 1 0 0 1 9.5 7.5H18.5A1 1 0 0 1 19.5 8.5V9.5" },
        //% "Cut"
        { name: "cut", text: qsTrId("office-sheet-cut"), icon: "",
          bright: "M14 21.5A3 3 0 1 1 8 21.5A3 3 0 1 1 14 21.5M12.8 19.1L21.5 7.5",
          dim: "M24 21.5A3 3 0 1 1 18 21.5A3 3 0 1 1 24 21.5M19.2 19.1L10.5 7.5" },
        //% "Paste"
        { name: "paste", text: qsTrId("office-sheet-paste"), icon: "image://theme/icon-m-clipboard", bright: "", dim: "" },
        //% "Fill down"
        { name: "fillDown", text: qsTrId("office-sheet-fill-down"), icon: "",
          bright: "M8.5 7.5H23.5V12.5H8.5ZM16 15.5V24.5M12 20.5L16 24.5L20 20.5",
          dim: "" },
        //% "Clear"
        { name: "clear", text: qsTrId("office-sheet-clear"), icon: "image://theme/icon-m-delete", bright: "", dim: "" }
    ]
    readonly property var titles: ({
        //% "Number"
        number: qsTrId("office-sheet-number"),
        //% "Colour"
        colour: qsTrId("office-sheet-colour"),
        //% "Border"
        border: qsTrId("office-sheet-border"),
        //% "More"
        more: qsTrId("office-sheet-more")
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
        ],
        more: [
            //% "Insert rows"
            { name: "insertRows", value: "", text: qsTrId("office-sheet-insert-rows") },
            //% "Insert columns"
            { name: "insertColumns", value: "", text: qsTrId("office-sheet-insert-columns") },
            //% "Delete rows"
            { name: "deleteRows", value: "", text: qsTrId("office-sheet-delete-rows") },
            //% "Delete columns"
            { name: "deleteColumns", value: "", text: qsTrId("office-sheet-delete-columns") },
            //% "Sort A to Z"
            { name: "sortUp", value: held, text: qsTrId("office-sheet-sort-up") },
            //% "Sort Z to A"
            { name: "sortDown", value: held, text: qsTrId("office-sheet-sort-down") },
            //% "Bold"
            { name: "bold", value: "", text: qsTrId("office-sheet-bold") }
        ]
    })

    signal tool(string name, string value)

    function reset() {
        open = ""
    }

    function choose(name, value) {
        reset()
        tool(name, value)
    }

    function numberName(code) {
        var known = sets.number.filter(function(choice) { return choice.value === code })
        //% "Custom"
        return known.length > 0 ? known[0].text : qsTrId("office-sheet-number-custom")
    }

    width: parent ? parent.width : 0
    height: fullHeight

    Label {
        objectName: "title"
        x: Theme.horizontalPageMargin
        width: back.x - x
        height: tools.titleHeight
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

    TextMetrics {
        id: actionTexts

        font.pixelSize: Theme.fontSizeExtraSmall
        font.family: Theme.fontFamily
        text: tools.actions.map(function(action) { return action.text }).join("")
    }
    Row {
        id: actionRow

        y: tools.titleHeight
        visible: tools.open === ""

        Repeater {
            model: tools.actions

            BackgroundItem {
                id: action

                objectName: modelData.name
                width: actionText.advanceWidth * Math.min(1, tools.width / actionTexts.advanceWidth)
                       + Math.max(0, tools.width - actionTexts.advanceWidth) / tools.actions.length
                height: Theme.itemSizeMedium
                enabled: modelData.name === "paste" ? tools.pasting
                                                    : tools.filled || modelData.name !== "copy" && modelData.name !== "cut"
                opacity: enabled ? 1 : Theme.opacityLow
                onClicked: tools.choose(modelData.name, "")

                TextMetrics {
                    id: actionText

                    font: actionTexts.font
                    text: modelData.text
                }
                Column {
                    anchors.centerIn: parent

                    Item {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: Theme.iconSizeMedium
                        height: Theme.iconSizeMedium

                        Icon {
                            objectName: "icon"
                            anchors.centerIn: parent
                            source: modelData.icon
                        }
                        Canvas {
                            property color ink: action.highlighted ? Theme.highlightColor : Theme.primaryColor

                            function draw(context, path, opacity) {
                                context.globalAlpha = opacity
                                context.path = path
                                context.stroke()
                            }

                            anchors.fill: parent
                            visible: modelData.icon === ""
                            onInkChanged: requestPaint()
                            onPaint: {
                                var context = getContext("2d")
                                context.reset()
                                context.scale(width / 32, height / 32)
                                context.strokeStyle = ink
                                context.lineCap = "round"
                                context.lineJoin = "round"
                                draw(context, modelData.dim, 0.6)
                                draw(context, modelData.bright, 1)
                            }
                        }
                    }
                    Label {
                        width: action.width - Theme.paddingSmall
                        horizontalAlignment: Text.AlignHCenter
                        font.pixelSize: Theme.fontSizeExtraSmall
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Theme.fontSizeTiny
                        truncationMode: TruncationMode.Fade
                        text: modelData.text
                    }
                }
            }
        }
    }
    Row {
        y: tools.titleHeight + actionRow.height
        visible: tools.open === ""

        Repeater {
            model: ["number", "colour", "border", "more"]

            BackgroundItem {
                id: opener

                objectName: "open-" + modelData
                width: tools.width * (modelData === "number" ? 0.34 : 0.22)
                height: Theme.itemSizeSmall
                onClicked: tools.open = modelData

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    x: modelData === "number" ? Theme.horizontalPageMargin : Theme.paddingSmall
                    width: parent.width - x - Theme.paddingSmall

                    Label {
                        width: parent.width
                        height: modelData === "number" ? implicitHeight : opener.height
                        horizontalAlignment: modelData === "number" ? Text.AlignLeft : Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        font.pixelSize: modelData === "number" ? Theme.fontSizeExtraSmall : Theme.fontSizeSmall
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Theme.fontSizeTiny
                        truncationMode: TruncationMode.Fade
                        color: opener.highlighted ? Theme.highlightColor
                                                  : modelData === "number" ? Theme.secondaryColor : Theme.primaryColor
                        text: tools.titles[modelData]
                    }
                    Label {
                        objectName: "look"
                        width: parent.width
                        visible: modelData === "number"
                        font.pixelSize: Theme.fontSizeSmall
                        fontSizeMode: Text.HorizontalFit
                        minimumPixelSize: Theme.fontSizeTiny
                        truncationMode: TruncationMode.Fade
                        color: Theme.highlightColor
                        text: tools.numberName(tools.number)
                    }
                }
            }
        }
    }

    Row {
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
    Grid {
        x: Theme.paddingMedium
        y: tools.titleHeight + tools.swatchHeight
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
