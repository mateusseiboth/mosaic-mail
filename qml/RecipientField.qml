import QtQuick
import Mosaic.Controls

// Um campo de destinatários ("Para:", "Cc:", "Cco:") no estilo da tela de
// escrever: o rótulo, o texto e uma linha embaixo. Enquanto se digita,
// aparecem os contatos do app Pessoas que combinam; tocar num deles o
// coloca no campo.
Column {
    id: field

    property var mail
    property string label
    property alias text: input.text
    property alias inputItem: input

    property var suggestions: []

    function refresh() {
        suggestions = mail ? JSON.parse(mail.suggest(input.text)) : []
    }
    function choose(s) {
        input.text = mail.applySuggestion(input.text, s.name, s.address)
        input.cursorPosition = input.text.length
        input.forceActiveFocus()
    }

    spacing: 0

    Item {
        width: parent.width
        height: 50

        Text {
            id: caption
            anchors.verticalCenter: parent.verticalCenter
            text: field.label
            color: Theme.subtle
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontMediumLarge
        }
        TextInput {
            id: input
            anchors { left: caption.right; leftMargin: 8; right: parent.right; verticalCenter: parent.verticalCenter }
            color: Theme.foreground
            selectionColor: Theme.accent
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontMediumLarge
            inputMethodHints: Qt.ImhEmailCharactersOnly | Qt.ImhNoAutoUppercase
            clip: true
            onTextEdited: field.refresh()
        }
    }

    Rectangle {
        width: parent.width
        height: 1
        color: input.activeFocus ? Theme.accent : Theme.chromeLight
    }

    Repeater {
        model: field.suggestions
        delegate: Tilt {
            id: suggestion
            required property var modelData
            width: field.width
            height: 62
            onClicked: field.choose(modelData)
            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width
                Text {
                    width: parent.width
                    text: suggestion.modelData.name
                    elide: Text.ElideRight
                    color: Theme.foreground
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontMediumLarge
                }
                Text {
                    width: parent.width
                    text: suggestion.modelData.address
                    elide: Text.ElideRight
                    color: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSmall
                }
            }
        }
    }
}
