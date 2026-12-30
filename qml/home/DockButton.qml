// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: button

    property string sign
    property string description
    property bool key

    height: Theme.itemSizeLarge
    Accessible.role: Accessible.Button
    Accessible.name: description

    Rectangle {
        visible: button.key
        anchors.fill: parent
        color: Theme.rgba(Theme.highlightBackgroundColor, Theme.highlightBackgroundOpacity)
    }
    Sign {
        anchors.centerIn: parent
        name: button.sign
        highlighted: button.highlighted || button.key
    }
}
