// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import "find.js" as Find

GuideWindow {
    steps: [
        { until: opened, check: openOddLink },
        { until: dialogShown, check: oddLinkWarns },
        { until: backOnPage, check: openHiddenLink },
        { until: dialogShown, check: hiddenLinkIsRefused },
        { until: backOnPage, check: openFileLink },
        { until: dialogShown, check: fileLinkIsRefused },
        { until: backOnPage, check: openMailLink },
        { until: dialogShown, check: mailLinkAsks }
    ]

    function openOddLink() {
        tap("odd")
    }

    function oddLinkWarns() {
        var warning = Find.named(current, "linkWarning")
        Find.same(words("linkTarget"), "larch-offers.example", "real site of an odd link")
        Find.same(words("linkWarning"), "The words in the text name another address: www.saha-virtanen.example", "warning")
        Find.same(isColor(warning.color, Theme.presenceColor(Theme.PresenceAway)), true, "colour of the warning")
        Find.same(current.canAccept, true, "an odd link can be opened")
        current.reject()
    }

    function openHiddenLink() {
        tap("hidden")
    }

    function hiddenLinkIsRefused() {
        var warning = Find.named(current, "linkWarning")
        Find.same(words("linkQuestion"), "Alcedo can't open this link", "words for a hidden site")
        Find.same(words("linkTarget"), "", "large site of a hidden link")
        Find.same(words("linkWarning"), "It only looks like www.saha-virtanen.example. The real site comes after the @: larch-offers.example", "hidden site")
        Find.same(isColor(warning.color, Theme.errorColor), true, "colour of a refusal")
        Find.same(current.canAccept, false, "a hidden link can be opened")
        current.reject()
    }

    function openFileLink() {
        tap("unknown")
    }

    function fileLinkIsRefused() {
        Find.same(words("linkDetails"), "file:///C:/Users/Jonas/prices.xlsx", "address of a file")
        Find.same(words("linkKinds"), "Alcedo only opens web and mail links.", "refusal of a file")
        Find.same(words("linkWarning"), "", "warning for a file")
        Find.same(current.canAccept, false, "a file can be opened")
        current.reject()
    }

    function openMailLink() {
        tap("mail")
    }

    function mailLinkAsks() {
        Find.same(words("linkQuestion"), "Do you want to write to this address?", "words for mail")
        Find.same(words("linkTarget"), "aino@lakeside-sailing.example", "who the mail goes to")
        Find.same(words("linkDetails"), "Cc: jonas@lakeside-sailing.example\nBcc: archive@lakeside-sailing.example\nSubject: East berths", "copies and subject of the mail")
        var link = current.link
        current.link = { kind: "mail", address: "mailto:?bcc=archive@lakeside-sailing.example", to: "", bcc: "archive@lakeside-sailing.example" }
        Find.same(words("linkTarget"), "", "open recipients of a mail with none")
        Find.same(Find.named(current, "linkCopy").visible, false, "button to copy a hidden recipient")
        current.link = link
        Clipboard.text = ""
        Find.named(current, "linkCopy").clicked(null)
        Find.same(Clipboard.text, "aino@lakeside-sailing.example", "copied address")
    }
}
