// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

IconTextSwitch {
    id: row

    property string sign

    automaticCheck: false
    icon {
        source: sign
        sourceSize: Qt.size(Theme.iconSizeMedium, Theme.iconSizeMedium)
        width: Theme.iconSizeMedium
        height: Theme.iconSizeMedium
    }
}
