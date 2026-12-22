use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, process::{Child, Command, Stdio}};

#[derive(Serialize, Deserialize, Default)]
struct Settings { executable: Option<PathBuf> }

pub struct SpotifyController { executable: Option<PathBuf>, child: Option<Child> }

impl SpotifyController {
    pub fn new() -> Self {
        let executable = fs::read_to_string(settings_path()).ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok()).and_then(|s| s.executable);
        Self { executable, child: None }
    }
    pub fn executable(&self) -> Option<&PathBuf> { self.executable.as_ref() }
    pub fn set_executable(&mut self, path: PathBuf) -> Result<(), String> {
        if !path.is_file() { return Err("Le fichier sélectionné n'existe pas.".into()); }
        self.executable = Some(path); self.save_settings()
    }
    fn save_settings(&self) -> Result<(), String> {
        let path = settings_path();
        let parent = path.parent().ok_or("Dossier de configuration introuvable")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let data = Settings { executable: self.executable.clone() };
        fs::write(path, serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }
    fn executable_path(&self) -> Result<&PathBuf, String> {
        self.executable.as_ref().ok_or_else(|| "Sélectionne d'abord soloist.exe.".into())
    }
    pub fn configure_key(&self) -> Result<(), String> {
        let mut command = Command::new(self.executable_path()?);
        command.arg("setup-api-key").stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
        #[cfg(target_os = "windows")]
        { use std::os::windows::process::CommandExt; command.creation_flags(0x00000010); }
        command.spawn().map(|_| ()).map_err(|e| format!("Impossible d'ouvrir la configuration Soloist : {e}"))
    }
    pub fn start(&mut self) -> Result<(), String> {
        if let Some(child) = self.child.as_mut() {
            if child.try_wait().ok().flatten().is_none() { return Ok(()); }
            self.child = None;
        }
        let exe = self.executable_path()?.clone();
        let mut command = Command::new(exe);
        command.args(["--device-name", "MRS Music", "--ws", "127.0.0.1:0"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(target_os = "windows")]
        { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        self.child = Some(command.spawn().map_err(|e| format!("Démarrage de Spotify Soloist impossible : {e}"))?);
        Ok(())
    }
    pub fn stop(&mut self) -> Result<(), String> {
        if let Some(mut child) = self.child.take() {
            child.kill().map_err(|e| format!("Arrêt de Soloist impossible : {e}"))?;
            let _ = child.wait();
        }
        Ok(())
    }
    pub fn ctl(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new(self.executable_path()?).arg("ctl").args(args).output()
            .map_err(|e| format!("Impossible de contacter Spotify Soloist : {e}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if output.status.success() { Ok(stdout) } else {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            Err(if stderr.is_empty() { format!("Soloist a retourné le code {}.", output.status) } else { stderr })
        }
    }
    pub fn status(&self) -> Result<String, String> { self.ctl(&["status"]) }
    pub fn now(&self) -> Result<String, String> { self.ctl(&["now", "--json"]) }
    pub fn play(&self, uri: &str) -> Result<String, String> { self.ctl(&["play", uri]) }
    pub fn pause(&self) -> Result<String, String> { self.ctl(&["pause"]) }
    pub fn next(&self) -> Result<String, String> { self.ctl(&["next"]) }
    pub fn previous(&self) -> Result<String, String> { self.ctl(&["prev"]) }
    pub fn enqueue(&self, uri: &str) -> Result<String, String> { self.ctl(&["add-to-queue", uri]) }
}
impl Drop for SpotifyController { fn drop(&mut self) { let _ = self.stop(); } }
fn settings_path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("MRS").join("Music").join("spotify-engine.json")
}
pub fn normalize_spotify_uri(input: &str) -> Result<String, String> {
    let value = input.trim();
    if value.starts_with("spotify:") {
        let parts: Vec<_> = value.split(':').collect();
        if parts.len() == 3 && ["track", "album", "playlist", "episode", "show"].contains(&parts[1]) && !parts[2].is_empty() {
            return Ok(value.to_owned());
        }
        return Err("URI Spotify invalide.".into());
    }
    let url = url::Url::parse(value).map_err(|_| "Colle un lien Spotify ou un URI spotify:…".to_string())?;
    if url.scheme() != "https" || url.host_str() != Some("open.spotify.com") {
        return Err("Le lien doit provenir de open.spotify.com.".into());
    }
    let mut segments = url.path_segments().ok_or("Lien Spotify invalide")?;
    let kind = segments.next().unwrap_or_default();
    let id = segments.next().unwrap_or_default();
    if !["track", "album", "playlist", "episode", "show"].contains(&kind) || id.is_empty() {
        return Err("Ce lien Spotify ne correspond pas à un titre, album, playlist ou épisode.".into());
    }
    Ok(format!("spotify:{kind}:{id}"))
}
