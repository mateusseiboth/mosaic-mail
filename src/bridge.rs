//! `Mail` QML element: a conta e a pasta abertas, as quatro listas do pivot
//! como JSON e as ações (ler, sinalizar, excluir, responder, enviar,
//! adicionar conta). A rede fica na thread do worker; o resultado volta
//! para esta thread pela fila do Qt.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("app_id.h");
        fn set_desktop_file_name(name: &QString);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, demo)]
        #[qproperty(bool, has_account)]
        #[qproperty(QString, account_id)]
        /// O nome da conta, para o título.
        #[qproperty(QString, account_title)]
        #[qproperty(QString, account_address)]
        /// A pasta aberta, como no servidor ("INBOX").
        #[qproperty(QString, folder)]
        #[qproperty(QString, folder_title)]
        /// [{name, title, kind, unread}]
        #[qproperty(QString, folders_json)]
        /// [{id, name, address}]
        #[qproperty(QString, accounts_json)]
        /// As linhas de cada página do pivot (listing::Row).
        #[qproperty(QString, all_json)]
        #[qproperty(QString, unread_json)]
        #[qproperty(QString, flagged_json)]
        #[qproperty(QString, urgent_json)]
        /// Conversas agrupadas por assunto.
        #[qproperty(bool, grouped)]
        #[qproperty(bool, syncing)]
        #[qproperty(bool, sending)]
        #[qproperty(bool, verifying)]
        /// "atualizado às 09:12".
        #[qproperty(QString, status)]
        /// O rascunho de `mosaic-mail mailto:...` (JSON), ou "".
        #[qproperty(QString, launch_draft)]
        type Mail = super::MailRust;

        #[qinvokable]
        fn select_account(self: Pin<&mut Mail>, id: &QString);

        #[qinvokable]
        fn select_folder(self: Pin<&mut Mail>, name: &QString);

        /// `manual`: o usuário pediu (erros aparecem na tela).
        #[qinvokable]
        fn sync(self: Pin<&mut Mail>, manual: bool);

        #[qinvokable]
        fn set_grouping(self: Pin<&mut Mail>, on: bool);

        /// A mensagem completa da pasta aberta; "{}" se não existir.
        #[qinvokable]
        fn message_json(self: &Mail, uid: i64) -> QString;

        /// Linhas só com estes UIDs (a página da conversa).
        #[qinvokable]
        fn conversation_json(self: &Mail, uids: &QString) -> QString;

        /// Abriu para ler: fica lida.
        #[qinvokable]
        fn open_message(self: Pin<&mut Mail>, uid: i64);

        /// `uids`: lista JSON.
        #[qinvokable]
        fn set_seen(self: Pin<&mut Mail>, uids: &QString, seen: bool);

        #[qinvokable]
        fn set_flagged(self: Pin<&mut Mail>, uids: &QString, flagged: bool);

        #[qinvokable]
        fn delete_messages(self: Pin<&mut Mail>, uids: &QString);

        /// Rascunho de resposta: `mode` = "reply" | "reply_all" | "forward".
        #[qinvokable]
        fn build_reply(self: &Mail, uid: i64, mode: &QString) -> QString;

        /// Rascunho vazio, com a assinatura.
        #[qinvokable]
        fn new_draft(self: &Mail) -> QString;

        /// Contatos para o que se está digitando num campo de destinatários.
        #[qinvokable]
        fn suggest(self: &Mail, text: &QString) -> QString;

        /// O campo com a sugestão no lugar do que se estava digitando.
        #[qinvokable]
        fn apply_suggestion(self: &Mail, text: &QString, name: &QString, address: &QString) -> QString;

        /// Confere e manda para o worker; `false` (e `failed`) se não vale.
        #[qinvokable]
        fn send(self: Pin<&mut Mail>, draft: &QString) -> bool;

        #[qinvokable]
        fn attachable_files(self: &Mail) -> QString;

        #[qinvokable]
        fn search(self: &Mail, query: &QString) -> QString;

        /// {found, imap_host, imap_port, smtp_host, smtp_port, smtp_security}
        #[qinvokable]
        fn discover(self: &Mail, address: &QString) -> QString;

        /// Confere o formulário e tenta entrar; `account_added` ou `failed`.
        #[qinvokable]
        fn add_account(self: Pin<&mut Mail>, form: &QString, password: &QString);

        /// A conta aberta, para as configurações.
        #[qinvokable]
        fn account_json(self: &Mail) -> QString;

        /// {name, display_name, signature}
        #[qinvokable]
        fn update_account(self: Pin<&mut Mail>, changes: &QString);

        #[qinvokable]
        fn remove_account(self: Pin<&mut Mail>, id: &QString);

        #[qsignal]
        fn failed(self: Pin<&mut Mail>, message: &QString);

        #[qsignal]
        fn sent(self: Pin<&mut Mail>);

        #[qsignal]
        fn account_added(self: Pin<&mut Mail>);
    }

    impl cxx_qt::Threading for Mail {}
    impl cxx_qt::Initialize for Mail {}
}

use core::pin::Pin;
use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde::{Deserialize, Serialize};

use crate::account::{Account, AccountForm, build_account};
use crate::address::{Address, format_address};
use crate::alerts::build_alert;
use crate::cache::{FolderUpdate, known_uids, merge_folder};
use crate::contacts::{Suggestion, find_suggestions, last_token, parse_contacts, replace_last_token};
use crate::date::{format_clock, format_full_date, local_offset};
use crate::discovery::{discover, guess_servers, saves_sent_copy};
use crate::draft::{Draft, ReplyContext, ReplyMode, build_reply};
use crate::files::{FileEntry, format_size, list_attachable_files};
use crate::folders::{Folder, FolderKind, find_folder};
use crate::listing::{Clock, Filter, Row, build_rows, search_rows};
use crate::mailto::{find_mailto_arg, parse_mailto};
use crate::message::Message;
use crate::notify::send_notification;
use crate::outgoing::build_outgoing;
use crate::store::{Store, data_dir, home_dir};
use crate::worker::{self, Done, Job};
use crate::{demo, secrets};

const INBOX: &str = "INBOX";
const MAX_SUGGESTIONS: usize = 5;
const DEMO_ACCOUNT: &str = "No modo de demonstração nenhuma conta é adicionada.";

#[derive(Default)]
pub struct MailRust {
    demo: bool,
    has_account: bool,
    account_id: QString,
    account_title: QString,
    account_address: QString,
    folder: QString,
    folder_title: QString,
    folders_json: QString,
    accounts_json: QString,
    all_json: QString,
    unread_json: QString,
    flagged_json: QString,
    urgent_json: QString,
    grouped: bool,
    syncing: bool,
    sending: bool,
    verifying: bool,
    status: QString,
    launch_draft: QString,
    store: Store,
    jobs: Option<Sender<Job>>,
    /// A sincronização em andamento foi pedida pelo usuário.
    manual_sync: bool,
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn clock() -> Clock {
    Clock { now: now(), offset: local_offset() }
}

fn to_json<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "[]".to_string())
}

fn qjson<T: Serialize + ?Sized>(value: &T) -> QString {
    QString::from(&to_json(value))
}

fn parse_uids(text: &QString) -> Vec<u32> {
    serde_json::from_str(&text.to_string()).unwrap_or_default()
}

fn to_uid(uid: i64) -> u32 {
    u32::try_from(uid).unwrap_or(0)
}

/// O que a página de leitura recebe.
#[derive(Serialize)]
struct MessageView<'a> {
    #[serde(flatten)]
    message: &'a Message,
    sender: &'a str,
    sender_address: &'a str,
    date_text: String,
    to_text: String,
    cc_text: String,
    files: Vec<FileRow>,
}

#[derive(Serialize)]
struct FileRow {
    name: String,
    size: String,
}

#[derive(Serialize)]
struct AccountRow<'a> {
    id: &'a str,
    name: &'a str,
    address: &'a str,
}

#[derive(Serialize)]
struct Discovered {
    found: bool,
    imap_host: String,
    imap_port: u16,
    smtp_host: String,
    smtp_port: u16,
    smtp_security: crate::discovery::Security,
}

#[derive(Deserialize)]
struct AccountChanges {
    name: String,
    display_name: String,
    signature: String,
}

fn join_labels(addresses: &[Address]) -> String {
    addresses.iter().map(|a| a.label()).collect::<Vec<_>>().join(", ")
}

impl cxx_qt::Initialize for qobject::Mail {
    fn initialize(mut self: Pin<&mut Self>) {
        let demo = std::env::var("MOSAIC_MAIL_DEMO").as_deref() == Ok("1");
        self.as_mut().set_demo(demo);
        self.as_mut().set_grouped(true);
        self.as_mut().set_folder(QString::from(INBOX));
        let launch = find_mailto_arg(std::env::args()).and_then(|url| parse_mailto(&url));
        self.as_mut().set_launch_draft(launch.map_or_else(QString::default, |draft| qjson(&draft)));
        let store = match demo {
            true => Store::demo(
                vec![demo::account()],
                vec![(demo::ADDRESS.into(), demo::folders())],
                demo::caches(now()),
                demo::ADDRESS,
            ),
            false => Store::open(),
        };
        self.as_mut().rust_mut().store = store;
        if !demo {
            let qt = self.qt_thread();
            let jobs = worker::spawn(move |done| {
                let _ = qt.queue(move |o| o.on_done(done));
            });
            self.as_mut().rust_mut().jobs = Some(jobs);
        }
        let first = self.store.accounts.first().map(|a| a.id.clone()).unwrap_or_default();
        self.as_mut().select_account(&QString::from(&first));
    }
}

impl qobject::Mail {
    fn current_ids(&self) -> (String, String) {
        (self.account_id.to_string(), self.folder.to_string())
    }

    fn current_account(&self) -> Option<Account> {
        self.store.account(&self.account_id.to_string()).cloned()
    }

    fn queue_job(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
    }

    fn fail(mut self: Pin<&mut Self>, message: &str) {
        self.as_mut().failed(&QString::from(message));
    }

    fn folder_list(mut self: Pin<&mut Self>) -> Vec<Folder> {
        let account = self.account_id.to_string();
        self.as_mut().rust_mut().store.folders(&account).to_vec()
    }

    fn messages(mut self: Pin<&mut Self>) -> Vec<Message> {
        let (account, folder) = self.current_ids();
        self.as_mut().rust_mut().store.folder(&account, &folder).messages.clone()
    }

    fn find_message(&self, uid: u32) -> Option<Message> {
        let (account, folder) = self.current_ids();
        let cached = self.store.cached(&account, &folder)?;
        cached.messages.iter().find(|m| m.uid == uid).cloned()
    }

    /// Recalcula tudo o que a tela mostra.
    fn publish(mut self: Pin<&mut Self>) {
        let accounts: Vec<AccountRow> =
            self.store.accounts.iter().map(|a| AccountRow { id: &a.id, name: &a.name, address: &a.address }).collect();
        let accounts_json = to_json(&accounts);
        self.as_mut().set_accounts_json(QString::from(&accounts_json));
        let account = self.current_account();
        self.as_mut().set_has_account(account.is_some());
        let (title, address) = account.map(|a| (a.name, a.address)).unwrap_or_default();
        self.as_mut().set_account_title(QString::from(&title));
        self.as_mut().set_account_address(QString::from(&address));

        let account_id = self.account_id.to_string();
        let mut folders = self.as_mut().folder_list();
        // As não lidas das pastas já abertas vêm do cache (mudam ao ler).
        for f in folders.iter_mut() {
            let cached = self.store.cached(&account_id, &f.name).filter(|c| !c.messages.is_empty());
            f.unread = cached.map_or(f.unread, |c| c.messages.iter().filter(|m| !m.seen).count() as u32);
        }
        let folder = self.folder.to_string();
        let folder_title =
            folders.iter().find(|f| f.name == folder).map_or_else(|| folder.clone(), |f| f.title.clone());
        self.as_mut().set_folders_json(qjson(&folders));
        self.as_mut().set_folder_title(QString::from(&folder_title));

        let messages = self.as_mut().messages();
        let (grouped, clock) = (self.grouped, clock());
        let rows = |filter| qjson(&build_rows(&messages, filter, grouped, clock));
        self.as_mut().set_all_json(rows(Filter::All));
        self.as_mut().set_unread_json(rows(Filter::Unread));
        self.as_mut().set_flagged_json(rows(Filter::Flagged));
        self.as_mut().set_urgent_json(rows(Filter::Urgent));
    }

    fn select_account(mut self: Pin<&mut Self>, id: &QString) {
        self.as_mut().set_account_id(id.clone());
        self.as_mut().set_folder(QString::from(INBOX));
        self.as_mut().set_status(QString::default());
        self.as_mut().publish();
        self.sync(false);
    }

    fn select_folder(mut self: Pin<&mut Self>, name: &QString) {
        self.as_mut().set_folder(name.clone());
        self.as_mut().publish();
        self.sync(false);
    }

    fn sync(mut self: Pin<&mut Self>, manual: bool) {
        let Some(account) = self.current_account() else { return };
        if self.syncing {
            return;
        }
        if self.demo {
            let status = format!("atualizado às {}", format_clock(now(), local_offset()));
            self.as_mut().set_status(QString::from(&status));
            return;
        }
        let folder = self.folder.to_string();
        let names: Vec<String> = match folder == INBOX {
            true => vec![folder],
            false => vec![folder, INBOX.to_string()],
        };
        let folders = names
            .into_iter()
            .map(|name| {
                let known = known_uids(self.as_mut().rust_mut().store.folder(&account.id, &name));
                (name, known)
            })
            .collect();
        let list_folders = self.as_mut().folder_list().is_empty() || manual;
        self.as_mut().rust_mut().manual_sync = manual;
        self.as_mut().set_syncing(true);
        self.queue_job(Job::Sync { account, folders, list_folders });
    }

    fn set_grouping(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut().set_grouped(on);
        self.publish();
    }

    fn message_json(&self, uid: i64) -> QString {
        let Some(message) = self.find_message(to_uid(uid)) else { return QString::from("{}") };
        let files = message
            .attachments
            .iter()
            .map(|a| FileRow { name: a.name.clone(), size: format_size(a.size as u64) })
            .collect();
        let view = MessageView {
            message: &message,
            sender: message.from.label(),
            sender_address: &message.from.address,
            date_text: format_full_date(message.date, local_offset()),
            to_text: join_labels(&message.to),
            cc_text: join_labels(&message.cc),
            files,
        };
        qjson(&view)
    }

    fn conversation_json(&self, uids: &QString) -> QString {
        let wanted = parse_uids(uids);
        let (account, folder) = self.current_ids();
        let messages: Vec<Message> = self
            .store
            .cached(&account, &folder)
            .map(|c| c.messages.iter().filter(|m| wanted.contains(&m.uid)).cloned().collect())
            .unwrap_or_default();
        let rows: Vec<Row> = build_rows(&messages, Filter::All, false, clock());
        qjson(&rows)
    }

    /// Muda as mensagens no cache, grava e republica.
    fn update_messages(mut self: Pin<&mut Self>, uids: &[u32], change: impl Fn(&mut Message)) {
        let (account, folder) = self.current_ids();
        {
            let mut r = self.as_mut().rust_mut();
            let cached = r.store.folder(&account, &folder);
            cached.messages.iter_mut().filter(|m| uids.contains(&m.uid)).for_each(&change);
            r.store.save_folder(&account, &folder);
        }
        self.publish();
    }

    fn queue_flag(&self, uids: Vec<u32>, flag: &'static str, value: bool) {
        let Some(account) = self.current_account() else { return };
        self.queue_job(Job::SetFlag { account, folder: self.folder.to_string(), uids, flag, value });
    }

    fn open_message(self: Pin<&mut Self>, uid: i64) {
        let uid = to_uid(uid);
        let is_unread = self.find_message(uid).is_some_and(|m| !m.seen);
        if !is_unread {
            return;
        }
        self.queue_flag(vec![uid], "\\Seen", true);
        self.update_messages(&[uid], |m| m.seen = true);
    }

    fn set_seen(self: Pin<&mut Self>, uids: &QString, seen: bool) {
        let uids = parse_uids(uids);
        self.queue_flag(uids.clone(), "\\Seen", seen);
        self.update_messages(&uids, |m| m.seen = seen);
    }

    fn set_flagged(self: Pin<&mut Self>, uids: &QString, flagged: bool) {
        let uids = parse_uids(uids);
        self.queue_flag(uids.clone(), "\\Flagged", flagged);
        self.update_messages(&uids, |m| m.flagged = flagged);
    }

    fn delete_messages(mut self: Pin<&mut Self>, uids: &QString) {
        let uids = parse_uids(uids);
        let (account_id, folder) = self.current_ids();
        let trash = find_folder(&self.as_mut().folder_list(), FolderKind::Trash).map(|f| f.name.clone());
        if let Some(account) = self.current_account() {
            self.queue_job(Job::Delete { account, folder: folder.clone(), uids: uids.clone(), trash });
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.store.folder(&account_id, &folder).messages.retain(|m| !uids.contains(&m.uid));
            r.store.save_folder(&account_id, &folder);
        }
        self.publish();
    }

    fn signature(&self) -> String {
        self.current_account().map(|a| a.signature).unwrap_or_default()
    }

    fn build_reply(&self, uid: i64, mode: &QString) -> QString {
        let (Some(message), Some(mode)) = (self.find_message(to_uid(uid)), ReplyMode::parse(&mode.to_string())) else {
            return QString::from("{}");
        };
        let (own, signature) = (self.account_address.to_string(), self.signature());
        let context = ReplyContext { own_address: &own, signature: &signature, offset: local_offset() };
        qjson(&build_reply(&message, mode, &context))
    }

    fn new_draft(&self) -> QString {
        let signature = self.signature();
        let body = match signature.trim().is_empty() {
            true => String::new(),
            false => format!("\n\n{}", signature.trim()),
        };
        qjson(&Draft { body, ..Draft::default() })
    }

    fn contacts(&self) -> Vec<Suggestion> {
        if self.demo {
            return demo::suggestions();
        }
        std::fs::read_to_string(data_dir().join("contacts.json")).map(|t| parse_contacts(&t)).unwrap_or_default()
    }

    fn suggest(&self, text: &QString) -> QString {
        let text = text.to_string();
        qjson(&find_suggestions(&self.contacts(), last_token(&text), MAX_SUGGESTIONS))
    }

    fn apply_suggestion(&self, text: &QString, name: &QString, address: &QString) -> QString {
        let suggestion = Suggestion { name: name.to_string(), address: address.to_string() };
        QString::from(&replace_last_token(&text.to_string(), &suggestion))
    }

    fn sent_folder(mut self: Pin<&mut Self>, account: &Account) -> Option<String> {
        if saves_sent_copy(&account.address) {
            return None;
        }
        find_folder(&self.as_mut().folder_list(), FolderKind::Sent).map(|f| f.name.clone())
    }

    fn send(mut self: Pin<&mut Self>, draft: &QString) -> bool {
        let Some(account) = self.current_account() else { return false };
        let Ok(draft) = serde_json::from_str::<Draft>(&draft.to_string()) else { return false };
        let from = Address::new(&account.display_name, &account.address);
        if let Err(e) = build_outgoing(&draft, &from, Vec::new()) {
            self.fail(&e.message());
            return false;
        }
        if self.demo {
            self.as_mut().sent();
            return true;
        }
        let sent_folder = self.as_mut().sent_folder(&account);
        self.as_mut().set_sending(true);
        self.queue_job(Job::Send { account, draft, sent_folder });
        true
    }

    fn attachable_files(&self) -> QString {
        if !self.demo {
            return qjson(&list_attachable_files(&home_dir()));
        }
        let fake = [
            ("contrato.pdf", "documentos", 312_400),
            ("planilha-gastos.ods", "documentos", 48_100),
            ("praia.jpg", "imagens", 2_300_000),
        ];
        let files: Vec<FileEntry> = fake
            .iter()
            .map(|(name, folder, size)| FileEntry {
                path: format!("/demo/{name}"),
                name: name.to_string(),
                folder: folder.to_string(),
                size: format_size(*size),
            })
            .collect();
        qjson(&files)
    }

    fn search(&self, query: &QString) -> QString {
        let (account, folder) = self.current_ids();
        let messages = self.store.cached(&account, &folder).map(|c| c.messages.as_slice()).unwrap_or_default();
        qjson(&search_rows(messages, &query.to_string(), clock()))
    }

    fn discover(&self, address: &QString) -> QString {
        let address = address.to_string();
        let found = discover(&address);
        let config = found.clone().unwrap_or_else(|| guess_servers(&address));
        let view = Discovered {
            found: found.is_some(),
            imap_host: config.imap.host,
            imap_port: config.imap.port,
            smtp_host: config.smtp.host,
            smtp_port: config.smtp.port,
            smtp_security: config.smtp.security,
        };
        qjson(&view)
    }

    fn add_account(mut self: Pin<&mut Self>, form: &QString, password: &QString) {
        if self.demo {
            self.fail(DEMO_ACCOUNT);
            return;
        }
        let form: AccountForm = serde_json::from_str(&form.to_string()).unwrap_or_default();
        let account = match build_account(&form, &self.store.accounts) {
            Ok(account) => account,
            Err(e) => {
                self.fail(e.message());
                return;
            }
        };
        if password.is_empty() {
            self.fail("Digite a senha.");
            return;
        }
        self.as_mut().set_verifying(true);
        self.queue_job(Job::Verify { account, password: password.to_string() });
    }

    fn account_json(&self) -> QString {
        self.current_account().map_or_else(|| QString::from("{}"), |a| qjson(&a))
    }

    fn update_account(mut self: Pin<&mut Self>, changes: &QString) {
        let Ok(changes) = serde_json::from_str::<AccountChanges>(&changes.to_string()) else { return };
        let id = self.account_id.to_string();
        {
            let mut r = self.as_mut().rust_mut();
            let Some(account) = r.store.accounts.iter_mut().find(|a| a.id == id) else { return };
            let name = changes.name.trim();
            account.name = if name.is_empty() { account.address.clone() } else { name.to_string() };
            account.display_name = changes.display_name.trim().to_string();
            account.signature = changes.signature.trim_end().to_string();
            r.store.save_accounts();
        }
        self.publish();
    }

    fn remove_account(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        self.as_mut().rust_mut().store.remove_account(&id);
        match self.demo {
            true => {}
            false => self.queue_job(Job::Forget { account_id: id }),
        }
        let first = self.store.accounts.first().map(|a| a.id.clone()).unwrap_or_default();
        self.select_account(&QString::from(&first));
    }

    /// O resultado de um pedido ao worker, já na thread da tela.
    fn on_done(mut self: Pin<&mut Self>, done: Done) {
        match done {
            Done::Idle => {}
            Done::Synced { account_id, folders, updates } => self.on_synced(&account_id, folders, updates),
            Done::SyncFailed { message } => {
                self.as_mut().set_syncing(false);
                if self.manual_sync {
                    self.fail(message);
                }
            }
            Done::Sent => {
                self.as_mut().set_sending(false);
                self.as_mut().sent();
            }
            Done::SendFailed(message) => {
                self.as_mut().set_sending(false);
                self.fail(&message);
            }
            Done::Verified { account, vault } => self.on_verified(account, vault),
            Done::VerifyFailed(message) => {
                self.as_mut().set_verifying(false);
                self.fail(message);
            }
            Done::ActionFailed(message) => self.fail(message),
        }
    }

    fn on_synced(
        mut self: Pin<&mut Self>,
        account_id: &str,
        folders: Option<Vec<Folder>>,
        updates: Vec<(String, FolderUpdate)>,
    ) {
        let mut fresh: Vec<Message> = Vec::new();
        {
            let mut r = self.as_mut().rust_mut();
            for (folder, update) in updates {
                let (merged, unseen) = merge_folder(r.store.folder(account_id, &folder), update);
                if folder == INBOX {
                    fresh.extend(merged.messages.iter().filter(|m| unseen.contains(&m.uid)).cloned());
                }
                *r.store.folder(account_id, &folder) = merged;
                r.store.save_folder(account_id, &folder);
            }
            if let Some(list) = folders {
                r.store.set_folders(account_id, list);
            }
        }
        let refs: Vec<&Message> = fresh.iter().collect();
        if let Some((summary, body)) = build_alert(&refs) {
            send_notification(summary, body);
        }
        let status = format!("atualizado às {}", format_clock(now(), local_offset()));
        self.as_mut().set_status(QString::from(&status));
        self.as_mut().set_syncing(false);
        self.publish();
    }

    fn on_verified(mut self: Pin<&mut Self>, account: Account, vault: secrets::Vault) {
        if vault == secrets::Vault::File {
            eprintln!(
                "mosaic-mail: senha de {} guardada em arquivo (sem Secret Service)",
                format_address(&Address::new("", &account.address))
            );
        }
        let id = account.id.clone();
        {
            let mut r = self.as_mut().rust_mut();
            r.store.accounts.push(account);
            r.store.save_accounts();
        }
        self.as_mut().set_verifying(false);
        self.as_mut().select_account(&QString::from(&id));
        self.as_mut().account_added();
    }
}
