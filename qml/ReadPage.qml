import QtQuick
import Mosaic.Controls

// Ler uma mensagem: o remetente grande, "para" (toque para ver todos e o
// cc), o assunto, a data, os anexos e o corpo em texto. Barra: responder
// (responder, responder a todos, encaminhar), excluir, sinalizar e
// marcar como não lida.
Page {
    id: page

    property var mail
    property int uid: 0

    // Relida quando a lista muda (depois de sinalizar ou marcar).
    readonly property var message: {
        if (!mail) return {}
        mail.allJson
        return JSON.parse(mail.messageJson(uid))
    }
    readonly property bool flagged: !!message.flagged
    property bool showAll: false

    readonly property var fileIcons: ({ jpg: "image", jpeg: "image", png: "image", gif: "image", webp: "image" })
    function iconFor(name) {
        const ext = name.split(".").pop().toLowerCase()
        return fileIcons[ext] || "document"
    }

    function reply() { chooser.show() }
    // O mesmo que tocar numa opção da lista "responder".
    function pickReply(mode) { chooser.choose(mode) }
    function chooseReply(mode) {
        const draft = JSON.parse(page.mail.buildReply(page.uid, mode))
        page.stack.push(Qt.resolvedUrl("ComposePage.qml"), { mail: page.mail, draft: draft })
    }
    function remove() {
        page.mail.deleteMessages(JSON.stringify([page.uid]))
        page.stack.pop()
    }
    function markUnread() {
        page.mail.setSeen(JSON.stringify([page.uid]), false)
        page.stack.pop()
    }

    Component.onCompleted: if (mail) mail.openMessage(uid)

    Rectangle { anchors.fill: parent; color: Theme.background }

    Flickable {
        anchors { fill: parent; bottomMargin: 64.8 }
        contentHeight: column.height + Theme.pageMargin * 2
        clip: true

        Column {
            id: column
            x: Theme.pageMargin
            y: Theme.margin
            width: parent.width - Theme.pageMargin * 2
            spacing: 4

            Label {
                width: parent.width
                text: page.mail ? page.mail.accountTitle : ""
                textStyle: "title"
                elide: Text.ElideRight
                wrapMode: Text.NoWrap
            }

            Text {
                width: parent.width
                text: page.message.sender || ""
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontExtraLarge
                font.weight: Font.Light
            }

            // "para: Lucas Almeida"; tocando, mostra todos e o cc.
            Tilt {
                width: parent.width
                height: recipients.height + 8
                maxAngle: 4
                onClicked: page.showAll = !page.showAll
                Column {
                    id: recipients
                    width: parent.width
                    Text {
                        width: parent.width
                        text: "para: " + (page.message.to_text || "")
                        wrapMode: page.showAll ? Text.Wrap : Text.NoWrap
                        elide: page.showAll ? Text.ElideNone : Text.ElideRight
                        color: Theme.subtle
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontSmall
                    }
                    Text {
                        width: parent.width
                        visible: (page.message.cc_text || "").length > 0
                        text: "cc: " + (page.message.cc_text || "")
                        wrapMode: page.showAll ? Text.Wrap : Text.NoWrap
                        elide: page.showAll ? Text.ElideNone : Text.ElideRight
                        color: Theme.subtle
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontSmall
                    }
                    Text {
                        width: parent.width
                        visible: page.showAll
                        text: "de: " + (page.message.sender_address || "")
                        wrapMode: Text.Wrap
                        color: Theme.subtle
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontSmall
                    }
                }
            }

            Text {
                width: parent.width
                text: page.message.subject || "(sem assunto)"
                wrapMode: Text.Wrap
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontMediumLarge
                font.weight: Font.DemiBold
            }

            Row {
                spacing: Theme.margin
                Text {
                    text: page.message.date_text || ""
                    color: Theme.subtle
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSmall
                }
            }

            Row {
                spacing: 6
                visible: page.flagged || !!page.message.urgent
                Icon { name: "important"; size: 18; color: Theme.accent; visible: !!page.message.urgent; anchors.verticalCenter: parent.verticalCenter }
                Text {
                    visible: !!page.message.urgent
                    text: "prioridade alta"
                    color: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSmall
                }
                Item { width: page.flagged && page.message.urgent ? 8 : 0; height: 1 }
                Icon { name: "flag"; size: 18; color: Theme.accent; visible: page.flagged; anchors.verticalCenter: parent.verticalCenter }
                Text {
                    visible: page.flagged
                    text: "sinalizada"
                    color: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSmall
                }
            }

            Item { width: 1; height: Theme.margin }

            Repeater {
                model: page.message.files || []
                delegate: ListItem {
                    required property var modelData
                    width: parent ? parent.width : 0
                    icon: page.iconFor(modelData.name)
                    title: modelData.name
                    subtitle: modelData.size
                    tiltEnabled: false
                }
            }

            Item { width: 1; height: (page.message.files || []).length > 0 ? Theme.margin : 0 }

            Text {
                width: parent.width
                text: page.message.body || ""
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontNormal
                lineHeight: 1.1
            }
        }
    }

    AppBar {
        buttons: [
            AppBarButton { icon: "arrow_reply"; text: "responder"; onClicked: page.reply() },
            AppBarButton { icon: "delete"; text: "excluir"; onClicked: page.remove() },
            AppBarButton {
                icon: page.flagged ? "flag_off" : "flag"
                text: page.flagged ? "remover sinalizador" : "sinalizar"
                onClicked: page.mail.setFlagged(JSON.stringify([page.uid]), !page.flagged)
            },
            AppBarButton { icon: "mail_unread"; text: "marcar como não lida"; onClicked: page.markUnread() }
        ]
    }

    ReplyChooser {
        id: chooser
        onChosen: (mode) => page.chooseReply(mode)
    }
}
