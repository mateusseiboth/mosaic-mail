//! Arquivos do app em ~/.local/share/mosaic/mail/ (ou $XDG_DATA_HOME):
//! accounts.json, e por conta <conta>/folders.json e <conta>/<pasta>.json
//! (o cache). Gravação atômica. No modo demo nada é lido nem gravado.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::account::{Account, parse_accounts, serialize_accounts};
use crate::cache::{CachedFolder, folder_file_name, parse_folder, serialize_folder};
use crate::folders::Folder;

const ACCOUNTS_FILE: &str = "accounts.json";
const FOLDERS_FILE: &str = "folders.json";

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

pub fn home_dir() -> PathBuf {
    home()
}

/// $XDG_DATA_HOME/mosaic ou ~/.local/share/mosaic.
pub fn data_dir() -> PathBuf {
    std::env::var("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".local/share")).join("mosaic")
}

pub fn mail_dir() -> PathBuf {
    data_dir().join("mail")
}

/// A pasta de uma conta: o id com o mesmo escape dos nomes de pasta.
fn account_dir(account_id: &str) -> PathBuf {
    let file = folder_file_name(account_id);
    mail_dir().join(file.trim_end_matches(".json"))
}

/// Grava num temporário ao lado e renomeia: quem lê nunca vê meio arquivo.
/// `mode` é a permissão do arquivo novo (0o600 para segredos).
fn write_with_mode(path: &Path, text: &str, mode: u32) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| io::Error::other("caminho sem pasta"))?;
    fs::create_dir_all(dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let written =
        fs::OpenOptions::new().write(true).create(true).truncate(true).mode(mode).open(&tmp).and_then(|mut file| {
            file.set_permissions(fs::Permissions::from_mode(mode))?;
            file.write_all(text.as_bytes())?;
            file.sync_all()
        });
    if let Err(e) = written.and_then(|()| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    write_with_mode(path, text, 0o644)
}

pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    write_with_mode(path, text, 0o600)
}

fn log_error(path: &Path, error: &io::Error) {
    eprintln!("mosaic-mail: {}: {error}", path.display());
}

/// Contas, pastas e o cache das pastas já abertas.
#[derive(Debug, Default)]
pub struct Store {
    pub accounts: Vec<Account>,
    folders: HashMap<String, Vec<Folder>>,
    cache: HashMap<(String, String), CachedFolder>,
    demo: bool,
}

impl Store {
    pub fn open() -> Self {
        let path = mail_dir().join(ACCOUNTS_FILE);
        let accounts = fs::read_to_string(&path).ok().and_then(|t| parse_accounts(&t)).unwrap_or_default();
        Self { accounts, ..Self::default() }
    }

    /// Um store só em memória, já preenchido (modo demo).
    pub fn demo(
        accounts: Vec<Account>,
        folders: Vec<(String, Vec<Folder>)>,
        cache: Vec<CachedFolder>,
        account_id: &str,
    ) -> Self {
        let cache = cache.into_iter().map(|c| ((account_id.to_string(), c.folder.clone()), c)).collect();
        Self { accounts, folders: folders.into_iter().collect(), cache, demo: true }
    }

    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn save_accounts(&self) {
        if self.demo {
            return;
        }
        let path = mail_dir().join(ACCOUNTS_FILE);
        if let Err(e) = write_atomic(&path, &serialize_accounts(&self.accounts)) {
            log_error(&path, &e);
        }
    }

    pub fn folders(&mut self, account_id: &str) -> &[Folder] {
        let demo = self.demo;
        self.folders.entry(account_id.to_string()).or_insert_with(|| match demo {
            true => Vec::new(),
            false => load_folders(account_id),
        })
    }

    pub fn set_folders(&mut self, account_id: &str, folders: Vec<Folder>) {
        self.folders.insert(account_id.to_string(), folders);
        if self.demo {
            return;
        }
        let path = account_dir(account_id).join(FOLDERS_FILE);
        let text = serde_json::to_string(&self.folders[account_id]).unwrap_or_default();
        if let Err(e) = write_atomic(&path, &text) {
            log_error(&path, &e);
        }
    }

    /// O cache da pasta se já foi carregado.
    pub fn cached(&self, account_id: &str, folder: &str) -> Option<&CachedFolder> {
        self.cache.get(&(account_id.to_string(), folder.to_string()))
    }

    /// O cache da pasta, lido do disco na primeira vez.
    pub fn folder(&mut self, account_id: &str, folder: &str) -> &mut CachedFolder {
        let demo = self.demo;
        self.cache.entry((account_id.to_string(), folder.to_string())).or_insert_with(|| match demo {
            true => CachedFolder::new(folder),
            false => load_cached(account_id, folder),
        })
    }

    pub fn save_folder(&mut self, account_id: &str, folder: &str) {
        if self.demo {
            return;
        }
        let text = serialize_folder(self.folder(account_id, folder));
        let path = account_dir(account_id).join(folder_file_name(folder));
        if let Err(e) = write_atomic(&path, &text) {
            log_error(&path, &e);
        }
    }

    /// Esquece a conta e apaga os arquivos dela.
    pub fn remove_account(&mut self, account_id: &str) {
        self.accounts.retain(|a| a.id != account_id);
        self.folders.remove(account_id);
        self.cache.retain(|(account, _), _| account != account_id);
        if self.demo {
            return;
        }
        self.save_accounts();
        let dir = account_dir(account_id);
        if let Err(e) = fs::remove_dir_all(&dir) {
            log_error(&dir, &e);
        }
    }
}

fn load_folders(account_id: &str) -> Vec<Folder> {
    let path = account_dir(account_id).join(FOLDERS_FILE);
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn load_cached(account_id: &str, folder: &str) -> CachedFolder {
    let path = account_dir(account_id).join(folder_file_name(folder));
    fs::read_to_string(path).ok().and_then(|t| parse_folder(&t)).unwrap_or_else(|| CachedFolder::new(folder))
}
