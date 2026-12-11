//! [Claude] 1.0.13 (Franz): Simple mode, the page Salin opens on until
//! "Open the full app" is pressed. It has only what live subtitles need:
//! Start, the captions, the overlay's main switches, Translate, and Install
//! model (which asks whether to install Whisper and where). Every part says
//! what it is when pointed at.
//! [Claude] 1.0.15 (Franz): Simple mode has Engine too (Automatic, Whisper or
//! Gemini), for PCs without an NVIDIA card; with Gemini the Whisper model
//! isn't needed to start.

use super::*;

/// Simple mode's Install model popup.
pub(in crate::app) struct ModelSetup {
    pub(in crate::app) step: ModelStep,
    pub(in crate::app) folder: String,
    pub(in crate::app) problem: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum ModelStep {
    Ask,
    Folder,
}

impl ModelSetup {
    pub(in crate::app) fn new(folder: &std::path::Path) -> Self {
        Self { step: ModelStep::Ask, folder: folder.display().to_string(), problem: None }
    }
}

enum ModelAction {
    None,
    Close,
    Install(PathBuf),
}

/// A heading over a part of Simple mode, with what the part is for.
fn simple_title(ui: &mut egui::Ui, title: &str, tip: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).size(15.0).strong()).on_hover_text(tip);
    let (rect, line) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    line.on_hover_text(tip);
    ui.painter().rect_filled(rect, 0.0, theme::accent().gamma_multiply(0.5));
    ui.add_space(6.0);
}

fn note(ui: &mut egui::Ui, text: impl Into<String>, tip: &str) {
    ui.add(egui::Label::new(RichText::new(text.into()).size(10.0).color(theme::muted())).wrap()).on_hover_text(tip);
}

/// The folder typed or picked in Install model, made and checked: whole
/// path, writable, and room for what still has to be downloaded there.
pub(in crate::app) fn prepare_model_folder(text: &str, need: u64) -> Result<PathBuf, String> {
    let text = text.trim().trim_matches('"').trim();
    if text.is_empty() {
        return Err("Type a folder, or press Browse.".to_owned());
    }
    let dir = PathBuf::from(text);
    if !dir.is_absolute() {
        return Err("Type the whole path, starting with the drive (for example D:\\Salin\\models).".to_owned());
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("Salin couldn't make this folder: {e}. Pick another one."))?;
    let probe = dir.join(format!(".salin-write-test-{}", std::process::id()));
    std::fs::write(&probe, b"salin").map_err(|e| format!("Salin can't save files in this folder: {e}. Pick another one."))?;
    std::fs::remove_file(&probe).map_err(|e| format!("Salin can't tidy up its test file in this folder: {e}. Pick another one."))?;
    if let Some(free) = free_space(&dir) {
        if free < need + 200_000_000 {
            return Err(format!("This drive has {} free, and the model needs about {}. Pick a folder on another drive.", format_bytes(free), format_bytes(need)));
        }
    }
    Ok(dir)
}

#[cfg(windows)]
fn free_space(dir: &std::path::Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = dir.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let mut free = 0_u64;
    // SAFETY: wide is a NUL-terminated UTF-16 path; free outlives the call.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
fn free_space(_: &std::path::Path) -> Option<u64> {
    None
}

/// A popup in the middle of the window, over a dimmed window that can't be
/// clicked while it is open.
pub(in crate::app) fn popup(ctx: &egui::Context, id: &str, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new((id, "dim"))).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(160));
    });
    let width = (screen.width() - 60.0).clamp(240.0, 480.0);
    egui::Window::new(title)
        .id(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(width)
        .show(ctx, |ui| {
            ui.set_width(width);
            add(ui);
        });
}

fn accent_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_owned()).strong().color(Color32::from_rgb(20, 21, 24))).fill(theme::accent()).min_size(Vec2::new(90.0, 26.0))
}

impl SalinApp {
    /// The Simple mode window body (the top bar is shared with the full app).
    pub(in crate::app) fn show_simple(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().frame(egui::Frame::none().fill(theme::panel_fill())).show(ctx, |ui| {
            if self.last_error.is_some() || self.warning.is_some() {
                ui.add_space(4.0);
                egui::Frame::none().inner_margin(egui::Margin::symmetric(8.0, 0.0)).show(ui, |ui| {
                    self.banners(ui);
                });
            }
            let body = ui.available_rect_before_wrap();
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body).id_salt("salin_simple_page"), |ui| {
                ui.set_clip_rect(body.intersect(ui.clip_rect()));
                // Like Live: the captions beside the settings when there is
                // room and the floating overlay is off.
                if tabs::is_wide(self.layout, body.width()) && !self.overlay_enabled() {
                    let (left, right) = tabs::split(ui, body, "simple", &mut self.live_split, tabs::LIVE_SPLIT);
                    self.captions_panel(ui, left);
                    self.scroll_page(ui, MainTab::Live, right, |app, ui| app.simple_settings(ui, false));
                } else {
                    self.scroll_page(ui, MainTab::Live, body, |app, ui| app.simple_settings(ui, true));
                }
            });
            ui.allocate_rect(body, egui::Sense::hover());
        });
    }

    /// Simple mode's parts, top to bottom. `captions`: the captions go in
    /// this column too (one-column page).
    fn simple_settings(&mut self, ui: &mut egui::Ui, captions: bool) {
        self.simple_engine(ui);
        if self.active_engine() == EngineChoice::Gemini {
            self.simple_voice(ui);
        }
        // [Claude] 1.0.19 (Franz): only what applies: the model until it is
        // installed (Whisper), the voice with Gemini.
        if self.uses_whisper() && (!self.model_ready || self.downloading) {
            self.simple_install(ui);
        }
        self.simple_start(ui);
        if captions {
            ui.add_space(8.0);
            self.transcript_box(ui);
        }
        self.simple_overlay(ui);
        self.simple_translate(ui);
        self.simple_full_app(ui);
        ui.add_space(12.0);
    }

    fn simple_start(&mut self, ui: &mut egui::Ui) {
        simple_title(ui, "Start", "Starts and stops the live subtitles.");
        ui.horizontal(|ui| {
            let active = self.running || self.starting;
            let color = if active { Color32::from_rgb(198, 96, 84) } else { theme::accent() };
            let button = egui::Button::new(RichText::new(if active { "Stop" } else { "Start" }).size(16.0).strong().color(Color32::from_rgb(20, 21, 24)))
                .fill(color)
                .stroke(Stroke::new(1.0_f32, color))
                .min_size(Vec2::new(140.0, 38.0));
            let tip = if active { "Stops listening. The captions stay until you press Start again." } else { "Starts listening to everything your PC plays and writes it as English subtitles." };
            let why_not = if self.downloading { "Wait for the speech model to finish downloading." } else { "Install the speech model first: press Install model." };
            let response = ui.add_enabled(self.can_start(), button).on_hover_text(tip).on_disabled_hover_text(why_not);
            if response.clicked() {
                if active { self.stop_session(); } else { self.start_session(); }
            }
            if self.starting {
                ui.spinner().on_hover_text("Loading the speech model. This takes a few seconds.");
            }
            if let Some(started) = self.started_at {
                ui.label(RichText::new(elapsed_label(started.elapsed())).monospace().size(11.0).color(theme::muted())).on_hover_text("How long Salin has been listening.");
            }
        });
        let hint = if self.running {
            "Listening. Play speech in any language; the English line appears a moment after each sentence."
        } else if self.can_start() {
            "Press Start, then play a video or audio on your PC."
        } else {
            "Install the speech model first (above), then press Start."
        };
        note(ui, self.activity_text().unwrap_or(hint), "What Salin is doing, or what to do next.");
    }

    /// [Claude] 1.0.15 (Franz): Automatic, Whisper or Gemini, and Set up Gemini.
    fn simple_engine(&mut self, ui: &mut egui::Ui) {
        simple_title(ui, "Engine", "What turns the sound into English subtitles. Whisper runs on this PC; Gemini runs in Google's cloud and is much faster on PCs without an NVIDIA graphics card.");
        self.engine_picker(ui, "salin_simple_engine", false);
        if self.offers_gemini_key() {
            self.gemini_key_row(ui, false);
        }
    }

    /// [Claude] 1.0.17 (Franz): one switch; the voice, output and volume are in the full app.
    fn simple_voice(&mut self, ui: &mut egui::Ui) {
        simple_title(ui, "Voice", "Gemini can read the translation aloud in a Google voice, about a second behind the speaker.");
        self.voice_switch(ui);
        if self.speech.enabled {
            note(ui, "Pick the voice, the output and the volume in the full app (Live > Voice).", "Where the other voice settings are.");
        }
    }

    fn simple_install(&mut self, ui: &mut egui::Ui) {
        let model = self.whisper_model.file();
        simple_title(ui, "Install model", "The speech model turns what your PC plays into English text. Salin needs it once.");
        if self.downloading {
            let fraction = self.download_total.map(|total| self.download_bytes as f32 / total.max(1) as f32).unwrap_or(0.0).clamp(0.0, 1.0);
            ui.add(egui::ProgressBar::new(fraction).show_percentage().animate(true)).on_hover_text("How much of the speech model is downloaded. Each file is checked when it arrives.");
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} downloaded into {}", format_bytes(self.download_bytes), self.model_dir.display())).size(10.0).color(theme::muted()))
                    .on_hover_text("The folder the speech model goes in.");
                if ui.button("Cancel").on_hover_text("Stops the download. Press Install model to start it again later.").clicked() {
                    self.cancel_download();
                }
            });
        } else {
            let text = format!("Salin needs its speech model, {} ({}), before it can start. It is downloaded once.", model.name, model.size_label.trim_start_matches("about "));
            ui.add(egui::Label::new(text).wrap()).on_hover_text("Whisper runs on this PC, so nothing you play is uploaded.");
            if ui.add(accent_button("Install model…")).on_hover_text("Asks whether to install Whisper and which folder to put it in, then downloads and checks it.").clicked() {
                self.model_setup = Some(ModelSetup::new(&self.model_dir));
            }
        }
    }

    fn simple_overlay(&mut self, ui: &mut egui::Ui) {
        simple_title(ui, "Subtitle overlay", "A see-through bar with the subtitles that floats over every window, even a full-screen video.");
        let Ok(mut overlay) = self.overlay.lock() else { return };
        let s = &mut overlay.settings;
        ui.checkbox(&mut s.enabled, "Show subtitles over other windows")
            .on_hover_text("On: the subtitles float over everything. Off: they show in the Captions panel in this window.");
        ui.checkbox(&mut s.live_only, "Show only the line being spoken").on_hover_text("Only the sentence being spoken shows, here and in the overlay. When it ends it stays until the next one starts (or for Keep for). Every line is still kept for Copy, TXT and SRT.");
        if s.enabled {
            ui.checkbox(&mut s.locked, "Lock it in place (clicks pass through)")
                .on_hover_text("Locked, the overlay can't be moved and clicks go to the window under it. Point at the overlay and click its lock to unlock it.");
            ui.checkbox(&mut s.hide_controls, "Hide its buttons until I point at it")
                .on_hover_text("Only the subtitles show. The bar, its buttons and its edges appear while the mouse is over the overlay.");
            ui.checkbox(&mut s.fixed_size, "Keep the box the same size")
                .on_hover_text("The overlay stays the size you gave it instead of growing for long lines; the oldest line goes first when they don't fit. With a background, the box fills the whole overlay, with or without text.");
            ui.horizontal(|ui| {
                ui.label("Text size").on_hover_text("How big the subtitle letters are.");
                ui.add(egui::Slider::new(&mut s.text_size, 12.0..=96.0).step_by(1.0).suffix(" pt")).on_hover_text("How big the subtitle letters are. The overlay grows to fit.");
            });
            note(ui, "Unlocked: drag its top bar to move it, drag an edge or a corner to resize it, double-click the bar to put it back at the bottom of the screen.", "How to move and size the overlay.");
        }
    }

    fn simple_translate(&mut self, ui: &mut egui::Ui) {
        // [Claude] 1.0.19: Gemini works the language out itself.
        // [Claude] 1.0.23 (Franz): and translates into the language picked.
        if !self.uses_whisper() {
            simple_title(ui, "Translate", "Gemini works out the language being spoken and translates it into the language picked here.");
            self.target_row(ui, "salin_simple_gemini_target");
            note(ui, format!("Heard: {}", self.heard_text()), "The language Gemini hears.");
            return;
        }
        simple_title(ui, "Translate", "Which language Salin listens for. Whisper's subtitles are always in English.");
        let modes = vec![
            (TranslationMode::AutoNonEnglish, "Automatic".to_owned()),
            (TranslationMode::AlwaysEnglish, "Always English".to_owned()),
            (TranslationMode::Manual, "Manual language".to_owned()),
        ];
        controls::dropdown_row(ui, "salin_simple_mode", "Language", "Automatic: Salin works out the language by itself. Always English: everything is translated to English. Manual language: you pick the language being spoken.", &mut self.mode, &modes);
        if self.mode == TranslationMode::Manual {
            let languages: Vec<(String, String)> = self.languages.iter().map(|(code, name)| (code.clone(), format!("{name} ({code})"))).collect();
            controls::dropdown_row(ui, "salin_simple_language", "Spoken", "The language being spoken in what you play.", &mut self.manual_language, &languages);
        }
        note(ui, format!("Heard: {}", self.heard_text()), "The language Salin thinks is being spoken, and when it last checked.");
        self.music_row(ui, "salin_simple_music");
        if self.music_switch != MusicSwitch::Off && !self.voice_page.finder.isolation_ready() {
            note(ui, "For better lyrics, install voice isolation in the full app (Media > Speakers).", "It takes the singing out of the music first.");
        }
    }

    fn simple_full_app(&mut self, ui: &mut egui::Ui) {
        simple_title(ui, "Full app", "Every setting Salin has.");
        note(ui, "Everything else: bigger Whisper models, speaker names (VoiceID), the video player, saving the captions as text or subtitles, every overlay option and the guide.", "What the full app adds.");
        if ui.button("Open the full app").on_hover_text("Switches to the full app. Salin opens in the full app from now on; Live > App > Back to Simple mode brings this page back.").clicked() {
            self.full_app = true;
            self.tab = MainTab::Live;
        }
    }

    /// The popups (Install model, Set up Gemini) over the window.
    pub(in crate::app) fn popups(&mut self, ctx: &egui::Context) {
        self.model_setup_window(ctx);
        self.gemini_setup_window(ctx);
    }

    fn model_setup_window(&mut self, ctx: &egui::Context) {
        let Some(mut setup) = self.model_setup.take() else { return };
        let model = self.whisper_model;
        let default_dir = self.default_model_dir.clone();
        let mut action = ModelAction::None;
        popup(ctx, "salin_model_setup", "Install the speech model", |ui| match setup.step {
            ModelStep::Ask => {
                ui.label(RichText::new("Install Whisper automatically?").size(15.0).strong());
                ui.add_space(4.0);
                ui.add(egui::Label::new(format!(
                    "Whisper is the speech model that turns what your PC plays into English text. It runs on this PC, so nothing is uploaded.\n\nSalin downloads {} ({}) and the small speech detector ({}), and checks each file before using it.",
                    model.name(),
                    model.file().size_label,
                    model::VAD.size_label
                )).wrap());
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(accent_button("Yes, install it")).on_hover_text("Next: pick the folder it goes in.").clicked() {
                        setup.step = ModelStep::Folder;
                    }
                    if ui.button("Not now").on_hover_text("Closes this. Press Install model when you are ready.").clicked() {
                        action = ModelAction::Close;
                    }
                });
            }
            ModelStep::Folder => {
                ui.label(RichText::new("Where should Salin keep it?").size(15.0).strong());
                ui.add_space(4.0);
                ui.add(egui::Label::new("Salin keeps all its speech models in this folder. The suggested folder is inside Salin's own folder.").wrap());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 80.0).max(120.0);
                    ui.add(egui::TextEdit::singleline(&mut setup.folder).desired_width(width)).on_hover_text("The folder for the speech models. Type a path, or press Browse.");
                    if ui.button("Browse…").on_hover_text("Pick a folder.").clicked() {
                        let mut dialog = rfd::FileDialog::new().set_title("Folder for Salin's speech models");
                        let start = PathBuf::from(setup.folder.trim());
                        if start.is_dir() {
                            dialog = dialog.set_directory(&start);
                        } else if let Some(parent) = start.parent().filter(|p| p.is_dir()) {
                            dialog = dialog.set_directory(parent);
                        }
                        if let Some(dir) = dialog.pick_folder() {
                            setup.folder = dir.display().to_string();
                            setup.problem = None;
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Suggested: {}", default_dir.display())).size(10.0).color(theme::muted())).on_hover_text("The folder Salin suggests, inside Salin's own folder.");
                    if PathBuf::from(setup.folder.trim()) != default_dir && ui.small_button("Use it").on_hover_text("Puts the suggested folder back in the box.").clicked() {
                        setup.folder = default_dir.display().to_string();
                        setup.problem = None;
                    }
                });
                if let Some(problem) = &setup.problem {
                    ui.add(egui::Label::new(RichText::new(problem).color(Color32::from_rgb(238, 164, 156))).wrap());
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Back").on_hover_text("Back to the first question.").clicked() {
                        setup.step = ModelStep::Ask;
                    }
                    if ui.add(accent_button("Install")).on_hover_text("Downloads the model into this folder and checks it. You can keep using Salin meanwhile.").clicked() {
                        let dir = PathBuf::from(setup.folder.trim().trim_matches('"').trim());
                        let need: u64 = model.missing(&dir).iter().map(|m| m.min_bytes).sum();
                        match prepare_model_folder(&setup.folder, need) {
                            Ok(dir) => action = ModelAction::Install(dir),
                            Err(problem) => setup.problem = Some(problem),
                        }
                    }
                    if ui.button("Cancel").on_hover_text("Closes this without installing.").clicked() {
                        action = ModelAction::Close;
                    }
                });
            }
        });
        match action {
            ModelAction::None => self.model_setup = Some(setup),
            ModelAction::Close => {}
            ModelAction::Install(dir) => {
                self.set_model_dir(dir);
                if self.model_ready {
                    self.status = format!("{} is already in that folder", self.whisper_model.name());
                } else {
                    self.begin_download();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_model_folder_is_checked_before_downloading() {
        assert!(prepare_model_folder("", 1).is_err());
        assert!(prepare_model_folder("models", 1).is_err(), "a path without its drive is refused");
        let dir = std::env::temp_dir().join(format!("salin-model-folder-{}", std::process::id())).join("deeper");
        let made = prepare_model_folder(&format!("\"{}\"", dir.display()), 1).unwrap();
        assert_eq!(made, dir);
        assert!(dir.is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "the test file is removed");
        assert!(prepare_model_folder(&dir.display().to_string(), u64::MAX / 4).is_err(), "no drive has this much room");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}
