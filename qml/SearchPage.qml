import QtQuick
import Mosaic.Controls

// "localizar": procura no remetente, no assunto e no texto das mensagens
// da pasta aberta, enquanto se digita.
Page {
    id: page

    property var mail
    property var rows: []

    function find(query) {
        box.text = query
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

    TextBox {
        id: box
        anchors { top: title.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        placeholder: "localizar"
        onTextChanged: page.rows = JSON.parse(page.mail.search(text))
        Component.onCompleted: forceActiveFocus()
    }

    ListView {
        anchors { top: box.bottom; topMargin: Theme.margin * 1.5; left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: Theme.pageMargin
        anchors.rightMargin: Theme.pageMargin
        clip: true
        spacing: 6
        model: page.rows
        delegate: MessageRow {
            required property var modelData
            width: ListView.view.width
            info: modelData
            onClicked: page.stack.push(Qt.resolvedUrl("ReadPage.qml"), { mail: page.mail, uid: modelData.uid })
        }
    }

    Label {
        visible: box.text.trim().length > 0 && page.rows.length === 0
        x: Theme.pageMargin
        y: box.y + box.height + Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: "Nenhuma mensagem encontrada."
        textStyle: "subtle"
    }
}
