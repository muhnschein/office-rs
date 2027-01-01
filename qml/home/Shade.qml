// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

OpacityRampEffect {
    property Item sheet

    anchors.fill: sheet
    sourceItem: sheet
    direction: OpacityRamp.TopToBottom
    offset: 0.2
    slope: 1 / 0.8
}
