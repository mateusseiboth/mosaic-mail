import QtQuick
import Mosaic.Controls

// "adicionar conta": email, senha e seu nome. Os servidores dos provedores
// conhecidos são descobertos pelo domínio; para os outros, a configuração
// avançada pede servidor e porta de entrada (IMAP) e de saída (SMTP).
Page {
    id: page

    property var mail
    // Primeira conta: não há caixa para voltar.
    property bool first: false
    property bool advanced: false
    property string hint

    readonly property var securities: ["SSL/TLS", "STARTTLS"]
    readonly property var securityValues: ["tls", "starttls"]

    function fill(address) {
        addressBox.text = address
        password.text = "senha-de-exemplo"
        displayName.text = "Ana Ribeiro"
    }

    // Preenche os servidores com o que se sabe do domínio.
    function showAdvanced() {
        const d = JSON.parse(page.mail.discover(addressBox.text))
        imapHost.text = d.imap_host
        imapPort.text = String(d.imap_port)
        smtpHost.text = d.smtp_host
        smtpPort.text = String(d.smtp_port)
        security.currentIndex = Math.max(0, page.securityValues.indexOf(d.smtp_security))
        username.text = addressBox.text.trim()
        page.advanced = true
    }

    function buildForm() {
        return {
            address: addressBox.text,
            display_name: displayName.text,
            advanced: page.advanced,
            username: username.text,
            imap_host: imapHost.text,
            imap_port: imapPort.text,
            smtp_host: smtpHost.text,
            smtp_port: smtpPort.text,
            smtp_security: page.securityValues[Math.max(0, security.currentIndex)]
        }
    }

    function submit() {
        Qt.inputMethod.hide()
        page.hint = ""
        const d = JSON.parse(page.mail.discover(addressBox.text))
        const known = d.found || page.advanced
        if (!known && addressBox.text.indexOf("@") > 0) {
            showAdvanced()
            page.hint = "Não encontramos as configurações desta conta. Confira os servidores."
            return
        }
        page.mail.addAccount(JSON.stringify(buildForm()), password.text)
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

            Label { text: "email"; textStyle: "title" }

            Text {
                width: parent.width
                text: "adicionar conta"
                color: Theme.foreground
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontExtraLarge
                font.weight: Font.Light
            }

            Label {
                width: parent.width
                text: "Digite o endereço de email e a senha da conta."
            }

            TextBox {
                id: addressBox
                width: parent.width
                header: "Endereço de email"
                inputMethodHints: Qt.ImhEmailCharactersOnly | Qt.ImhNoAutoUppercase
            }
            TextBox {
                id: password
                width: parent.width
                header: "Senha"
                echoMode: showPassword.checked ? TextInput.Normal : TextInput.Password
                inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText
            }
            CheckBox { id: showPassword; text: "mostrar senha" }
            TextBox { id: displayName; width: parent.width; header: "Seu nome" }

            Label {
                width: parent.width
                visible: page.hint.length > 0
                text: page.hint
                textStyle: "accent"
            }

            Column {
                width: parent.width
                spacing: Theme.margin
                visible: page.advanced

                TextBox { id: username; width: parent.width; header: "Nome de usuário"; inputMethodHints: Qt.ImhNoAutoUppercase }
                Row {
                    width: parent.width
                    spacing: Theme.margin
                    TextBox { id: imapHost; width: parent.width - 100 - Theme.margin; header: "Servidor de entrada (IMAP)"; inputMethodHints: Qt.ImhUrlCharactersOnly }
                    TextBox { id: imapPort; width: 100; header: "Porta"; inputMethodHints: Qt.ImhDigitsOnly }
                }
                Row {
                    width: parent.width
                    spacing: Theme.margin
                    TextBox { id: smtpHost; width: parent.width - 100 - Theme.margin; header: "Servidor de saída (SMTP)"; inputMethodHints: Qt.ImhUrlCharactersOnly }
                    TextBox { id: smtpPort; width: 100; header: "Porta"; inputMethodHints: Qt.ImhDigitsOnly }
                }
                ListPicker {
                    id: security
                    width: parent.width
                    header: "Segurança do servidor de saída"
                    model: page.securities
                    currentIndex: 1
                }
            }

            Tilt {
                visible: !page.advanced
                width: advancedText.implicitWidth
                height: 40
                onClicked: page.showAdvanced()
                Text {
                    id: advancedText
                    anchors.verticalCenter: parent.verticalCenter
                    text: "configuração avançada"
                    color: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontMediumLarge
                }
            }

            Column {
                width: parent.width
                spacing: 6
                visible: page.mail && page.mail.verifying
                Label { text: "Entrando na conta..."; textStyle: "subtle" }
                ProgressBar { width: parent.width; indeterminate: true }
            }
        }
    }

    AppBar {
        buttons: [
            AppBarButton { icon: "checkmark"; text: "entrar"; enabled: !page.mail.verifying; onClicked: page.submit() },
            AppBarButton { icon: "dismiss"; text: "cancelar"; enabled: !page.first; onClicked: page.stack.pop() }
        ]
    }
}
