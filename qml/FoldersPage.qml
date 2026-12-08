import QtQuick
import Mosaic.Controls

// "pastas": as pastas da conta, com as não lidas na cor de destaque.
// Tocar abre a pasta na caixa.
Page {
    id: page

    property var mail

    readonly property var folders: mail ? JSON.parse(mail.foldersJson) : []

    function open(name) {
        page.mail.selectFolder(name)
        page.stack.pop()
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: page.mail ? page.mail.accountTitle : ""
        textStyle: "title"
        elide: Text.ElideRight
        wrapMode: Text.NoWrap
    }
    Text {
        id: header
        x: Theme.pageMargin - 2
        anchors.top: title.bottom
        anchors.topMargin: -6
        text: "pastas"
        color: Theme.foreground
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontPivotHeader
        font.weight: Font.Light
    }

    ListView {
        anchors { top: header.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: Theme.pageMargin
        anchors.rightMargin: Theme.pageMargin
        clip: true
        model: page.folders
        delegate: Tilt {
            id: folderRow
            required property var modelData
            readonly property bool current: page.mail && page.mail.folder === modelData.name
            width: ListView.view.width
            height: 58
            onClicked: page.open(modelData.name)
            Text {
                anchors { left: parent.left; right: count.left; rightMargin: Theme.margin; verticalCenter: parent.verticalCenter }
                text: folderRow.modelData.title
                elide: Text.ElideRight
                color: folderRow.current ? Theme.accent : Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontLarge
                font.weight: Font.Light
            }
            Text {
                id: count
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                text: folderRow.modelData.unread > 0 ? folderRow.modelData.unread : ""
                color: Theme.accent
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontMediumLarge
            }
        }
    }

    Label {
        visible: page.folders.length === 0
        x: Theme.pageMargin
        y: header.y + header.height + Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: "As pastas aparecem depois da primeira sincronização."
        textStyle: "subtle"
    }
}
