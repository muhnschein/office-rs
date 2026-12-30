// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6

SignButton {
    property TextActions actions
    property string format
    readonly property bool lit: actions.look[format] === true

    objectName: format
    sign: "../icons/" + format + ".svg"
    highlighted: down || lit
    onClicked: actions.document.format(format, "")
}
