// SPDX-License-Identifier: LGPL-2.1-or-later

function midnight(date) {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate())
}

function daysAgo(then, now) {
    return Math.round((midnight(now) - midnight(then)) / 86400000)
}

function clock(date) {
    return Format.formatDate(date, Formatter.TimeValue)
}

function day(then, now) {
    var sameYear = then.getFullYear() === now.getFullYear()
    return Format.formatDate(then, sameYear ? Formatter.DateMediumWithoutYear : Formatter.DateMedium)
}

function shortTime(seen, now) {
    var then = new Date(seen * 1000)
    switch (daysAgo(then, now)) {
    case 0:
        return clock(then)
    case 1:
        //% "Yesterday"
        return qsTrId("office-recent-short-yesterday")
    default:
        return day(then, now)
    }
}

function longTime(seen, now) {
    var then = new Date(seen * 1000)
    switch (daysAgo(then, now)) {
    case 0:
        //% "today %1"
        return qsTrId("office-recent-today").arg(clock(then))
    case 1:
        //% "yesterday"
        return qsTrId("office-recent-yesterday")
    default:
        return day(then, now)
    }
}

function fill(text, first, second) {
    var parts = { "%1": first, "%2": second }
    return text.replace(/%[12]/g, function(part) { return parts[part] })
}

function isMissing(file) {
    return file.presence === "gone" || file.presence === "card-out"
}

function presence(file) {
    return file.presence === "changed" && file.unsaved ? "here" : file.presence
}

function folders(path) {
    var names = path.split("/").slice(1, -1)
    if (path.indexOf(StandardPaths.home + "/") === 0)
        return names.slice(StandardPaths.home.split("/").length - 1)
    if (path.indexOf("/run/media/") === 0)
        //% "Memory card"
        return [qsTrId("office-recent-card")].concat(names.slice(4))
    return names
}

function folder(path) {
    return folders(path).join(" \u203a ")
}

function shortLine(file, now) {
    switch (presence(file)) {
    case "gone":
        //% "File not found"
        return qsTrId("office-recent-gone")
    case "card-out":
        //% "Card not inserted"
        return qsTrId("office-recent-short-card-out")
    case "changed":
        //% "Changed"
        return qsTrId("office-recent-short-changed")
    default:
        return folders(file.path).pop() || shortTime(file.seen, now)
    }
}

function longLine(file, now, place) {
    if (file.presence === "gone")
        return qsTrId("office-recent-gone")
    if (file.presence === "card-out")
        //% "Memory card not inserted"
        return qsTrId("office-recent-card-out")
    if (presence(file) === "changed")
        //% "Changed since you opened it"
        return qsTrId("office-recent-changed")
    var time = longTime(file.seen, now)
    if (file.kind === "slides")
        //% "Continue at slide %1, %2"
        return fill(qsTrId("office-recent-slide"), file.page + 1, time)
    if (file.kind === "sheet" && file.place)
        //% "Continue at sheet “%1”, %2"
        return fill(qsTrId("office-recent-sheet"), place, time)
    if (file.place)
        //% "Continue at “%1”, %2"
        return fill(qsTrId("office-recent-heading"), place, time)
    //% "Continue reading, %1"
    return fill(qsTrId("office-recent-text"), time)
}
