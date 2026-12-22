use eframe::egui;
use rand::seq::SliceRandom;
use rodio::{Decoder, OutputStream, Sink, Source};
use serde::{Deserialize, Serialize};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::sync::mpsc::{self, Receiver};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
mod spotify;
use spotify::SpotifyController;
use std::{
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    time::Duration,
};

const BG: egui::Color32 = egui::Color32::from_rgb(8, 11, 16);
const PANEL: egui::Color32 = egui::Color32::from_rgba_premultiplied(25, 32, 42, 220);
const PANEL_SOFT: egui::Color32 = egui::Color32::from_rgba_premultiplied(20, 27, 37, 190);
const BORDER: egui::Color32 = egui::Color32::from_rgba_premultiplied(150, 180, 200, 34);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(115, 231, 183);
const MUTED: egui::Color32 = egui::Color32::from_rgb(139, 153, 169);

#[derive(Clone, Serialize, Deserialize)]
struct Track {
    path: PathBuf,
    title: String,
    #[serde(default)] artist: String,
    #[serde(default)] album: String,
    #[serde(default)] cover_path: Option<PathBuf>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
struct Playlist {
    name: String,
    tracks: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize, Default)]
struct SavedData {
    library: Vec<Track>,
    liked: Vec<PathBuf>,
    playlists: Vec<Playlist>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Home,
    Library,
    Liked,
    Queue,
    Playlist(usize),
    Spotify,
}

struct MrsMusic {
    tracks: Vec<Track>,
    liked: Vec<PathBuf>,
    playlists: Vec<Playlist>,
    queue: Vec<PathBuf>,
    selected: Option<PathBuf>,
    current: Option<PathBuf>,
    stream: Option<OutputStream>,
    sink: Option<Sink>,
    current_duration: f32,
    search: String,
    playlist_name: String,
    status: String,
    volume: f32,
    shuffle: bool,
    repeat: u8,
    view: View,
    save_path: Option<PathBuf>,
    last_save: String,
    sort_mode: u8,
    media_controls: Option<MediaControls>,
    media_rx: Receiver<MediaControlEvent>,
    cover_texture: Option<egui::TextureHandle>,
    cover_texture_path: Option<PathBuf>,
    spotify: SpotifyController,
    spotify_uri: String,
    spotify_status: String,
    spotify_now: String,
}

impl MrsMusic {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (media_tx, media_rx) = mpsc::channel();
        #[cfg(target_os = "windows")]
        let hwnd = cc.window_handle().ok().and_then(|h| match h.as_raw() {
            RawWindowHandle::Win32(w) => Some(w.hwnd.get() as *mut std::ffi::c_void),
            _ => None,
        });
        #[cfg(not(target_os = "windows"))]
        let hwnd = None;
        let mut media_controls = MediaControls::new(PlatformConfig {
            dbus_name: "mrs_music", display_name: "MRS Music", hwnd,
        }).ok();
        if let Some(controls) = media_controls.as_mut() {
            let tx = media_tx.clone();
            let repaint = cc.egui_ctx.clone();
            let _ = controls.attach(move |event| {
                let _ = tx.send(event);
                repaint.request_repaint();
            });
        }
        let save_path = dirs::data_dir().map(|p| p.join("MRS").join("Music").join("library.json"));
        let saved = save_path.as_ref().and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<SavedData>(&s).ok()).unwrap_or_default();
        let mut tracks = saved.library;
        for track in &mut tracks {
            if track.artist.is_empty() || track.album.is_empty() || track.cover_path.is_none() {
                let (tag_title, artist, album, cover) = read_audio_metadata(&track.path);
                if !artist.is_empty() { track.artist = artist; }
                if !album.is_empty() { track.album = album; }
                if cover.is_some() { track.cover_path = cover; }
                if track.title.trim().is_empty() { track.title = tag_title; }
            }
        }
        Self {
            tracks,
            liked: saved.liked,
            playlists: saved.playlists,
            queue: Vec::new(),
            selected: None,
            current: None,
            stream: None,
            sink: None,
            current_duration: 0.0,
            search: String::new(),
            playlist_name: String::new(),
            status: "Bibliothèque prête".into(),
            volume: 0.72,
            shuffle: false,
            repeat: 0,
            view: View::Home,
            save_path,
            last_save: String::new(),
            sort_mode: 0,
            media_controls,
            media_rx,
            cover_texture: None,
            cover_texture_path: None,
            spotify: SpotifyController::new(),
            spotify_uri: String::new(),
            spotify_status: "Moteur Spotify non démarré".into(),
            spotify_now: String::new(),
        }
    }

    fn spotify_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Spotify · moteur autonome").size(27.0).strong());
        ui.label(egui::RichText::new("Lecture via Spotify Soloist, sans lancer Spotify Desktop.").color(MUTED));
        ui.add_space(14.0);
        glass_frame().show(ui, |ui| {
            ui.label(egui::RichText::new("CONFIGURATION DU MOTEUR").size(10.0).strong().color(MUTED));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let exe = self.spotify.executable().map(|p| p.display().to_string())
                    .unwrap_or_else(|| "Aucun soloist.exe sélectionné".into());
                ui.label(egui::RichText::new(exe).color(MUTED));
                if ui.button("Choisir soloist.exe").clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter("Spotify Soloist", &["exe"]).pick_file() {
                        self.spotify_status = match self.spotify.set_executable(path) {
                            Ok(()) => "Exécutable Soloist enregistré.".into(), Err(e) => e,
                        };
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Configurer la clé API").clicked() {
                    self.spotify_status = match self.spotify.configure_key() {
                        Ok(()) => "Fenêtre Soloist ouverte : suis les instructions pour enregistrer ta clé.".into(), Err(e) => e,
                    };
                }
                if primary_button(ui, "Démarrer le moteur").clicked() {
                    self.spotify_status = match self.spotify.start() {
                        Ok(()) => "Démarrage demandé. Vérifie la connexion dans quelques secondes.".into(), Err(e) => e,
                    };
                }
                if ui.button("Arrêter").clicked() {
                    self.spotify_status = match self.spotify.stop() { Ok(()) => "Moteur arrêté.".into(), Err(e) => e };
                }
                if ui.button("Tester la connexion").clicked() {
                    self.spotify_status = match self.spotify.status() { Ok(s) => s, Err(e) => e };
                }
            });
            ui.label(egui::RichText::new("La première configuration nécessite ta clé Soloist personnelle et un appairage Spotify Connect. MRS ne stocke pas cette clé.").size(11.0).color(MUTED));
        });
        ui.add_space(12.0);
        glass_frame().show(ui, |ui| {
            ui.label(egui::RichText::new("LECTURE SPOTIFY").size(10.0).strong().color(MUTED));
            ui.add_space(6.0);
            ui.add_sized([ui.available_width(), 34.0], egui::TextEdit::singleline(&mut self.spotify_uri)
                .hint_text("Lien Spotify ou URI spotify:track:…"));
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Lire").clicked() {
                    self.spotify_status = match spotify::normalize_spotify_uri(&self.spotify_uri)
                        .and_then(|uri| self.spotify.play(&uri)) {
                        Ok(_) => "Lecture Spotify demandée.".into(), Err(e) => e,
                    };
                }
                if ui.button("Ajouter à la file").clicked() {
                    self.spotify_status = match spotify::normalize_spotify_uri(&self.spotify_uri)
                        .and_then(|uri| self.spotify.enqueue(&uri)) {
                        Ok(_) => "Ajout à la file demandé.".into(), Err(e) => e,
                    };
                }
                if ui.button("Pause").clicked() { self.spotify_status = self.spotify.pause().unwrap_or_else(|e| e); }
                if ui.button("Précédent").clicked() { self.spotify_status = self.spotify.previous().unwrap_or_else(|e| e); }
                if ui.button("Suivant").clicked() { self.spotify_status = self.spotify.next().unwrap_or_else(|e| e); }
                if ui.button("Actualiser le titre").clicked() {
                    self.spotify_now = self.spotify.now().unwrap_or_else(|e| {
                        self.spotify_status = e; String::new()
                    });
                }
            });
            if !self.spotify_now.is_empty() {
                if let Ok(value) = serde_json::from_str::<serde_json::Value>(&self.spotify_now) {
                    let item = &value["item"];
                    let title = item["decorations"]["identity"]["name"].as_str().unwrap_or("Lecture Spotify");
                    let artists = item["decorations"]["creators"].as_array().map(|a| {
                        a.iter().filter_map(|v| v["entity"]["decorations"]["identity"]["name"].as_str())
                            .collect::<Vec<_>>().join(", ")
                    }).unwrap_or_default();
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(title).strong().size(17.0));
                    if !artists.is_empty() { ui.label(egui::RichText::new(artists).color(MUTED)); }
                    ui.label(egui::RichText::new(format!("État : {}", value["status"].as_str().unwrap_or("inconnu"))).size(11.0).color(MUTED));
                } else {
                    ui.label(egui::RichText::new(&self.spotify_now).size(10.0).color(MUTED));
                }
            }
        });
        ui.add_space(8.0);
        ui.label(egui::RichText::new(&self.spotify_status).color(ACCENT));
        ui.label(egui::RichText::new("Cette première étape pilote le moteur Soloist. La recherche et la navigation du catalogue Spotify dans MRS restent à intégrer.").size(11.0).color(MUTED));
    }

    fn save(&mut self) {
        let Some(path) = &self.save_path else { return };
        let data = SavedData {
            library: self.tracks.clone(),
            liked: self.liked.clone(),
            playlists: self.playlists.clone(),
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&data)
            .map_err(|e| e.to_string())
            .and_then(|json| fs::write(path, json).map_err(|e| e.to_string())) {
            Ok(()) => self.last_save = "Enregistré".into(),
            Err(e) => self.last_save = format!("Sauvegarde impossible : {e}"),
        }
    }

    fn add_files(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for path in paths {
            if is_audio(&path) && !self.tracks.iter().any(|t| t.path == path) {
                let (title, artist, album, cover_path) = read_audio_metadata(&path);
                self.tracks.push(Track { path, title, artist, album, cover_path });
                added += 1;
            }
        }
        self.tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        self.status = format!("{added} nouveau(x) titre(s) · {} dans la bibliothèque", self.tracks.len());
        if self.selected.is_none() {
            self.selected = self.tracks.first().map(|t| t.path.clone());
        }
        self.save();
    }

    fn add_folder(&mut self, root: &Path) {
        let mut found = Vec::new();
        collect_audio(root, &mut found);
        self.add_files(found);
    }

    fn artist_for(&self, path: &Path) -> String {
        self.tracks.iter().find(|t| t.path.as_path() == path).map(|t| t.artist.clone()).unwrap_or_default()
    }

    fn album_for(&self, path: &Path) -> String {
        self.tracks.iter().find(|t| t.path.as_path() == path).map(|t| t.album.clone()).unwrap_or_default()
    }

    fn sync_media_metadata(&mut self) {
        if let (Some(controls), Some(path)) = (self.media_controls.as_mut(), self.current.as_ref()) {
            if let Some(track) = self.tracks.iter().find(|t| &t.path == path) {
                let cover_url = track.cover_path.as_ref()
                    .and_then(|path| url::Url::from_file_path(path).ok())
                    .map(|url| url.to_string());
                let _ = controls.set_metadata(MediaMetadata {
                    title: Some(&track.title),
                    artist: if track.artist.is_empty() { None } else { Some(&track.artist) },
                    album: if track.album.is_empty() { None } else { Some(&track.album) },
                    cover_url: cover_url.as_deref(),
                    duration: (self.current_duration > 0.0).then(|| Duration::from_secs_f32(self.current_duration)),
                });
            }
        }
    }

    fn title_for(&self, path: &Path) -> String {
        self.tracks.iter().find(|t| t.path.as_path() == path)
            .map(|t| t.title.clone()).unwrap_or_else(|| path.file_stem()
                .and_then(|s| s.to_str()).unwrap_or("Sans titre").to_owned())
    }

    fn play_path(&mut self, path: &Path) {
        let Some(track) = self.tracks.iter().find(|t| t.path == path) else { return };
        let title = track.title.clone();
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) => {
                self.status = format!("Ouverture impossible : {error}");
                return;
            }
        };
        let (stream, handle) = match OutputStream::try_default() {
            Ok(value) => value,
            Err(error) => {
                self.status = format!("Sortie audio indisponible : {error}");
                return;
            }
        };
        let sink = match Sink::try_new(&handle) {
            Ok(sink) => sink,
            Err(error) => {
                self.status = format!("Lecteur audio indisponible : {error}");
                return;
            }
        };
        match Decoder::new(BufReader::new(file)) {
            Ok(source) => {
                self.current_duration = source.total_duration().map(|d| d.as_secs_f32()).unwrap_or(0.0);
                sink.set_volume(self.volume);
                sink.append(source);
                self.stream = Some(stream);
                self.sink = Some(sink);
                self.current = Some(path.to_path_buf());
                self.selected = Some(path.to_path_buf());
                self.queue.retain(|queued| queued.as_path() != path);
                self.status = format!("Lecture · {title}");
                self.sync_media_metadata();
            }
            Err(error) => self.status = format!("Décodage impossible : {error}"),
        }
    }

    fn toggle_play(&mut self) {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                if let Some(c) = self.media_controls.as_mut() { let _ = c.set_playback(MediaPlayback::Playing { progress: None }); }
                self.status = "Lecture en cours".into();
            } else {
                sink.pause();
                if let Some(c) = self.media_controls.as_mut() { let _ = c.set_playback(MediaPlayback::Paused { progress: None }); }
                self.status = "Lecture en pause".into();
            }
        } else if let Some(path) = self.selected.clone() {
            self.play_path(&path);
        } else if let Some(track) = self.tracks.first() {
            let path = track.path.clone();
            self.play_path(&path);
        }
    }

    fn move_queue(&mut self, index: usize, delta: isize) {
        let target = index as isize + delta;
        if target >= 0 && (target as usize) < self.queue.len() {
            self.queue.swap(index, target as usize);
        }
    }

    fn handle_media_events(&mut self) {
        while let Ok(event) = self.media_rx.try_recv() {
            match event {
                MediaControlEvent::Play => { if let Some(s) = &self.sink { s.play(); } else { self.toggle_play(); } },
                MediaControlEvent::Pause => { if let Some(s) = &self.sink { s.pause(); } },
                MediaControlEvent::Toggle => self.toggle_play(),
                MediaControlEvent::Next => self.next(),
                MediaControlEvent::Previous => self.previous(),
                MediaControlEvent::Stop => { if let Some(s) = &self.sink { s.stop(); } },
                _ => {}
            }
        }
        let state = if self.is_playing() { MediaPlayback::Playing { progress: None } } else { MediaPlayback::Paused { progress: None } };
        if let Some(c) = self.media_controls.as_mut() {
            let _ = c.set_playback(state);
        }
    }

    fn enqueue(&mut self, path: &Path) {
        if self.current.as_deref() != Some(path) && !self.queue.iter().any(|p| p.as_path() == path) {
            self.queue.push(path.to_path_buf());
            self.status = format!("Ajouté à la file · {} en attente", self.queue.len());
        }
    }

    fn next(&mut self) {
        if self.repeat == 2 {
            if let Some(path) = self.current.clone() {
                self.play_path(&path);
                return;
            }
        }
        if self.shuffle && !self.tracks.is_empty() {
            let candidates: Vec<_> = self.tracks.iter()
                .filter(|t| self.current.as_ref() != Some(&t.path))
                .map(|t| t.path.clone()).collect();
            if let Some(path) = candidates.choose(&mut rand::thread_rng()).cloned() {
                self.play_path(&path);
                return;
            }
        }
        if !self.queue.is_empty() {
            let path = self.queue.remove(0);
            self.play_path(&path);
            return;
        }
        if let Some(current) = &self.current {
            if let Some(index) = self.tracks.iter().position(|t| &t.path == current) {
                if index + 1 < self.tracks.len() {
                    let path = self.tracks[index + 1].path.clone();
                    self.play_path(&path);
                } else if self.repeat == 1 && !self.tracks.is_empty() {
                    let path = self.tracks[0].path.clone();
                    self.play_path(&path);
                } else {
                    self.sink = None;
                    self.stream = None;
                    self.status = "Fin de la lecture".into();
                }
            }
        }
    }

    fn previous(&mut self) {
        let position = self.sink.as_ref().map(|s| s.get_pos()).unwrap_or_default();
        if position > Duration::from_secs(3) {
            if let Some(sink) = &self.sink {
                let _ = sink.try_seek(Duration::ZERO);
            }
            return;
        }
        if let Some(current) = &self.current {
            if let Some(index) = self.tracks.iter().position(|t| &t.path == current) {
                if index > 0 {
                    let path = self.tracks[index - 1].path.clone();
                    self.play_path(&path);
                } else if self.repeat == 1 && !self.tracks.is_empty() {
                    let path = self.tracks[self.tracks.len() - 1].path.clone();
                    self.play_path(&path);
                }
            }
        }
    }

    fn is_playing(&self) -> bool {
        self.sink.as_ref().is_some_and(|sink| !sink.is_paused() && !sink.empty())
    }

    fn toggle_like(&mut self, path: &Path) {
        if let Some(index) = self.liked.iter().position(|p| p.as_path() == path) {
            self.liked.remove(index);
        } else {
            self.liked.push(path.to_path_buf());
        }
        self.save();
    }

    fn is_liked(&self, path: &Path) -> bool {
        self.liked.iter().any(|p| p.as_path() == path)
    }

    fn create_playlist(&mut self) {
        let name = self.playlist_name.trim().to_owned();
        if !name.is_empty() && !self.playlists.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            let tracks = self.selected.iter().cloned().collect();
            self.playlists.push(Playlist { name, tracks });
            self.playlist_name.clear();
            self.status = "Playlist créée".into();
            self.save();
        }
    }

    fn add_selected_to_playlist(&mut self, index: usize) {
        if let (Some(path), Some(playlist)) = (self.selected.clone(), self.playlists.get_mut(index)) {
            if !playlist.tracks.contains(&path) {
                playlist.tracks.push(path);
                self.status = format!("Ajouté à {}", playlist.name);
                self.save();
            }
        }
    }

    fn visible_paths(&self) -> Vec<PathBuf> {
        let query = self.search.to_lowercase();
        let mut paths: Vec<PathBuf> = match self.view {
            View::Liked => self.liked.clone(),
            View::Queue => self.queue.clone(),
            View::Playlist(index) => self.playlists.get(index).map(|p| p.tracks.clone()).unwrap_or_default(),
            _ => self.tracks.iter().map(|t| t.path.clone()).collect(),
        };
        paths.retain(|p| self.tracks.iter().any(|t| &t.path == p)
            && {
                self.title_for(p).to_lowercase().contains(&query)
                    || self.artist_for(p).to_lowercase().contains(&query)
                    || self.album_for(p).to_lowercase().contains(&query)
            });
        let tracks = &self.tracks;
        if self.view != View::Queue { paths.sort_by(|a, b| {
            let ta = tracks.iter().find(|t| &t.path == a);
            let tb = tracks.iter().find(|t| &t.path == b);
            match self.sort_mode {
                1 => ta.map(|t| t.artist.to_lowercase()).cmp(&tb.map(|t| t.artist.to_lowercase())),
                2 => ta.map(|t| t.album.to_lowercase()).cmp(&tb.map(|t| t.album.to_lowercase())),
                3 => a.file_name().cmp(&b.file_name()),
                4 => a.cmp(b),
                _ => ta.map(|t| t.title.to_lowercase()).cmp(&tb.map(|t| t.title.to_lowercase())),
            }
        }); }
        paths
    }
}

fn read_audio_metadata(path: &Path) -> (String, String, String, Option<PathBuf>) {
    use lofty::prelude::*;
    let fallback = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Sans titre").to_owned();
    let Ok(tagged) = lofty::probe::Probe::open(path).and_then(|p| p.read()) else {
        return (fallback, String::new(), String::new(), None);
    };
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return (fallback, String::new(), String::new(), None);
    };
    let title = tag.title().map(|s| s.to_string()).filter(|s| !s.trim().is_empty()).unwrap_or(fallback);
    let artist = tag.artist().unwrap_or_default().to_string();
    let album = tag.album().unwrap_or_default().to_string();
    let cover_path = tag.pictures().first().and_then(|pic| {
        let dir = dirs::cache_dir()?.join("MRS").join("Music").join("covers");
        fs::create_dir_all(&dir).ok()?;
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        path.hash(&mut hasher);
        let dest = dir.join(format!("{:x}.img", hasher.finish()));
        if !dest.exists() { fs::write(&dest, pic.data()).ok()?; }
        Some(dest)
    });
    (title, artist, album, cover_path)
}

fn is_audio(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str(),
        "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "aiff"
    )
}

fn collect_audio(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_audio(&path, out);
        } else if is_audio(&path) {
            out.push(path);
        }
    }
}

fn glass_frame() -> egui::Frame {
    egui::Frame::new().fill(PANEL).stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(18)).inner_margin(egui::Margin::same(14))
}

fn soft_frame() -> egui::Frame {
    egui::Frame::new().fill(PANEL_SOFT).stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(14)).inner_margin(egui::Margin::same(12))
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(egui::Button::new(egui::RichText::new(label)
        .color(egui::Color32::from_rgb(9, 20, 17)).strong())
        .fill(ACCENT).stroke(egui::Stroke::NONE)
        .corner_radius(egui::CornerRadius::same(11)).min_size(egui::vec2(0.0, 36.0)))
}

fn time_label(seconds: f32) -> String {
    let total = seconds.max(0.0) as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

impl eframe::App for MrsMusic {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_media_events();
        let cover_path = self.current.as_ref().and_then(|p| self.tracks.iter().find(|t| &t.path == p)).and_then(|t| t.cover_path.clone());
        if cover_path != self.cover_texture_path {
            self.cover_texture = cover_path.as_ref().and_then(|path| fs::read(path).ok()).and_then(|bytes| image::load_from_memory(&bytes).ok()).map(|img| {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                ctx.load_texture("current-track-cover", color, egui::TextureOptions::LINEAR)
            });
            self.cover_texture_path = cover_path;
        }
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = PANEL;
        visuals.extreme_bg_color = egui::Color32::from_rgb(11, 15, 21);
        visuals.faint_bg_color = egui::Color32::from_rgb(30, 39, 49);
        visuals.selection.bg_fill = egui::Color32::from_rgb(39, 92, 75);
        visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
        visuals.widgets.noninteractive.bg_fill = PANEL_SOFT;
        visuals.widgets.noninteractive.fg_stroke.color = egui::Color32::from_rgb(220, 229, 236);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(34, 43, 54);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(47, 62, 72);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(49, 83, 72);
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT);
        visuals.window_corner_radius = egui::CornerRadius::same(18);
        visuals.menu_corner_radius = egui::CornerRadius::same(12);
        visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(9);
        visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(9);
        visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(9);
        visuals.widgets.active.corner_radius = egui::CornerRadius::same(9);
        ctx.set_visuals(visuals);
        ctx.style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(9.0, 8.0);
            style.spacing.button_padding = egui::vec2(12.0, 8.0);
            style.spacing.window_margin = egui::Margin::same(16);
            style.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(25.0));
            style.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            style.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        });

        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(20, 15)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("M").size(23.0).strong().color(ACCENT));
                    ui.label(egui::RichText::new("MRS MUSIC").size(16.0).strong().extra_letter_spacing(1.4));
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("YOUR SOUND. YOUR SPACE.").size(9.0).color(MUTED).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if primary_button(ui, "＋  Importer").clicked() {
                            if let Some(files) = rfd::FileDialog::new()
                                .add_filter("Fichiers audio", &["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "aiff"])
                                .pick_files() { self.add_files(files); }
                        }
                        if ui.button("Dossier").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() { self.add_folder(&folder); }
                        }
                    });
                });
            });

        egui::SidePanel::left("navigation")
            .resizable(true).default_width(218.0).width_range(180.0..=280.0)
            .frame(egui::Frame::new().fill(BG)
                .inner_margin(egui::Margin { left: 16, right: 12, top: 8, bottom: 14 }))
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("ESPACE MUSICAL").size(10.0).strong().color(MUTED));
                ui.add_space(8.0);
                let nav = [
                    (View::Home, "⌂", "Accueil"),
                    (View::Library, "▤", "Bibliothèque"),
                    (View::Liked, "♥", "Titres likés"),
                    (View::Queue, "☷", "File d'attente"),
                    (View::Spotify, "♫", "Spotify"),
                ];
                for (view, icon, label) in nav {
                    let selected = self.view == view;
                    if ui.selectable_label(selected, format!("{icon}   {label}")).clicked() {
                        self.view = view;
                    }
                }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("PLAYLISTS").size(10.0).strong().color(MUTED));
                    if ui.small_button("+").clicked() {
                        self.playlist_name = "Nouvelle playlist".into();
                    }
                });
                for (index, playlist) in self.playlists.iter().enumerate() {
                    if ui.selectable_label(self.view == View::Playlist(index),
                        format!("♫   {}", playlist.name)).clicked() {
                        self.view = View::Playlist(index);
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(egui::RichText::new(&self.last_save).size(10.0).color(MUTED));
                    ui.label(egui::RichText::new(&self.status).size(10.0).color(MUTED));
                    ui.label(egui::RichText::new("MRS MUSIC · LOCAL").size(9.0).color(MUTED));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG)
                .inner_margin(egui::Margin { left: 8, right: 18, top: 8, bottom: 10 }))
            .show(ctx, |ui| {
                if self.view == View::Spotify {
                    self.spotify_ui(ui);
                } else {
                egui::Frame::new().fill(egui::Color32::from_rgb(18, 30, 32))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 77, 72)))
                    .corner_radius(egui::CornerRadius::same(20))
                    .inner_margin(egui::Margin::same(22))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("TON UNIVERS AUDIO").size(10.0).strong().color(ACCENT));
                                ui.add_space(4.0);
                                let heading = match self.view {
                                    View::Home => "Toute ta musique.",
                                    View::Library => "Bibliothèque",
                                    View::Liked => "Titres likés",
                                    View::Queue => "File d'attente",
                                    View::Playlist(_) => "Ta playlist",
                                    View::Spotify => "Spotify",
                                };
                                ui.heading(egui::RichText::new(heading).size(29.0).strong());
                                ui.label(egui::RichText::new("Une expérience fluide, sans bruit en arrière-plan.").color(MUTED));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                egui::Frame::new().fill(egui::Color32::from_rgb(31, 57, 51))
                                    .corner_radius(egui::CornerRadius::same(16))
                                    .inner_margin(egui::Margin::same(15))
                                    .show(ui, |ui| {
                                        ui.vertical_centered(|ui| {
                                            ui.label(egui::RichText::new("♫").size(29.0).color(ACCENT));
                                            ui.label(egui::RichText::new(format!("{} TITRES", self.tracks.len())).size(9.0).strong().color(ACCENT));
                                        });
                                    });
                            });
                        });
                    });

                ui.add_space(14.0);
                glass_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("⌕").size(19.0).color(MUTED));
                        ui.add_sized([ui.available_width(), 30.0],
                            egui::TextEdit::singleline(&mut self.search)
                                .hint_text("Rechercher titres et fichiers…").frame(false));
                        if !self.search.is_empty() && ui.small_button("Effacer").clicked() {
                            self.search.clear();
                        }
                    });
                });
                ui.add_space(12.0);

                if !self.playlist_name.is_empty() {
                    soft_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Nouvelle playlist");
                            ui.text_edit_singleline(&mut self.playlist_name);
                            if primary_button(ui, "Créer").clicked() { self.create_playlist(); }
                            if ui.small_button("Annuler").clicked() { self.playlist_name.clear(); }
                        });
                    });
                    ui.add_space(8.0);
                }

                let visible = self.visible_paths();
                soft_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(match self.view {
                            View::Liked => "TES TITRES AIMÉS",
                            View::Queue => "À SUIVRE",
                            View::Playlist(_) => "PLAYLIST",
                            _ => "TA COLLECTION",
                        }).size(11.0).strong().color(MUTED));
                        ui.label(egui::RichText::new(format!("·  {} morceau(x)", visible.len())).size(10.0).color(MUTED));
                        if self.view != View::Queue {
                            egui::ComboBox::from_id_salt("sort_mode")
                                .selected_text(match self.sort_mode { 1 => "Artiste", 2 => "Album", 3 => "Nom de fichier", 4 => "Chemin", _ => "Titre" })
                                .show_ui(ui, |ui| {
                                    for (value, label) in [(0, "Titre"), (1, "Artiste"), (2, "Album"), (3, "Nom de fichier"), (4, "Chemin")] {
                                        ui.selectable_value(&mut self.sort_mode, value, label);
                                    }
                                });
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("＋ Playlist").clicked() {
                                self.playlist_name = "Nouvelle playlist".into();
                            }
                            if ui.small_button("Tout lire").clicked() {
                                if let Some(path) = visible.first().cloned() {
                                    self.queue = visible.iter().skip(1).cloned().collect();
                                    self.play_path(&path);
                                }
                            }
                        });
                    });
                    ui.add_space(7.0);
                    ui.horizontal(|ui| {
                        ui.add_sized([30.0, 18.0], egui::Label::new(egui::RichText::new("#").size(10.0).color(MUTED)));
                        ui.add_sized([ui.available_width() * 0.53, 18.0],
                            egui::Label::new(egui::RichText::new("TITRE").size(9.0).strong().color(MUTED)));
                        ui.label(egui::RichText::new("FORMAT").size(9.0).strong().color(MUTED));
                    });
                    ui.separator();

                    egui::ScrollArea::vertical().auto_shrink([false, false])
                        .max_height(ui.available_height().max(120.0))
                        .show(ui, |ui| {
                            for (row, path) in visible.iter().enumerate() {
                                let title = self.title_for(path);
                                let artist = self.artist_for(path);
                                let album = self.album_for(path);
                                let active = self.current.as_ref() == Some(path);
                                let selected = self.selected.as_ref() == Some(path);
                                let liked = self.is_liked(path);
                                ui.horizontal(|ui| {
                                    ui.add_sized([30.0, 30.0], egui::Label::new(
                                        egui::RichText::new(if active { "♫".into() } else { format!("{:02}", row + 1) })
                                            .size(11.0).color(if active { ACCENT } else { MUTED })));
                                    let title_width = ui.available_width() * 0.55;
                                    if ui.add_sized([title_width, 32.0],
                                        egui::Button::new(egui::RichText::new(&title)
                                            .color(if active { ACCENT } else { egui::Color32::from_rgb(225, 232, 238) }))
                                            .fill(if selected { egui::Color32::from_rgb(35, 54, 53) } else { egui::Color32::TRANSPARENT })
                                            .stroke(egui::Stroke::NONE).corner_radius(egui::CornerRadius::same(8))
                                            ).clicked() {
                                        self.selected = Some(path.clone());
                                        self.play_path(path);
                                    }
                                    ui.vertical(|ui| {
                                        if !artist.is_empty() || !album.is_empty() {
                                            ui.label(egui::RichText::new(format!("{}  ·  {}", if artist.is_empty() { "Artiste inconnu" } else { &artist }, if album.is_empty() { "Album inconnu" } else { &album })).size(9.0).color(MUTED));
                                        }
                                    });
                                    ui.label(egui::RichText::new(path.extension().and_then(|s| s.to_str())
                                        .unwrap_or("AUDIO").to_uppercase()).size(9.0).color(MUTED));
                                    if ui.small_button(if liked { "♥" } else { "♡" }).clicked() {
                                        self.toggle_like(path);
                                    }
                                    if ui.small_button("＋").on_hover_text("Ajouter à la file").clicked() {
                                        self.enqueue(path);
                                    }
                                    if !self.playlists.is_empty() {
                                        ui.menu_button("···", |ui| {
                                            for index in 0..self.playlists.len() {
                                                let name = self.playlists[index].name.clone();
                                                if ui.button(format!("Ajouter à {name}")).clicked() {
                                                    self.selected = Some(path.clone());
                                                    self.add_selected_to_playlist(index);
                                                    ui.close_menu();
                                                }
                                            }
                                        });
                                    }
                                    if self.view == View::Queue {
                                        if ui.small_button("↑").clicked() { self.move_queue(row, -1); }
                                        if ui.small_button("↓").clicked() { self.move_queue(row, 1); }
                                    }
                                    if self.view == View::Queue || matches!(self.view, View::Playlist(_)) {
                                        if ui.small_button("×").on_hover_text("Retirer de cette liste").clicked() {
                                            match self.view {
                                                View::Queue => self.queue.retain(|p| p != path),
                                                View::Playlist(index) => {
                                                    if let Some(playlist) = self.playlists.get_mut(index) {
                                                        playlist.tracks.retain(|p| p != path);
                                                    }
                                                    self.save();
                                                }
                                                _ => {}
                                            }
                                        }
                                    }
                                });
                            }
                        });
                });
                }
            });

        egui::TopBottomPanel::bottom("now_playing")
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(13, 18, 25))
                .stroke(egui::Stroke::new(1.0, BORDER))
                .inner_margin(egui::Margin::symmetric(18, 9)))
            .show(ctx, |ui| {
                let current = self.current.clone();
                let title = current.as_ref().map(|p| self.title_for(p)).unwrap_or_else(|| "Prêt à écouter".into());
                ui.horizontal(|ui| {
                    if let Some(texture) = &self.cover_texture {
                        ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(54.0, 54.0)));
                    } else {
                        egui::Frame::new().fill(egui::Color32::from_rgb(34, 58, 52))
                            .corner_radius(egui::CornerRadius::same(9)).inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| { ui.label(egui::RichText::new("♫").size(19.0).color(ACCENT)); });
                    }
                    ui.add_space(3.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(title).strong().color(egui::Color32::from_rgb(235, 240, 244)));
                        let artist = current.as_ref().map(|p| self.artist_for(p)).unwrap_or_default();
                        let album = current.as_ref().map(|p| self.album_for(p)).unwrap_or_default();
                        ui.label(egui::RichText::new(if artist.is_empty() { "MRS MUSIC" } else { &artist }).size(9.0).color(MUTED));
                        if !album.is_empty() { ui.label(egui::RichText::new(album).size(8.0).color(MUTED)); }
                    });
                    ui.add_space(10.0);
                    if ui.small_button("⏮").clicked() { self.previous(); }
                    if ui.small_button(if self.is_playing() { "Ⅱ" } else { "▶" }).clicked() { self.toggle_play(); }
                    if ui.small_button("⏭").clicked() { self.next(); }
                    if ui.small_button(if self.shuffle { "🔀" } else { "⇄" })
                        .on_hover_text("Lecture aléatoire").clicked() { self.shuffle = !self.shuffle; }
                    if ui.small_button(match self.repeat { 1 => "🔁", 2 => "🔂", _ => "↻" })
                        .on_hover_text("Répétition : désactivée / tout / un titre").clicked() {
                        self.repeat = (self.repeat + 1) % 3;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("VOL").size(9.0).strong().color(MUTED));
                        if ui.add_sized([90.0, 18.0], egui::Slider::new(&mut self.volume, 0.0..=1.0).show_value(false)).changed() {
                            if let Some(sink) = &self.sink { sink.set_volume(self.volume); }
                        }
                    });
                });

                let position = self.sink.as_ref().map(|s| s.get_pos().as_secs_f32()).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(time_label(position)).size(9.0).color(MUTED));
                    if self.current_duration > 0.0 {
                        let mut seek = position.min(self.current_duration);
                        let response = ui.add_sized([ui.available_width() - 45.0, 12.0],
                            egui::Slider::new(&mut seek, 0.0..=self.current_duration).show_value(false));
                        if response.drag_stopped() {
                            if let Some(sink) = &self.sink {
                                let _ = sink.try_seek(Duration::from_secs_f32(seek));
                            }
                        }
                    } else {
                        ui.add_sized([ui.available_width() - 45.0, 12.0], egui::ProgressBar::new(0.0));
                    }
                    ui.label(egui::RichText::new(time_label(self.current_duration)).size(9.0).color(MUTED));
                });
            });

        if self.sink.as_ref().is_some_and(|sink| sink.empty()) && self.current.is_some() {
            self.next();
        }
        if self.is_playing() {
            ctx.request_repaint_after(Duration::from_millis(700));
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MRS Music")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([820.0, 580.0]),
        ..Default::default()
    };
    eframe::run_native("MRS Music", options, Box::new(|cc| Ok(Box::new(MrsMusic::new(cc)))))
}
