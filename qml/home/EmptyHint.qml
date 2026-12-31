// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0

ViewPlaceholder {
    objectName: "empty"
    enabled: Recent.count === 0
    //% "No files opened yet"
    text: qsTrId("office-home-empty")
    //% "Pull down to open or create one"
    hintText: qsTrId("office-home-empty-hint")
}
