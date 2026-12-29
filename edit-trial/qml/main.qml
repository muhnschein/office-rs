// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0

ApplicationWindow {
    allowedOrientations: Orientation.Portrait
    cover: Component { CoverBackground { CoverPlaceholder { text: "Editing trial" } } }
    initialPage: Component { StartPage {} }
}
