import QtQuick 2.6
import Sailfish.Silica 1.0

ApplicationWindow {
    id: app
    allowedOrientations: Orientation.All
    cover: Component { CoverBackground { CoverPlaceholder { text: "Office spike" } } }
    initialPage: Component {
        Page {
            allowedOrientations: Orientation.All
            property var tour: startWith.length > 0 ? startWith.split(",") : []
            property int visited: 0
            Timer {
                interval: 1500
                running: tour.length > visited && status === PageStatus.Active
                onTriggered: {
                    pageStack.push(Qt.resolvedUrl("Document.qml"), { file: tour[visited], touring: true })
                    visited += 1
                }
            }
            SilicaListView {
                anchors.fill: parent
                header: PageHeader { title: "Office spike" }
                model: ["report-short.docx", "report-long.docx", "crossings.xlsx", "crossings-50k.xlsx", "slides.pptx", "refactor.pptx"]
                delegate: ListItem {
                    Label { x: Theme.horizontalPageMargin; anchors.verticalCenter: parent.verticalCenter; text: modelData }
                    onClicked: pageStack.push(Qt.resolvedUrl("Document.qml"), { file: modelData })
                }
                VerticalScrollDecorator {}
            }
        }
    }
}
