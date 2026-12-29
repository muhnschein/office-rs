// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Nemo.DBus 2.0

DBusAdaptor {
    signal activated
    signal opened(string url)

    function rcActivate(platformData) {
        activated()
    }

    function rcOpen(urls, platformData) {
        if (urls.length > 0)
            opened(urls[0])
        else
            activated()
    }

    service: "io.github.muhnschein.kirjo"
    path: "/io/github/muhnschein/kirjo"
    iface: "org.freedesktop.Application"
    xml: "<interface name=\"org.freedesktop.Application\">"
         + "<method name=\"Activate\"><arg type=\"a{sv}\" direction=\"in\"/></method>"
         + "<method name=\"Open\"><arg type=\"as\" direction=\"in\"/><arg type=\"a{sv}\" direction=\"in\"/></method>"
         + "</interface>"
}
