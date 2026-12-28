// SPDX-License-Identifier: LGPL-2.1-or-later
.pragma library

function named(item, name) {
    for (var i = 0; i < item.children.length; ++i) {
        var child = item.children[i]
        var found = child.objectName === name ? child : named(child, name)
        if (found)
            return found
    }
    return null
}

function same(found, wanted, what) {
    if (found !== wanted)
        console.error("FAILED: " + what + ": \"" + found + "\", not \"" + wanted + "\"")
}
