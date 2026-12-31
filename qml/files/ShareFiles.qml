// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Share 1.0

ShareAction {
    function urlOf(path) {
        return "file://" + path.split("/").map(encodeURIComponent).join("/")
    }

    function share(paths) {
        resources = paths.map(urlOf)
        trigger()
    }

    mimeType: "application/*"
}
