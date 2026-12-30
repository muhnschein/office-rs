// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

Rectangle {
    property string fill

    visible: fill.length > 0
    width: Theme.iconSizeSmall
    height: width
    color: visible ? fill : "transparent"
    border {
        width: Math.max(1, Theme.paddingSmall / 6)
        color: Theme.highlightColor
    }
}
