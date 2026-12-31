// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

TextField {
    id: field

    property bool offered

    function offer() {
        _editor.persistentSelection = true
        selectAll()
        offered = selectedText.length > 0
    }

    cursorColor: offered ? "transparent" : Theme.primaryColor
    onSelectedTextChanged: {
        if (selectedText.length < text.length)
            offered = false
    }
}
