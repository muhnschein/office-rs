// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6

HandedOverFile {
    fileName: "signed.xlsx"
    stages: [openSheet, change, saveAndLeave, isAskedAboutLosses, openLetter, cancel, end]

    function saveAndLeave() {
        current.saveAndLeave()
        return true
    }

    function isAskedAboutLosses() {
        return current.lost !== undefined
    }

    function end() {
        reachedEnd = true
        return true
    }
}
