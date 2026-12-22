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

fn validate_name(name: &str) -> Result<String, String> {
    let value = name.trim();
    if value.is_empty() || value == "." || value == ".." {
        return Err("Nom de fichier invalide.".into());
    }
    if value.chars().any(|c| matches!(c, '/' | '\\' | ':' | '\0')) {
        return Err("Le nom ne doit pas contenir de séparateur ni de caractère réservé.".into());
    }
    Ok(value.to_string())
}

fn copy_directory(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir(destination).map_err(|e| format!("Création de {} impossible : {e}", destination.display()))?;
    for item in fs::read_dir(source).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        let from = item.path();
        let to = destination.join(item.file_name());
        let kind = fs::symlink_metadata(&from).map_err(|e| e.to_string())?.file_type();
        if kind.is_symlink() {
            return Err(format!("Copie interrompue : lien symbolique non pris en charge ({})", from.display()));
        } else if kind.is_dir() {
            copy_directory(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to).map_err(|e| format!("Copie de {} impossible : {e}", from.display()))?;
        }
    }
    Ok(())
}

fn copy_entry(source: &Path, destination: &Path) -> Result<(), String> {
    if source.is_dir() {
        if let Err(error) = copy_directory(source, destination) {
            let _ = fs::remove_dir_all(destination);
            return Err(error);
        }
    } else {
        fs::copy(source, destination).map_err(|e| format!("Copie impossible : {e}"))?;
    }
    Ok(())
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
        let item = match item { Ok(value) => value, Err(_) => continue };
        let item_path = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        let metadata = match item.metadata() { Ok(value) => value, Err(_) => continue };
        let hidden = name.starts_with('.');
        if hidden && !show_hidden { continue; }
        let modified = metadata.modified().ok()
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
    entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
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
        (b'A'..=b'Z').filter_map(|letter| {
            let drive = format!("{}:\\", letter as char);
            Path::new(&drive).is_dir().then_some(drive)
        }).collect()
    }
    #[cfg(not(windows))]
    { vec!["/".to_string()] }
}

#[tauri::command]
fn create_directory(parent: String, name: String) -> Result<String, String> {
    let name = validate_name(&name)?;
    let parent = PathBuf::from(parent).canonicalize().map_err(|e| e.to_string())?;
    if !parent.is_dir() { return Err("Le dossier parent est invalide.".into()); }
    let destination = parent.join(name);
    if destination.exists() { return Err("Un élément portant ce nom existe déjà.".into()); }
    fs::create_dir(&destination).map_err(|e| format!("Création impossible : {e}"))?;
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
fn rename_path(path: String, new_name: String) -> Result<String, String> {
    let name = validate_name(&new_name)?;
    let source = PathBuf::from(path).canonicalize().map_err(|e| e.to_string())?;
    let parent = source.parent().ok_or("Impossible de renommer la racine d'un lecteur.")?;
    let destination = parent.join(name);
    if destination.exists() { return Err("Un élément portant ce nom existe déjà.".into()); }
    fs::rename(&source, &destination).map_err(|e| format!("Renommage impossible : {e}"))?;
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
fn copy_path(source: String, destination_dir: String) -> Result<String, String> {
    let source = PathBuf::from(source).canonicalize().map_err(|e| e.to_string())?;
    let destination_dir = PathBuf::from(destination_dir).canonicalize().map_err(|e| e.to_string())?;
    if !destination_dir.is_dir() { return Err("La destination n'est pas un dossier.".into()); }
    if source == destination_dir || (source.is_dir() && destination_dir.starts_with(&source)) {
        return Err("Impossible de copier un dossier dans lui-même ou dans l'un de ses sous-dossiers.".into());
    }
    let name = source.file_name().ok_or("Source invalide.")?;
    let destination = destination_dir.join(name);
    if destination.exists() { return Err(format!("La destination existe déjà : {}", destination.display())); }
    copy_entry(&source, &destination)?;
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
fn move_path(source: String, destination_dir: String) -> Result<String, String> {
    let source = PathBuf::from(source).canonicalize().map_err(|e| e.to_string())?;
    let destination_dir = PathBuf::from(destination_dir).canonicalize().map_err(|e| e.to_string())?;
    if !destination_dir.is_dir() { return Err("La destination n'est pas un dossier.".into()); }
    if source == destination_dir || (source.is_dir() && destination_dir.starts_with(&source)) {
        return Err("Impossible de déplacer un dossier dans lui-même ou dans l'un de ses sous-dossiers.".into());
    }
    let name = source.file_name().ok_or("Source invalide.")?;
    let destination = destination_dir.join(name);
    if destination.exists() { return Err(format!("La destination existe déjà : {}", destination.display())); }
    if let Err(rename_error) = fs::rename(&source, &destination) {
        copy_entry(&source, &destination).map_err(|copy_error| {
            format!("Déplacement impossible ({rename_error}). Copie de secours impossible : {copy_error}")
        })?;
        if let Err(trash_error) = trash::delete(&source) {
            if destination.is_dir() { let _ = fs::remove_dir_all(&destination); }
            else { let _ = fs::remove_file(&destination); }
            return Err(format!("Copie effectuée mais mise à la corbeille de la source impossible : {trash_error}"));
        }
    }
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
fn delete_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(path).canonicalize().map_err(|e| e.to_string())?;
    if target.parent().is_none() { return Err("La racine d'un lecteur ne peut pas être supprimée.".into()); }
    trash::delete(&target).map_err(|e| format!("Mise à la corbeille impossible : {e}"))
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_directory, get_drives, create_directory, rename_path, copy_path, move_path, delete_path
        ])
        .run(tauri::generate_context!())
        .expect("Erreur au démarrage de MRS Explorer");
}
