// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Dialog {
    id: question

    property var link: ({})
    readonly property bool mail: link.kind === "mail"
    readonly property bool opens: mail || link.kind === "web"
    readonly property color away: Theme.presenceColor(Theme.PresenceAway)
    readonly property color oddColor: Theme.colorScheme === Theme.DarkOnLight ? Qt.darker(away, 1.7) : away

    function asked() {
        if (!opens)
            //% "Alcedo can't open this link"
            return qsTrId("office-link-refused")
        if (mail)
            //% "Do you want to write to this address?"
            return qsTrId("office-link-ask-mail")
        //% "Do you want to open this link?"
        return qsTrId("office-link-ask-web")
    }

    function target() {
        if (mail)
            return link.to
        return opens ? link.host : ""
    }

    function details() {
        if (!mail)
            return link.address || ""
        var lines = []
        if (link.cc)
            //% "Cc: %1"
            lines.push(qsTrId("office-link-cc").arg(link.cc))
        if (link.bcc)
            //% "Bcc: %1"
            lines.push(qsTrId("office-link-bcc").arg(link.bcc))
        if (link.subject)
            //% "Subject: %1"
            lines.push(qsTrId("office-link-subject").arg(link.subject))
        return lines.join("\n")
    }

    function warning() {
        if (opens && link.named)
            //% "The words in the text name another address: %1"
            return qsTrId("office-link-other-words").arg(link.named)
        if (link.kind === "hidden" && link.seems)
            //% "It only looks like %1. The real site comes after the @: %2"
            return filled(qsTrId("office-link-hidden"), [link.seems, link.host])
        if (link.kind === "hidden")
            //% "The real site comes after the @: %1"
            return qsTrId("office-link-hidden-plain").arg(link.host)
        return ""
    }

    function copied() {
        return (mail ? link.to : link.address) || ""
    }

    function filled(text, parts) {
        return text.replace(/%(\d)/g, function(all, number) { return parts[number - 1] })
    }

    allowedOrientations: Orientation.All
    canAccept: opens
    onAccepted: Qt.openUrlExternally(link.address)

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column

            width: parent.width
            spacing: Theme.paddingLarge
            bottomPadding: Theme.paddingLarge

            DialogHeader {
                objectName: "linkHeader"
                dialog: question
                acceptText: question.mail
                            //% "Write"
                            ? qsTrId("office-link-write")
                            //% "Open"
                            : qsTrId("office-link-open")
                cancelText: qsTrId("office-replace-cancel")
            }
            Label {
                objectName: "linkQuestion"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                text: question.asked()
            }
            Label {
                objectName: "linkTarget"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                visible: text.length > 0
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                textFormat: Text.PlainText
                font.pixelSize: Theme.fontSizeLarge
                text: question.target()
            }
            Label {
                objectName: "linkDetails"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                visible: text.length > 0
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                textFormat: Text.PlainText
                color: question.opens ? Theme.secondaryColor : Theme.primaryColor
                text: question.details()
            }
            Row {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                visible: caution.text.length > 0
                spacing: Theme.paddingMedium

                Icon {
                    id: sign

                    source: "image://theme/icon-s-warning"
                    color: caution.color
                }
                Label {
                    id: caution

                    objectName: "linkWarning"
                    width: parent.width - parent.spacing - sign.width
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                    textFormat: Text.PlainText
                    color: question.opens ? question.oddColor : Theme.errorColor
                    text: question.warning()
                }
            }
            Label {
                objectName: "linkKinds"
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * x
                visible: question.link.kind === "unknown"
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                //% "Alcedo only opens web and mail links."
                text: qsTrId("office-link-kinds")
            }
            Button {
                objectName: "linkCopy"
                visible: question.copied().length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                text: question.mail
                      //% "Copy address"
                      ? qsTrId("office-link-copy-address")
                      //% "Copy link"
                      : qsTrId("office-link-copy")
                onClicked: {
                    Clipboard.text = question.copied()
                    question.reject()
                }
            }
        }

        VerticalScrollDecorator { }
    }
}
