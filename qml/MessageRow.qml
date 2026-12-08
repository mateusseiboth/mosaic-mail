import QtQuick
import Mosaic.Controls

// Uma mensagem (ou conversa) na lista: o remetente grande, na cor de
// destaque se não lida, a hora à direita, o assunto com os ícones de
// sinalizador, anexo e urgência, e a primeira linha do corpo.
Tilt {
    id: row

    property var info: ({})
    property bool selecting: false
    property bool checked: false

    readonly property bool unread: !!info.unread

    height: 100

    // Mesmo desenho da CheckBox dos controles; o toque é da linha inteira.
    Rectangle {
        id: box
        visible: row.selecting
        width: row.selecting ? 29 : 0
        height: 29
        y: 12
        color: row.pressed ? Theme.accent : "transparent"
        border.color: Theme.foreground
        border.width: 2.7
        Icon {
            anchors.centerIn: parent
            name: "checkmark"
            size: 22
            visible: row.checked
        }
    }

    Item {
        id: body
        anchors { left: box.right; leftMargin: row.selecting ? 16 : 0; right: parent.right; top: parent.top; bottom: parent.bottom }

        Text {
            id: time
            anchors.right: parent.right
            anchors.baseline: sender.baseline
            text: row.info.time || ""
            color: row.unread ? Theme.accent : Theme.subtle
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSmall
        }

        Text {
            id: sender
            anchors { left: parent.left; right: time.left; rightMargin: Theme.margin }
            y: 0
            text: (row.info.sender || "") + (row.info.count > 1 ? "  (" + row.info.count + ")" : "")
            elide: Text.ElideRight
            color: row.unread ? Theme.accent : Theme.foreground
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontLarge
            font.weight: Font.Light
        }

        Row {
            id: marks
            anchors.right: parent.right
            anchors.verticalCenter: subject.verticalCenter
            spacing: 6
            Icon { name: "important"; size: 18; color: Theme.accent; visible: !!row.info.urgent }
            Icon { name: "attach"; size: 18; color: Theme.subtle; visible: !!row.info.attachment }
            Icon { name: "flag"; size: 18; color: Theme.accent; visible: !!row.info.flagged }
        }

        Text {
            id: subject
            anchors { left: parent.left; right: marks.left; rightMargin: marks.width > 0 ? Theme.margin : 0; top: sender.bottom; topMargin: -3 }
            text: row.info.subject || ""
            elide: Text.ElideRight
            color: Theme.foreground
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontNormal
            font.weight: row.unread ? Font.DemiBold : Font.Normal
        }

        Text {
            anchors { left: parent.left; right: parent.right; top: subject.bottom; topMargin: 1 }
            text: row.info.preview || ""
            elide: Text.ElideRight
            maximumLineCount: 1
            color: Theme.subtle
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontNormal
        }
    }
}
