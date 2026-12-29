// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import OfficeRs 1.0
import "../../qml/document"
import "../../qml/pages"
import "find.js" as Find

Item {
    id: root

    property bool reachedEnd

    AboutPage { id: about }
    DocumentPage { id: document }
    LossPage { id: losses }
    Saving { id: saving }

    Component.onCompleted: {
        Find.same(Find.named(about, "appVersion").text, "office-rs " + App.version, "version line")
        var expected = {
            "unknown": "This is not a document office-rs knows",
            "unreadable": "This file can't be read",
            "too-large": "This file is too large for this phone",
            "locked": "Documents with a password can't be opened yet",
            "memory": "This document needs more memory than this phone has",
            "damaged": "This document can't be opened"
        }
        for (var name in expected)
            Find.same(document.problem(name), expected[name], "text for " + name)
        Find.same(document.hint("locked"), "", "hint for a locked document")
        Find.same(document.hint("memory"), "Close office-rs before you open another document", "hint for memory")
        var kinds = ["text", "cells", "pictures", "drawings", "charts", "diagrams", "embedded", "macros", "controls",
            "media", "comments", "tracked-changes", "notes", "fields", "equations", "content-controls", "links",
            "bookmarks", "animations", "transitions", "format-rules", "validations", "names", "pivot-tables",
            "signatures", "properties"]
        var told = {}
        kinds.forEach(function(kind) {
            var words = losses.words(kind, 2)
            Find.same(words.indexOf("2 "), 0, "number of lost " + kind)
            Find.same(told[words], undefined, "same words for another kind as for " + kind)
            told[words] = kind
        })
        Find.same(losses.words("pictures", 1), "1 picture", "one lost picture")
        Find.same(losses.words("formatting", 1), "Some formatting", "lost formatting")
        Find.same(losses.words("unknown", 1), "Parts office-rs can't read", "loss of unknown kind")
        Find.same(saving.words("read-only"), "Not saved: this file or its folder can't be changed", "read-only file")
        Find.same(saving.words("full"), "Not saved: no space left", "full storage")
        Find.same(saving.words("unwritable"), "Not saved: the file can't be written", "file that can't be written")
        Find.same(saving.words("refused"), "Not saved: something went wrong", "refused save")
        reachedEnd = true
    }
}
