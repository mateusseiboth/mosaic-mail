import QtQuick
import Mosaic.Controls

// Uma conversa: o assunto e as mensagens dela, a mais nova primeiro.
Page {
    id: page

    property var mail
    property var uids: []
    property string subject

    readonly property var rows: {
        if (!mail) return []
        mail.allJson
        return JSON.parse(mail.conversationJson(JSON.stringify(uids)))
    }

    function openRow(row) {
        page.stack.push(Qt.resolvedUrl("ReadPage.qml"), { mail: page.mail, uid: row.uid })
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
        anchors { top: title.bottom; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        text: page.subject
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
        color: Theme.foreground
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontExtraLarge
        font.weight: Font.Light
    }

    ListView {
        anchors { top: header.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: Theme.pageMargin
        anchors.rightMargin: Theme.pageMargin
        clip: true
        spacing: 6
        model: page.rows
        delegate: MessageRow {
            required property var modelData
            width: ListView.view.width
            info: modelData
            onClicked: page.openRow(modelData)
        }
    }
}
