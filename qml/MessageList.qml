import QtQuick
import Mosaic.Controls

// A lista de uma página do pivot. `rows` vem pronta do Rust (a mais nova
// primeiro); tocar abre, segurar começa a seleção.
Item {
    id: root

    property var rows: []
    property string emptyText
    property bool selecting: false
    // uid → true para os marcados.
    property var selected: ({})

    signal picked(var row)
    signal held(var row)

    ListView {
        id: list
        anchors.fill: parent
        anchors.leftMargin: Theme.pageMargin
        anchors.rightMargin: Theme.pageMargin
        clip: true
        model: root.rows
        spacing: 6
        delegate: MessageRow {
            required property var modelData
            width: ListView.view.width
            info: modelData
            selecting: root.selecting
            checked: !!root.selected[modelData.uid]
            onClicked: root.picked(modelData)
            onPressAndHold: root.held(modelData)
        }
        footer: Item { width: 1; height: Theme.margin * 2 }
    }

    Label {
        visible: root.rows.length === 0
        x: Theme.pageMargin
        width: parent.width - Theme.pageMargin * 2
        text: root.emptyText
        textStyle: "subtle"
    }
}
