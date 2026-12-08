import QtQuick
import Mosaic.Controls

// "configurações" da conta aberta: nome da conta, seu nome, assinatura,
// conversas agrupadas, de quanto em quanto tempo baixar e excluir a
// conta. Barra: salvar e cancelar.
Page {
    id: page

    property var mail
    property var app

    readonly property var account: mail ? JSON.parse(mail.accountJson()) : ({})
    readonly property var intervals: ["a cada 15 minutos", "a cada 30 minutos", "de hora em hora", "manualmente"]
    readonly property var minutes: [15, 30, 60, 0]

    Component.onCompleted: {
        accountName.text = account.name || ""
        displayName.text = account.display_name || ""
        signature.text = account.signature || ""
        grouped.checked = page.app ? page.app.grouped : true
        interval.currentIndex = Math.max(0, minutes.indexOf(page.app ? page.app.syncMinutes : 15))
    }

    function save() {
        Qt.inputMethod.hide()
        page.mail.updateAccount(JSON.stringify({ name: accountName.text, display_name: displayName.text, signature: signature.text }))
        if (page.app) page.app.setPrefs(grouped.checked, page.minutes[interval.currentIndex])
        page.stack.pop()
    }

    function removeAccount() {
        page.mail.removeAccount(page.account.id)
        if (page.mail.hasAccount) {
            page.stack.pop()
            return
        }
        page.stack.clear()
        page.stack.push(Qt.resolvedUrl("SetupPage.qml"), { mail: page.mail, first: true })
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Flickable {
        anchors { fill: parent; bottomMargin: 64.8 }
        contentHeight: form.height + Theme.pageMargin * 2
        clip: true

        Column {
            id: form
            x: Theme.pageMargin
            y: Theme.margin
            width: parent.width - Theme.pageMargin * 2
            spacing: Theme.margin

            Label {
                width: parent.width
                text: page.account.address || ""
                textStyle: "title"
                elide: Text.ElideRight
                wrapMode: Text.NoWrap
            }
            Text {
                x: -2
                text: "configurações"
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontPivotHeader
                font.weight: Font.Light
            }

            TextBox { id: accountName; width: parent.width; header: "Nome da conta" }
            TextBox { id: displayName; width: parent.width; header: "Seu nome" }
            TextBox { id: signature; width: parent.width; header: "Assinatura" }

            ToggleSwitch { id: grouped; width: parent.width; header: "Agrupar por conversa" }

            ListPicker {
                id: interval
                width: parent.width
                header: "Baixar novos emails"
                model: page.intervals
            }

            Item { width: 1; height: Theme.margin }

            Button { text: "excluir conta"; onClicked: confirm.show() }
        }
    }

    AppBar {
        buttons: [
            AppBarButton { icon: "checkmark"; text: "salvar"; onClicked: page.save() },
            AppBarButton { icon: "dismiss"; text: "cancelar"; onClicked: page.stack.pop() }
        ]
    }

    MessageBox {
        id: confirm
        title: "Excluir esta conta?"
        message: "As mensagens dela serão removidas deste celular."
        buttons: ["excluir", "cancelar"]
        onClosed: (i) => { if (i === 0) page.removeAccount() }
    }
}
