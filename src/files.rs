//! Arquivos para anexar: os das pastas Documentos, Imagens e Downloads, o
//! mais recente primeiro, e o tamanho em texto ("1,2 MB").

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

/// Pastas onde a tela de anexar procura (o primeiro nome que existir).
const FOLDERS: [(&str, &[&str]); 3] = [
    ("documentos", &["Documentos", "Documents"]),
    ("imagens", &["Imagens", "Pictures"]),
    ("downloads", &["Downloads"]),
];
const MAX_FILES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileEntry {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub size: String,
}

/// "820 bytes", "12 KB", "1,2 MB", "3,4 GB".
pub fn format_size(bytes: u64) -> String {
    const UNITS: [(u64, &str); 3] = [(1 << 30, "GB"), (1 << 20, "MB"), (1 << 10, "KB")];
    let Some((size, unit)) = UNITS.iter().find(|(size, _)| bytes >= *size) else {
        return format!("{bytes} bytes");
    };
    let tenths = (bytes * 10 + size / 2) / size;
    match (unit, tenths % 10) {
        (&"KB", _) | (_, 0) => format!("{} {unit}", (tenths + 5) / 10),
        _ => format!("{},{} {unit}", tenths / 10, tenths % 10),
    }
}

/// O nome do arquivo de um caminho.
pub fn file_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn find_folder(home: &Path, names: &[&str]) -> Option<PathBuf> {
    names.iter().map(|n| home.join(n)).find(|p| p.is_dir())
}

/// Os arquivos (sem os ocultos) das pastas conhecidas da pasta pessoal.
pub fn list_attachable_files(home: &Path) -> Vec<FileEntry> {
    let mut found: Vec<(SystemTime, FileEntry)> = Vec::new();
    for (label, names) in FOLDERS {
        let Some(dir) = find_folder(home, names) else { continue };
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(meta) = entry.metadata() else { continue };
            if name.starts_with('.') || !meta.is_file() {
                continue;
            }
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let path = entry.path().to_string_lossy().into_owned();
            found.push((modified, FileEntry { path, name, folder: label.to_string(), size: format_size(meta.len()) }));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().take(MAX_FILES).map(|(_, entry)| entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_in_portuguese() {
        assert_eq!(format_size(0), "0 bytes");
        assert_eq!(format_size(820), "820 bytes");
        assert_eq!(format_size(12_288), "12 KB");
        assert_eq!(format_size(1_258_291), "1,2 MB");
        assert_eq!(format_size(3_650_722_202), "3,4 GB");
    }

    #[test]
    fn file_name_of_a_path() {
        assert_eq!(file_name("/home/a/Documentos/nota fiscal.pdf"), "nota fiscal.pdf");
        assert_eq!(file_name(""), "");
    }
}
