//! Senhas das contas. Primeiro o Secret Service da sessão
//! (org.freedesktop.secrets: GNOME Keyring, KWallet, KeePassXC), na coleção
//! padrão, com os atributos `application=org.mosaic.Mail` e `account=<id>`.
//! Se ele não existir ou a coleção estiver trancada, o arquivo
//! passwords.json (0600) na pasta do app.

use std::collections::{BTreeMap, HashMap};
use std::fs;

use zbus::{Connection, OwnedObjectPath, OwnedVariant, Variant};

use crate::passwords::{parse_passwords, serialize_passwords};
use crate::store::{mail_dir, write_private};

const APP: &str = "org.mosaic.Mail";
const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const SERVICE_IFACE: &str = "org.freedesktop.Secret.Service";
const COLLECTION_IFACE: &str = "org.freedesktop.Secret.Collection";
const ITEM_IFACE: &str = "org.freedesktop.Secret.Item";
const DEFAULT_COLLECTION: &str = "/org/freedesktop/secrets/aliases/default";
const PASSWORDS_FILE: &str = "passwords.json";

/// Onde a senha ficou guardada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vault {
    Keyring,
    File,
}

/// (sessão, parâmetros, valor, tipo): o `Secret` da especificação.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

fn attributes(account_id: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", APP), ("account", account_id)])
}

/// Uma conexão com sessão "plain" aberta (o segredo vai pelo barramento da
/// própria sessão do usuário).
struct Keyring {
    conn: Connection,
    session: OwnedObjectPath,
}

impl Keyring {
    fn open() -> zbus::Result<Self> {
        zbus::block_on(async {
            let conn = Connection::session().await?;
            let reply = conn
                .call_method(
                    Some(SERVICE),
                    SERVICE_PATH,
                    Some(SERVICE_IFACE),
                    "OpenSession",
                    &("plain", Variant::from("")),
                )
                .await?;
            let (_, session): (OwnedVariant, OwnedObjectPath) = reply.body().deserialize()?;
            Ok(Self { conn, session })
        })
    }

    fn find_items(&self, account_id: &str) -> zbus::Result<Vec<OwnedObjectPath>> {
        zbus::block_on(async {
            let reply = self
                .conn
                .call_method(
                    Some(SERVICE),
                    SERVICE_PATH,
                    Some(SERVICE_IFACE),
                    "SearchItems",
                    &(attributes(account_id),),
                )
                .await?;
            let (unlocked, _locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = reply.body().deserialize()?;
            Ok(unlocked)
        })
    }

    fn read(&self, account_id: &str) -> zbus::Result<Option<String>> {
        let Some(item) = self.find_items(account_id)?.into_iter().next() else { return Ok(None) };
        zbus::block_on(async {
            let reply = self
                .conn
                .call_method(Some(SERVICE), item.as_str(), Some(ITEM_IFACE), "GetSecret", &(&self.session,))
                .await?;
            let (_, _, value, _): Secret = reply.body().deserialize()?;
            Ok(Some(String::from_utf8_lossy(&value).into_owned()))
        })
    }

    /// Grava (ou troca) o item. Coleção trancada pede confirmação: aí não
    /// grava e devolve erro, para cair no arquivo.
    fn write(&self, account_id: &str, label: &str, password: &str) -> zbus::Result<()> {
        let attrs = attributes(account_id);
        let properties: HashMap<&str, Variant> = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", Variant::from(label)),
            ("org.freedesktop.Secret.Item.Attributes", Variant::from(attrs)),
        ]);
        let secret = (&self.session, Vec::<u8>::new(), password.as_bytes().to_vec(), "text/plain; charset=utf8");
        zbus::block_on(async {
            let reply = self
                .conn
                .call_method(
                    Some(SERVICE),
                    DEFAULT_COLLECTION,
                    Some(COLLECTION_IFACE),
                    "CreateItem",
                    &(properties, secret, true),
                )
                .await?;
            let (_, prompt): (OwnedObjectPath, OwnedObjectPath) = reply.body().deserialize()?;
            match prompt.as_str() {
                "/" => Ok(()),
                _ => Err(zbus::Error::Failure("chaveiro trancado".into())),
            }
        })
    }

    fn delete(&self, account_id: &str) -> zbus::Result<()> {
        for item in self.find_items(account_id)? {
            zbus::block_on(self.conn.call_method(Some(SERVICE), item.as_str(), Some(ITEM_IFACE), "Delete", &()))?;
        }
        Ok(())
    }
}

fn read_file() -> BTreeMap<String, String> {
    fs::read_to_string(mail_dir().join(PASSWORDS_FILE)).map(|t| parse_passwords(&t)).unwrap_or_default()
}

fn write_file(passwords: &BTreeMap<String, String>) -> std::io::Result<()> {
    let path = mail_dir().join(PASSWORDS_FILE);
    if passwords.is_empty() {
        let _ = fs::remove_file(&path);
        return Ok(());
    }
    write_private(&path, &serialize_passwords(passwords))
}

fn save_to_file(account_id: &str, password: &str) -> Result<Vault, String> {
    let mut passwords = read_file();
    passwords.insert(account_id.to_string(), password.to_string());
    write_file(&passwords).map(|()| Vault::File).map_err(|e| e.to_string())
}

/// Guarda a senha: no chaveiro se der, senão no arquivo 0600.
pub fn save_password(account_id: &str, label: &str, password: &str) -> Result<Vault, String> {
    let saved = Keyring::open().and_then(|k| k.write(account_id, label, password));
    match saved {
        Ok(()) => {
            remove_from_file(account_id);
            Ok(Vault::Keyring)
        }
        Err(e) => {
            eprintln!("mosaic-mail: Secret Service: {e}; usando {PASSWORDS_FILE}");
            save_to_file(account_id, password)
        }
    }
}

pub fn load_password(account_id: &str) -> Option<String> {
    let from_keyring = Keyring::open().and_then(|k| k.read(account_id)).ok().flatten();
    from_keyring.or_else(|| read_file().remove(account_id))
}

fn remove_from_file(account_id: &str) {
    let mut passwords = read_file();
    if passwords.remove(account_id).is_some() {
        let _ = write_file(&passwords);
    }
}

pub fn delete_password(account_id: &str) {
    if let Err(e) = Keyring::open().and_then(|k| k.delete(account_id)) {
        eprintln!("mosaic-mail: Secret Service: {e}");
    }
    remove_from_file(account_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Só leitura: abre a sessão e procura uma conta que não existe. Roda
    /// com `cargo test -- --ignored` numa sessão com chaveiro.
    #[test]
    #[ignore]
    fn keyring_session_opens_and_searches() {
        let keyring = Keyring::open().expect("Secret Service");
        assert!(keyring.read("conta-que-nao-existe@mosaic.invalid").unwrap().is_none());
    }
}
