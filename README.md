# mosaic-mail

The Email app of **Mosaic**, a Linux phone shell with the look of Windows Phone 8.1 / 10 Mobile: the account pivot with "todos", "não lidos", "sinalizados" and "urgentes", the reading page, the "responder" list, the compose page with suggestions from People, folders, accounts and the "adicionar conta" page with server discovery.

| Caixa | Ler | Responder | Escrever |
|---|---|---|---|
| ![Caixa](docs/screenshots/inbox.png) | ![Ler](docs/screenshots/read.png) | ![Responder](docs/screenshots/reply.png) | ![Escrever](docs/screenshots/compose.png) |

| Sugestões | Pastas | Adicionar conta | Configuração avançada |
|---|---|---|---|
| ![Sugestões](docs/screenshots/suggest.png) | ![Pastas](docs/screenshots/folders.png) | ![Adicionar conta](docs/screenshots/setup.png) | ![Avançada](docs/screenshots/advanced.png) |

| Conversa | Anexos | Selecionar | Configurações |
|---|---|---|---|
| ![Conversa](docs/screenshots/conversation.png) | ![Anexos](docs/screenshots/attachments.png) | ![Selecionar](docs/screenshots/select.png) | ![Configurações](docs/screenshots/settings.png) |

More in [docs/screenshots](docs/screenshots) (não lidos, sinalizados, urgentes, menu, anexar, contas, localizar). Screenshots use demo data: `MOSAIC_MAIL_DEMO=1 cargo run -- --screenshots=docs/screenshots`.

## What works

- **Caixa**: the small caps title is the account name (the address by default; the folder name is added outside the inbox). Pivot **todos**, **não lidos**, **sinalizados**, **urgentes**. Each row shows the sender in large light type (in the accent colour while unread), the time on the right ("08:59" today, "qui" this week, "27/11" this year, "04/12/2025" before), the subject (semibold while unread) with flag, attachment and high priority marks, and the first line of the body. Conversations are grouped by subject ("Re:", "RES:", "Fwd:", "ENC:"… ignored) with the count after the sender; a conversation opens a page with its messages. Grouping can be turned off in **configurações**.
- App bar: "novo", "selecionar", "sincronizar", "localizar"; menu: "pastas", "contas", "configurações". Holding a row also starts the selection: check boxes, then "excluir", "sinalizar", "marcar como lida" (menu: "remover sinalizador", "marcar como não lida").
- **Ler**: sender, "para" (tap to see every recipient, cc and the sender's address), subject, full date ("segunda-feira, 7 de dezembro de 2026 17:26"), high priority and flag, attachments with their size, and the body as plain text. HTML mail is converted to clean text (no web engine): scripts, styles and comments go away, paragraphs and `<br>` become line breaks, list items get "• ", entities are decoded. App bar: "responder" (opens the full-screen list "responder", "responder a todos", "encaminhar"), "excluir", "sinalizar" / "remover sinalizador", "marcar como não lida".
- **Escrever**: "Para:" with suggestions from the People contacts while typing (name or address, accents ignored), "Cc:" and "Cco:" from the menu ("mostrar cc e cco"), "Assunto:", attachments and the text. Replies get "Re: " / "Fwd: " (never "Re: Re:"), the recipients of reply / reply all (without yourself), `In-Reply-To` and `References`, the signature and the quoted text ("Em …, Ana <ana@…> escreveu:" plus "> " lines); forwards get the "Mensagem encaminhada" header block. App bar: "enviar", "anexar" (files from Documentos, Imagens and Downloads, newest first), "descartar"; menu: "mostrar cc e cco", "prioridade alta" (sends `X-Priority: 1` and `Importance: high`).
- **pastas**: the IMAP folders, the known ones by their special-use attribute or name (caixa de entrada, rascunhos, itens enviados, arquivo, lixo eletrônico, itens excluídos), the rest in alphabetical order, with the unread count. Names in IMAP modified UTF-7 are decoded.
- **contas**: every account, tap to switch; "adicionar conta".
- **adicionar conta**: email, password ("mostrar senha") and "Seu nome". The servers are found from the domain (table below); an unknown domain opens **configuração avançada** with `imap.<domain>:993` and `smtp.<domain>:587` filled in to be corrected: user name, incoming server (IMAP, TLS) and port, outgoing server (SMTP) and port, and the outgoing security (SSL/TLS or STARTTLS). The account is saved only after the IMAP login works.
- **configurações**: account name, "Seu nome", signature ("Enviado do meu celular" by default), "Agrupar por conversa", "Baixar novos emails" (every 15 or 30 minutes, every hour or manually) and "excluir conta" (forgets the password and deletes the cache).
- **localizar**: searches sender, subject and body of the open folder while you type, ignoring accents and case.
- **New mail notification**: while the app runs, new unread mail in the inbox (not on the first sync of an account) raises a notification through `org.freedesktop.Notifications` with the hint `desktop-entry` = `org.mosaic.Mail`, so the shell counts it on the Email tile. One message shows the sender and subject; several show "3 novos emails" and the senders.

### Known providers

| Domains | IMAP | SMTP |
|---|---|---|
| gmail.com, googlemail.com | imap.gmail.com:993 (TLS) | smtp.gmail.com:465 (TLS) |
| outlook.com(.br), hotmail.com(.br), live.com, msn.com | outlook.office365.com:993 (TLS) | smtp-mail.outlook.com:587 (STARTTLS) |
| yahoo.com(.br), ymail.com, rocketmail.com | imap.mail.yahoo.com:993 (TLS) | smtp.mail.yahoo.com:465 (TLS) |
| icloud.com, me.com, mac.com | imap.mail.me.com:993 (TLS) | smtp.mail.me.com:587 (STARTTLS) |
| uol.com.br | imap.uol.com.br:993 (TLS) | smtps.uol.com.br:587 (STARTTLS) |
| bol.com.br | imap.bol.com.br:993 (TLS) | smtps.bol.com.br:587 (STARTTLS) |
| terra.com.br | imap.terra.com.br:993 (TLS) | smtp.terra.com.br:587 (STARTTLS) |

The login is a plain IMAP `LOGIN` / SMTP `AUTH` with the password: there is no OAuth. Gmail, Yahoo and iCloud need an **app password** (created in the provider's account security page); Microsoft accounts (Outlook.com, Hotmail) have turned basic authentication off for IMAP and SMTP, so they will refuse the login until OAuth is added. Sent mail is copied to the "itens enviados" folder with `APPEND`, except on Gmail and Outlook, whose servers already keep the copy.

## Sync

Network work runs on a worker thread (blocking `imap` over rustls, `lettre` for SMTP); results come back to the UI thread through the Qt event queue. Each sync opens the folder read-only, reads the flags of its 50 most recent messages and downloads only the messages the cache doesn't have yet (up to 256 KB each, enough for text and the list of attachments). Messages that vanished from that window are dropped from the cache, a new `UIDVALIDITY` resets it, and the cache keeps 200 messages per folder. Marking read or flagged and deleting change the cache at once and are sent to the server in the background; deleting moves to "itens excluídos" (`UID MOVE`, or copy + `\Deleted` + `EXPUNGE`), or deletes for good when already there.

## Files

Everything lives in `~/.local/share/mosaic/mail/` (or `$XDG_DATA_HOME/mosaic/mail/`); writes are atomic (temporary file, then rename):

- `accounts.json`: `{"version":1,"accounts":[{"id","name","address","display_name","username","imap":{"host","port","security"},"smtp":{…},"signature"}]}`, `security` is `"tls"` or `"starttls"`.
- `<account>/folders.json`: the folder list.
- `<account>/<folder>.json`: the cache of a folder, `{"version":1,"folder","uid_validity","messages":[…]}`. Folder and account names are escaped (anything but letters, digits and "-" becomes `_xx`), so `[Gmail]/Sent Mail` is `_5bGmail_5d_2fSent_20Mail.json`. A file of another version is ignored and rebuilt by the next sync.

Preferences (grouping, sync interval) are in `~/.config/mosaic/mail.ini`. Contacts for the suggestions are read from `~/.local/share/mosaic/contacts.json`, the file of the People app (`version` 1; each email of each contact becomes a suggestion).

### Passwords

The password is stored with the session's **Secret Service** (`org.freedesktop.secrets`: GNOME Keyring, KWallet, KeePassXC), in the default collection, labelled "Email: <address>" with the attributes `application=org.mosaic.Mail` and `account=<address>`. When there is no Secret Service, or the collection is locked and would need a prompt, the app falls back to **`passwords.json` in plain text with mode 0600** in the same folder. Anyone who can read your home folder as you can read it: keep a keyring running on the phone if that matters to you.

## Opening from other apps

`mosaic-mail mailto:ana@exemplo.com.br?subject=Oi&body=...` opens the compose page filled in (RFC 6068: several addresses separated by commas, `to`, `cc`, `bcc`, `subject`, `body`, percent-encoded UTF-8; a `+` stays a `+`), plus `attach=` (or `attachment=`) with a path or `file://` URL for each file another app shares (Fotos uses it). The `.desktop` file registers `x-scheme-handler/mailto`, so the People app's `xdg-open mailto:…` lands here.

Part of Mosaic — see [mosaic-shell](https://github.com/mateusseiboth/mosaic-shell), [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls), [mosaic-people](https://github.com/mateusseiboth/mosaic-people) and [mosaic-messaging](https://github.com/mateusseiboth/mosaic-messaging).

## Building

Needs Rust, Qt 6 (Base, Declarative) and [mosaic-controls](https://github.com/mateusseiboth/mosaic-controls) next to this repository. TLS is rustls with the `ring` provider and the Mozilla roots (`webpki-roots`), so no OpenSSL is needed:

```sh
git clone https://github.com/mateusseiboth/mosaic-controls
git clone https://github.com/mateusseiboth/mosaic-mail
cd mosaic-mail
cargo run                         # your accounts
MOSAIC_MAIL_DEMO=1 cargo run      # made-up account, folders and mail, no network, nothing saved
cargo test                        # parsing, HTML to text, conversations, replies, mailto, dates, cache
cargo test -- --ignored           # reads the Secret Service (read-only) and a TLS IMAP greeting
```

Install `target/release/mosaic-mail` in `PATH` and `dist/org.mosaic.Mail.desktop` in `/usr/share/applications`.

## Not affiliated with Microsoft

Independent project inspired by the Windows Phone design; not affiliated with or endorsed by Microsoft. Windows Phone is a trademark of Microsoft Corporation.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
