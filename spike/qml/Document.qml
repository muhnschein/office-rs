import QtQuick 2.6
import Sailfish.Silica 1.0

Page {
    id: page
    property string file
    property int count
    property bool touring
    allowedOrientations: Orientation.All
    Timer { interval: 50; running: true; onTriggered: page.count = engine.open(samples + "/" + page.file) }
    SequentialAnimation {
        running: page.touring && page.count > 0
        PauseAnimation { duration: 5000 }
        NumberAnimation { target: list; property: "contentY"; to: Math.min(list.originY + 4 * page.height, Math.max(list.originY, list.originY + list.contentHeight - page.height)); duration: 5000; easing.type: Easing.InOutQuad }
        PauseAnimation { duration: 4000 }
        ScriptAction { script: pageStack.pop() }
    }
    SilicaListView {
        id: list
        anchors.fill: parent
        model: page.count
        spacing: Theme.paddingMedium
        cacheBuffer: page.height
        header: PageHeader { title: page.file; description: page.count + " pages" }
        delegate: Rectangle {
            width: list.width
            height: width * engine.ratio(index)
            color: "white"
            Image {
                anchors.fill: parent
                asynchronous: true
                cache: false
                sourceSize.width: list.width
                source: "image://page/" + page.file + "/" + index
                onStatusChanged: if (status === Image.Ready) engine.painted(page.file + " " + index)
            }
        }
        VerticalScrollDecorator {}
    }
}
