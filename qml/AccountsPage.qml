import QtQuick
import Mosaic.Controls

// "contas": as contas de email do celular e "adicionar conta". Tocar
// numa conta abre a caixa dela.
Page {
    id: page

    property var mail

    readonly property var accounts: mail ? JSON.parse(mail.accountsJson) : []

    function open(id) {
        page.mail.selectAccount(id)
        page.stack.pop()
    }
    function add() {
        page.stack.push(Qt.resolvedUrl("SetupPage.qml"), { mail: page.mail })
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        text: "email"
        textStyle: "title"
    }
    Text {
        id: header
        x: Theme.pageMargin - 2
        anchors.top: title.bottom
        anchors.topMargin: -6
        text: "contas"
        color: Theme.foreground
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontPivotHeader
        font.weight: Font.Light
    }

    Column {
        anchors { top: header.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; leftMargin: Theme.pageMargin; rightMargin: Theme.pageMargin }
        spacing: 6

        Repeater {
            model: page.accounts
            delegate: Tilt {
                id: accountRow
                required property var modelData
                readonly property bool current: page.mail && page.mail.accountId === modelData.id
                width: parent.width
                height: 72
                onClicked: page.open(modelData.id)
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width
                    spacing: -2
                    Text {
                        width: parent.width
                        text: accountRow.modelData.name
                        elide: Text.ElideRight
                        color: accountRow.current ? Theme.accent : Theme.foreground
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontLarge
                        font.weight: Font.Light
                    }
                    Text {
                        width: parent.width
                        text: accountRow.modelData.address
                        visible: accountRow.modelData.address !== accountRow.modelData.name
                        elide: Text.ElideRight
                        color: Theme.subtle
                        font.family: Theme.fontFamily
                        font.pixelSize: Theme.fontSmall
                    }
                }
            }
        }

        // Botão redondo "+" com o rótulo, como no app Pessoas.
        Tilt {
            id: addRow
            width: parent.width
            height: 60
            onClicked: page.add()
            Rectangle {
                id: ring
                anchors.verticalCenter: parent.verticalCenter
                width: 34; height: 34; radius: 17
                color: addRow.pressed ? Theme.foreground : "transparent"
                border.color: Theme.foreground
                border.width: 2
                Icon { anchors.centerIn: parent; name: "add"; size: 18; color: addRow.pressed ? Theme.background : Theme.foreground }
            }
            Text {
                anchors.left: ring.right
                anchors.leftMargin: 14
                anchors.verticalCenter: parent.verticalCenter
                text: "adicionar conta"
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontMediumLarge
            }
        }
    }
}
