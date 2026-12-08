import QtQuick
import Mosaic.Controls

// Escrever: Para (com os contatos), Cc e Cco quando pedidos, Assunto, os
// anexos e o texto. Barra: enviar, anexar, descartar; no menu, mostrar
// cc e cco e a prioridade.
Page {
    id: page

    property var mail
    // Draft do Rust: {to, cc, bcc, subject, body, in_reply_to, references, attachments, urgent}
    property var draft: ({})

    property bool showCc: (draft.cc || "").length > 0 || (draft.bcc || "").length > 0
    property bool urgent: !!draft.urgent
    property var attachments: draft.attachments || []

    function buildDraft() {
        return {
            to: toField.text,
            cc: ccField.text,
            bcc: bccField.text,
            subject: subject.text,
            body: body.text,
            in_reply_to: page.draft.in_reply_to || "",
            references: page.draft.references || [],
            attachments: page.attachments,
            urgent: page.urgent
        }
    }

    function send() {
        Qt.inputMethod.hide()
        page.mail.send(JSON.stringify(buildDraft()))
    }
    function discard() {
        Qt.inputMethod.hide()
        page.stack.pop()
    }
    function attach() {
        page.stack.push(Qt.resolvedUrl("AttachPage.qml"), { mail: page.mail, target: page })
    }
    function addAttachment(path) {
        if (page.attachments.indexOf(path) >= 0) return
        page.attachments = page.attachments.concat([path])
    }
    function removeAttachment(path) {
        page.attachments = page.attachments.filter(p => p !== path)
    }
    function typeRecipient(text) {
        toField.text = text
        toField.refresh()
    }

    function fileName(path) { return path.split("/").pop() }

    Component.onCompleted: {
        toField.text = draft.to || ""
        ccField.text = draft.cc || ""
        bccField.text = draft.bcc || ""
        subject.text = draft.subject || ""
        body.text = draft.body || ""
        // Campos longos mostram o começo, não o fim.
        for (const input of [toField.inputItem, ccField.inputItem, bccField.inputItem, subject]) input.cursorPosition = 0
        // Resposta: o cursor vai para o texto; mensagem nova: para o Para.
        if ((draft.to || "").length > 0) body.forceActiveFocus()
        else toField.inputItem.forceActiveFocus()
        body.cursorPosition = 0
    }

    Connections {
        target: page.mail
        function onSent() { if (page.stack && page.stack.currentItem === page) page.stack.pop() }
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    ProgressBar {
        anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: 2 }
        indeterminate: true
        visible: page.mail && page.mail.sending
        z: 5
    }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: page.mail ? page.mail.accountAddress : ""
        textStyle: "title"
        elide: Text.ElideRight
        wrapMode: Text.NoWrap
    }

    Flickable {
        id: flick
        anchors { top: title.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: 64.8 }
        contentHeight: form.height + Theme.pageMargin * 2
        clip: true

        Column {
            id: form
            x: Theme.pageMargin
            width: parent.width - Theme.pageMargin * 2
            spacing: 2

            RecipientField { id: toField; width: parent.width; mail: page.mail; label: "Para:" }
            RecipientField { id: ccField; width: parent.width; mail: page.mail; label: "Cc:"; visible: page.showCc }
            RecipientField { id: bccField; width: parent.width; mail: page.mail; label: "Cco:"; visible: page.showCc }

            Item {
                width: parent.width
                height: 50
                Text {
                    id: subjectCaption
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Assunto:"
                    color: Theme.subtle
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontMediumLarge
                }
                TextInput {
                    id: subject
                    anchors { left: subjectCaption.right; leftMargin: 8; right: parent.right; verticalCenter: parent.verticalCenter }
                    color: Theme.foreground
                    selectionColor: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontMediumLarge
                    clip: true
                }
            }
            Rectangle { width: parent.width; height: 1; color: subject.activeFocus ? Theme.accent : Theme.chromeLight }

            Row {
                visible: page.urgent
                topPadding: 8
                spacing: 6
                Icon { name: "important"; size: 18; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
                Text {
                    text: "prioridade alta"
                    color: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSmall
                }
            }

            Repeater {
                model: page.attachments
                delegate: Item {
                    id: attached
                    required property string modelData
                    width: form.width
                    height: 48
                    Icon { id: clip; name: "attach"; size: 20; color: Theme.subtle; anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        anchors { left: clip.right; leftMargin: 10; right: removeButton.left; verticalCenter: parent.verticalCenter }
                        text: page.fileName(attached.modelData)
                        elide: Text.ElideMiddle
                        color: Theme.foreground
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontNormal
                    }
                    Tilt {
                        id: removeButton
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: Theme.touchTarget
                        height: Theme.touchTarget
                        onClicked: page.removeAttachment(attached.modelData)
                        Icon { anchors.centerIn: parent; name: "dismiss"; size: 18 }
                    }
                }
            }

            Item { width: 1; height: Theme.margin }

            TextEdit {
                id: body
                width: parent.width
                height: Math.max(implicitHeight, 300)
                wrapMode: TextEdit.Wrap
                textFormat: TextEdit.PlainText
                color: Theme.foreground
                selectionColor: Theme.accent
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontNormal
                Text {
                    text: "mensagem"
                    visible: body.text.length === 0 && !body.activeFocus
                    color: Theme.subtle
                    font: body.font
                }
            }
        }
    }

    AppBar {
        buttons: [
            AppBarButton { icon: "send"; text: "enviar"; enabled: !page.mail.sending; onClicked: page.send() },
            AppBarButton { icon: "attach"; text: "anexar"; onClicked: page.attach() },
            AppBarButton { icon: "delete"; text: "descartar"; onClicked: confirm.show() }
        ]
        menuItems: [
            AppBarMenuItem { text: page.showCc ? "ocultar cc e cco" : "mostrar cc e cco"; onTriggered: page.showCc = !page.showCc },
            AppBarMenuItem { text: page.urgent ? "prioridade normal" : "prioridade alta"; onTriggered: page.urgent = !page.urgent }
        ]
    }

    MessageBox {
        id: confirm
        title: "Descartar esta mensagem?"
        buttons: ["descartar", "cancelar"]
        onClosed: (i) => { if (i === 0) page.discard() }
    }
}
