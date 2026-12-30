// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

BackgroundItem {
    id: button

    property alias sign: picture.source
    property string name

    height: Theme.itemSizeSmall
    Accessible.role: Accessible.Button
    Accessible.name: name

    Sign {
        id: picture

        anchors.centerIn: parent
        opacity: button.enabled ? 1 : Theme.opacityLow
        highlighted: button.highlighted
    }
}
