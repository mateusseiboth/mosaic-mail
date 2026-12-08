import QtQuick
import QtQuick.Window
import Mosaic.Controls

// "responder": a lista em tela cheia com responder, responder a todos e
// encaminhar, que entra girando como a lista de um ListPicker. Voltar
// fecha sem escolher.
Rectangle {
    id: chooser

    property bool isOpen: false
    property Item previousFocus: null
    signal chosen(string mode)

    readonly property var options: [
        { mode: "reply", text: "responder" },
        { mode: "reply_all", text: "responder a todos" },
        { mode: "forward", text: "encaminhar" }
    ]

    function show() {
        previousFocus = chooser.Window.activeFocusItem
        isOpen = true
        forceActiveFocus()
    }
    function hide() {
        if (!isOpen) return
        isOpen = false
        if (previousFocus) previousFocus.forceActiveFocus()
    }
    function choose(mode) {
        hide()
        chosen(mode)
    }

    parent: chooser.Window.window ? chooser.Window.window.contentItem : null
    anchors.fill: parent
    z: 1000
    color: Theme.background
    visible: opacity > 0
    opacity: isOpen ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: Theme.durationFast } }

    Keys.onBackPressed: (e) => { hide(); e.accepted = true }
    Keys.onEscapePressed: (e) => { hide(); e.accepted = true }

    // Toques no vazio não chegam à página de baixo.
    MouseArea { anchors.fill: parent }

    Text {
        id: header
        x: Theme.pageMargin
        y: Theme.pageMargin * 2
        text: "RESPONDER"
        color: Theme.subtle
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontSmall
        font.weight: Font.DemiBold
    }

    Column {
        anchors { top: header.bottom; topMargin: Theme.pageMargin; left: parent.left; right: parent.right }
        Repeater {
            model: chooser.options
            delegate: Item {
                id: option
                required property var modelData
                required property int index
                width: parent.width
                height: 64

                transform: Rotation {
                    origin.x: 0
                    origin.y: option.height / 2
                    axis { x: 0; y: 1; z: 0 }
                    angle: chooser.isOpen ? 0 : -80
                    Behavior on angle {
                        SequentialAnimation {
                            PauseAnimation { duration: option.index * 35 }
                            NumberAnimation { duration: 260; easing.type: Easing.OutQuart }
                        }
                    }
                }

                Text {
                    x: Theme.pageMargin
                    anchors.verticalCenter: parent.verticalCenter
                    text: option.modelData.text
                    color: Theme.foreground
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontLarge
                    font.weight: Font.Light
                    scale: tap.pressed ? 0.96 : 1
                    transformOrigin: Item.Left
                }
                MouseArea {
                    id: tap
                    anchors.fill: parent
                    onClicked: chooser.choose(option.modelData.mode)
                }
            }
        }
    }
}
