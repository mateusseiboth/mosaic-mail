import QtQuick
import Mosaic.Controls

// Escolher um arquivo para anexar: os das pastas Documentos, Imagens e
// Downloads, o mais recente primeiro.
Page {
    id: page

    property var mail
    // A página de escrever, que recebe o caminho escolhido.
    property var target

    readonly property var files: mail ? JSON.parse(mail.attachableFiles()) : []
    readonly property var fileIcons: ({ jpg: "image", jpeg: "image", png: "image", gif: "image", webp: "image",
                                        mp3: "music_note_2", ogg: "music_note_2", mp4: "video_clip" })
    function iconFor(name) {
        const ext = name.split(".").pop().toLowerCase()
        return fileIcons[ext] || "document"
    }

    function pick(path) {
        if (page.target) page.target.addAttachment(path)
        page.stack.pop()
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    Label {
        id: title
        x: Theme.pageMargin
        y: Theme.margin
        text: "anexar"
        textStyle: "title"
    }
    Text {
        id: header
        x: Theme.pageMargin - 2
        anchors.top: title.bottom
        anchors.topMargin: -6
        text: "arquivos"
        color: Theme.foreground
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontPivotHeader
        font.weight: Font.Light
    }

    ListView {
        anchors { top: header.bottom; topMargin: Theme.margin; left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: Theme.pageMargin
        anchors.rightMargin: Theme.pageMargin
        clip: true
        spacing: 4
        model: page.files
        delegate: ListItem {
            required property var modelData
            width: ListView.view.width
            icon: page.iconFor(modelData.name)
            title: modelData.name
            subtitle: modelData.folder + ", " + modelData.size
            onClicked: page.pick(modelData.path)
        }
    }

    Label {
        visible: page.files.length === 0
        x: Theme.pageMargin
        y: header.y + header.height + Theme.margin
        width: parent.width - Theme.pageMargin * 2
        text: "Nenhum arquivo nas pastas Documentos, Imagens ou Downloads."
        textStyle: "subtle"
    }
}
