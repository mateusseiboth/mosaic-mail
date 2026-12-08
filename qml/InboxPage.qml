import QtQuick
import Mosaic.Controls

// A caixa de uma conta: título com o nome da conta (e a pasta, fora da
// caixa de entrada), pivot todos | não lidos | sinalizados | urgentes e a
// barra com novo, selecionar, sincronizar e localizar. Selecionando:
// caixas de seleção e excluir, sinalizar, marcar como lida.
Page {
    id: page
    objectName: "inbox"

    property var mail
    property var app
    property alias pivot: pivot
    property alias appBar: mainBar

    readonly property var pages: [
        { header: "todos", rows: mail ? JSON.parse(mail.allJson) : [], empty: "Nenhuma mensagem." },
        { header: "não lidos", rows: mail ? JSON.parse(mail.unreadJson) : [], empty: "Nenhuma mensagem não lida." },
        { header: "sinalizados", rows: mail ? JSON.parse(mail.flaggedJson) : [], empty: "Nenhuma mensagem sinalizada." },
        { header: "urgentes", rows: mail ? JSON.parse(mail.urgentJson) : [], empty: "Nenhuma mensagem urgente." }
    ]

    readonly property bool isInbox: mail && mail.folder === "INBOX"
    readonly property string title: !mail ? "" : isInbox ? mail.accountTitle : mail.accountTitle + "   " + mail.folderTitle

    property bool selecting: false
    // uid → true para os marcados (todas as mensagens da conversa).
    property var selected: ({})
    readonly property var selectedUids: Object.keys(selected).map(Number)
    readonly property int selectedCount: selectedUids.length

    function openRow(row) {
        if (!row) return
        if (row.count > 1) {
            page.stack.push(Qt.resolvedUrl("ConversationPage.qml"), { mail: page.mail, uids: row.uids, subject: row.subject })
            return
        }
        page.stack.push(Qt.resolvedUrl("ReadPage.qml"), { mail: page.mail, uid: row.uid })
    }
    function compose() {
        page.stack.push(Qt.resolvedUrl("ComposePage.qml"), { mail: page.mail, draft: JSON.parse(page.mail.newDraft()) })
    }
    function openFolders() {
        page.stack.push(Qt.resolvedUrl("FoldersPage.qml"), { mail: page.mail })
    }
    function openAccounts() {
        page.stack.push(Qt.resolvedUrl("AccountsPage.qml"), { mail: page.mail })
    }
    function openSettings() {
        page.stack.push(Qt.resolvedUrl("SettingsPage.qml"), { mail: page.mail, app: page.app })
    }
    function openSearch() {
        page.stack.push(Qt.resolvedUrl("SearchPage.qml"), { mail: page.mail })
    }

    function startSelecting() {
        selected = {}
        selecting = true
        backTrap.forceActiveFocus()
    }
    function stopSelecting() {
        selecting = false
        selected = {}
        page.stack.forceActiveFocus()
    }
    function toggleRow(row) {
        if (!row) return
        const s = Object.assign({}, selected)
        const wasChecked = !!s[row.uid]
        for (const uid of row.uids) delete s[uid]
        if (!wasChecked) for (const uid of row.uids) s[uid] = true
        selected = s
    }
    function pick(row) {
        if (selecting) return toggleRow(row)
        openRow(row)
    }
    function applyToSelected(action) {
        action(JSON.stringify(selectedUids))
        stopSelecting()
    }

    Rectangle { anchors.fill: parent; color: Theme.background }

    // Com a seleção aberta, Voltar só sai da seleção.
    Item {
        id: backTrap
        Keys.onBackPressed: (e) => { page.stopSelecting(); e.accepted = true }
        Keys.onEscapePressed: (e) => { page.stopSelecting(); e.accepted = true }
    }

    // Os pontinhos correndo no alto enquanto sincroniza.
    ProgressBar {
        anchors { left: parent.left; right: parent.right; top: parent.top; topMargin: 2 }
        indeterminate: true
        visible: page.mail && (page.mail.syncing || page.mail.sending)
        z: 5
    }

    Pivot {
        id: pivot
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: parent.bottom; bottomMargin: 64.8 }
        title: page.title

        PivotItem {
            header: page.pages[0].header
            MessageList {
                anchors.fill: parent
                rows: page.pages[0].rows
                emptyText: page.pages[0].empty
                selecting: page.selecting
                selected: page.selected
                onPicked: (row) => page.pick(row)
                onHeld: (row) => { page.startSelecting(); page.toggleRow(row) }
            }
        }
        PivotItem {
            header: page.pages[1].header
            MessageList {
                anchors.fill: parent
                rows: page.pages[1].rows
                emptyText: page.pages[1].empty
                selecting: page.selecting
                selected: page.selected
                onPicked: (row) => page.pick(row)
                onHeld: (row) => { page.startSelecting(); page.toggleRow(row) }
            }
        }
        PivotItem {
            header: page.pages[2].header
            MessageList {
                anchors.fill: parent
                rows: page.pages[2].rows
                emptyText: page.pages[2].empty
                selecting: page.selecting
                selected: page.selected
                onPicked: (row) => page.pick(row)
                onHeld: (row) => { page.startSelecting(); page.toggleRow(row) }
            }
        }
        PivotItem {
            header: page.pages[3].header
            MessageList {
                anchors.fill: parent
                rows: page.pages[3].rows
                emptyText: page.pages[3].empty
                selecting: page.selecting
                selected: page.selected
                onPicked: (row) => page.pick(row)
                onHeld: (row) => { page.startSelecting(); page.toggleRow(row) }
            }
        }
    }

    AppBar {
        id: mainBar
        visible: !page.selecting
        buttons: [
            AppBarButton { icon: "add"; text: "novo"; onClicked: page.compose() },
            AppBarButton { icon: "multiselect"; text: "selecionar"; enabled: page.pages[0].rows.length > 0; onClicked: page.startSelecting() },
            AppBarButton { icon: "arrow_sync"; text: "sincronizar"; enabled: !page.mail.syncing; onClicked: page.mail.sync(true) },
            AppBarButton { icon: "search"; text: "localizar"; onClicked: page.openSearch() }
        ]
        menuItems: [
            AppBarMenuItem { text: "pastas"; onTriggered: page.openFolders() },
            AppBarMenuItem { text: "contas"; onTriggered: page.openAccounts() },
            AppBarMenuItem { text: "configurações"; onTriggered: page.openSettings() }
        ]
    }

    AppBar {
        visible: page.selecting
        buttons: [
            AppBarButton { icon: "delete"; text: "excluir"; enabled: page.selectedCount > 0; onClicked: page.applyToSelected(u => page.mail.deleteMessages(u)) },
            AppBarButton { icon: "flag"; text: "sinalizar"; enabled: page.selectedCount > 0; onClicked: page.applyToSelected(u => page.mail.setFlagged(u, true)) },
            AppBarButton { icon: "mail_read"; text: "marcar como lida"; enabled: page.selectedCount > 0; onClicked: page.applyToSelected(u => page.mail.setSeen(u, true)) }
        ]
        menuItems: [
            AppBarMenuItem { text: "remover sinalizador"; enabled: page.selectedCount > 0; onTriggered: page.applyToSelected(u => page.mail.setFlagged(u, false)) },
            AppBarMenuItem { text: "marcar como não lida"; enabled: page.selectedCount > 0; onTriggered: page.applyToSelected(u => page.mail.setSeen(u, false)) }
        ]
    }
}
