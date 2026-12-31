// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Alcedo 1.0
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd
    property var pushed: []
    readonly property var pageStack: ({
        push: function (url, properties) { root.pushed = [String(url), properties] }
    })
    readonly property Item picture: Find.named(about, "aboutPicture")
    readonly property int pictureStatus: picture ? picture.status : Image.Null

    function checkEntries() {
        Find.same(/^Sailfish OS \d/.test(App.osName()), true, "system's name and version")
        var expected = {
            "sourceEntry": "Source code",
            "partsEntry": "Third-party software",
            "privacyEntry": "Privacy",
            "reportEntry": "Report a problem"
        }
        for (var name in expected)
            Find.same(Find.named(about, name).label, expected[name], name)
        Clipboard.text = ""
        Find.named(about, "reportEntry").clicked(null)
        Find.same(Clipboard.text, "Alcedo " + App.version + "\n" + App.osName(), "versions copied for a report")
        Find.named(about, "partsEntry").clicked(null)
        checkPushed("PartsPage.qml")
    }

    function checkPushed(page) {
        var component = Qt.createComponent(pushed[0])
        Find.same(component.status, Component.Ready, "opened page loads")
        Find.same(pushed[0].split("/").pop(), page, "opened page")
    }

    function checkLayout() {
        Find.same(picture.width, about.width, "picture's width")
        var version = Find.named(about, "appVersion").mapToItem(about, 0, 0)
        Find.same(version.y > picture.y + picture.height * 0.95, true, "name is below the picture")
        Find.same(version.y < picture.y + picture.height * 1.1, true, "name is close to the picture")
    }

    function checkParts() {
        var list = Find.named(parts, "parts")
        var shown = list.model
        Find.same(shown[0].name, "Rust standard library", "first part")
        var names = shown.map(function (part) { return part.name })
        var binding = names.indexOf("qmetaobject")
        Find.same(binding > 0, true, "Qt binding is listed")
        Find.same(names.indexOf("Caladea") > 0 && names.indexOf("Carlito") > 0, true, "fonts are listed")
        for (var i = 0; i < shown.length; ++i) {
            if (App.partText(parts.notices, i).length === 0 || shown[i].licence.length === 0)
                console.error("FAILED: no licence for " + shown[i].name)
        }
        list.positionViewAtIndex(binding, ListView.Center)
        list.currentIndex = binding
        list.currentItem.clicked(null)
        checkPushed("PartPage.qml")
        checkPart(shown[binding], pushed[1])
    }

    function checkHeight() {
        var entry = Find.named(about, "partsEntry")
        var shown = entry.height
        Find.same(shown > Theme.itemSizeSmall, true, "an entry has room for two lines")
        about.visible = false
        Find.same(entry.height, shown, "height of an entry while another page is open")
        about.visible = true
    }

    function checkPart(wanted, properties) {
        var part = partPage.createObject(root, properties)
        var header = Find.named(part, "text").headerItem
        Find.same(Find.named(header, "partHeader").title, wanted.name + " " + wanted.version, "title of a part")
        Find.same(Find.named(header, "partHeader").description, wanted.licence, "licence of a part")
        Find.same(Find.named(header, "partSource").description, wanted.source, "source of a part")
        var list = Find.named(part, "text")
        list.forceLayout()
        header.height += 100
        list.forceLayout()
        Find.same(list.contentY, -header.height, "a part opens at its title when the title grows")
        var text = Find.named(part, "text").model.join("\n")
        Find.same(text.indexOf("Olivier Goffart") >= 0, true, "Qt binding's copyright line")
    }

    onPictureStatusChanged: {
        if (pictureStatus === Image.Error)
            console.error("FAILED: kingfisher does not load")
        if (pictureStatus === Image.Ready) {
            checkLayout()
            checkHeight()
            reachedEnd = true
        }
    }

    AboutPage { id: about; width: 540; height: 960 }
    PartsPage { id: parts; width: 540; height: 960 }
    Component { id: partPage; PartPage { width: 540; height: 960 } }

    Component.onCompleted: {
        checkEntries()
        checkParts()
    }
}
