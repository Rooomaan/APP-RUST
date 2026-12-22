use eframe::egui;
use rodio::{Decoder, OutputStream, Sink};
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
            status: "Importe tes premiers morceaux".into(),
            volume: 0.72,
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
        self.tracks.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
        self.status = format!("{added} nouveau(x) titre(s) · {} dans la bibliothèque", self.tracks.len());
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
                sink.set_volume(self.volume);
                sink.append(source);
                self.stream = Some(stream);
                self.sink = Some(sink);
                self.current = Some(index);
                self.selected = Some(index);
                self.status = format!("Lecture · {}", track.title);
            }
            Err(error) => self.status = format!("Décodage impossible : {error}"),
        }
    }

    fn toggle_play(&mut self) {
        if let Some(sink) = &self.sink {
            if sink.is_paused() {
                sink.play();
                self.status = "Lecture en cours".into();
            } else {
                sink.pause();
                self.status = "Lecture en pause".into();
            }
        } else if let Some(index) = self.selected {
            self.play_index(index);
        } else if !self.tracks.is_empty() {
            self.play_index(0);
        }
    }

    fn next(&mut self) {
        if !self.tracks.is_empty() {
            let index = self.current.map_or(0, |i| (i + 1) % self.tracks.len());
            self.play_index(index);
        }
    }

    fn previous(&mut self) {
        if !self.tracks.is_empty() {
            let index = self.current.map_or(0, |i| i.saturating_sub(1));
            self.play_index(index);
        }
    }

    fn is_playing(&self) -> bool {
        self.sink.as_ref().is_some_and(|sink| !sink.is_paused() && !sink.empty())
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

fn glass_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(18))
        .inner_margin(egui::Margin::same(14))
}

fn soft_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL_SOFT)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(12))
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(egui::Color32::from_rgb(9, 20, 17)).strong())
            .fill(ACCENT)
            .stroke(egui::Stroke::NONE)
            .corner_radius(egui::CornerRadius::same(11))
            .min_size(egui::vec2(0.0, 36.0)),
    )
}

impl eframe::App for MrsMusic {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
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

        egui::SidePanel::left("navigation")
            .resizable(true)
            .default_width(218.0)
            .width_range(180.0..=280.0)
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin { left: 16, right: 12, top: 8, bottom: 14 }))
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("ESPACE MUSICAL").size(10.0).strong().color(MUTED));
                ui.add_space(8.0);
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(25, 43, 40))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(53, 105, 85)))
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(12, 11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("◫").size(17.0).color(ACCENT));
                            ui.label(egui::RichText::new("Bibliothèque").strong().color(egui::Color32::WHITE));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(self.tracks.len().to_string()).small().color(ACCENT));
                            });
                        });
                    });
                ui.add_space(18.0);
                ui.label(egui::RichText::new("COLLECTION").size(10.0).strong().color(MUTED));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("♫").color(ACCENT));
                    ui.label("Tous les titres");
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("♡").color(MUTED));
                    ui.label(egui::RichText::new("Favoris").color(MUTED));
                });
                ui.add_space(18.0);
                ui.label(egui::RichText::new("LECTURE").size(10.0).strong().color(MUTED));
                ui.add_space(7.0);
                ui.label(egui::RichText::new("Ta musique, en local.").color(MUTED).small());
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.label(egui::RichText::new("MRS MUSIC  ·  0.1").size(10.0).color(MUTED));
                    ui.label(egui::RichText::new(&self.status).size(10.0).color(MUTED));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin { left: 8, right: 18, top: 8, bottom: 10 }))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(18, 30, 32))
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(48, 77, 72)))
                    .corner_radius(egui::CornerRadius::same(20))
                    .inner_margin(egui::Margin::same(22))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new("TON UNIVERS AUDIO").size(10.0).strong().color(ACCENT));
                                ui.add_space(4.0);
                                ui.heading(egui::RichText::new("Toute ta musique.").size(29.0).strong());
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
                                .hint_text("Rechercher dans ta bibliothèque…")
                                .frame(false));
                        if !self.search.is_empty() && ui.small_button("Effacer").clicked() {
                            self.search.clear();
                        }
                    });
                });
                ui.add_space(12.0);

                let query = self.search.to_lowercase();
                let visible: Vec<usize> = self.tracks.iter().enumerate()
                    .filter(|(_, track)| track.title.to_lowercase().contains(&query))
                    .map(|(i, _)| i).collect();

                soft_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("MORCEAUX").size(11.0).strong().color(MUTED));
                        ui.label(egui::RichText::new(format!("·  {} résultat(s)", visible.len())).size(10.0).color(MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Lecture aléatoire").clicked() && !self.tracks.is_empty() {
                                let index = (self.tracks.len() / 2).min(self.tracks.len() - 1);
                                self.play_index(index);
                            }
                        });
                    });
                    ui.add_space(7.0);
                    ui.horizontal(|ui| {
                        ui.add_sized([30.0, 18.0], egui::Label::new(egui::RichText::new("#").size(10.0).color(MUTED)));
                        ui.add_sized([ui.available_width() * 0.52, 18.0], egui::Label::new(egui::RichText::new("TITRE").size(9.0).strong().color(MUTED)));
                        ui.label(egui::RichText::new("FICHIER").size(9.0).strong().color(MUTED));
                    });
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(ui.available_height().max(120.0))
                        .show(ui, |ui| {
                            for index in visible {
                                let track = &self.tracks[index];
                                let active = self.current == Some(index);
                                let selected = self.selected == Some(index);
                                let response = ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), 43.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        let track_number = if active { "♫".to_owned() } else { format!("{:02}", index + 1) };
                                        ui.add_sized([30.0, 30.0], egui::Label::new(
                                            egui::RichText::new(track_number)
                                                .size(11.0).color(if active { ACCENT } else { MUTED })
                                        ));
                                        let title_width = ui.available_width() * 0.56;
                                        let title = ui.add_sized([title_width, 32.0],
                                            egui::Button::new(egui::RichText::new(&track.title)
                                                .color(if active { ACCENT } else { egui::Color32::from_rgb(225, 232, 238) }))
                                                .fill(if selected { egui::Color32::from_rgb(35, 54, 53) } else { egui::Color32::TRANSPARENT })
                                                .stroke(egui::Stroke::NONE)
                                                .corner_radius(egui::CornerRadius::same(8))
                                                .horizontal_align(egui::Align::LEFT));
                                        ui.label(egui::RichText::new(track.path.extension().and_then(|s| s.to_str()).unwrap_or("AUDIO").to_uppercase())
                                            .size(9.0).color(MUTED));
                                        title.clicked()
                                    },
                                );
                                if response.inner {
                                    self.play_index(index);
                                }
                                if response.response.hovered() {
                                    ui.painter().rect_stroke(response.response.rect, 8.0,
                                        egui::Stroke::new(1.0, BORDER), egui::StrokeKind::Inside);
                                }
                            }
                        });
                });
            });

        egui::TopBottomPanel::bottom("now_playing")
            .frame(egui::Frame::new().fill(egui::Color32::from_rgb(13, 18, 25))
                .stroke(egui::Stroke::new(1.0, BORDER))
                .inner_margin(egui::Margin::symmetric(18, 10)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let current = self.current.and_then(|i| self.tracks.get(i));
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(34, 58, 52))
                        .corner_radius(egui::CornerRadius::same(9))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("♫").size(19.0).color(ACCENT));
                        });
                    ui.add_space(3.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(current.map(|t| t.title.as_str()).unwrap_or("Prêt à écouter"))
                            .strong().color(egui::Color32::from_rgb(235, 240, 244)));
                        ui.label(egui::RichText::new(current.and_then(|t| t.path.extension())
                            .and_then(|s| s.to_str()).unwrap_or("MRS MUSIC"))
                            .size(9.0).color(MUTED));
                    });
                    ui.add_space(20.0);
                    if ui.button("⏮").clicked() { self.previous(); }
                    let playing = self.is_playing();
                    let play = ui.add(egui::Button::new(egui::RichText::new(if playing { "Ⅱ" } else { "▶" }).size(17.0).color(egui::Color32::from_rgb(8, 20, 16)))
                        .fill(ACCENT).corner_radius(egui::CornerRadius::same(18)).min_size(egui::vec2(38.0, 38.0)));
                    if play.clicked() { self.toggle_play(); }
                    if ui.button("⏭").clicked() { self.next(); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("VOL").size(9.0).strong().color(MUTED));
                        if ui.add_sized([100.0, 18.0], egui::Slider::new(&mut self.volume, 0.0..=1.0).show_value(false)).changed() {
                            if let Some(sink) = &self.sink { sink.set_volume(self.volume); }
                        }
                        ui.label(egui::RichText::new("◖))").color(MUTED));
                    });
                });
            });

        // Idle mode is event-driven; periodic repaint is requested only during playback.
        if self.is_playing() {
            ctx.request_repaint_after(Duration::from_millis(900));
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
    eframe::run_native("MRS Music", options, Box::new(|_cc| Ok(Box::new(MrsMusic::default()))))
}
