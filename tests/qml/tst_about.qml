// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Kirjo 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    readonly property Item picture: Find.named(about, "aboutPicture")
    readonly property int pictureStatus: picture ? picture.status : Image.Null

    function checkEntries() {
        Find.same(Find.named(about, "appVersion").text, "Kirjo " + App.version, "version line")
        Find.same(/^Sailfish OS \d/.test(App.osName()), true, "system's name and version")
        var expected = {
            "sourceEntry": "Source code and licence",
            "partsEntry": "Parts made by others",
            "privacyEntry": "Privacy",
            "reportEntry": "Report a problem"
        }
        for (var name in expected)
            Find.same(Find.named(about, name).label, expected[name], name)
        Clipboard.text = ""
        Find.named(about, "reportEntry").clicked(null)
        Find.same(Clipboard.text, "Kirjo " + App.version + "\n" + App.osName(), "versions copied for a report")
    }

    function checkParts() {
        var shown = Find.named(parts, "parts").model
        Find.same(shown[0].name, "Rust standard library", "first part")
        var names = shown.map(function (part) { return part.name })
        Find.same(names.indexOf("qmetaobject") > 0, true, "Qt binding is listed")
        for (var i = 0; i < shown.length; ++i) {
            if (App.partText(parts.notices, i).length === 0 || shown[i].licence.length === 0)
                console.error("FAILED: no licence for " + shown[i].name)
        }
        part.part = shown[0]
        Find.same(Find.named(part, "text").count > 10, true, "text of the first part is shown")
    }

    onPictureStatusChanged: {
        if (pictureStatus === Image.Error)
            console.error("FAILED: kingfisher does not load")
        if (pictureStatus === Image.Ready)
            reachedEnd = true
    }

    AboutPage { id: about }
    PartsPage { id: parts }
    PartPage { id: part; notices: parts.notices; number: 0 }

    Component.onCompleted: {
        checkEntries()
        checkParts()
    }
}
