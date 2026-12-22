use eframe::egui;
use rodio::{Decoder, OutputStream, Sink};
use std::{
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
};

#[derive(Clone)]
struct Track {
    path: PathBuf,
    title: String,
}

struct MrsMusic {
    tracks: Vec<Track>,
    selected: Option<usize>,
    current: Option<usize>,
    stream: Option<OutputStream>,
    sink: Option<Sink>,
    search: String,
    status: String,
    volume: f32,
}

impl Default for MrsMusic {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            selected: None,
            current: None,
            stream: None,
            sink: None,
            search: String::new(),
            status: "Ajoute un dossier ou des fichiers pour commencer.".into(),
            volume: 0.75,
        }
    }
}

impl MrsMusic {
    fn add_files(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0;
        for path in paths {
            if is_audio(&path) && !self.tracks.iter().any(|t| t.path == path) {
                let title = path.file_stem().and_then(|s| s.to_str())
                    .unwrap_or("Sans titre").to_owned();
                self.tracks.push(Track { path, title });
                added += 1;
            }
        }
        self.status = format!("{added} titre(s) ajouté(s) · {} au total", self.tracks.len());
        if self.selected.is_none() && !self.tracks.is_empty() {
            self.selected = Some(0);
        }
    }

    fn add_folder(&mut self, root: &Path) {
        let mut found = Vec::new();
        collect_audio(root, &mut found);
        self.add_files(found);
    }

    fn play_index(&mut self, index: usize) {
        let Some(track) = self.tracks.get(index) else { return };
        let file = match File::open(&track.path) {
            Ok(file) => file,
            Err(error) => {
                self.status = format!("Impossible d'ouvrir le fichier : {error}");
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
                self.status = format!("Impossible de créer le lecteur : {error}");
                return;
            }
        };
        match Decoder::new(BufReader::new(file)) {
            Ok(source) => {
                sink.set_volume(self.volume);
                sink.append(source);
                self.stream = Some(stream);
                self.sink = Some(sink);
                self.current = Some(index);
                self.selected = Some(index);
                self.status = format!("Lecture : {}", track.title);
            }
            Err(error) => self.status = format!("Format audio non pris en charge : {error}"),
        }
    }

    fn toggle_play(&mut self) {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                self.status = "Lecture".into();
            } else {
                sink.pause();
                self.status = "En pause".into();
            }
        } else if let Some(index) = self.selected {
            self.play_index(index);
        } else if !self.tracks.is_empty() {
            self.play_index(0);
        }
    }

    fn next(&mut self) {
        if self.tracks.is_empty() { return; }
        let next = self.current.map_or(0, |i| (i + 1) % self.tracks.len());
        self.play_index(next);
    }

    fn previous(&mut self) {
        if self.tracks.is_empty() { return; }
        let previous = self.current.map_or(0, |i| i.saturating_sub(1));
        self.play_index(previous);
    }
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

impl eframe::App for MrsMusic {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        let accent = egui::Color32::from_rgb(70, 205, 145);

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("MRS").color(accent).strong());
                ui.heading("MUSIC");
                ui.add_space(18.0);
                ui.label(egui::RichText::new("LECTEUR LOCAL").small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("＋ Ajouter des fichiers").clicked() {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Audio", &["mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "aiff"])
                            .pick_files() {
                            self.add_files(files);
                        }
                    }
                    if ui.button("Dossier").clicked() {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            self.add_folder(&folder);
                        }
                    }
                });
            });
        });

        egui::SidePanel::left("sidebar").resizable(true).default_width(205.0).show(ctx, |ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new("BIBLIOTHÈQUE").small().strong().color(accent));
            ui.add_space(8.0);
            ui.label(format!("♫  Tous les titres  ·  {}", self.tracks.len()));
            ui.separator();
            ui.label(egui::RichText::new("COLLECTION").small().weak());
            ui.label("♪  Ma musique");
            ui.add_space(12.0);
            ui.label(egui::RichText::new("À PROPOS").small().weak());
            ui.label("MRS Music");
            ui.label(egui::RichText::new("Natif · Rust · Léger").small().weak());
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new(&self.status).small().weak());
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);
            ui.heading("Ta bibliothèque");
            ui.label(egui::RichText::new("Toute ta musique, sans compte ni service en arrière-plan.").weak());
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label("⌕");
                ui.add_sized([ui.available_width(), 30.0],
                    egui::TextEdit::singleline(&mut self.search).hint_text("Rechercher un titre…"));
            });
            ui.add_space(12.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Grid::new("tracks").striped(true).num_columns(3).spacing([12.0, 9.0]).show(ui, |ui| {
                    ui.label(egui::RichText::new("TITRE").small().weak());
                    ui.label(egui::RichText::new("FICHIER").small().weak());
                    ui.label(egui::RichText::new("ACTION").small().weak());
                    ui.end_row();

                    let query = self.search.to_lowercase();
                    let visible: Vec<usize> = self.tracks.iter().enumerate()
                        .filter(|(_, track)| track.title.to_lowercase().contains(&query))
                        .map(|(i, _)| i).collect();
                    for index in visible {
                        let track = &self.tracks[index];
                        let is_current = self.current == Some(index);
                        let title = if is_current { format!("♫  {}", track.title) } else { track.title.clone() };
                        if ui.selectable_label(self.selected == Some(index),
                            egui::RichText::new(title).color(if is_current { accent } else { ui.visuals().text_color() })).clicked() {
                            self.selected = Some(index);
                        }
                        ui.label(track.path.file_name().and_then(|s| s.to_str()).unwrap_or("Audio"));
                        if ui.small_button("▶").clicked() {
                            self.play_index(index);
                        }
                        ui.end_row();
                    }
                });
            });
        });

        egui::TopBottomPanel::bottom("player").show(ctx, |ui| {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                if ui.button("⏮").clicked() { self.previous(); }
                let playing = self.sink.as_ref().is_some_and(|s| !s.is_paused());
                if ui.button(if playing { "Ⅱ" } else { "▶" }).clicked() { self.toggle_play(); }
                if ui.button("⏭").clicked() { self.next(); }
                ui.separator();
                let now = self.current.and_then(|i| self.tracks.get(i))
                    .map(|t| t.title.as_str()).unwrap_or("Aucun titre");
                ui.label(egui::RichText::new(now).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label("Volume");
                    if ui.add(egui::Slider::new(&mut self.volume, 0.0..=1.0).show_value(false).fixed_decimals(2)).changed() {
                        if let Some(sink) = &self.sink { sink.set_volume(self.volume); }
                    }
                });
            });
            ui.add_space(5.0);
        });

        ctx.request_repaint_after(std::time::Duration::from_millis(250));
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MRS Music")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([760.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("MRS Music", options, Box::new(|_cc| Ok(Box::new(MrsMusic::default()))))
}
