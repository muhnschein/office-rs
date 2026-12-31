// SPDX-License-Identifier: LGPL-2.1-or-later
.pragma library

function named(item, name) {
    var children = item.children || []
    for (var i = 0; i < children.length; ++i) {
        var child = children[i]
        var found = child.objectName === name ? child : named(child, name)
        if (found)
            return found
    }
    return null
}

function all(item, name) {
    var found = []
    var children = item.children || []
    for (var i = 0; i < children.length; ++i)
        found = found.concat(children[i].objectName === name ? [children[i]] : [], all(children[i], name))
    return found
}

function same(found, wanted, what) {
    if (found !== wanted)
        console.error("FAILED: " + what + ": \"" + found + "\", not \"" + wanted + "\"")
}

function helper(item, name) {
    var helpers = item.resources
    for (var i = 0; i < helpers.length; ++i) {
        if (helpers[i].objectName === name)
            return helpers[i]
    }
    return null
}

function missDrafts(file) {
    file.savingChanged.connect(function() {
        if (!file.drafting && file.drafted)
            file.drafted = false
    })
}
