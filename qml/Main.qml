import QtQuick
import QtQuick.Window
import QtCore
import Mosaic.Controls
import Mosaic.Mail

Window {
    id: win
    width: 432
    height: 960
    visible: true
    visibility: Qt.platform.pluginName === "eglfs" ? Window.FullScreen : Window.Windowed
    color: Theme.background
    title: "Email"

    Mail { id: mail }

    // Preferências em ~/.config/mosaic/mail.ini. No modo demo valem só
    // enquanto o app está aberto.
    Settings {
        id: prefs
        location: StandardPaths.writableLocation(StandardPaths.ConfigLocation) + "/mosaic/mail.ini"
        category: "mail"
        property bool grouped: true
        // Minutos entre as sincronizações; 0 = só quando pedir.
        property int syncMinutes: 15
    }
    property bool grouped: prefs.grouped
    property int syncMinutes: prefs.syncMinutes
    onGroupedChanged: mail.setGrouping(grouped)

    function setPrefs(newGrouped, newMinutes) {
        win.grouped = newGrouped
        win.syncMinutes = newMinutes
        if (mail.demo) return
        prefs.grouped = newGrouped
        prefs.syncMinutes = newMinutes
        prefs.sync()
    }

    // Sincroniza de tempos em tempos enquanto o app está aberto.
    Timer {
        interval: Math.max(1, win.syncMinutes) * 60000
        repeat: true
        running: win.syncMinutes > 0 && mail.hasAccount
        onTriggered: mail.sync(false)
    }

    function openCompose(draft) {
        stack.push(Qt.resolvedUrl("ComposePage.qml"), { mail: mail, draft: draft })
    }

    PageStack {
        id: stack
        anchors.fill: parent
        anchors.topMargin: Qt.platform.pluginName === "wayland" ? 0 : 26
        Component.onCompleted: {
            mail.setGrouping(win.grouped)
            if (!mail.hasAccount) {
                push(Qt.resolvedUrl("SetupPage.qml"), { mail: mail, first: true })
                return
            }
            push(Qt.resolvedUrl("InboxPage.qml"), { mail: mail, app: win })
            // `mosaic-mail mailto:...` (o app Pessoas abre com xdg-open).
            if (mail.launchDraft.length > 0) win.openCompose(JSON.parse(mail.launchDraft))
        }
    }

    // A primeira conta entrou: a caixa de entrada toma o lugar da tela de
    // configuração.
    Connections {
        target: mail
        function onAccountAdded() {
            if (stack.get(0) && stack.get(0).objectName === "inbox") {
                stack.pop(stack.get(0))
                return
            }
            stack.clear()
            stack.push(Qt.resolvedUrl("InboxPage.qml"), { mail: mail, app: win })
        }
        function onFailed(message) { failure.message = message; failure.show() }
    }

    // Algo que o usuário pediu não deu certo.
    MessageBox {
        id: failure
        z: 200
        buttons: ["ok"]
    }

    // Development: `--screenshots=<dir>` walks through the main screens.
    Timer {
        readonly property string dir: {
            const a = Qt.application.arguments.find(s => s.startsWith("--screenshots="))
            return a ? a.split("=")[1] : ""
        }
        property int step: 0
        interval: 1300
        repeat: true
        running: dir.length > 0
        onTriggered: {
            const save = n => win.contentItem.grabToImage(r => r.saveToFile(dir + "/" + n + ".png"))
            const inbox = () => stack.get(0)
            const top = () => stack.currentItem
            const rowOf = (subject) => JSON.parse(mail.allJson).find(r => r.subject.indexOf(subject) >= 0)
            const steps = [
                () => save("inbox"),
                () => inbox().pivot.goTo(1),
                () => save("unread"),
                () => inbox().pivot.goTo(2),
                () => save("flagged"),
                () => inbox().pivot.goTo(3),
                () => save("urgent"),
                () => { inbox().pivot.goTo(0); inbox().appBar.expanded = true },
                () => save("menu"),
                () => { inbox().appBar.expanded = false; inbox().openRow(rowOf("Reunião de planejamento")) },
                () => save("conversation"),
                () => { stack.pop(); inbox().openRow(rowOf("Prazo final")) },
                () => save("read"),
                () => top().reply(),
                () => save("reply"),
                () => top().pickReply("reply_all"),
                () => save("compose"),
                () => { stack.pop(); stack.pop(); inbox().openRow(rowOf("Fotos da viagem")) },
                () => save("attachments"),
                () => { stack.pop(); inbox().compose() },
                () => top().typeRecipient("a"),
                () => save("suggest"),
                () => top().attach(),
                () => save("attach"),
                () => { stack.pop(); stack.pop(); inbox().openFolders() },
                () => save("folders"),
                () => { stack.pop(); inbox().openAccounts() },
                () => save("accounts"),
                () => { stack.pop(); inbox().openSettings() },
                () => save("settings"),
                () => { stack.pop(); inbox().openSearch() },
                () => top().find("reuniao"),
                () => save("search"),
                () => { stack.pop(); inbox().startSelecting(); inbox().toggleRow(rowOf("Fotos")); inbox().toggleRow(rowOf("Churrasco")) },
                () => save("select"),
                () => { inbox().stopSelecting(); stack.push(Qt.resolvedUrl("SetupPage.qml"), { mail: mail }) },
                () => top().fill("ana@minhaempresa.com.br"),
                () => save("setup"),
                () => top().showAdvanced(),
                () => save("advanced"),
            ]
            if (step < steps.length) steps[step]()
            else Qt.quit()
            step++
        }
    }
}
