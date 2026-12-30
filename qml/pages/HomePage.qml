// SPDX-License-Identifier: LGPL-2.1-or-later
import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Pickers 1.0
import Kirjo 1.0
import "../files"
import "../home"

Page {
    id: homePage

    property Item document
    property bool discarding
    readonly property bool reading: !!document && document.status === PageStatus.Active && !document.leaving
    property var waiting
    property var opening
    property var remorse
    property var sharing
    property bool passing
    property date now: new Date()
    readonly property bool settled: width !== height && isPortrait === width < height
                                      && Math.min(width, height) === (parent ? parent.width : Screen.width)
    readonly property bool selecting: Recent.selectedCount > 0
    //% "%n selected"
    readonly property string title: selecting ? qsTrId("office-home-selected", Recent.selectedCount)
                                              : qsTrId("office-app-name")

    function onceActive(work) {
        waiting = work
        workLater.restart()
    }

    function work() {
        if (status !== PageStatus.Active || saveQueue.busy || document && document.drafting)
            return
        if (document && document.unsaved && !document.drafted && !discarding) {
            ask()
            return
        }
        if (document)
            closeDocument()
        var next = waiting || opening
        if (!next)
            return
        if (waiting)
            waiting = undefined
        else
            opening = undefined
        next()
        if (opening)
            workLater.restart()
    }

    function look() {
        if (status !== PageStatus.Active)
            return
        now = new Date()
        Recent.check()
    }

    function open(path, fileName, operation, fresh) {
        var made = Qt.createComponent(Qt.resolvedUrl("DocumentPage.qml"))
        document = made.createObject(homePage, { path: path, fileName: fileName, fresh: fresh === true })
        document.copied.connect(openCopy)
        pageStack.push(document, {}, operation)
    }

    function openCopy(path) {
        passing = true
        openOnceActive(path, path.split("/").pop())
        if (document.unsaved)
            discard(PageStackAction.Immediate)
        else
            pageStack.pop(homePage, PageStackAction.Immediate)
    }

    function askForNew() {
        var dialog = pageStack.push(Qt.resolvedUrl("NewFileDialog.qml"))
        dialog.chosen.connect(function(path) {
            homePage.passing = true
            Files.create(path, Qt.locale().name)
        })
    }

    function openNew(path, problem) {
        if (problem) {
            passing = false
            Notices.show(newProblem(problem), Notice.Long)
        } else {
            openOnceActive(path, path.split("/").pop(), PageStackAction.Animated, true)
        }
    }

    function newProblem(problem) {
        switch (problem) {
        case "read-only":
            //% "Couldn't create the file: this folder can't be changed"
            return qsTrId("office-new-read-only")
        case "full":
            //% "Couldn't create the file: no space left"
            return qsTrId("office-new-full")
        case "taken":
            //% "Couldn't create the file: this name already exists"
            return qsTrId("office-new-taken")
        case "name":
            //% "Couldn't create the file: this name can't be used in that folder"
            return qsTrId("office-new-name")
        default:
            //% "Couldn't create the file"
            return qsTrId("office-new-failed")
        }
    }

    function closeDocument() {
        var closed = document
        document = null
        if (discarding)
            discardDrafts([closed.path])
        discarding = false
        closed.destroy()
    }

    function ask() {
        var question = pageStack.push([document, {
            page: Qt.resolvedUrl("QuestionDialog.qml"),
            properties: {
                //% "Save changes?"
                title: qsTrId("office-leave-title"),
                //% "%1 has changes that are not saved yet."
                text: qsTrId("office-leave-text").arg(document.fileName),
                //% "Save"
                acceptText: qsTrId("office-leave-save"),
                cancelText: qsTrId("office-replace-cancel"),
                //% "Discard changes"
                otherText: qsTrId("office-leave-discard")
            }
        }])
        question.accepted.connect(document.saveAndLeave)
        question.otherChosen.connect(function() { discard() })
    }

    function discard(how) {
        discarding = !!pageStack.pop(homePage, how)
    }

    function openOnceActive(path, fileName, operation, fresh) {
        opening = function() { homePage.open(path, fileName, operation, fresh) }
        workLater.restart()
    }

    function choose(path, fileName) {
        if (selecting)
            Recent.toggle(path)
        else
            openOnceActive(path, fileName)
    }

    function pick() {
        pageStack.push(picker)
    }

    function lay() {
        dragSelect.end()
        layout.row = layout.item ? layout.item.view.row : -1
        layout.sourceComponent = isPortrait ? upright : turned
    }

    function afterRemorse(text, work) {
        if (remorse && remorse.active)
            remorse.trigger()
        remorse = Remorse.popupAction(homePage, text, work)
    }

    function clear() {
        //% "Cleared the list"
        afterRemorse(qsTrId("office-home-cleared"), function() { homePage.report(Recent.clear()) })
    }

    function report(done) {
        if (!done)
            notSaved.show()
    }

    function confirm(words, work) {
        words.cancelText = qsTrId("office-replace-cancel")
        var url = Qt.resolvedUrl("QuestionDialog.qml")
        var question = status === PageStatus.Active ? pageStack.push(url, words) : pageStack.replace(url, words)
        question.accepted.connect(function() { homePage.onceActive(work) })
    }

    function share() {
        if (Recent.selectedUnsaved === 0) {
            shareSaved()
            return
        }
        confirm({
            //% "Share without the latest changes?"
            title: qsTrId("office-share-title"),
            //% "%n of the selected files have changes that are not saved yet. What you share are the files as you last saved them."
            text: qsTrId("office-share-text", Recent.selectedUnsaved),
            acceptText: qsTrId("office-select-share")
        }, shareSaved)
    }

    function shareSaved() {
        sharing = Recent.selectedPaths()
        Recent.check()
    }

    function shareChecked() {
        var asked = sharing
        var paths = Recent.selectedPaths()
        sharing = undefined
        if (!asked || asked.join("\0") !== paths.join("\0") || !Recent.shareable || status !== PageStatus.Active)
            return
        Recent.unselect()
        shareAction.share(paths)
    }

    function showMore() {
        var paths = Recent.selectedPaths()
        var page = pageStack.push(Qt.resolvedUrl("SelectionPage.qml"), { title: title, unsaved: Recent.selectedUnsaved > 0 })
        page.removal.connect(function() { homePage.remove(paths) })
        page.saving.connect(function() { homePage.save(paths) })
        page.discarding.connect(function() { homePage.discardAll(paths) })
    }

    function save(paths) {
        Recent.unselect()
        onceActive(function() { saveQueue.start(paths) })
    }

    function discardAll(paths) {
        confirm({
            //% "Discard changes?"
            title: qsTrId("office-discard-title"),
            //% "The unsaved changes in %n files will be gone for good. The files stay as you last saved them."
            text: qsTrId("office-discard-text", paths.length),
            //% "Discard"
            acceptText: qsTrId("office-discard-accept")
        }, function() {
            Recent.unselect()
            homePage.discardDrafts(paths)
        })
    }

    function discardDrafts(paths) {
        if (!Recent.discard(paths))
            //% "Couldn't discard the changes. Is the phone's storage full?"
            Notices.show(qsTrId("office-home-not-discarded"), Notice.Long)
    }

    function remove(paths) {
        Recent.unselect()
        onceActive(function() {
            //% "Removed %n files from the list"
            var text = qsTrId("office-recent-forgotten", paths.length)
            afterRemorse(text, function() { homePage.report(Recent.forget(paths)) })
        })
    }

    allowedOrientations: Orientation.All
    onSettledChanged: if (settled) lay()
    onReadingChanged: {
        if (reading) {
            waiting = undefined
            opening = undefined
        }
    }
    Component.onCompleted: lay()
    onStatusChanged: {
        if (status === PageStatus.Inactive)
            passing = false
        workLater.restart()
        look()
    }

    Connections {
        target: Qt.application
        onActiveChanged: {
            if (Qt.application.active)
                homePage.look()
        }
    }

    Connections {
        target: Recent
        onChecked: homePage.shareChecked()
    }

    Connections {
        target: Files
        onCreated: homePage.openNew(path, problem)
    }

    Connections {
        target: homePage.document
        onDraftingChanged: workLater.restart()
    }

    SaveQueue {
        id: saveQueue

        objectName: "saveQueue"
        onDone: {
            homePage.look()
            workLater.restart()
            if (failed > 0)
                //% "%n files are not saved. Open them and save there to see why."
                Notices.show(qsTrId("office-home-save-failed", failed), Notice.Long)
        }
    }
    PageBusyIndicator {
        running: saveQueue.busy || homePage.passing
                 || !!(homePage.waiting || homePage.opening) && !!homePage.document && homePage.document.drafting
    }

    Notice {
        id: notSaved

        //% "Couldn't change the list"
        text: qsTrId("office-home-not-saved")
        duration: Notice.Long
    }

    Timer {
        id: workLater

        interval: 0
        onTriggered: homePage.work()
    }

    ShareFiles {
        id: shareAction

        objectName: "sharing"
    }

    Component {
        id: picker

        FilePickerPage {
            nameFilters: App.fileFilters
            onSelectedContentPropertiesChanged: {
                var file = selectedContentProperties
                homePage.openOnceActive(file.filePath, file.fileName)
            }
        }
    }

    Component {
        id: upright

        Item {
            readonly property alias view: grid

            function show(row) {
                grid.show(row)
                menu.createObject(grid.contentItem)
            }

            FileGrid {
                id: grid

                x: -gap
                width: homePage.width + 2 * gap
                height: homePage.height
                latest: headerItem ? headerItem.latest : null
                unsaved: headerItem ? headerItem.unsaved : null
                drag: dragSelect
                now: homePage.now
                room: panel.visibleSize
                onChosen: homePage.choose(path, fileName)
                header: Item {
                    property alias latest: latestFile
                    property alias unsaved: unsavedFiles

                    width: grid.width
                    height: head.height

                    Column {
                        id: head

                        x: grid.gap
                        width: homePage.width

                        PageHeader {
                            objectName: "title"
                            page: homePage
                            title: homePage.title
                        }
                        LatestFile {
                            id: latestFile

                            width: parent.width
                            height: implicitHeight
                            drag: dragSelect
                            now: homePage.now
                            onChosen: homePage.choose(path, fileName)
                        }
                        UnsavedFiles {
                            id: unsavedFiles

                            x: -grid.gap
                            width: grid.width
                            headingX: grid.gap
                            headingWidth: homePage.width
                            cells: grid
                            drag: dragSelect
                            now: homePage.now
                            onChosen: homePage.choose(path, fileName)
                        }
                        SectionHeader {
                            objectName: "section"
                            visible: grid.count > 0
                            //% "Recent"
                            text: qsTrId("office-home-recent")
                        }
                    }
                }

                EmptyHint { }
            }
        }
    }

    Component {
        id: menu

        HomeMenu {
            owner: homePage
        }
    }

    Component {
        id: turned

        SilicaFlickable {
            readonly property alias view: grid

            function show(row) {
                grid.show(row)
            }

            anchors {
                fill: parent
                bottomMargin: panel.visibleSize
            }
            contentHeight: height

            HomeMenu {
                owner: homePage
            }
            PageHeader {
                id: header

                objectName: "title"
                page: homePage
                title: homePage.title
            }
            LatestFile {
                id: latestFile

                anchors.top: header.bottom
                width: Math.floor(parent.width / 2)
                height: parent.height - header.height
                drag: dragSelect
                now: homePage.now
                onChosen: homePage.choose(path, fileName)
            }
            FileGrid {
                id: grid

                anchors.top: header.bottom
                x: latestFile.width
                width: parent.width - x + gap
                height: latestFile.height
                clip: true
                latest: latestFile
                unsaved: headerItem ? headerItem.unsaved : null
                drag: dragSelect
                now: homePage.now
                onChosen: homePage.choose(path, fileName)
                header: Column {
                    property alias unsaved: unsavedFiles

                    width: grid.width - grid.gap

                    UnsavedFiles {
                        id: unsavedFiles

                        width: parent.width
                        cells: grid
                        drag: dragSelect
                        now: homePage.now
                        onChosen: homePage.choose(path, fileName)
                    }
                    SectionHeader {
                        objectName: "section"
                        visible: grid.count > 0
                        text: qsTrId("office-home-recent")
                    }
                }
            }
            EmptyHint { }
        }
    }

    Loader {
        id: layout

        objectName: "layout"
        property int row
        readonly property Item view: item ? item.view : null

        anchors.fill: parent
        visible: !homePage.passing
        enabled: !saveQueue.busy
        onLoaded: item.show(row)
    }

    DragSelect {
        id: dragSelect

        objectName: "drag"
        view: layout.view
        bottomInset: homePage.isPortrait ? panel.visibleSize : 0
    }

    SelectionPanel {
        id: panel

        objectName: "panel"
        onShare: homePage.share()
        onMore: homePage.showMore()
    }
}
