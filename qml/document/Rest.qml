// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6

QtObject {
    property bool live
    readonly property var kept: ({})

    function last(name, read) {
        if (live)
            kept[name] = read()
        return kept[name] || 0
    }
}
