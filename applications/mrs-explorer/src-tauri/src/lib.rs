use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use tauri::{Emitter, State};

#[derive(Default)]
struct TransferRegistry(Mutex<HashMap<String, Arc<TransferControl>>>);

struct TransferControl {
    cancelled: AtomicBool,
    paused: AtomicBool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransferRequest {
    id: String,
    source: String,
    destination_dir: String,
    mode: String,
    conflict_action: String,
    destination_name: Option<String>,
}

struct CopyProgress<'a> {
    control: &'a TransferControl,
    app: &'a tauri::AppHandle,
    id: &'a str,
    total: u64,
    transferred: &'a mut u64,
    started: Instant,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TransferProgress {
    id: String,
    phase: String,
    current_file: String,
    transferred: u64,
    total: u64,
    bytes_per_second: u64,
    percent: f64,
    elapsed_ms: u64,
}

fn emit_transfer(
    app: &tauri::AppHandle,
    id: &str,
    phase: &str,
    current: &str,
    transferred: u64,
    total: u64,
    started: Instant,
) {
    let elapsed = started.elapsed();
    let seconds = elapsed.as_secs_f64().max(0.001);
    let _ = app.emit(
        "mrs-transfer-progress",
        TransferProgress {
            id: id.to_string(),
            phase: phase.to_string(),
            current_file: current.to_string(),
            transferred,
            total,
            bytes_per_second: (transferred as f64 / seconds) as u64,
            percent: if total == 0 {
                if phase == "completed" {
                    100.0
                } else {
                    0.0
                }
            } else {
                (transferred as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
            },
            elapsed_ms: elapsed.as_millis() as u64,
        },
    );
}

fn check_transfer(control: &TransferControl) -> Result<(), String> {
    while control.paused.load(Ordering::Relaxed) {
        if control.cancelled.load(Ordering::Relaxed) {
            return Err("Transfert annulé.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    if control.cancelled.load(Ordering::Relaxed) {
        return Err("Transfert annulé.".into());
    }
    Ok(())
}

fn total_bytes(path: &Path, control: &TransferControl) -> Result<u64, String> {
    check_transfer(control)?;
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "Lien symbolique non pris en charge : {}",
            path.display()
        ));
    }
    if metadata.is_file() {
        return Ok(metadata.len());
    }
    let mut total = 0u64;
    for item in fs::read_dir(path).map_err(|e| e.to_string())? {
        total = total.saturating_add(total_bytes(
            &item.map_err(|e| e.to_string())?.path(),
            control,
        )?);
    }
    Ok(total)
}

fn copy_with_progress(
    source: &Path,
    destination: &Path,
    progress: &mut CopyProgress<'_>,
) -> Result<(), String> {
    check_transfer(progress.control)?;
    let metadata = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if metadata.file_type().is_symlink() {
        return Err(format!(
            "Lien symbolique non pris en charge : {}",
            source.display()
        ));
    }
    if metadata.is_dir() {
        fs::create_dir(destination).map_err(|e| format!("Création impossible : {e}"))?;
        for item in fs::read_dir(source).map_err(|e| e.to_string())? {
            let item = item.map_err(|e| e.to_string())?;
            copy_with_progress(
                &item.path(),
                &destination.join(item.file_name()),
                progress,
            )?;
        }
    } else {
        let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
        let mut output = fs::File::create(destination).map_err(|e| e.to_string())?;
        let mut buffer = vec![0u8; 1024 * 1024];
        loop {
            check_transfer(progress.control)?;
            let count = input.read(&mut buffer).map_err(|e| e.to_string())?;
            if count == 0 {
                break;
            }
            output
                .write_all(&buffer[..count])
                .map_err(|e| e.to_string())?;
            *progress.transferred = progress.transferred.saturating_add(count as u64);
            emit_transfer(
                progress.app,
                progress.id,
                if progress.control.paused.load(Ordering::Relaxed) {
                    "paused"
                } else {
                    "running"
                },
                &source.to_string_lossy(),
                *progress.transferred,
                progress.total,
                progress.started,
            );
        }
        output.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewResult {
    kind: String,
    mime: String,
    content: String,
    size: u64,
    truncated: bool,
    message: String,
}

#[tauri::command]
fn preview_file(path: String) -> Result<PreviewResult, String> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};

    const MAX_TEXT_BYTES: u64 = 1024 * 1024;
    const MAX_MEDIA_BYTES: u64 = 24 * 1024 * 1024;

    let target = PathBuf::from(path)
        .canonicalize()
        .map_err(|e| format!("Fichier inaccessible : {e}"))?;
    let metadata = fs::metadata(&target).map_err(|e| e.to_string())?;
    if !metadata.is_file() {
        return Err("L’aperçu est réservé aux fichiers.".into());
    }
    let size = metadata.len();
    let ext = target
        .extension()
        .map(|value| value.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let (kind, mime) = match ext.as_str() {
        "png" => ("image", "image/png"),
        "jpg" | "jpeg" => ("image", "image/jpeg"),
        "gif" => ("image", "image/gif"),
        "webp" => ("image", "image/webp"),
        "bmp" => ("image", "image/bmp"),
        "ico" => ("image", "image/x-icon"),
        "pdf" => ("pdf", "application/pdf"),
        "mp4" | "m4v" => ("video", "video/mp4"),
        "webm" => ("video", "video/webm"),
        "mov" => ("video", "video/quicktime"),
        "mp3" => ("audio", "audio/mpeg"),
        "wav" => ("audio", "audio/wav"),
        "ogg" => ("audio", "audio/ogg"),
        "flac" => ("audio", "audio/flac"),
        "m4a" => ("audio", "audio/mp4"),
        "aac" => ("audio", "audio/aac"),
        "txt" | "md" | "markdown" | "rs" | "toml" | "json" | "jsonc" | "yaml" | "yml" | "xml"
        | "html" | "css" | "js" | "jsx" | "ts" | "tsx" | "py" | "java" | "c" | "h" | "cpp"
        | "hpp" | "cs" | "go" | "php" | "rb" | "sh" | "bat" | "ps1" | "sql" | "log" | "ini"
        | "cfg" | "conf" | "env" | "gitignore" | "dockerfile" | "makefile" | "csv" | "tsv"
        | "svg" | "svelte" | "vue" | "rsx" | "kt" | "swift" | "dart" | "lua" | "r" | "ipynb" => {
            ("text", "text/plain; charset=utf-8")
        }
        _ => ("unsupported", "application/octet-stream"),
    };

    if kind == "unsupported" {
        return Ok(PreviewResult { kind: kind.into(), mime: mime.into(), content: String::new(), size, truncated: false, message: "Aucun aperçu intégré pour ce format. Les propriétés du fichier restent disponibles.".into() });
    }

    if kind == "text" {
        let read_len = size.min(MAX_TEXT_BYTES) as usize;
        let mut file = fs::File::open(&target).map_err(|e| e.to_string())?;
        let mut bytes = vec![0u8; read_len];
        file.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        let mut content = String::from_utf8_lossy(&bytes).into_owned();
        if content.contains('\0') {
            return Ok(PreviewResult {
                kind: "unsupported".into(),
                mime: "application/octet-stream".into(),
                content: String::new(),
                size,
                truncated: false,
                message: "Ce fichier ne semble pas être du texte lisible.".into(),
            });
        }
        let truncated = size > MAX_TEXT_BYTES;
        if truncated {
            content.push_str("\n\n… Aperçu limité au premier Mo.");
        }
        return Ok(PreviewResult {
            kind: kind.into(),
            mime: mime.into(),
            content,
            size,
            truncated,
            message: String::new(),
        });
    }

    if size > MAX_MEDIA_BYTES {
        return Ok(PreviewResult {
            kind: "unsupported".into(),
            mime: mime.into(),
            content: String::new(),
            size,
            truncated: false,
            message: "Fichier trop volumineux pour l’aperçu intégré (limite : 24 Mo).".into(),
        });
    }

    let bytes = fs::read(&target).map_err(|e| format!("Lecture impossible : {e}"))?;
    Ok(PreviewResult {
        kind: kind.into(),
        mime: mime.into(),
        content: STANDARD.encode(bytes),
        size,
        truncated: false,
        message: String::new(),
    })
}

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
    fs::create_dir(destination)
        .map_err(|e| format!("Création de {} impossible : {e}", destination.display()))?;
    for item in fs::read_dir(source).map_err(|e| e.to_string())? {
        let item = item.map_err(|e| e.to_string())?;
        let from = item.path();
        let to = destination.join(item.file_name());
        let kind = fs::symlink_metadata(&from)
            .map_err(|e| e.to_string())?
            .file_type();
        if kind.is_symlink() {
            return Err(format!(
                "Copie interrompue : lien symbolique non pris en charge ({})",
                from.display()
            ));
        } else if kind.is_dir() {
            copy_directory(&from, &to)?;
        } else if kind.is_file() {
            fs::copy(&from, &to)
                .map_err(|e| format!("Copie de {} impossible : {e}", from.display()))?;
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
            size: if metadata.is_file() {
                Some(metadata.len())
            } else {
                None
            },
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

#[tauri::command]
fn create_directory(parent: String, name: String) -> Result<String, String> {
    let name = validate_name(&name)?;
    let parent = PathBuf::from(parent)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.is_dir() {
        return Err("Le dossier parent est invalide.".into());
    }
    let destination = parent.join(name);
    if destination.exists() {
        return Err("Un élément portant ce nom existe déjà.".into());
    }
    fs::create_dir(&destination).map_err(|e| format!("Création impossible : {e}"))?;
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
fn rename_path(path: String, new_name: String) -> Result<String, String> {
    let name = validate_name(&new_name)?;
    let source = PathBuf::from(path)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = source
        .parent()
        .ok_or("Impossible de renommer la racine d'un lecteur.")?;
    let destination = parent.join(name);
    if destination.exists() {
        return Err("Un élément portant ce nom existe déjà.".into());
    }
    fs::rename(&source, &destination).map_err(|e| format!("Renommage impossible : {e}"))?;
    Ok(destination.to_string_lossy().to_string())
}

fn staging_path(parent: &Path) -> Result<PathBuf, String> {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    for _ in 0..1000 {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".mrs-staging-{}-{id}", std::process::id()));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }
    Err("Impossible de réserver un nom temporaire sûr.".into())
}

fn files_match(left: &Path, right: &Path) -> Result<bool, String> {
    let left_meta = fs::symlink_metadata(left).map_err(|e| e.to_string())?;
    let right_meta = fs::symlink_metadata(right).map_err(|e| e.to_string())?;
    if left_meta.file_type().is_symlink() || right_meta.file_type().is_symlink() {
        return Ok(false);
    }
    if left_meta.is_file() != right_meta.is_file() || left_meta.is_dir() != right_meta.is_dir() {
        return Ok(false);
    }
    if left_meta.is_file() {
        if left_meta.len() != right_meta.len() {
            return Ok(false);
        }
        let mut a = fs::File::open(left).map_err(|e| e.to_string())?;
        let mut b = fs::File::open(right).map_err(|e| e.to_string())?;
        let mut ab = [0u8; 64 * 1024];
        let mut bb = [0u8; 64 * 1024];
        loop {
            let ac = a.read(&mut ab).map_err(|e| e.to_string())?;
            let bc = b.read(&mut bb).map_err(|e| e.to_string())?;
            if ac != bc || ab[..ac] != bb[..bc] {
                return Ok(false);
            }
            if ac == 0 {
                return Ok(true);
            }
        }
    }
    let mut a_names = fs::read_dir(left)
        .map_err(|e| e.to_string())?
        .map(|entry| entry.map(|e| e.file_name()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut b_names = fs::read_dir(right)
        .map_err(|e| e.to_string())?
        .map(|entry| entry.map(|e| e.file_name()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    a_names.sort();
    b_names.sort();
    if a_names != b_names {
        return Ok(false);
    }
    for name in a_names {
        if !files_match(&left.join(&name), &right.join(&name))? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn cleanup_staging(path: &Path) {
    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
}

fn publish_staged(staged: &Path, destination: &Path, replace: bool) -> Result<(), String> {
    let mut backup = None;
    if destination.exists() {
        if !replace {
            return Err(format!(
                "La destination existe déjà : {}",
                destination.display()
            ));
        }
        let parent = destination
            .parent()
            .ok_or("Destination sans dossier parent.")?;
        let backup_path = staging_path(parent)?;
        fs::rename(destination, &backup_path)
            .map_err(|e| format!("Impossible de préserver l'ancien élément : {e}"))?;
        backup = Some(backup_path);
    }
    if let Err(error) = fs::rename(staged, destination) {
        if let Some(backup_path) = backup.as_ref() {
            let _ = fs::rename(backup_path, destination);
        }
        return Err(format!("Publication du transfert impossible : {error}"));
    }
    if let Some(backup_path) = backup {
        if let Err(error) = trash::delete(&backup_path) {
            return Err(format!(
                "Nouvel élément installé, mais l'ancien élément est préservé ici : {} ({error})",
                backup_path.display()
            ));
        }
    }
    Ok(())
}

#[tauri::command]
fn copy_path(source: String, destination_dir: String) -> Result<String, String> {
    let source = PathBuf::from(source)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let destination_dir = PathBuf::from(destination_dir)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !destination_dir.is_dir() {
        return Err("La destination n'est pas un dossier.".into());
    }
    if source == destination_dir || (source.is_dir() && destination_dir.starts_with(&source)) {
        return Err(
            "Impossible de copier un dossier dans lui-même ou dans l'un de ses sous-dossiers."
                .into(),
        );
    }
    let name = source.file_name().ok_or("Source invalide.")?;
    let destination = destination_dir.join(name);
    if destination.exists() {
        return Err(format!(
            "La destination existe déjà : {}",
            destination.display()
        ));
    }
    let staged = staging_path(&destination_dir)?;
    if let Err(error) = copy_entry(&source, &staged) {
        cleanup_staging(&staged);
        return Err(error);
    }
    if !files_match(&source, &staged)? {
        cleanup_staging(&staged);
        return Err(
            "Vérification du contenu copié impossible : la source et la copie diffèrent.".into(),
        );
    }
    if let Err(error) = publish_staged(&staged, &destination, false) {
        cleanup_staging(&staged);
        return Err(error);
    }
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
fn move_path(source: String, destination_dir: String) -> Result<String, String> {
    let source = PathBuf::from(source)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let destination_dir = PathBuf::from(destination_dir)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !destination_dir.is_dir() {
        return Err("La destination n'est pas un dossier.".into());
    }
    if source == destination_dir || (source.is_dir() && destination_dir.starts_with(&source)) {
        return Err(
            "Impossible de déplacer un dossier dans lui-même ou dans l'un de ses sous-dossiers."
                .into(),
        );
    }
    let name = source.file_name().ok_or("Source invalide.")?;
    let destination = destination_dir.join(name);
    if destination.exists() {
        return Err(format!(
            "La destination existe déjà : {}",
            destination.display()
        ));
    }
    if fs::rename(&source, &destination).is_ok() {
        return Ok(destination.to_string_lossy().to_string());
    }
    let staged = staging_path(&destination_dir)?;
    if let Err(error) = copy_entry(&source, &staged) {
        cleanup_staging(&staged);
        return Err(error);
    }
    if !files_match(&source, &staged)? {
        cleanup_staging(&staged);
        return Err(
            "Vérification du contenu copié impossible : la source et la copie diffèrent.".into(),
        );
    }
    if let Err(error) = publish_staged(&staged, &destination, false) {
        cleanup_staging(&staged);
        return Err(error);
    }
    if let Err(error) = trash::delete(&source) {
        return Err(format!(
            "Copie vérifiée effectuée, source conservée à son emplacement d'origine : {error}"
        ));
    }
    Ok(destination.to_string_lossy().to_string())
}

#[tauri::command]
async fn transfer_path(
    app: tauri::AppHandle,
    registry: State<'_, TransferRegistry>,
    request: TransferRequest,
) -> Result<String, String> {
    let TransferRequest { id, source, destination_dir, mode, conflict_action, destination_name } = request;
    let source = PathBuf::from(source)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let destination_dir = PathBuf::from(destination_dir)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !destination_dir.is_dir() {
        return Err("La destination n'est pas un dossier.".into());
    }
    if source == destination_dir || (source.is_dir() && destination_dir.starts_with(&source)) {
        return Err("Destination située dans le dossier source.".into());
    }
    if mode != "copy" && mode != "move" {
        return Err("Mode de transfert inconnu.".into());
    }
    let name = source.file_name().ok_or("Source invalide.")?;
    let requested_name = destination_name
        .as_deref()
        .map(validate_name)
        .transpose()?
        .unwrap_or_else(|| name.to_string_lossy().to_string());
    let mut destination = destination_dir.join(&requested_name);
    if destination.exists() {
        match conflict_action.as_str() {
            "replace" => {}
            "rename" => {
                let stem = Path::new(&requested_name)
                    .file_stem()
                    .and_then(|v| v.to_str())
                    .unwrap_or("Élément");
                let ext = Path::new(&requested_name)
                    .extension()
                    .and_then(|v| v.to_str());
                let mut index = 2;
                loop {
                    let candidate_name = match ext {
                        Some(ext) => format!("{stem} ({index}).{ext}"),
                        None => format!("{stem} ({index})"),
                    };
                    let candidate = destination_dir.join(candidate_name);
                    if !candidate.exists() {
                        destination = candidate;
                        break;
                    }
                    index += 1;
                    if index > 10_000 {
                        return Err("Impossible de trouver un nom disponible.".into());
                    }
                }
            }
            _ => return Err(format!("Conflit ignoré : {}", destination.display())),
        }
    }
    let replace_existing = conflict_action == "replace";
    let control = Arc::new(TransferControl {
        cancelled: AtomicBool::new(false),
        paused: AtomicBool::new(false),
    });
    registry
        .0
        .lock()
        .map_err(|_| "Registre de transferts indisponible.")?
        .insert(id.clone(), control.clone());
    let app_handle = app.clone();
    let id_for_task = id.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        emit_transfer(
            &app_handle,
            &id_for_task,
            "scanning",
            &source.to_string_lossy(),
            0,
            0,
            started,
        );
        let total = total_bytes(&source, &control)?;
        check_transfer(&control)?;
        emit_transfer(
            &app_handle,
            &id_for_task,
            "running",
            &source.to_string_lossy(),
            0,
            total,
            started,
        );

        if mode == "move" && !destination.exists() && fs::rename(&source, &destination).is_ok() {
            emit_transfer(
                &app_handle,
                &id_for_task,
                "completed",
                &destination.to_string_lossy(),
                total,
                total,
                started,
            );
            return Ok(destination.to_string_lossy().to_string());
        }

        let parent = destination
            .parent()
            .ok_or("Destination sans dossier parent.")?;
        let staged = staging_path(parent)?;
        let mut transferred = 0u64;
        let mut progress = CopyProgress {
            control: &control,
            app: &app_handle,
            id: &id_for_task,
            total,
            transferred: &mut transferred,
            started,
        };
        if let Err(error) = copy_with_progress(&source, &staged, &mut progress) {
            cleanup_staging(&staged);
            emit_transfer(
                &app_handle,
                &id_for_task,
                if control.cancelled.load(Ordering::Relaxed) {
                    "cancelled"
                } else {
                    "error"
                },
                "",
                transferred,
                total,
                started,
            );
            return Err(error);
        }
        let matches = match files_match(&source, &staged) {
            Ok(value) => value,
            Err(error) => {
                cleanup_staging(&staged);
                return Err(format!("Vérification de la copie impossible : {error}"));
            }
        };
        if !matches {
            cleanup_staging(&staged);
            return Err(
                "Vérification du contenu copié impossible : la source et la copie diffèrent."
                    .into(),
            );
        }
        if let Err(error) = check_transfer(&control) {
            cleanup_staging(&staged);
            emit_transfer(
                &app_handle,
                &id_for_task,
                "cancelled",
                "",
                transferred,
                total,
                started,
            );
            return Err(error);
        }
        if let Err(error) = publish_staged(&staged, &destination, replace_existing) {
            cleanup_staging(&staged);
            return Err(error);
        }
        if mode == "move" {
            if let Err(error) = trash::delete(&source) {
                return Err(format!(
                    "Destination vérifiée et conservée, source laissée intacte : {error}"
                ));
            }
        }
        emit_transfer(
            &app_handle,
            &id_for_task,
            "completed",
            &destination.to_string_lossy(),
            total,
            total,
            started,
        );
        Ok(destination.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| format!("Tâche de transfert interrompue : {e}"))?;
    if let Ok(mut map) = registry.0.lock() {
        map.remove(&id);
    }
    result
}

#[tauri::command]
fn control_transfer(
    registry: State<'_, TransferRegistry>,
    id: String,
    action: String,
) -> Result<(), String> {
    let map = registry
        .0
        .lock()
        .map_err(|_| "Registre de transferts indisponible.")?;
    let control = map
        .get(&id)
        .ok_or("Transfert introuvable ou déjà terminé.")?;
    match action.as_str() {
        "pause" => control.paused.store(true, Ordering::Relaxed),
        "resume" => control.paused.store(false, Ordering::Relaxed),
        "cancel" => {
            control.cancelled.store(true, Ordering::Relaxed);
            control.paused.store(false, Ordering::Relaxed);
        }
        _ => return Err("Action de transfert inconnue.".into()),
    }
    Ok(())
}

fn is_hidden_index_entry(entry: &walkdir::DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        name.starts_with('.')
            || entry
                .metadata()
                .map(|metadata| metadata.file_attributes() & 0x2 != 0)
                .unwrap_or(false);
    }
    #[cfg(not(windows))]
    {
        name.starts_with('.')
    }
}

#[derive(Default)]
struct SearchIndex(Arc<Mutex<Vec<IndexedEntry>>>);

#[derive(Clone)]
struct IndexedEntry {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    modified: u64,
    extension: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchResult {
    name: String,
    path: String,
    is_dir: bool,
    size: u64,
    modified: u64,
    extension: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct IndexProgress {
    scanned: u64,
    roots: usize,
    current_path: String,
    errors: u64,
    phase: String,
}

#[tauri::command]
async fn index_directories(
    app: tauri::AppHandle,
    index: State<'_, SearchIndex>,
    roots: Vec<String>,
    include_hidden: bool,
) -> Result<u64, String> {
    if roots.is_empty() {
        return Err("Sélectionne au moins un lecteur ou dossier à indexer.".into());
    }
    let index_store = index.0.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut indexed = Vec::new();
        let mut scanned = 0u64;
        let mut errors = 0u64;
        let root_count = roots.len();
        for root in roots {
            let root_path = match PathBuf::from(&root).canonicalize() {
                Ok(path) if path.is_dir() => path,
                _ => {
                    errors += 1;
                    continue;
                }
            };
            for item in walkdir::WalkDir::new(&root_path)
                .follow_links(false)
                .max_open(32)
                .into_iter()
                .filter_entry(|entry| {
                    if entry.depth() == 0 {
                        return true;
                    }
                    let name = entry.file_name().to_string_lossy();
                    if !include_hidden && is_hidden_index_entry(entry) {
                        return false;
                    }
                    if entry.file_type().is_dir()
                        && matches!(
                            name.to_lowercase().as_str(),
                            "$recycle.bin"
                                | "system volume information"
                                | "winsxs"
                                | "node_modules"
                                | ".git"
                        )
                    {
                        return false;
                    }
                    true
                })
            {
                match item {
                    Ok(entry) => {
                        if entry.depth() == 0 {
                            continue;
                        }
                        let path = entry.path();
                        let metadata = match entry.metadata() {
                            Ok(m) => m,
                            Err(_) => {
                                errors += 1;
                                continue;
                            }
                        };
                        let name = entry.file_name().to_string_lossy().to_string();
                        let extension = path
                            .extension()
                            .map(|e| e.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        let modified = metadata
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        indexed.push(IndexedEntry {
                            name,
                            path: path.to_string_lossy().to_string(),
                            is_dir: metadata.is_dir(),
                            size: if metadata.is_file() {
                                metadata.len()
                            } else {
                                0
                            },
                            modified,
                            extension,
                        });
                        scanned += 1;
                        if scanned.is_multiple_of(250) {
                            let _ = app.emit(
                                "mrs-index-progress",
                                IndexProgress {
                                    scanned,
                                    roots: root_count,
                                    current_path: path.to_string_lossy().to_string(),
                                    errors,
                                    phase: "indexing".into(),
                                },
                            );
                        }
                    }
                    Err(_) => errors += 1,
                }
            }
        }
        indexed.sort_by_key(|a| a.path.to_lowercase());
        let count = indexed.len() as u64;
        *index_store.lock().map_err(|_| "Index indisponible.")? = indexed;
        let _ = app.emit(
            "mrs-index-progress",
            IndexProgress {
                scanned,
                roots: root_count,
                current_path: String::new(),
                errors,
                phase: "completed".into(),
            },
        );
        Ok(count)
    })
    .await
    .map_err(|e| format!("Indexation interrompue : {e}"))?
}

#[tauri::command]
fn search_index(
    index: State<'_, SearchIndex>,
    query: String,
    extension: String,
    kind: String,
    min_size: Option<u64>,
    max_size: Option<u64>,
    limit: Option<usize>,
) -> Result<Vec<SearchResult>, String> {
    let query = query.trim().to_lowercase();
    let extension = extension.trim().trim_start_matches('.').to_lowercase();
    if query.is_empty() && extension.is_empty() {
        return Ok(Vec::new());
    }
    let terms: Vec<&str> = query.split_whitespace().collect();
    let max_results = limit.unwrap_or(500).clamp(1, 2000);
    let entries = index.0.lock().map_err(|_| "Index indisponible.")?;
    let mut matches: Vec<&IndexedEntry> = entries
        .iter()
        .filter(|item| {
            if kind == "files" && item.is_dir {
                return false;
            }
            if kind == "folders" && !item.is_dir {
                return false;
            }
            if !extension.is_empty() && (item.is_dir || item.extension != extension) {
                return false;
            }
            if let Some(min) = min_size {
                if !item.is_dir && item.size < min {
                    return false;
                }
            }
            if let Some(max) = max_size {
                if !item.is_dir && item.size > max {
                    return false;
                }
            }
            let name = item.name.to_lowercase();
            let path = item.path.to_lowercase();
            terms
                .iter()
                .all(|term| name.contains(term) || path.contains(term))
        })
        .collect();
    matches.sort_by_key(|item| {
        let name = item.name.to_lowercase();
        let exact = !query.is_empty() && name == query;
        let prefix = !query.is_empty() && name.starts_with(&query);
        (!exact, !prefix, name.len())
    });
    Ok(matches
        .into_iter()
        .take(max_results)
        .map(|item| SearchResult {
            name: item.name.clone(),
            path: item.path.clone(),
            is_dir: item.is_dir,
            size: item.size,
            modified: item.modified,
            extension: item.extension.clone(),
        })
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecycleEntry {
    id: String,
    name: String,
    original_path: String,
    deleted_at: i64,
}

#[tauri::command]
fn list_recycle_bin() -> Result<Vec<RecycleEntry>, String> {
    let mut items = trash::os_limited::list()
        .map_err(|e| format!("Lecture de la corbeille impossible : {e}"))?;
    items.sort_by_key(|a| std::cmp::Reverse(a.time_deleted));
    Ok(items
        .into_iter()
        .map(|item| RecycleEntry {
            id: item.id.to_string_lossy().to_string(),
            name: item.name.to_string_lossy().to_string(),
            original_path: item.original_path().to_string_lossy().to_string(),
            deleted_at: item.time_deleted,
        })
        .collect())
}

#[tauri::command]
fn restore_recycle_item(original_path: String) -> Result<(), String> {
    let items = trash::os_limited::list()
        .map_err(|e| format!("Lecture de la corbeille impossible : {e}"))?;
    let item = items
        .into_iter()
        .find(|item| item.original_path().to_string_lossy() == original_path)
        .ok_or(
            "Élément introuvable dans la corbeille. Il a peut-être déjà été restauré ou supprimé.",
        )?;
    trash::os_limited::restore_all(vec![item]).map_err(|e| format!("Restauration impossible : {e}"))
}

#[tauri::command]
fn path_exists(path: String) -> bool {
    Path::new(&path).exists()
}

#[tauri::command]
fn delete_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(path)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if target.parent().is_none() {
        return Err("La racine d'un lecteur ne peut pas être supprimée.".into());
    }
    trash::delete(&target).map_err(|e| format!("Mise à la corbeille impossible : {e}"))
}

pub fn run() {
    tauri::Builder::default()
        .manage(TransferRegistry::default())
        .manage(SearchIndex::default())
        .invoke_handler(tauri::generate_handler![
            list_directory,
            preview_file,
            get_drives,
            create_directory,
            rename_path,
            copy_path,
            move_path,
            delete_path,
            transfer_path,
            control_transfer,
            list_recycle_bin,
            restore_recycle_item,
            path_exists,
            index_directories,
            search_index
        ])
        .run(tauri::generate_context!())
        .expect("Erreur au démarrage de MRS Explorer");
}

#[cfg(test)]
mod tests;
