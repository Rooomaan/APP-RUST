use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileEntry {
    name: String,
    path: String,
    is_dir: bool,
    is_hidden: bool,
    size: Option<u64>,
    modified: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DirectoryResult {
    path: String,
    parent: Option<String>,
    entries: Vec<FileEntry>,
}

#[tauri::command]
fn list_directory(path: String, show_hidden: bool) -> Result<DirectoryResult, String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err("Ce chemin n'existe pas.".into());
    }
    if !target.is_dir() {
        return Err("Le chemin indiqué n'est pas un dossier.".into());
    }

    let canonical = target.canonicalize().map_err(|e| e.to_string())?;
    let mut entries = Vec::new();

    for item in fs::read_dir(&canonical).map_err(|e| e.to_string())? {
        let item = match item {
            Ok(value) => value,
            Err(_) => continue,
        };
        let item_path = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        let metadata = match item.metadata() {
            Ok(value) => value,
            Err(_) => continue,
        };

        let hidden = name.starts_with('.');
        if hidden && !show_hidden {
            continue;
        }

        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_secs());

        entries.push(FileEntry {
            name,
            path: item_path.to_string_lossy().to_string(),
            is_dir: metadata.is_dir(),
            is_hidden: hidden,
            size: if metadata.is_file() { Some(metadata.len()) } else { None },
            modified,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(DirectoryResult {
        path: canonical.to_string_lossy().to_string(),
        parent: canonical.parent().map(|p| p.to_string_lossy().to_string()),
        entries,
    })
}

#[tauri::command]
fn get_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        (b'A'..=b'Z')
            .filter_map(|letter| {
                let drive = format!("{}:\\", letter as char);
                Path::new(&drive).is_dir().then_some(drive)
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec!["/".to_string()]
    }
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![list_directory, get_drives])
        .run(tauri::generate_context!())
        .expect("Erreur au démarrage de MRS Explorer");
}
