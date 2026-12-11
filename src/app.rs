use crate::audio;
use crate::console::{self, Level, Part};
use crate::console_page::ConsolePage;
use crate::controls;
use crate::engine;
use crate::events::{self, Activity, EngineChoice, MusicSwitch, TranscriptEntry, TranslationMode, UiEvent};
use crate::gemini;
use crate::race;
use crate::guide;
use crate::lyrics;
use crate::model;
use crate::music;
use crate::songs::{self, Library};
use crate::songs_page::SongsPage;
use crate::speech;
use crate::overlay::{self, BackgroundStyle, OverlaySettings, OverlayState, SharedOverlay, TextAlign};
use crate::settings::{self, Settings};
use crate::tabs::{self, MainTab};
use crate::theme;
use crate::tray::{Live, Tray};
use crate::transcript;
use crate::voiceid::{self, MatchSettings, Matcher, Store};
use crate::voiceid_page::{self, MediaExtra, MediaView, VoiceIdPage};
use eframe::egui::{self, Align, Color32, FontId, Layout, RichText, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// [Claude] 1.0.13 (Franz): Simple mode (the first page Salin opens on) and
// the guided Gemini setup.
mod gemini_setup;
mod simple;
// [Claude] 1.0.22 (Franz): files dragged from File Explorer onto the window.
mod dropped;

const DETECTION_LABEL: &str = if cfg!(feature = "cuda") { "Checked on every line" } else { "Checked again every 5 s" };

/// [Claude] 1.0.3: the narrowest a column of settings gets; wider panels
/// put the sections side by side.
const SECTION_WIDTH: f32 = 320.0;

pub struct SalinApp {
    /// [Claude] 1.0.5: the Whisper model chosen in Settings → Engine.
    whisper_model: model::WhisperModel,
    model_dir: PathBuf,
    events_tx: Sender<UiEvent>,
    events_rx: Receiver<UiEvent>,
    model_ready: bool,
    downloading: bool,
    download_cancel: Arc<AtomicBool>,
    download_handle: Option<JoinHandle<()>>,
    download_bytes: u64,
    download_total: Option<u64>,
    mode: TranslationMode,
    manual_language: String,
    languages: Vec<(String, String)>,
    entries: Vec<TranscriptEntry>,
    status: String,
    last_error: Option<String>,
    detected_language: String,
    detected_code: String,
    detected_confidence: f32,
    /// [Claude] 1.0.19: when the language was last checked, what Whisper is
    /// doing, and the language choice the running engine reads.
    detected_at: Option<Instant>,
    activity: Option<Activity>,
    language_choice: engine::LanguageChoice,
    audio_level: f32,
    backend: String,
    starting: bool,
    running: bool,
    stop_flag: Option<Arc<AtomicBool>>,
    pending_audio_tx: Option<SyncSender<Vec<f32>>>,
    workers: Vec<JoinHandle<()>>,
    started_at: Option<Instant>,
    clipboard_notice: String,
    /// [Claude] 1.0.11: the tab in front and the part under the Media
    /// player (saved in settings).
    tab: MainTab,
    media_view: MediaView,
    panel_right: bool,
    partial: String,
    /// [Claude] 1.0.14: when the last finished line came (Show only the line
    /// being spoken keeps it up for Keep for).
    last_final_at: Option<Instant>,
    speed_ratio: Option<f32>,
    overlay: SharedOverlay,
    overlay_started: bool,
    settings_path: PathBuf,
    saved_settings: Settings,
    settings_changed_at: Option<Instant>,
    /// The last save failed with this message; shown once, retried on the
    /// next change.
    settings_save_error: Option<String>,
    /// [Claude] 1.0.0: a problem that did not stop anything (shown in amber).
    warning: Option<String>,
    voice_store: Store,
    voice_store_path: PathBuf,
    voice_settings: MatchSettings,
    /// What the engine matches against; rebuilt when cards or settings change.
    matcher: Arc<RwLock<Matcher>>,
    matcher_settings: MatchSettings,
    voice_model_path: PathBuf,
    voice_model_ready: bool,
    voice_downloading: bool,
    voice_download_bytes: u64,
    voice_download_total: Option<u64>,
    voice_download_cancel: Arc<AtomicBool>,
    voice_download_handle: Option<JoinHandle<()>>,
    voice_page: VoiceIdPage,
    guide: guide::GuideState,
    /// [Claude] 1.0.3: the Media tab was showing last frame (it pauses when hidden).
    media_was_shown: bool,
    /// [Claude] 1.0.2: the window as the user left it, saved in settings.
    window_size: Option<[f32; 2]>,
    window_maximized: bool,
    /// [Claude] 1.0.6: Music mode is on now: the song heard and whether it
    /// came from the library.
    music_now: Option<(Option<String>, bool)>,
    /// [Claude] 1.0.6: the Music switch (saved), shared with the engine so a
    /// change applies at once.
    music_switch: MusicSwitch,
    music_flag: Arc<AtomicU8>,
    /// [Claude] 1.0.6: the song library and the Songs tab.
    songs: SongsPage,
    /// [Claude] 1.0.9: the tray icon and its panel, and whether minimizing
    /// sends Salin to the tray (saved).
    tray: Tray,
    minimize_to_tray: bool,
    /// [Claude] gemini-test: Whisper, Gemini or both (saved), and the
    /// last race's timings (kept after Stop so they can be saved).
    engine: EngineChoice,
    race: Option<race::SharedRace>,
    /// [Claude] 1.0.11 (Franz): Race and its results only show in developer mode.
    developer_mode: bool,
    /// [Claude] 1.0.12 (Franz): Wide or Narrow, and the Live and Media
    /// dividers (saved).
    layout: tabs::PageLayout,
    live_split: f32,
    media_split: f32,
    /// [Claude] 1.0.13 (Franz): false shows Simple mode (saved); true after
    /// "Open the full app".
    full_app: bool,
    /// [Claude] 1.0.13: <Salin's folder>\models, the suggested models folder.
    default_model_dir: PathBuf,
    /// [Claude] 1.0.13: Simple mode's Install model popup, while open.
    model_setup: Option<simple::ModelSetup>,
    /// [Claude] 1.0.13 (Franz): the Gemini setup popup, while open.
    gemini_setup: Option<gemini_setup::GeminiSetup>,
    /// [Claude] 1.0.17 (Franz): Live > Voice (saved); the running voice
    /// (switch and volume shared with the player) while a Gemini session
    /// speaks; the outputs listed in Voice (read when first shown).
    speech: speech::SpeechSettings,
    speech_live: Option<speech::Live>,
    output_devices: Option<Result<Vec<(String, String)>, String>>,
    /// [Claude] 1.0.22: the check that Windows can deliver dropped files has run.
    drop_checked: bool,
    /// [Claude] 1.0.23 (Franz): the Console tab (developer mode), and what
    /// the window last showed, so each new message is recorded once.
    console_page: ConsolePage,
    console_seen: ConsoleSeen,
    /// [Claude] 1.0.23 (Franz): the language Gemini translates into (saved),
    /// and the one the running Gemini session uses.
    gemini_target: String,
    running_target: Option<String>,
}

/// [Claude] 1.0.23: the messages the window showed last frame.
#[derive(Default)]
struct ConsoleSeen {
    status: String,
    warning: Option<String>,
    error: Option<String>,
    media: Option<String>,
    songs: Option<String>,
}

impl SalinApp {
    /// [Claude] 1.0.15: a problem found before the window opened (the icon).
    pub fn show_warning(&mut self, text: String) {
        self.warning = Some(text);
    }

    /// [Claude] 1.0.23: a warning in the amber line, recorded under the part
    /// it is about.
    fn warn_about(&mut self, part: Part, text: String) {
        console::warn(part, text.clone());
        self.warning = Some(text);
    }

    /// [Claude] 1.0.23: an error in the red line, recorded under its part.
    fn error_about(&mut self, part: Part, text: String) {
        console::error(part, text.clone());
        self.last_error = Some(text);
    }

    /// [Claude] 1.0.23: what the window shows (status, warnings, errors, the
    /// Media and Songs message lines) goes to the console when it changes.
    /// Messages a part already recorded are not recorded twice.
    fn record_shown(&mut self) {
        if self.status != self.console_seen.status {
            self.console_seen.status = self.status.clone();
            console::shown(Level::Info, Part::App, &self.status);
        }
        if self.warning != self.console_seen.warning {
            self.console_seen.warning = self.warning.clone();
            if let Some(text) = &self.warning {
                console::shown(Level::Warning, Part::App, text);
            }
        }
        if self.last_error != self.console_seen.error {
            self.console_seen.error = self.last_error.clone();
            if let Some(text) = &self.last_error {
                console::shown(Level::Error, Part::App, text);
            }
        }
        let media = self.voice_page.message.as_ref().map(|(text, _)| text.clone());
        if media != self.console_seen.media {
            self.console_seen.media = media.clone();
            if let Some((text, color)) = &self.voice_page.message {
                console::shown(if *color == theme::muted() { Level::Info } else { Level::Warning }, Part::Media, text);
            }
        }
        let songs = self.songs.message_text();
        if songs != self.console_seen.songs {
            self.console_seen.songs = songs.clone();
            if let Some((text, problem)) = self.songs.message_text_and_kind() {
                console::shown(if problem { Level::Error } else { Level::Info }, Part::Songs, &text);
            }
        }
    }

    pub fn new(data_dir: PathBuf) -> Self {
        let settings_path = settings::settings_path(&data_dir);
        let (saved, settings_problem) = match settings::load(&settings_path) {
            settings::Loaded::Ok(saved) => (saved, None),
            settings::Loaded::Missing => (Settings::default(), None),
            settings::Loaded::Damaged { error, kept_as } => {
                let kept = kept_as
                    .map(|path| format!(" The old file was kept as {}.", path.display()))
                    .unwrap_or_else(|| " The old file could not be copied aside.".to_owned());
                let problem = format!("Settings could not be loaded, so the defaults are used: {error}.{kept}");
                console::error(Part::Settings, problem.clone());
                (Settings::default(), Some(problem))
            }
        };
        // [Claude] 1.0.13: the models folder picked in Install model, if any.
        let default_model_dir = data_dir.join("models");
        let model_dir = saved.model_folder.clone().unwrap_or_else(|| default_model_dir.clone());
        let whisper_model = saved.whisper_model;
        let model_ready = whisper_model.is_ready(&model_dir);
        let voice_store_path = voiceid::store_path(&data_dir);
        let mut warning = None;
        let voice_store = match voiceid::load(&voice_store_path) {
            voiceid::Loaded::Ok(store) => store,
            voiceid::Loaded::Missing => Store::default(),
            voiceid::Loaded::Damaged { error, kept_as } => {
                let kept = kept_as
                    .map(|path| format!(" The old file was kept as {}.", path.display()))
                    .unwrap_or_else(|| " The old file could not be copied aside.".to_owned());
                let problem = format!("VoiceID cards could not be loaded, so none are shown: {error}.{kept}");
                console::error(Part::VoiceId, problem.clone());
                warning = Some(problem);
                Store::default()
            }
        };
        let voice_model_path = model_dir.join(model::VOICEPRINT.file);
        let voice_model_ready = model::file_is_ready(&model::VOICEPRINT, &voice_model_path);
        let voice_settings = saved.voiceid.clone();
        let (saved_window_size, saved_window_maximized) = (saved.window_size, saved.window_maximized);
        let matcher = Arc::new(RwLock::new(Matcher::new(&voice_store, &voice_settings)));
        let voice_page = VoiceIdPage::new(data_dir.clone(), voice_model_path.clone());
        let songs = SongsPage::new(Library::load(songs::folder(&data_dir)));
        if let Some(problem) = songs.load_problems() {
            console::warn(Part::Songs, problem.clone());
            warning = Some(match warning {
                Some(before) => format!("{before} {problem}"),
                None => problem,
            });
        }
        let music_switch = saved.music;
        let minimize_to_tray = saved.minimize_to_tray;
        let developer_mode = saved.developer_mode;
        let full_app = saved.full_app;
        // [Claude] 1.0.23: the Console tab only exists in developer mode.
        let saved_tab = if saved.tab == MainTab::Console && !developer_mode { MainTab::Live } else { saved.tab };
        let gemini_target = if saved.gemini_target.trim().is_empty() { "en".to_owned() } else { saved.gemini_target.clone() };
        let saved_layout = (saved.layout, saved.live_split, saved.media_split);
        let saved_speech = saved.speech.clone();
        // [Claude] 1.0.11: Race is a developer tool; outside developer mode
        // a saved Race becomes Automatic.
        let engine = if saved.engine == EngineChoice::Race && !developer_mode { EngineChoice::Auto } else { saved.engine };
        let (events_tx, events_rx) = mpsc::channel();
        let mut languages = Vec::new();
        for id in 0..=whisper_rs::get_lang_max_id() {
            if let (Some(code), Some(name)) = (whisper_rs::get_lang_str(id), whisper_rs::get_lang_str_full(id)) {
                languages.push((code.to_owned(), title_case(name)));
            }
        }
        languages.sort_by(|a, b| a.1.cmp(&b.1));
        Self {
            model_ready,
            whisper_model,
            model_dir,
            events_tx,
            events_rx,
            downloading: false,
            download_cancel: Arc::new(AtomicBool::new(false)),
            download_handle: None,
            download_bytes: 0,
            download_total: None,
            mode: saved.mode,
            manual_language: saved.manual_language.clone(),
            languages,
            entries: Vec::new(),
            status: if model_ready {
                "Ready".to_owned()
            } else {
                format!("{} needs to be installed", whisper_model.name())
            },
            last_error: settings_problem,
            detected_language: "Not detected".to_owned(),
            detected_code: String::new(),
            detected_confidence: 0.0,
            detected_at: None,
            activity: None,
            language_choice: Arc::new(Mutex::new((TranslationMode::AutoNonEnglish, String::new()))),
            audio_level: 0.0,
            backend: "Not loaded".to_owned(),
            starting: false,
            running: false,
            stop_flag: None,
            pending_audio_tx: None,
            workers: Vec::new(),
            started_at: None,
            clipboard_notice: String::new(),
            tab: saved_tab,
            media_view: saved.media_view,
            panel_right: saved.panel_right,
            partial: String::new(),
            last_final_at: None,
            speed_ratio: None,
            overlay: Arc::new(Mutex::new({
                let mut state = OverlayState::with_settings(saved.overlay.clone());
                state.position = saved.overlay_position;
                state.size = saved.overlay_size;
                state
            })),
            overlay_started: false,
            settings_path,
            saved_settings: saved,
            settings_changed_at: None,
            settings_save_error: None,
            warning,
            voice_store,
            voice_store_path,
            matcher_settings: voice_settings.clone(),
            voice_settings,
            matcher,
            voice_model_path,
            voice_model_ready,
            voice_downloading: false,
            voice_download_bytes: 0,
            voice_download_total: None,
            voice_download_cancel: Arc::new(AtomicBool::new(false)),
            voice_download_handle: None,
            voice_page,
            guide: guide::GuideState::default(),
            media_was_shown: false,
            window_size: saved_window_size,
            window_maximized: saved_window_maximized,
            music_now: None,
            music_flag: Arc::new(AtomicU8::new(music::switch_value(music_switch))),
            music_switch,
            songs,
            tray: Tray::default(),
            minimize_to_tray,
            engine,
            race: None,
            developer_mode,
            layout: saved_layout.0,
            live_split: saved_layout.1,
            media_split: saved_layout.2,
            full_app,
            default_model_dir,
            model_setup: None,
            gemini_setup: None,
            speech: saved_speech,
            speech_live: None,
            output_devices: None,
            drop_checked: false,
            console_page: ConsolePage::default(),
            console_seen: ConsoleSeen::default(),
            gemini_target,
            running_target: None,
        }
    }

    /// [Claude] 1.0.13: every model is looked for in `dir` from now on.
    fn set_model_dir(&mut self, dir: PathBuf) {
        if dir == self.model_dir {
            return;
        }
        self.voice_model_path = dir.join(model::VOICEPRINT.file);
        self.voice_model_ready = model::file_is_ready(&model::VOICEPRINT, &self.voice_model_path);
        self.voice_page.set_model_path(self.voice_model_path.clone());
        self.model_ready = self.whisper_model.is_ready(&dir);
        self.model_dir = dir;
    }

    fn poll_events(&mut self) {
        while let Ok(event) = self.events_rx.try_recv() {
            debug_event(&event);
            match event {
                UiEvent::Status(status) => self.status = status,
                UiEvent::ModelProgress { downloaded, total } => {
                    self.download_bytes = downloaded;
                    self.download_total = total;
                    self.status = format!("Downloading {}", self.whisper_model.name());
                }
                UiEvent::ModelReady => {
                    self.model_ready = self.whisper_model.is_ready(&self.model_dir);
                    self.downloading = false;
                    self.download_bytes = 0;
                    self.download_total = None;
                    self.status = format!("{} installed", self.whisper_model.name());
                    self.last_error = None;
                    self.join_finished_workers();
                }
                UiEvent::ModelError(error) => {
                    self.downloading = false;
                    if !error.to_ascii_lowercase().contains("cancelled") {
                        self.last_error = Some(error.clone());
                        self.status = "Model download failed".to_owned();
                    } else {
                        self.status = "Download cancelled".to_owned();
                    }
                    self.join_finished_workers();
                }
                UiEvent::EngineReady { backend } => {
                    console::info(Part::App, format!("Live translation is running on {backend}"));
                    self.backend = backend;
                    self.starting = false;
                    self.running = true;
                    self.status = "Listening to PC audio".to_owned();
                    self.started_at = Some(Instant::now());
                    if let (Some(audio_tx), Some(stop)) = (self.pending_audio_tx.take(), self.stop_flag.clone()) {
                        let events = self.events_tx.clone();
                        // [Claude] 1.0.17: while the voice speaks, Salin's own sound is left out.
                        let leave_out_salin = self.speech_live.as_ref().map(|live| live.allowed.clone());
                        // [Claude] 1.0.24: the capture makes up for the other programs being lowered.
                        let dip_gain = self.speech_live.as_ref().map(|live| live.dip_gain.clone());
                        // [Claude] gemini-test debugging: SALIN_DEBUG_WAV feeds a 16 kHz mono WAV instead of the PC's sound.
                        if let Ok(wav) = std::env::var("SALIN_DEBUG_WAV") {
                            if let Ok(handle) = thread::Builder::new().name("salin-debug-wav".to_owned()).spawn(move || debug_feed_wav(&wav, audio_tx, stop)) {
                                self.workers.push(handle);
                            }
                            continue;
                        }
                        let handle = thread::Builder::new()
                            .name("salin-system-audio".to_owned())
                            .spawn(move || {
                                if let Err(error) = audio::run_system_loopback(stop.clone(), audio_tx, events.clone(), leave_out_salin, dip_gain) {
                                    let message = format!("System audio capture failed: {error:#}");
                                    console::error(Part::Audio, message.clone());
                                    let _ = events.send(UiEvent::Error(message));
                                    stop.store(true, Ordering::Relaxed);
                                }
                            });
                        if let Ok(handle) = handle {
                            self.workers.push(handle);
                        } else {
                            self.error_about(Part::Audio, "Could not start the Windows audio capture thread".to_owned());
                            self.stop_session();
                        }
                    }
                }
                UiEvent::LanguageDetected { code, name, confidence } => {
                    self.detected_code = code;
                    self.detected_language = name;
                    self.detected_confidence = confidence;
                    self.detected_at = Some(Instant::now());
                }
                UiEvent::Activity(activity) => self.activity = Some(activity),
                UiEvent::Transcript(entry) => {
                    self.partial.clear();
                    let (text, color) = voiceid::shown_line(&entry.text, entry.speaker.as_ref(), &self.voice_settings);
                    if let Ok(mut overlay) = self.overlay.lock() {
                        overlay.push_line(&text, color);
                    }
                    self.entries.push(entry);
                    self.last_final_at = Some(Instant::now());
                    if self.entries.len() > 100_000 {
                        self.entries.drain(..10_000);
                    }
                }
                UiEvent::Partial(text) => {
                    if let Ok(mut overlay) = self.overlay.lock() {
                        overlay.set_partial(&text);
                    }
                    self.partial = text;
                }
                UiEvent::Performance { speed_ratio, backlog_seconds: _ } => self.speed_ratio = Some(speed_ratio),
                UiEvent::AudioLevel(level) => self.audio_level = level,
                UiEvent::Warning(text) => self.warning = Some(text),
                UiEvent::VoiceModelProgress { downloaded, total } => {
                    self.voice_download_bytes = downloaded;
                    self.voice_download_total = total;
                }
                UiEvent::VoiceModelReady => {
                    self.voice_downloading = false;
                    self.voice_model_ready = true;
                    self.voice_page.message = Some(("Voiceprint model installed. You can add clips now.".to_owned(), theme::muted()));
                    self.join_finished_workers();
                }
                UiEvent::VoiceModelError(error) => {
                    self.voice_downloading = false;
                    if !error.to_ascii_lowercase().contains("cancelled") {
                        self.warning = Some(format!("The voiceprint model was not downloaded: {error}"));
                    }
                    self.join_finished_workers();
                }
                UiEvent::Error(error) => {
                    self.last_error = Some(error.clone());
                    self.status = "A problem stopped translation".to_owned();
                    if let Some(stop) = &self.stop_flag {
                        stop.store(true, Ordering::Relaxed);
                    }
                }
                UiEvent::Music { active, song, known } => self.music_now = active.then_some((song, known)),
                UiEvent::SessionStopped => {
                    if self.running || self.starting {
                        console::info(Part::App, format!("Live translation stopped{}", self.last_error.as_ref().map(|e| format!(" after an error: {e}")).unwrap_or_default()));
                    }
                    self.music_now = None;
                    self.activity = None;
                    self.detected_at = None;
                    self.speech_live = None;
                    self.running_target = None;
                    self.running = false;
                    self.starting = false;
                    self.stop_flag = None;
                    self.pending_audio_tx = None;
                    self.started_at = None;
                    self.partial.clear();
                    if let Ok(mut overlay) = self.overlay.lock() {
                        overlay.set_partial("");
                    }
                    if self.last_error.is_none() {
                        self.status = "Stopped".to_owned();
                    }
                    self.join_finished_workers();
                }
            }
        }
    }

    fn join_finished_workers(&mut self) {
        let mut index = 0;
        while index < self.workers.len() {
            if self.workers[index].is_finished() {
                let handle = self.workers.swap_remove(index);
                let _ = handle.join();
            } else {
                index += 1;
            }
        }
        if self.download_handle.as_ref().is_some_and(|handle| handle.is_finished()) {
            if let Some(handle) = self.download_handle.take() {
                let _ = handle.join();
            }
        }
        if self.voice_download_handle.as_ref().is_some_and(|handle| handle.is_finished()) {
            if let Some(handle) = self.voice_download_handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn begin_download(&mut self) {
        if self.downloading || self.model_ready {
            return;
        }
        self.last_error = None;
        self.download_cancel = Arc::new(AtomicBool::new(false));
        self.downloading = true;
        self.download_bytes = 0;
        self.download_total = None;
        match model::start_download(self.whisper_model, self.model_dir.clone(), self.events_tx.clone(), self.download_cancel.clone()) {
            Ok(handle) => self.download_handle = Some(handle),
            Err(error) => {
                self.downloading = false;
                self.last_error = Some(format!("The model download could not start: {error}"));
                self.status = "Model download failed".to_owned();
            }
        }
    }

    fn cancel_download(&mut self) {
        self.download_cancel.store(true, Ordering::Relaxed);
        self.status = "Cancelling download".to_owned();
    }

    fn start_session(&mut self) {
        if self.running || self.starting || !self.can_start() {
            return;
        }
        // [Claude] gemini-test: Gemini needs its API key.
        // [Claude] 1.0.11: Automatic is settled here, at Start.
        let engine = self.active_engine();
        let gemini_key = if engine == EngineChoice::Whisper {
            None
        } else {
            match gemini::api_key() {
                Some(key) => Some(key),
                None => {
                    // [Claude] 1.0.13 (Franz): walk the person through getting a key.
                    self.status = "Gemini needs a key: follow the steps in Set up Gemini".to_owned();
                    self.gemini_setup = Some(gemini_setup::GeminiSetup::new(false));
                    return;
                }
            }
        };
        self.race = None;
        self.speech_live = None;
        self.last_error = None;
        self.entries.clear();
        self.partial.clear();
        self.speed_ratio = None;
        if let Ok(mut overlay) = self.overlay.lock() {
            overlay.clear();
        }
        self.detected_language = if self.mode == TranslationMode::Manual {
            self.languages.iter().find(|(code, _)| code == &self.manual_language).map(|(_, name)| name.clone()).unwrap_or_else(|| "Manual".to_owned())
        } else {
            "Listening for speech".to_owned()
        };
        self.detected_code = if self.mode == TranslationMode::Manual { self.manual_language.clone() } else { String::new() };
        self.detected_confidence = 0.0;
        self.detected_at = None;
        self.activity = None;
        self.starting = true;
        console::info(Part::App, format!(
            "Starting live translation: engine {:?}{}",
            engine,
            if engine == EngineChoice::Gemini { format!(", into {}", self.target_name()) } else { format!(", {}, {:?}", self.whisper_model.name(), self.mode) }
        ));
        self.status = format!("Loading {}", self.whisper_model.name());
        let (audio_tx, audio_rx) = mpsc::sync_channel::<Vec<f32>>(600);
        let stop = Arc::new(AtomicBool::new(false));
        self.stop_flag = Some(stop.clone());
        self.pending_audio_tx = Some(audio_tx);
        // [Claude] gemini-test: Gemini alone, or Whisper and Gemini side by side.
        let (audio_rx, events) = match (engine, gemini_key) {
            (EngineChoice::Gemini, Some(key)) => {
                let events = self.events_tx.clone();
                let thread_stop = stop.clone();
                let target = self.gemini_target.clone();
                self.running_target = Some(target.clone());
                self.status = "Connecting to Gemini".to_owned();
                // [Claude] 1.0.17 (Franz): the translated voice, when Voice is on at Start.
                let mut voice_out = None;
                if self.speech.enabled {
                    let live = speech::Live::new(true, self.speech.volume);
                    let (voice_tx, voice_rx) = mpsc::channel::<Vec<f32>>();
                    match speech::spawn_player(self.speech.device.clone(), live.clone(), voice_rx, stop.clone(), self.events_tx.clone()) {
                        Ok(handle) => {
                            self.workers.push(handle);
                            let interruptions = live.interruptions.clone();
                            self.speech_live = Some(live);
                            voice_out = Some(gemini::VoiceOut { voice: self.speech.voice.clone(), audio: voice_tx, interruptions });
                        }
                        Err(error) => self.warn_about(Part::Voice, format!("The translated voice could not start (the subtitles go on): {error}")),
                    }
                }
                match thread::Builder::new().name("salin-gemini-worker".to_owned()).spawn(move || {
                    if let Err(error) = gemini::run_gemini_worker(key, target, audio_rx, events.clone(), thread_stop.clone(), voice_out) {
                        let message = format!("Gemini engine failed: {error:#}");
                        console::error(Part::Gemini, message.clone());
                        let _ = events.send(UiEvent::Error(message));
                        thread_stop.store(true, Ordering::Relaxed);
                    }
                    let _ = events.send(UiEvent::SessionStopped);
                }) {
                    Ok(handle) => self.workers.push(handle),
                    Err(error) => self.fail_start(format!("Could not start the Gemini worker: {error}")),
                }
                return;
            }
            (EngineChoice::Race, Some(key)) => {
                let log: race::SharedRace = Arc::new(Mutex::new(race::RaceLog::new(Instant::now())));
                self.race = Some(log.clone());
                let gate = Arc::new(race::Gate::default());
                let (whisper_audio_tx, whisper_audio_rx) = mpsc::sync_channel::<Vec<f32>>(600);
                let (gemini_audio_tx, gemini_audio_rx) = mpsc::sync_channel::<Vec<f32>>(600);
                let (whisper_events_tx, whisper_events_rx) = mpsc::channel();
                let (gemini_events_tx, gemini_events_rx) = mpsc::channel();
                let out = self.events_tx.clone();
                let vad_path = self.model_dir.join(model::VAD.file);
                let thread_stop = stop.clone();
                let spawned = (move || -> std::io::Result<Vec<JoinHandle<()>>> {
                    let mut handles = vec![
                        race::spawn_fanout(audio_rx, vec![whisper_audio_tx, gemini_audio_tx], vad_path, log.clone(), out.clone())?,
                        race::spawn_relay(race::Racer::Whisper, whisper_events_rx, out.clone(), log.clone(), gate.clone())?,
                        race::spawn_relay(race::Racer::Gemini, gemini_events_rx, out, log, gate)?,
                    ];
                    handles.push(thread::Builder::new().name("salin-gemini-worker".to_owned()).spawn(move || {
                        // The race compares the two engines on the same job: English.
                        if let Err(error) = gemini::run_gemini_worker(key, "en".to_owned(), gemini_audio_rx, gemini_events_tx.clone(), thread_stop.clone(), None) {
                            let message = format!("Gemini engine failed: {error:#}");
                            console::error(Part::Gemini, message.clone());
                            let _ = gemini_events_tx.send(UiEvent::Error(message));
                            thread_stop.store(true, Ordering::Relaxed);
                        }
                        let _ = gemini_events_tx.send(UiEvent::SessionStopped);
                    })?);
                    Ok(handles)
                })();
                match spawned {
                    Ok(handles) => self.workers.extend(handles),
                    Err(error) => {
                        self.fail_start(format!("Could not start the race: {error}"));
                        return;
                    }
                }
                (whisper_audio_rx, whisper_events_tx)
            }
            _ => (audio_rx, self.events_tx.clone()),
        };

        let engine_model = engine::EngineModel {
            path: self.whisper_model.path(&self.model_dir),
            name: self.whisper_model.name(),
            vad_path: self.model_dir.join(model::VAD.file),
        };
        self.language_choice = Arc::new(Mutex::new((self.mode, self.manual_language.clone())));
        let choice = self.language_choice.clone();
        let thread_stop = stop.clone();
        // [Claude] 1.0.6: Music mode writes lyrics with Large-v3 when it is installed.
        let music_setup = engine::MusicSetup {
            switch: self.music_flag.clone(),
            library: self.songs.library.clone(),
            isolation: crate::speakers::SpeakerFinder::isolation_paths(&self.model_dir),
            lyrics_model: (self.whisper_model != model::WhisperModel::LargeV3 && model::WhisperModel::LargeV3.is_ready(&self.model_dir)).then(|| model::WhisperModel::LargeV3.path(&self.model_dir)),
        };
        self.music_now = None;
        let voice = self.voice_model_ready.then(|| engine::VoiceSetup {
            model_path: self.voice_model_path.clone(),
            matcher: self.matcher.clone(),
            isolation: crate::speakers::SpeakerFinder::isolation_paths(self.voice_model_path.parent().unwrap_or(std::path::Path::new("models"))),
        });
        match thread::Builder::new()
            .name("salin-whisper-worker".to_owned())
            .spawn(move || {
                if let Err(error) = engine::run_translation_worker(
                    engine_model,
                    choice,
                    audio_rx,
                    events.clone(),
                    thread_stop.clone(),
                    voice,
                    music_setup,
                ) {
                    let message = format!("Translation engine failed: {error:#}");
                    console::error(Part::Whisper, message.clone());
                    let _ = events.send(UiEvent::Error(message));
                    thread_stop.store(true, Ordering::Relaxed);
                }
                let _ = events.send(UiEvent::SessionStopped);
            })
        {
            Ok(handle) => self.workers.push(handle),
            Err(error) => {
                self.starting = false;
                self.stop_flag = None;
                self.pending_audio_tx = None;
                self.error_about(Part::Whisper, format!("Could not start the translation worker: {error}"));
                self.status = "Could not start translation".to_owned();
            }
        }
    }

    /// [Claude] 1.0.23 (Franz): the languages Gemini can translate into,
    /// English first.
    fn target_choices(&self) -> Vec<(String, String)> {
        let mut list = vec![("en".to_owned(), "English (en)".to_owned())];
        list.extend(self.languages.iter().filter(|(code, _)| code != "en").map(|(code, name)| (code.clone(), format!("{name} ({code})"))));
        list
    }

    /// The name of the language Gemini translates into.
    fn target_name(&self) -> String {
        self.languages.iter().find(|(code, _)| *code == self.gemini_target).map(|(_, name)| name.clone()).unwrap_or_else(|| self.gemini_target.clone())
    }

    /// [Claude] 1.0.23 (Franz): Translate to (Gemini), full app and Simple mode.
    pub(in crate::app) fn target_row(&mut self, ui: &mut egui::Ui, id: &str) {
        let choices = self.target_choices();
        if controls::dropdown_row(ui, id, "Translate to", "The language Gemini translates into: the subtitles and the spoken voice. Used from the next Start.", &mut self.gemini_target, &choices) {
            console::info(Part::Gemini, format!("Translate to changed to {} ({}); used from the next Start", self.target_name(), self.gemini_target));
        }
        if let Some(running) = &self.running_target {
            if *running != self.gemini_target {
                ui.label(RichText::new("The new language is used from the next Start (Stop, then Start).").size(10.0).color(Color32::from_rgb(230, 170, 60)));
            }
        }
    }

    /// [Claude] 1.0.19 (Franz): what the engine in use has, so settings that
    /// don't apply are hidden. Race uses both.
    fn uses_whisper(&self) -> bool {
        self.active_engine() != EngineChoice::Gemini
    }

    fn uses_gemini(&self) -> bool {
        self.active_engine() != EngineChoice::Whisper
    }

    /// The Gemini key row: while Gemini is in use, or on a PC without an
    /// NVIDIA card where Automatic would use it once there is a key.
    fn offers_gemini_key(&self) -> bool {
        self.uses_gemini() || (self.engine != EngineChoice::Whisper && !cfg!(feature = "cuda"))
    }

    /// The running engine follows the language picked now.
    fn sync_language_choice(&mut self) {
        if let Ok(mut choice) = self.language_choice.lock() {
            if choice.0 != self.mode || choice.1 != self.manual_language {
                *choice = (self.mode, self.manual_language.clone());
                self.detected_at = None;
                self.detected_code.clear();
                self.detected_language = "Listening for speech".to_owned();
            }
        }
    }

    /// The language line: the picked one, or the last one heard and how long ago.
    fn heard_text(&self) -> String {
        if self.uses_whisper() && self.mode == TranslationMode::Manual {
            let name = self.languages.iter().find(|(code, _)| code == &self.manual_language).map(|(_, name)| name.as_str()).unwrap_or("Unknown");
            return format!("{name} ({}), picked by you", self.manual_language);
        }
        if self.detected_code.is_empty() {
            return if self.running { self.detected_language.clone() } else { "Not detected yet".to_owned() };
        }
        let heard = format!("{} ({})", title_case(&self.detected_language), self.detected_code);
        match self.detected_at {
            Some(at) if self.uses_whisper() => format!("{heard}, checked {} s ago", at.elapsed().as_secs()),
            _ => heard,
        }
    }

    /// What Salin is doing right now (Whisper, while running).
    fn activity_text(&self) -> Option<&'static str> {
        if !self.running {
            return None;
        }
        Some(match self.activity? {
            Activity::Quiet => "No sound is playing on this PC.",
            Activity::Listening => "Listening…",
            Activity::NoSpeech if self.music_switch == MusicSwitch::Off => "Sound is playing, but no speech is heard. For a song, set Song lyrics to On.",
            Activity::NoSpeech => "Sound is playing, but no speech is heard.",
            Activity::Speech => "Hearing speech…",
            Activity::Writing => "Writing the line…",
            Activity::NoWords => "No words could be made out in the last line.",
            Activity::Song => "Song: waiting for the next sung line…",
        })
    }

    /// [Claude] 1.0.6 / 1.0.19: the Song lyrics dropdown (full app and Simple mode).
    fn music_row(&mut self, ui: &mut egui::Ui, id: &str) {
        let choices = vec![
            (MusicSwitch::Off, "Off".to_owned()),
            (MusicSwitch::On, "On".to_owned()),
            (MusicSwitch::Auto, "Auto".to_owned()),
        ];
        if controls::dropdown_row(ui, id, "Song lyrics", "On: write out the lyrics of songs. Auto: switch on by itself while a song plays. Off: speech only (music is ignored).", &mut self.music_switch, &choices) {
            self.music_flag.store(music::switch_value(self.music_switch), Ordering::Relaxed);
        }
    }

    /// [Claude] gemini-test: Gemini alone needs no Whisper model.
    fn can_start(&self) -> bool {
        !self.downloading && (self.model_ready || self.active_engine() == EngineChoice::Gemini)
    }

    /// [Claude] 1.0.11: the engine Start runs: Automatic settled from the
    /// race results (events::automatic), and Race only in developer mode.
    fn active_engine(&self) -> EngineChoice {
        // [Claude] 1.0.15 (Franz): Simple mode uses the engine picked too (it
        // offers Gemini for PCs without an NVIDIA card); Race only in the full
        // app with developer mode on.
        match self.engine {
            EngineChoice::Auto => self.automatic_engine(),
            EngineChoice::Race if !self.developer_mode || !self.full_app => self.automatic_engine(),
            other => other,
        }
    }

    fn automatic_engine(&self) -> EngineChoice {
        events::automatic(cfg!(feature = "cuda"), self.model_ready, gemini::api_key().is_some())
    }

    fn fail_start(&mut self, message: String) {
        if let Some(stop) = &self.stop_flag {
            stop.store(true, Ordering::Relaxed);
        }
        self.starting = false;
        self.stop_flag = None;
        self.pending_audio_tx = None;
        self.error_about(Part::App, message);
        self.status = "Could not start translation".to_owned();
    }

    /// [Claude] gemini-test: the race's timings so far.
    /// [Claude] 1.0.11 (Franz): the race gives its answer (the phrase
    /// measure), and the faster engine can be picked from here.
    fn race_section(&mut self, ui: &mut egui::Ui) {
        controls::section_title_tip(ui, "Race: Whisper vs Gemini", "How it is measured: every three-word phrase both engines showed (live or finished), and which one showed it first. Speed is not everything: also look at which one reads better.");
        let Some(shared) = self.race.clone() else {
            ui.label(RichText::new("Pick Race in Engine and press Start. Both engines then hear the same sound, and Salin works out which one shows the same words sooner. Let it run a few minutes on a video with plenty of talking.").size(10.0).color(theme::muted()));
            return;
        };
        let Ok(log) = shared.lock() else { return };
        let lead = race::phrase_lead(&log);
        match lead.as_ref().and_then(race::verdict) {
            Some((winner, text)) => {
                ui.label(RichText::new(text).size(12.0).strong());
                let pick = if winner == race::Racer::Whisper { EngineChoice::Whisper } else { EngineChoice::Gemini };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Faster on this PC: {}.", winner.name())).size(11.0).color(theme::accent()));
                    let can = !self.running && !self.starting && self.engine != pick;
                    if ui.add_enabled(can, egui::Button::new(format!("Use {}", winner.name()))).on_hover_text("Sets Engine to this one (used from the next Start). Stop the race first.").clicked() {
                        self.engine = pick;
                    }
                });
            }
            None => {
                let shared_now = lead.map(|l| l.shared).unwrap_or(0);
                ui.label(RichText::new(format!("{shared_now} of {} phrases needed for an answer: both engines must show the same words. Keep it running.", race::PHRASES_FOR_VERDICT)).size(11.0).color(theme::muted()));
            }
        }
        if let Some(problem) = &log.vad_problem {
            ui.label(RichText::new(problem).size(10.0).color(Color32::from_rgb(230, 170, 60)));
        }
        ui.label(RichText::new(format!("{} stretches of speech so far", log.speech.len())).size(10.0).color(theme::muted()));
        let lines: Vec<String> = race::Racer::BOTH.iter().map(|e| format!("{} {}", e.name(), race::summary(&log, *e).lines)).collect();
        ui.label(RichText::new(format!("Finished lines: {}.", lines.join(", "))).size(10.0).color(theme::muted()));
        drop(log);
        if ui.button("Save race CSV…").clicked() {
            if let Some(path) = rfd::FileDialog::new().set_file_name("Salin race.csv").add_filter("CSV", &["csv"]).save_file() {
                let table = shared.lock().map(|log| race::csv(&log)).unwrap_or_default();
                match std::fs::write(&path, table) {
                    Ok(()) => self.clipboard_notice = format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()),
                    Err(error) => self.last_error = Some(format!("Could not save the race CSV: {error}")),
                }
            }
        }
    }

    fn stop_session(&mut self) {
        if let Some(stop) = &self.stop_flag {
            stop.store(true, Ordering::Relaxed);
        }
        self.pending_audio_tx = None;
        if self.running || self.starting {
            self.status = "Stopping".to_owned();
        }
    }

    fn copy_transcript(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        // [Claude] 1.0.25 (Franz): checked, with a clear ✓ or ✗.
        let count = self.entries.len();
        self.clipboard_notice = controls::copy_notice(controls::copy_checked(&transcript::as_plain_text(&self.entries)), &format!("Copied {count} line{}", if count == 1 { "" } else { "s" }));
    }

    fn save_txt(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new().set_file_name("Salin transcript.txt").add_filter("Text", &["txt"]).save_file() {
            match transcript::save_txt(&path, &self.entries) {
                Ok(()) => self.clipboard_notice = format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()),
                Err(error) => self.last_error = Some(format!("Could not save TXT: {error:#}")),
            }
        }
    }

    fn save_srt(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        if let Some(path) = rfd::FileDialog::new().set_file_name("Salin subtitles.srt").add_filter("SubRip subtitles", &["srt"]).save_file() {
            match transcript::save_srt(&path, &self.entries) {
                Ok(()) => self.clipboard_notice = format!("Saved {}", path.file_name().unwrap_or_default().to_string_lossy()),
                Err(error) => self.last_error = Some(format!("Could not save SRT: {error:#}")),
            }
        }
    }


    /// [Claude] 1.0.0: the VoiceID page (player, timeline, cards, matching).
    /// The voiceprint model download, shown on the People and Speakers tabs
    /// until the model is installed.
    fn voiceprint_download_block(&mut self, ui: &mut egui::Ui) {
        controls::section_title(ui, "Voiceprint model");
        ui.label(RichText::new(format!("VoiceID needs the voiceprint model ({}). It is downloaded once and checked before use.", model::VOICEPRINT.size_label)).size(11.0));
        if self.voice_downloading {
            if ui.button("Cancel download").clicked() {
                self.voice_download_cancel.store(true, Ordering::Relaxed);
            }
            let fraction = self.voice_download_total.map(|t| self.voice_download_bytes as f32 / t.max(1) as f32).unwrap_or(0.0).clamp(0.0, 1.0);
            ui.add(egui::ProgressBar::new(fraction).show_percentage().animate(true));
        } else if ui.button("Download voiceprint model").clicked() {
            self.voice_download_cancel = Arc::new(AtomicBool::new(false));
            self.voice_downloading = true;
            self.voice_download_bytes = 0;
            self.voice_download_total = None;
            self.voice_download_handle = Some(model::start_voiceprint_download(self.voice_model_path.clone(), self.events_tx.clone(), self.voice_download_cancel.clone()));
        }
        controls::section_divider(ui);
    }

    fn save_voice_store(&mut self) {
        if let Err(error) = voiceid::save(&self.voice_store_path, &self.voice_store) {
            self.warn_about(Part::VoiceId, format!("VoiceID cards were not saved: {error:#}"));
        }
        self.rebuild_matcher();
    }

    fn rebuild_matcher(&mut self) {
        let failed = match self.matcher.write() {
            Ok(mut matcher) => {
                *matcher = Matcher::new(&self.voice_store, &self.voice_settings);
                false
            }
            Err(_) => true,
        };
        if failed {
            self.warn_about(Part::VoiceId, "VoiceID names stopped working after an error; restart Salin.".to_owned());
        }
        self.matcher_settings = self.voice_settings.clone();
    }

    /// [Claude] 1.0.3: hiding the Media tab (another tab in front, or the
    /// other half filling the window) pauses its player. The window is never
    /// resized for a tab.
    fn pause_hidden_media(&mut self) {
        let shown = self.full_app && self.tab == MainTab::Media;
        if self.media_was_shown && !shown && !self.voice_page.player.is_paused() {
            if let Err(error) = self.voice_page.player.pause() {
                self.warn_about(Part::Player, format!("The VoiceID player could not be paused: {error}"));
            }
        }
        self.media_was_shown = shown;
    }

    /// [Claude] 1.0.2: remembers the window size (while not maximized or
    /// minimized) and whether it is maximized, so it opens that way again.
    fn track_window(&mut self, ctx: &egui::Context) {
        let (inner, maximized, minimized) = ctx.input(|i| {
            let viewport = i.viewport();
            (viewport.inner_rect, viewport.maximized, viewport.minimized)
        });
        if minimized == Some(true) {
            return;
        }
        if let Some(maximized) = maximized {
            self.window_maximized = maximized;
        }
        if !self.window_maximized {
            if let Some(rect) = inner {
                if rect.width() >= 1.0 && rect.height() >= 1.0 {
                    self.window_size = Some([rect.width().round(), rect.height().round()]);
                }
            }
        }
    }

    /// [Claude] 1.0.9: starts the tray on the first frame, tells it the live
    /// state and handles what was asked from it (the switch, Close).
    fn tray_frame(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        if !self.tray.started() {
            self.tray.start(ctx.clone(), main_window(frame));
        }
        let live = if self.starting {
            Live::Starting
        } else if self.running && self.stop_flag.as_ref().is_some_and(|stop| stop.load(Ordering::Relaxed)) {
            Live::Stopping
        } else if self.running {
            Live::On
        } else {
            Live::Off
        };
        let can_start = self.can_start();
        let (toggle, close, problem) = match self.tray.shared.lock() {
            Ok(mut state) => {
                state.minimize_to_tray = self.minimize_to_tray;
                state.live = live;
                state.can_start = can_start;
                if state.status != self.status {
                    state.status = self.status.clone();
                }
                (std::mem::take(&mut state.toggle_requested), std::mem::take(&mut state.close_requested), state.problem.take())
            }
            Err(_) => (false, false, None),
        };
        if let Some(problem) = problem {
            self.warning = Some(problem);
        }
        if toggle {
            match live {
                Live::Off if can_start => self.start_session(),
                Live::Starting | Live::On => self.stop_session(),
                _ => {}
            }
        }
        if close {
            // Close from the tray icon: quit completely, as the window's X does.
            self.stop_session();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn overlay_enabled(&self) -> bool {
        self.overlay.lock().map(|overlay| overlay.settings.enabled).unwrap_or(false)
    }

    fn show_top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("salin_top_bar")
            .frame(egui::Frame::none().fill(theme::grip_fill()).inner_margin(egui::Margin::symmetric(10.0, 6.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // [Claude] 1.0.13 (Franz): every part of Simple mode, the top bar too, says what it is when pointed at.
                    ui.label(RichText::new("Salin").font(FontId::proportional(17.0)).strong()).on_hover_text("Salin: live English subtitles for anything your PC plays.");
                    ui.label(RichText::new(env!("CARGO_PKG_VERSION")).size(10.0).color(theme::muted())).on_hover_text("The version of Salin you are running.");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let level_tip = "How loud the PC's sound is right now. It moves while something plays.";
                        ui.label(RichText::new(format!("{}%", (self.audio_level * 100.0).round() as u32)).monospace().size(10.0).color(theme::muted())).on_hover_text(level_tip);
                        let width = (self.audio_level * 62.0).clamp(2.0, 62.0);
                        let (rect, level) = ui.allocate_exact_size(Vec2::new(64.0, 6.0), egui::Sense::hover());
                        level.on_hover_text(level_tip);
                        ui.painter().rect_filled(rect, 0.0, theme::field_fill());
                        let level_rect = egui::Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
                        ui.painter().rect_filled(level_rect, 0.0, theme::accent());
                        ui.label(RichText::new(if self.running { "LIVE" } else { "LOCAL" }).size(10.0).strong().color(theme::muted()))
                            .on_hover_text(if self.running { "LIVE: Salin is listening to the PC's sound and writing subtitles." } else { "Salin is not listening. Press Start to begin." });
                    });
                });
                let status_color = if self.last_error.is_some() {
                    Color32::from_rgb(225, 112, 102)
                } else if self.running {
                    Color32::from_rgb(145, 190, 150)
                } else {
                    theme::muted()
                };
                ui.label(RichText::new(&self.status).size(11.0).color(status_color)).on_hover_text("What Salin is doing now.");
                if self.running {
                    let (text, color) = match self.speed_ratio {
                        Some(ratio) if ratio > 1.0 => (format!("{} · {:.1}× real time — too slow", self.backend, ratio), Color32::from_rgb(225, 170, 102)),
                        Some(ratio) => (format!("{} · {:.1}× real time", self.backend, ratio), theme::muted()),
                        None => (self.backend.clone(), theme::muted()),
                    };
                    ui.label(RichText::new(text).size(10.0).color(color)).on_hover_text("What runs the speech model, and how fast: 0.5× means one second of speech takes half a second. Above 1.0× this PC can't keep up.");
                }
                // [Claude] 1.0.6: Music mode, and the song if it is known.
                if let Some((song, known)) = &self.music_now {
                    let text = match (song, known) {
                        (Some(name), true) => format!("♪ Music mode · {name} (from the song library)"),
                        (Some(name), false) => format!("♪ Music mode · {name} (being saved)"),
                        (None, _) => "♪ Music mode · writing out the song".to_owned(),
                    };
                    ui.label(RichText::new(text).size(10.0).strong().color(theme::accent()));
                }
            });
    }

    /// [Claude] 1.0.11 (Franz): one page at a time: the tab row, any error
    /// or warning, then the page in front, filling the window.
    fn show_main(&mut self, ctx: &egui::Context) {
        // [Claude] 1.0.23: the Console tab goes with developer mode.
        if self.tab == MainTab::Console && !self.developer_mode {
            self.tab = MainTab::Live;
        }
        self.console_page.pull();
        let errors = self.console_page.error_count();
        egui::CentralPanel::default().frame(egui::Frame::none().fill(theme::panel_fill())).show(ctx, |ui| {
            tabs::tab_row(ui, &mut self.tab, tabs::shown_tabs(self.developer_mode), |t| {
                if t == MainTab::Console && errors > 0 { format!("Console ({errors})") } else { t.name().to_owned() }
            });
            if self.last_error.is_some() || self.warning.is_some() {
                ui.add_space(4.0);
                egui::Frame::none().inner_margin(egui::Margin::symmetric(8.0, 0.0)).show(ui, |ui| {
                    self.banners(ui);
                });
            }
            let body = ui.available_rect_before_wrap();
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body).id_salt(("salin_page", self.tab)), |ui| {
                ui.set_clip_rect(body.intersect(ui.clip_rect()));
                self.page_contents(ui, body);
            });
            ui.allocate_rect(body, egui::Sense::hover());
        });
    }

    fn banners(&mut self, ui: &mut egui::Ui) {
        if let Some(error) = self.last_error.clone() {
            egui::Frame::none()
                .fill(Color32::from_rgb(56, 34, 35))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(125, 67, 68)))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&error).size(11.0).color(Color32::from_rgb(238, 164, 156)));
                        if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                            self.last_error = None;
                        }
                    });
                });
            ui.add_space(4.0);
        }
        if let Some(warning) = self.warning.clone() {
            egui::Frame::none()
                .fill(Color32::from_rgb(52, 44, 30))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(122, 98, 58)))
                .inner_margin(egui::Margin::same(6.0))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&warning).size(11.0).color(Color32::from_rgb(232, 196, 136)));
                        if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                            self.warning = None;
                        }
                    });
                });
            ui.add_space(4.0);
        }
    }

    /// A scrolling page with a margin.
    fn scroll_page(&mut self, ui: &mut egui::Ui, t: MainTab, body: egui::Rect, add: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let inner = body.shrink2(Vec2::new(12.0, 8.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
            egui::ScrollArea::vertical()
                .id_salt(("salin_page_scroll", t))
                .auto_shrink([false, false])
                .drag_to_scroll(false)
                .show(ui, |ui| {
                    ui.set_max_width(inner.width() - 6.0);
                    add(self, ui);
                });
        });
    }

    /// [Claude] 1.0.11 (Franz): what each of the three pages shows.
    fn page_contents(&mut self, ui: &mut egui::Ui, body: egui::Rect) {
        match self.tab {
            MainTab::Live => {
                // [Claude] 1.0.12 (Franz): Wide: the captions on the left and
                // the settings on the right, while the floating overlay is
                // off. With it on, the subtitles are there and the settings
                // take the whole page.
                if tabs::is_wide(self.layout, body.width()) && !self.overlay_enabled() {
                    let (left, right) = tabs::split(ui, body, "live", &mut self.live_split, tabs::LIVE_SPLIT);
                    self.captions_panel(ui, left);
                    self.scroll_page(ui, MainTab::Live, right, |app, ui| app.live_settings(ui));
                } else {
                    self.scroll_page(ui, MainTab::Live, body, |app, ui| app.live_page(ui));
                }
            }
            MainTab::Media => {
                if !self.voice_model_ready && matches!(self.media_view, MediaView::People | MediaView::Speakers) {
                    egui::Frame::none().inner_margin(egui::Margin::symmetric(10.0, 4.0)).show(ui, |ui| self.voiceprint_download_block(ui));
                }
                // [Claude] 1.0.6: the song lyrics row under the controls.
                let media = self.voice_page.media_file();
                let make_job = self.lyrics_job_maker();
                let songs = &mut self.songs;
                // [Claude] 1.0.12 (Franz): Wide: the player on the left, the rest on the right.
                let split = if tabs::is_wide(self.layout, body.width()) { Some(&mut self.media_split) } else { None };
                let changed = self.voice_page.media_tab(ui, &mut self.voice_store, &mut self.voice_settings, self.voice_model_ready, &mut self.media_view, split, &mut |ui, part| match part {
                    MediaExtra::LyricsRow => songs.media_row(ui, media.clone(), &make_job),
                    MediaExtra::Songs => songs.songs_tab(ui),
                });
                if changed {
                    self.save_voice_store();
                }
            }
            MainTab::Guide => {
                let inner = body.shrink2(Vec2::new(12.0, 8.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| guide::show_tab(ui, &mut self.guide));
            }
            // [Claude] 1.0.23 (Franz): developer mode's Console.
            MainTab::Console => {
                let inner = body.shrink2(Vec2::new(12.0, 8.0));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| self.console_page.show_page(ui));
            }
        }
    }

    /// [Claude] 1.0.11 (Franz): the Live page, everything for live
    /// translation on one page: the transcript, then Translation (Translate,
    /// language, Engine, Music, Speaker names), Subtitle overlay and App
    /// (models, tray, developer mode). It was the Translate, Transcript,
    /// Overlay and Settings tabs.
    fn live_page(&mut self, ui: &mut egui::Ui) {
        self.transcript_box(ui);
        self.live_settings(ui);
    }

    /// [Claude] 1.0.12: the Live page's settings: Translation, Subtitle
    /// overlay and App (beside the captions panel in the Wide layout).
    fn live_settings(&mut self, ui: &mut egui::Ui) {
        group_title(ui, "Translation");
        self.translate_tab(ui);
        group_title(ui, "Subtitle overlay");
        self.overlay_tab(ui);
        group_title(ui, "App");
        self.settings_tab(ui);
        ui.add_space(12.0);
    }

    /// [Claude] 1.0.12 (Franz): the captions panel, the left half of Live in
    /// the Wide layout while the floating overlay is off: every line, newest
    /// at the bottom, over the panel's full height.
    fn captions_panel(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let inner = egui::Rect::from_min_max(rect.min + Vec2::new(12.0, 8.0), rect.max - Vec2::new(0.0, 8.0));
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner).id_salt("salin_captions"), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Captions").size(11.0).strong().color(theme::muted()))
                    .on_hover_text(if self.full_app { "Every English line Salin writes, newest at the bottom. Turn on the floating overlay to see them over other windows instead. Copy, TXT and SRT at the bottom save them. Right-click a line to copy it." } else { "Every English line Salin writes, newest at the bottom. Turn on the floating overlay to see them over other windows instead. Right-click a line to copy it." });
                // [Claude] 1.0.25: Simple mode has no bottom bar, so a copy's ✓ shows here.
                if !self.full_app && !self.clipboard_notice.is_empty() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(&self.clipboard_notice).size(11.0).strong().color(controls::notice_color(&self.clipboard_notice)));
                    });
                }
            });
            let room = ui.available_size();
            let size = Vec2::new((room.x - 16.0).max(40.0), (room.y - 16.0).max(40.0));
            egui::Frame::none().fill(theme::field_fill()).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                    ui.set_min_size(size);
                    ui.set_max_width(size.x);
                    self.transcript_tab(ui);
                });
            });
        });
    }

    /// The transcript at the top of Live while the overlay is off; a line
    /// saying where the subtitles are while it is on.
    fn transcript_box(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(if self.full_app { "Transcript" } else { "Captions" }).size(11.0).strong().color(theme::muted()))
            .on_hover_text("Every English line Salin writes, newest at the bottom.");
        if self.overlay_enabled() {
            let lines = format!("{} line{} so far", self.entries.len(), if self.entries.len() == 1 { "" } else { "s" });
            let text = if self.full_app {
                format!("Subtitles show in the overlay over your screen (turn it off under Subtitle overlay to read them here). {lines}; Copy, TXT and SRT below export them.")
            } else {
                format!("Subtitles show in the floating overlay over your screen. Turn off \"Show subtitles over other windows\" to read them here. {lines}.")
            };
            ui.label(RichText::new(text).size(10.0).color(theme::muted())).on_hover_text("Where the subtitles are showing.");
            return;
        }
        let width = ui.available_width();
        let height = (ui.ctx().screen_rect().height() * 0.35).clamp(140.0, 380.0);
        egui::Frame::none().fill(theme::field_fill()).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
            ui.allocate_ui_with_layout(Vec2::new(width - 16.0, height), Layout::top_down(Align::Min), |ui| {
                ui.set_min_size(Vec2::new(width - 16.0, height));
                self.transcript_tab(ui);
            });
        });
    }

    /// [Claude] 1.0.6: what Get lyrics needs for a file's sound, or why it
    /// cannot run yet.
    fn lyrics_job_maker(&self) -> impl Fn(Arc<Vec<f32>>) -> Result<lyrics::Job, String> + use<> {
        let large = model::WhisperModel::LargeV3;
        let chosen = if large.is_ready(&self.model_dir) {
            Some(large)
        } else if self.model_ready {
            Some(self.whisper_model)
        } else {
            None
        };
        let model_dir = self.model_dir.clone();
        let library = self.songs.library.clone();
        let (mode, manual) = (self.mode, self.manual_language.clone());
        move |samples| {
            let chosen = chosen.ok_or_else(|| "Install the speech model first: pick Whisper under Live > Engine, then Download model.".to_owned())?;
            Ok(lyrics::Job {
                samples,
                library: library.clone(),
                model_path: chosen.path(&model_dir),
                model_name: chosen.name(),
                vad_path: model_dir.join(model::VAD.file),
                isolation: crate::speakers::SpeakerFinder::isolation_paths(&model_dir),
                mode,
                manual_language: manual.clone(),
            })
        }
    }

    fn model_download_block(&mut self, ui: &mut egui::Ui) {
        controls::section_title(ui, "Speech model");
        let missing: Vec<String> = self.whisper_model.missing(&self.model_dir).iter().map(|m| format!("{} ({})", m.name, m.size_label)).collect();
        ui.label(RichText::new(format!("Not installed yet: {}.", missing.join(" and "))).size(11.0));
        ui.horizontal(|ui| {
            if !self.downloading {
                if ui.button("Download model").clicked() {
                    self.begin_download();
                }
            } else if ui.button("Cancel download").clicked() {
                self.cancel_download();
            }
        });
        if self.downloading {
            let fraction = self.download_total.map(|total| self.download_bytes as f32 / total.max(1) as f32).unwrap_or(0.0).clamp(0.0, 1.0);
            ui.add(egui::ProgressBar::new(fraction).show_percentage().animate(true));
            ui.label(RichText::new(format!("{} downloaded", format_bytes(self.download_bytes))).size(10.0).color(theme::muted()));
        }
        controls::section_divider(ui);
    }

    /// [Claude] 1.0.3: its sections sit side by side when the panel is wide.
    fn translate_tab(&mut self, ui: &mut egui::Ui) {
        let whisper = self.uses_whisper();
        if whisper && !self.model_ready {
            self.model_download_block(ui);
        }
        // [Claude] 1.0.19 (Franz): only the sections the engine in use has.
        // Language mode, song lyrics and speaker names are Whisper's; the
        // voice is Gemini's.
        // [Claude] 1.0.23 (Franz): Gemini has Translate to (6) instead.
        let mut sections = if whisper { vec![0, 1, 2, 3, 4] } else { vec![6, 1, 4] };
        if self.active_engine() == EngineChoice::Gemini {
            sections.push(5);
        }
        controls::flow_sections(ui, "salin_translate", sections.len(), SECTION_WIDTH, |ui, i| match sections[i] {
            4 => self.engine_section(ui),
            5 => self.voice_section(ui),
            6 => {
                controls::section_title_tip(ui, "Translate", "Gemini works out the language being spoken by itself and translates it into this one. Speech already in this language is written down as it is.");
                self.target_row(ui, "salin_gemini_target");
            }
            0 => {
                controls::section_title(ui, "Translate");
                let modes = vec![
                    (TranslationMode::AutoNonEnglish, "Automatic".to_owned()),
                    (TranslationMode::AlwaysEnglish, "Always English".to_owned()),
                    (TranslationMode::Manual, "Manual language".to_owned()),
                ];
                controls::dropdown_row(ui, "salin_mode", "Mode", "Automatic detects the language; Manual uses the language you pick.", &mut self.mode, &modes);
                if self.mode == TranslationMode::Manual {
                    let languages: Vec<(String, String)> = self.languages.iter().map(|(code, name)| (code.clone(), format!("{name} ({code})"))).collect();
                    controls::dropdown_row(ui, "salin_language", "Language", "The language being spoken.", &mut self.manual_language, &languages);
                }
                ui.horizontal(|ui| {
                    ui.label("Output");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("English").color(theme::accent()).strong());
                    });
                });
            }
            1 => {
                controls::section_title(ui, "Detected language");
                ui.label(RichText::new(self.heard_text()).strong());
                if let Some(activity) = self.activity_text() {
                    ui.label(RichText::new(activity).size(11.0).color(theme::accent()));
                }
                if whisper && self.mode != TranslationMode::Manual {
                    ui.label(RichText::new(DETECTION_LABEL).size(10.0).color(theme::muted()));
                }
            }
            2 => {
                // [Claude] 1.0.6: song lyrics.
                let large = model::WhisperModel::LargeV3;
                let writer = if large.is_ready(&self.model_dir) { large.name() } else { self.whisper_model.name() };
                let isolation = self.voice_page.finder.isolation_ready();
                let mut notes = vec![format!("Lyrics are written by {writer}{}.", if large.is_ready(&self.model_dir) || self.whisper_model == large { "" } else { " (install Whisper Large-v3 under Engine for better lyrics)" })];
                if !isolation {
                    notes.push("Install voice isolation (Media > Speakers) so the singing is taken out of the music first; without it Auto only switches on for songs already in Media > Songs.".to_owned());
                }
                notes.push("Every song is saved in Media > Songs (a small fingerprint and the lines, no sound), recognised the next time it plays and shown in time with it.".to_owned());
                // [Claude] 1.0.25 (Franz): the notes are the title's tooltip.
                controls::section_title_tip(ui, "Music", &notes.join(" "));
                self.music_row(ui, "salin_music");
            }
            _ => {
                controls::section_title(ui, "Speaker names (VoiceID)");
                ui.checkbox(&mut self.voice_settings.enabled, "Name who is speaking").on_hover_text("Adds the VoiceID name to each line. Set people up in Media > People.");
                if !self.voice_settings.enabled {
                    return;
                }
                let mut collections: Vec<(Option<u64>, String)> = vec![(None, "All VoiceIDs".to_owned())];
                collections.extend(self.voice_store.collections.iter().map(|c| (Some(c.id), c.name.clone())));
                controls::dropdown_row(ui, "salin_translate_collection", "Use", "Only these people are matched. Pick the group you are watching.", &mut self.voice_settings.collection, &collections);
                let in_use = Matcher::new(&self.voice_store, &self.voice_settings).card_count();
                let note = if !self.voice_model_ready {
                    "Open Media > People to download the voiceprint model and add people.".to_owned()
                } else if in_use == 0 {
                    "No VoiceIDs with clips yet: add people in Media > People.".to_owned()
                } else {
                    format!("{in_use} VoiceID{} in use. Changes apply to the next line.", if in_use == 1 { "" } else { "s" })
                };
                ui.label(RichText::new(note).size(10.0).color(theme::muted()));
            }
        });
    }

    /// [Claude] 1.0.3: its sections sit side by side when the panel is wide.
    fn overlay_tab(&mut self, ui: &mut egui::Ui) {
        let (mut s, families) = match self.overlay.lock() {
            Ok(overlay) => (overlay.settings.clone(), overlay.font_families.clone()),
            Err(_) => return,
        };
        let before = s.clone();
        let d = OverlaySettings::default();
        // [Claude] 1.0.19 (Franz): the overlay's settings only while it is on
        // (Keep for also times the captions' one line).
        let sections: Vec<usize> = if s.enabled { (0..5).collect() } else if s.live_only { vec![0, 4] } else { vec![0] };
        controls::flow_sections(ui, "salin_overlay", sections.len(), SECTION_WIDTH, |ui, i| {
            let i = sections[i];
            if i == 0 {
                controls::section_title_tip(ui, "Overlay", "Unlocked: drag the bar along its top to move it (double-click it to put the overlay back at the bottom centre), drag any edge or corner to resize it. The bar's buttons: A− and A+ change the text size, the lock locks it, × hides it. Locked, every click passes through; hover over the overlay and click its lock to unlock it. The text keeps its size; the overlay grows when it needs more room.");
                ui.checkbox(&mut s.enabled, "Show subtitles over other windows");
                // [Claude] 1.0.14 (Franz): for the overlay and the captions alike.
                ui.checkbox(&mut s.live_only, "Show only the line being spoken").on_hover_text("Only the sentence being spoken shows, here and in the overlay. When it ends it stays until the next one starts (or for Keep for). Every line is still kept for Copy, TXT and SRT.");
                if s.enabled {
                    ui.checkbox(&mut s.locked, "Lock position (clicks pass through)");
                    // [Claude] 1.0.12 (Franz): the controls stay out of sight until hovered.
                    ui.checkbox(&mut s.hide_controls, "Hide the controls until I hover")
                        .on_hover_text("The bar, its buttons and the edges are invisible until the mouse is over the overlay; only the subtitles show.");
                    // [Claude] 1.0.13 (Franz): a box that stays one size.
                    ui.checkbox(&mut s.fixed_size, "Keep the box the same size")
                        .on_hover_text("The overlay stays the size you gave it instead of growing for long lines; the oldest line goes first when they don't fit. With a background, the box fills the whole overlay, with or without text.");
                    if !s.live_only {
                        ui.checkbox(&mut s.show_live_line, "Show the line being spoken");
                    }
                    controls::slider_percent(ui, &mut s.opacity, "Opacity", "Fades the whole overlay.", d.opacity);
                    if s.opacity < 0.05 {
                        s.opacity = 0.05;
                    }
                }
                return;
            }
            match i {
                1 => {
                    controls::section_title(ui, "Text");
                    let mut fonts: Vec<(String, String)> = families.iter().map(|f| (f.clone(), f.clone())).collect();
                    if !fonts.iter().any(|(f, _)| *f == s.font_family) {
                        fonts.insert(0, (s.font_family.clone(), s.font_family.clone()));
                    }
                    controls::dropdown_row(ui, "salin_font", "Font", "Any font installed in Windows.", &mut s.font_family, &fonts);
                    controls::slider_f32(ui, &mut s.text_size, 12.0..=96.0, 1.0, "Size", " pt", "Text size. It stays this size; the overlay grows to fit more lines.", d.text_size);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut s.bold, "Bold");
                        ui.checkbox(&mut s.italic, "Italic");
                    });
                    let aligns = vec![(TextAlign::Left, "Left".to_owned()), (TextAlign::Center, "Centre".to_owned()), (TextAlign::Right, "Right".to_owned())];
                    controls::dropdown_row(ui, "salin_align", "Align", "Where lines sit across the overlay.", &mut s.align, &aligns);
                    controls::color_row(ui, "Colour", "Text colour.", &mut s.text_color, d.text_color);
                    controls::slider_percent(ui, &mut s.text_alpha, "Text opacity", "0 % is invisible text.", d.text_alpha);
                }
                2 => {
                    controls::section_title(ui, "Background");
                    let styles = vec![
                        (BackgroundStyle::PerLine, "Box per line".to_owned()),
                        (BackgroundStyle::Block, "One box".to_owned()),
                        (BackgroundStyle::None, "None".to_owned()),
                    ];
                    controls::dropdown_row(ui, "salin_background", "Style", "A box behind each line, one behind all lines, or none.", &mut s.background, &styles);
                    if s.background != BackgroundStyle::None {
                        controls::color_row(ui, "Colour", "Background colour.", &mut s.background_color, d.background_color);
                        controls::slider_percent(ui, &mut s.background_alpha, "Opacity", "0 % is a fully see-through background.", d.background_alpha);
                    }
                }
                3 => {
                    controls::section_title(ui, "Outline and shadow");
                    controls::slider_f32(ui, &mut s.outline_width, 0.0..=8.0, 0.5, "Outline", " px", "Thickness of the edge around the letters; 0 turns it off.", d.outline_width);
                    if s.outline_width > 0.0 {
                        controls::color_row(ui, "Outline colour", "Colour of the edge around the letters.", &mut s.outline_color, d.outline_color);
                        controls::slider_percent(ui, &mut s.outline_alpha, "Outline opacity", "", d.outline_alpha);
                    }
                    controls::slider_percent(ui, &mut s.shadow_alpha, "Shadow", "Drop shadow opacity; 0 % turns it off.", d.shadow_alpha);
                    if s.shadow_alpha > 0.0 {
                        controls::color_row(ui, "Shadow colour", "Colour of the drop shadow.", &mut s.shadow_color, d.shadow_color);
                    }
                }
                _ => {
                    controls::section_title(ui, "Lines");
                    if !s.live_only {
                        controls::slider_u32(ui, &mut s.max_lines, 1..=6, 1, "Lines", "", "How many finished lines are shown.", d.max_lines);
                    }
                    controls::slider_f32(ui, &mut s.hold_seconds, 2.0..=20.0, 1.0, "Keep for", " s", "How long a line stays on screen.", d.hold_seconds);
                    if !s.live_only {
                        controls::slider_f32(ui, &mut s.line_spacing, 0.0..=30.0, 1.0, "Line gap", " px", "Space between lines.", d.line_spacing);
                    }
                }
            }
        });

        if s != before {
            if let Ok(mut overlay) = self.overlay.lock() {
                overlay.settings = s;
            }
        }
    }

    /// [Claude] 1.0.15 (Franz): the engine dropdown and what Automatic picked,
    /// shared by the full app's Engine section and Simple mode. Picking Gemini
    /// without a key opens Set up Gemini. The cloud is mentioned once, in Set
    /// up Gemini, not here.
    pub(in crate::app) fn engine_picker(&mut self, ui: &mut egui::Ui, id: &str, with_race: bool) {
        let mut engines = vec![
            (EngineChoice::Auto, "Automatic (fastest for this PC)".to_owned()),
            (EngineChoice::Whisper, "Whisper (on this PC)".to_owned()),
            (EngineChoice::Gemini, "Gemini Live Translate (cloud)".to_owned()),
        ];
        if with_race {
            engines.push((EngineChoice::Race, "Race: both side by side".to_owned()));
        }
        let before = self.engine;
        // [Claude] 1.0.25 (Franz): why Automatic picked its engine is in the tooltip.
        let mut help = "Automatic picks the faster engine for this PC (from the Whisper vs Gemini race). Whisper runs on this PC. Gemini runs in Google's cloud and needs a key from Google (Set up Gemini walks you through it). A new engine is used the next time you press Start.".to_owned();
        if matches!(self.engine, EngineChoice::Auto | EngineChoice::Race) && !(with_race && self.engine == EngineChoice::Race) {
            let why = match (self.active_engine(), cfg!(feature = "cuda")) {
                (EngineChoice::Whisper, true) => "Automatic uses Whisper: this Salin runs Whisper on an NVIDIA card, where it showed the same words 1.4–1.9 s sooner than Gemini in the race.",
                (EngineChoice::Whisper, false) => "Automatic uses Whisper: no Gemini key is set up. Without an NVIDIA card Whisper is slow here (about 20 s a line on a laptop processor); press Set up Gemini below to use Gemini (about 1 s).",
                (_, true) => "Automatic uses Gemini until the Whisper model is installed (with an NVIDIA card Whisper is faster).",
                _ => "Automatic uses Gemini: without an NVIDIA card it showed words about 1 s after the speech; Whisper on the processor took about 20 s a line.",
            };
            help.push_str("\n\n");
            help.push_str(why);
        }
        // Race isn't offered here: show it as Automatic, which is what it runs.
        let mut shown = if !with_race && self.engine == EngineChoice::Race { EngineChoice::Auto } else { self.engine };
        ui.add_enabled_ui(!self.running && !self.starting, |ui| {
            controls::dropdown_row(ui, id, "Engine", &help, &mut shown, &engines);
        });
        if shown != before && !(shown == EngineChoice::Auto && before == EngineChoice::Race && !with_race) {
            self.engine = shown;
        }
        // [Claude] 1.0.13 (Franz): picking Gemini without a key opens the setup.
        if self.engine != before && self.engine == EngineChoice::Gemini && gemini::api_key().is_none() {
            self.engine = before;
            self.gemini_setup = Some(gemini_setup::GeminiSetup::new(true));
        }
    }

    /// [Claude] gemini-test: Whisper, Gemini or both.
    /// [Claude] 1.0.11: Automatic first; Race only in developer mode.
    fn engine_section(&mut self, ui: &mut egui::Ui) {
        controls::section_title_tip(ui, "Engine", "A new engine or model is used the next time you press Start.");
        self.engine_picker(ui, "salin_engine", self.developer_mode);
        // [Claude] 1.0.13 (Franz): the key is set up from here, step by step.
        // [Claude] 1.0.25 (Franz): once a key is set up, nothing shows here;
        // Change key and Remove key are in Live > App > Audio and models.
        if self.offers_gemini_key() {
            self.gemini_key_row(ui, false);
        }
        if !self.uses_whisper() {
            return;
        }
        // [Claude] 1.0.5: the model list.
        let mut choice = self.whisper_model;
        let choices: Vec<(model::WhisperModel, String)> = model::WhisperModel::ALL.iter().map(|m| (*m, m.choice_label())).collect();
        ui.add_enabled_ui(!self.downloading, |ui| {
            controls::dropdown_row(ui, "salin_whisper_model", "Whisper model", "Large models translate better and need an NVIDIA GPU to keep up. Each model is its own download; switching back does not download again.", &mut choice, &choices);
        });
        if choice != self.whisper_model {
            self.whisper_model = choice;
            self.model_ready = choice.is_ready(&self.model_dir);
            if !self.running && !self.starting {
                self.status = if self.model_ready { "Ready".to_owned() } else { format!("{} needs to be installed", choice.name()) };
            }
        }
    }

    /// [Claude] 1.0.17 (Franz): Voice: Gemini speaks the translation.
    fn voice_section(&mut self, ui: &mut egui::Ui) {
        controls::section_title_tip(ui, "Voice", "Every sentence is spoken to the end: during long nonstop talk the voice falls behind and catches up in the pauses. Voice and Output are used from the next Start; the switch, Volume and Lower other sound change at once. Speech already in the language it is translated into is not spoken again. While the voice is on, Salin doesn't listen to its own sound (the voice, and the Media player too), so the voice is never translated again.");
        self.voice_switch(ui);
        if !self.speech.enabled {
            return;
        }
        let voices: Vec<(String, String)> = speech::VOICES.iter().map(|(name, label)| (name.to_string(), label.to_string())).collect();
        controls::dropdown_row(ui, "salin_voice_name", "Voice", "Which of Google's voices speaks. Like the speaker: Gemini copies each speaker's own voice (it can drift after long pauses). A named voice is the same for everyone.", &mut self.speech.voice, &voices);
        if self.output_devices.is_none() {
            self.output_devices = Some(std::thread::spawn(speech::output_devices).join().map_err(|_| "listing the outputs failed".to_owned()).and_then(|r| r.map_err(|e| format!("{e:#}"))));
        }
        let mut outputs: Vec<(Option<String>, String)> = vec![(None, "Windows default output".to_owned())];
        if let Some(Ok(list)) = &self.output_devices {
            outputs.extend(list.iter().map(|(id, name)| (Some(id.clone()), name.clone())));
        }
        if let Some(id) = &self.speech.device {
            if !outputs.iter().any(|(o, _)| o.as_ref() == Some(id)) {
                outputs.push((Some(id.clone()), "Saved output (not connected)".to_owned()));
            }
        }
        // [Claude] 1.0.25 (Franz): Refresh sits at the right end of the Output row.
        let (_, refresh) = controls::dropdown_row_button(ui, "salin_voice_output", "Output", "Where the voice plays: speakers, headphones or another output.", &mut self.speech.device, &outputs, "↻", "Refresh outputs: lists them again, for headphones plugged in after Salin opened.");
        if refresh {
            self.output_devices = None;
        }
        if let Some(Err(error)) = &self.output_devices {
            ui.label(RichText::new(format!("The outputs could not be listed: {error}")).size(10.0).color(Color32::from_rgb(230, 170, 60)));
        }
        // [Claude] 1.0.24 (Franz): up to 200 %; above 100 % the peaks are rounded off, not clipped.
        controls::slider_percent_upto(ui, &mut self.speech.volume, speech::MAX_VOLUME, "Volume", "How loud the voice is. Above 100 % it is boosted; the loudest peaks are rounded off so it doesn't crackle. Changes at once.", 1.0);
        if self.speech.volume > 1.0 {
            ui.label(RichText::new("Boosted above 100 %.").size(10.0).color(Color32::from_rgb(230, 170, 60)));
        }
        // [Claude] 1.0.24 (Franz): lower the other sound while the voice speaks.
        ui.checkbox(&mut self.speech.dip, "Lower other sound while the voice speaks").on_hover_text("While the voice speaks, the other programs (browser, video player…) are turned down in the Windows volume mixer, and back up about half a second after it stops. The Windows volume itself is not touched. What Salin translates is not made quieter.");
        if self.speech.dip {
            let mut percent = (self.speech.dip_level * 100.0).round();
            if controls::slider_f32(ui, &mut percent, (crate::duck::MIN_LEVEL * 100.0)..=100.0, 5.0, "Other sound", " %", "How loud the other programs stay while the voice speaks.", (crate::duck::DEFAULT_LEVEL * 100.0).round()) {
                self.speech.dip_level = (percent / 100.0).clamp(crate::duck::MIN_LEVEL, 1.0);
            }
        }
        // [Claude] 1.0.18: how often Gemini cut its own voice off this session.
        if let Some(live) = &self.speech_live {
            let stops = live.interruptions.load(Ordering::Relaxed);
            if stops > 0 {
                ui.label(RichText::new(format!("Gemini stopped its own voice {stops} time{} this session.", if stops == 1 { "" } else { "s" })).size(10.0).color(theme::muted()));
            }
        }
    }

    /// [Claude] 1.0.17: the Speak the translation switch (full app and Simple mode).
    pub(in crate::app) fn voice_switch(&mut self, ui: &mut egui::Ui) {
        ui.checkbox(&mut self.speech.enabled, "Speak the translation").on_hover_text("Gemini reads the translation aloud in a Google voice, about a second behind the speaker. Needs the Gemini engine.");
        if self.speech.enabled && (self.running || self.starting) && self.speech_live.is_none() {
            ui.label(RichText::new("The voice starts at the next Start.").size(10.0).color(Color32::from_rgb(230, 170, 60)));
        }
        if let Some(live) = &self.speech_live {
            if !live.allowed.load(Ordering::Relaxed) {
                ui.label(RichText::new("Muted for this session: Windows could not leave Salin's own sound out of what it listens to.").size(10.0).color(Color32::from_rgb(230, 170, 60)));
            }
        }
    }

    /// [Claude] 1.0.11: the App group on Live (was the Settings tab): models,
    /// tray and developer mode (with the race).
    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        let row = |ui: &mut egui::Ui, name: &str, value: &str| {
            ui.horizontal(|ui| {
                ui.label(name);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(value).color(theme::muted()));
                });
            });
        };
        let mut kinds = vec![0, 1, 4, 5, 2];
        if self.developer_mode {
            kinds.push(3);
        }
        controls::flow_sections(ui, "salin_settings", kinds.len(), SECTION_WIDTH, |ui, i| match kinds[i] {
            0 => {
                controls::section_title(ui, "Audio and models");
                row(ui, "Source", "All PC sound (system output)");
                let backend = if self.running || self.starting { self.backend.clone() } else { "Auto".to_owned() };
                row(ui, "Device", &backend);
                if self.uses_whisper() {
                    row(ui, "Whisper model", if self.model_ready { "Installed" } else { "Not installed" });
                }
                // [Claude] 1.0.13: the folder picked in Simple mode's Install model.
                ui.horizontal(|ui| {
                    ui.label("Models folder");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(self.model_dir.display().to_string()).color(theme::muted())).truncate())
                            .on_hover_text(format!("Every model Salin downloads is kept in this folder:\n{}", self.model_dir.display()));
                    });
                });
                row(ui, "VoiceID model", if self.voice_model_ready { "Installed (runs on the CPU)" } else { "Not installed" });
                // [Claude] 1.0.1: Find speakers and voice isolation models.
                row(ui, "Speaker finding", if self.voice_page.finder.segmentation_ready() { "Installed (runs on the CPU)" } else { "Not installed (Media > Speakers)" });
                row(ui, "Voice isolation", if self.voice_page.finder.isolation_ready() { "Installed (runs on the CPU)" } else { "Not installed (Media > Speakers)" });
                let cards = self.voice_store.cards.len();
                row(ui, "VoiceIDs", &format!("{cards} card{}, {} collection{}", if cards == 1 { "" } else { "s" }, self.voice_store.collections.len(), if self.voice_store.collections.len() == 1 { "" } else { "s" }));
                // [Claude] 1.0.25 (Franz): the Gemini key lives here once it is set up.
                ui.add_space(4.0);
                self.gemini_key_row(ui, true);
            }
            1 => {
                // [Claude] 1.0.9: the tray icon.
                controls::section_title_tip(ui, "Tray", "Click Salin's icon by the clock to open Salin. Right-click it to start or stop live translation, or to close Salin completely.");
                ui.checkbox(&mut self.minimize_to_tray, "Minimize to the tray")
                    .on_hover_text("Minimizing takes Salin off the taskbar; it keeps translating.");
                ui.add_space(6.0);
                ui.label(RichText::new(concat!("SALIN ", env!("CARGO_PKG_VERSION"), " · WINDOWS")).size(9.0).color(theme::muted()));
            }
            2 => {
                // [Claude] 1.0.11 (Franz): the race lives under developer mode.
                let log_note = console::log_folder().map(|folder| format!(" Salin always writes the same lines to a log file in {} and deletes log files after {} days.", folder.display(), console::KEEP_DAYS)).unwrap_or_default();
                controls::section_title_tip(ui, "Developer", &format!("Adds the Console tab (Ctrl+4: every error, warning and step Salin recorded, with the time and the part it came from) and Race to Engine (Whisper and Gemini on the same sound, and which one is faster on this PC).{log_note}"));
                if ui.checkbox(&mut self.developer_mode, "Developer mode").on_hover_text("Shows the Console tab (everything Salin recorded) and the Whisper vs Gemini race: Race in Engine, and its results here.").changed() && !self.developer_mode && self.engine == EngineChoice::Race {
                    self.engine = EngineChoice::Auto;
                }
            }
            4 => {
                // [Claude] 1.0.12 (Franz): Wide or Narrow.
                controls::section_title(ui, "Window");
                let layouts = vec![
                    (tabs::PageLayout::Wide, "Wide: panels side by side".to_owned()),
                    (tabs::PageLayout::Narrow, "Narrow: one column".to_owned()),
                ];
                let layout_help = format!(
                    "Wide puts the captions beside Live's settings and the player beside Media's parts. Narrow stacks each page in one column. Wide needs a window at least {} px wide; in a narrower one each page is one column. Drag the line between the panels to resize them; ↺ at its top, or a double-click on it, puts it back. While the floating overlay is on, the subtitles show there and Live's settings fill the page.",
                    tabs::WIDE_MIN_WIDTH as u32
                );
                controls::dropdown_row(ui, "salin_layout", "Layout", &layout_help, &mut self.layout, &layouts);
            }
            5 => {
                // [Claude] 1.0.13 (Franz): back to the simple page.
                controls::section_title(ui, "Simple mode");
                if ui.button("Back to Simple mode").on_hover_text("Shows the one simple page again, with only what live subtitles need: Start, the captions, the overlay and Translate. Salin opens on it until you press Open the full app.").clicked() {
                    self.full_app = false;
                }
            }
            _ => self.race_section(ui),
        });
    }

    fn transcript_tab(&mut self, ui: &mut egui::Ui) {
        // [Claude] 1.0.14 (Franz): Show only the line being spoken.
        let (live_only, hold) = self.overlay.lock().map(|o| (o.settings.live_only, o.settings.hold_seconds.max(1.0))).unwrap_or((false, 7.0));
        if live_only {
            self.live_only_caption(ui, hold);
            return;
        }
        if self.entries.is_empty() && self.partial.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.label(RichText::new("English text appears here").size(15.0).strong().color(Color32::from_rgb(174, 181, 193)));
                ui.label(RichText::new(if self.running { "Play speech in any language." } else { "Press Start, then play a video or audio." }).size(11.0).color(theme::muted()));
            });
            return;
        }
        // [Claude] 1.0.25 (Franz): right-click a line to copy it, or all of them.
        let mut copy_line: Option<String> = None;
        let mut copy_all = false;
        let menu = |response: egui::Response, line: String, copy_line: &mut Option<String>, copy_all: &mut bool| {
            response.context_menu(|ui| {
                if ui.button("Copy this line").clicked() {
                    *copy_line = Some(line);
                    ui.close_menu();
                }
                if ui.button("Copy all lines").clicked() {
                    *copy_all = true;
                    ui.close_menu();
                }
            });
        };
        egui::ScrollArea::vertical()
            .id_salt("salin_transcript_scroll")
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for entry in &self.entries {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(transcript::format_timestamp(entry.start)).monospace().size(10.0).color(theme::muted()));
                        let source = if entry.translated { format!("{} → EN", entry.source_name) } else { "EN · original".to_owned() };
                        ui.label(RichText::new(source).size(9.0).color(theme::accent()));
                    });
                    match &entry.speaker {
                        Some(label) => {
                            let tag = voiceid::name_tag(label, self.voice_settings.show_percent);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(RichText::new(format!("{tag}:")).size(13.0).strong().color(Color32::from_rgb(label.color[0], label.color[1], label.color[2])));
                                let response = ui.label(RichText::new(&entry.text).size(13.0));
                                menu(response, format!("{tag}: {}", entry.text), &mut copy_line, &mut copy_all);
                            });
                        }
                        None => {
                            let response = ui.label(RichText::new(&entry.text).size(13.0));
                            menu(response, entry.text.clone(), &mut copy_line, &mut copy_all);
                        }
                    }
                    ui.add_space(6.0);
                }
                // [Claude] 1.0.14 (Franz): the line being spoken looks like the others.
                if !self.partial.is_empty() {
                    ui.label(RichText::new(&self.partial).size(13.0));
                }
            });
        if let Some(line) = copy_line {
            self.clipboard_notice = controls::copy_notice(controls::copy_checked(&line), "Copied 1 line");
        }
        if copy_all {
            self.copy_transcript();
        }
    }

    /// [Claude] 1.0.14 (Franz): the captions with only the line being spoken
    /// (or the last finished one, for `hold` seconds).
    fn live_only_caption(&mut self, ui: &mut egui::Ui, hold: f32) {
        let recent = self.last_final_at.is_some_and(|at| at.elapsed().as_secs_f32() <= hold);
        let (text, speaker) = if !self.partial.is_empty() {
            (self.partial.clone(), None)
        } else if let (true, Some(entry)) = (recent, self.entries.last()) {
            (entry.text.clone(), entry.speaker.clone())
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(40.0);
                ui.label(RichText::new(if self.running { "Waiting for speech" } else { "English text appears here" }).size(15.0).strong().color(Color32::from_rgb(174, 181, 193)));
                ui.label(RichText::new("Only the line being spoken is shown.").size(11.0).color(theme::muted()))
                    .on_hover_text("Show only the line being spoken is on (Subtitle overlay).");
            });
            return;
        };
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            if let Some(label) = &speaker {
                let tag = voiceid::name_tag(label, self.voice_settings.show_percent);
                ui.label(RichText::new(format!("{tag}:")).size(18.0).strong().color(Color32::from_rgb(label.color[0], label.color[1], label.color[2])));
            }
            ui.label(RichText::new(text).size(18.0));
        });
    }

    fn show_overlay(&mut self) {
        if !self.overlay_started {
            overlay::start(self.overlay.clone());
            self.overlay_started = true;
        }
        let closed = self.overlay.lock().map(|mut overlay| overlay.take_closed_by_user()).unwrap_or(false);
        if closed {
            self.status = "Subtitle overlay hidden; turn it back on in Live > Subtitle overlay".to_owned();
        }
    }

    fn current_settings(&self) -> Settings {
        let (overlay_settings, position, size) = match self.overlay.lock() {
            Ok(overlay) => (overlay.settings.clone(), overlay.position, overlay.size),
            Err(_) => (self.saved_settings.overlay.clone(), None, None),
        };
        Settings {
            mode: self.mode,
            manual_language: self.manual_language.clone(),
            panel_right: self.panel_right,
            overlay: overlay_settings,
            overlay_position: position.or(self.saved_settings.overlay_position),
            overlay_size: size.or(self.saved_settings.overlay_size),
            voiceid: self.voice_settings.clone(),
            whisper_model: self.whisper_model,
            window_size: self.window_size,
            window_maximized: self.window_maximized,
            tab: self.tab,
            media_view: self.media_view,
            music: self.music_switch,
            minimize_to_tray: self.minimize_to_tray,
            engine: self.engine,
            developer_mode: self.developer_mode,
            layout: self.layout,
            live_split: self.live_split,
            media_split: self.media_split,
            full_app: self.full_app,
            model_folder: (self.model_dir != self.default_model_dir).then(|| self.model_dir.clone()),
            speech: self.speech.clone(),
            gemini_target: self.gemini_target.clone(),
        }
    }

    /// Saves one second after the last change, so dragging a slider or the
    /// overlay writes the file once.
    fn save_settings_when_changed(&mut self, force: bool) {
        let current = self.current_settings();
        if current == self.saved_settings {
            self.settings_changed_at = None;
            return;
        }
        let changed_at = *self.settings_changed_at.get_or_insert_with(Instant::now);
        if !force && changed_at.elapsed() < Duration::from_secs(1) {
            return;
        }
        match settings::save(&self.settings_path, &current) {
            Ok(()) => {
                self.settings_save_error = None;
                self.saved_settings = current;
                self.settings_changed_at = None;
            }
            Err(error) => {
                let message = format!("Settings were not saved: {error:#}");
                if self.settings_save_error.as_deref() != Some(message.as_str()) {
                    console::error(Part::Settings, message.clone());
                    self.last_error = Some(message.clone());
                    self.settings_save_error = Some(message);
                }
                // Try again after the next change instead of every frame.
                self.saved_settings = current;
                self.settings_changed_at = None;
            }
        }
    }

    fn show_bottom_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("salin_bottom_bar")
            .frame(egui::Frame::none().fill(theme::grip_fill()).inner_margin(egui::Margin::symmetric(10.0, 8.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let active = self.running || self.starting;
                    let start_text = if active { "Stop" } else { "Start" };
                    let start_color = if active { Color32::from_rgb(198, 96, 84) } else { theme::accent() };
                    let start_button = egui::Button::new(RichText::new(start_text).strong().color(Color32::from_rgb(20, 21, 24)))
                        .fill(start_color)
                        .stroke(Stroke::new(1.0, start_color))
                        .min_size(Vec2::new(82.0, 28.0));
                    if ui.add_enabled(self.can_start(), start_button).clicked() {
                        if active { self.stop_session(); } else { self.start_session(); }
                    }
                    if self.starting {
                        ui.spinner();
                    }
                    ui.separator();
                    ui.label(RichText::new(if let Some(started) = self.started_at { format!("{}", elapsed_label(started.elapsed())) } else { "Ready".to_owned() }).monospace().size(10.0).color(theme::muted()));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        // [Claude] 1.0.25 (Franz: Copy on the Console copied the translation):
                        // on the Console tab the bar's Copy copies the console lines, and the
                        // translation's Clear, SRT and TXT are not shown.
                        if self.tab == MainTab::Console {
                            if ui.button("Copy").on_hover_text("Copies the console lines shown (with the filters).").clicked() {
                                self.clipboard_notice = self.console_page.copy_shown();
                            }
                            return;
                        }
                        let has_text = !self.entries.is_empty();
                        if ui.add_enabled(has_text, egui::Button::new("Clear")).clicked() {
                            self.entries.clear();
                            if let Ok(mut overlay) = self.overlay.lock() {
                                overlay.clear();
                            }
                            self.clipboard_notice.clear();
                        }
                        if ui.add_enabled(has_text, egui::Button::new("SRT")).clicked() { self.save_srt(); }
                        if ui.add_enabled(has_text, egui::Button::new("TXT")).clicked() { self.save_txt(); }
                        if ui.add_enabled(has_text, egui::Button::new("Copy")).on_hover_text("Copies the translation (every caption line).").clicked() { self.copy_transcript(); }
                    });
                });
                if !self.clipboard_notice.is_empty() {
                    ui.label(RichText::new(&self.clipboard_notice).size(11.0).strong().color(controls::notice_color(&self.clipboard_notice)));
                }
            });
    }
}

impl eframe::App for SalinApp {
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.save_settings_when_changed(true);
        self.tray.shutdown();
        if let Some(gl) = gl {
            self.voice_page.player.shutdown_with_gl(gl);
        }
        self.voice_page.cleanup();
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // [Claude] gemini-test debugging: SALIN_DEBUG_AUTOSTART starts translating on the first frame.
        static AUTOSTARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if std::env::var("SALIN_DEBUG_AUTOSTART").is_ok() && !AUTOSTARTED.swap(true, Ordering::Relaxed) {
            self.start_session();
            debug_line(&format!("autostart: status {:?}, error {:?}", self.status, self.last_error));
        }
        self.poll_events();
        self.sync_language_choice();
        // [Claude] 1.0.17: the Voice switch and Volume reach the player at once.
        if let Some(live) = &self.speech_live {
            live.set(self.speech.enabled, self.speech.volume, if self.speech.dip { self.speech.dip_level } else { 1.0 });
        }
        self.join_finished_workers();
        self.tray_frame(ctx, frame);
        if let Some(problem) = crate::gemini_key::take_load_problem() {
            self.warn_about(Part::Gemini, problem);
        }
        self.show_top_bar(ctx);
        if self.full_app {
            self.show_bottom_bar(ctx);
        }
        // [Claude] 1.0.3: the VoiceID work and keys run whichever tabs show.
        let media = self.tab == MainTab::Media;
        let keys = voiceid_page::Keys { media, people: media && self.media_view == MediaView::People };
        if self.voice_page.tick(ctx, &mut self.voice_store, &mut self.voice_settings, keys) {
            self.save_voice_store();
        }
        self.songs.tick(self.voice_page.media_file());
        if self.songs.busy() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // [Claude] 1.0.22 (Franz): a file dropped from File Explorer.
        self.take_dropped_files(ctx);
        // [Claude] 1.0.13 (Franz): Simple mode until Open the full app.
        if self.full_app {
            self.show_main(ctx);
        } else {
            self.show_simple(ctx);
        }
        self.popups(ctx);
        self.drop_hover_overlay(ctx);
        if std::mem::take(&mut self.voice_page.show_speakers) {
            self.media_view = MediaView::Speakers;
        }
        if std::mem::take(&mut self.voice_page.show_people) {
            self.media_view = MediaView::People;
        }
        self.pause_hidden_media();
        self.track_window(ctx);
        if self.voice_settings != self.matcher_settings {
            self.rebuild_matcher();
        }
        self.show_overlay();
        self.save_settings_when_changed(false);
        self.record_shown();
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}


impl Drop for SalinApp {
    fn drop(&mut self) {
        self.save_settings_when_changed(true);
        self.download_cancel.store(true, Ordering::Relaxed);
        self.voice_download_cancel.store(true, Ordering::Relaxed);
        if let Some(stop) = &self.stop_flag {
            stop.store(true, Ordering::Relaxed);
        }
        self.pending_audio_tx = None;
    }
}

/// [Claude] gemini-test debugging: SALIN_DEBUG_EVENTS=<file> writes every
/// event the window receives (not levels or speed), with the time.
fn debug_line(line: &str) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let Ok(path) = std::env::var("SALIN_DEBUG_EVENTS") else { return };
    let at = START.get_or_init(Instant::now).elapsed().as_secs_f32();
    use std::io::Write;
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{at:7.2} {line}");
    }
}

fn debug_event(event: &UiEvent) {
    if !matches!(event, UiEvent::AudioLevel(_) | UiEvent::Performance { .. }) {
        debug_line(&format!("{event:?}"));
    }
}

fn debug_feed_wav(path: &str, audio_tx: SyncSender<Vec<f32>>, stop: Arc<AtomicBool>) {
    let Ok(wav) = std::fs::read(path) else { debug_line("debug wav: could not read"); return };
    let Some(at) = wav.windows(4).position(|w| w == b"data").map(|p| p + 8) else { return };
    let mut samples: Vec<f32> = wav[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    samples.extend(std::iter::repeat_n(0.0, 16_000 * 20));
    let t0 = Instant::now();
    for (n, block) in samples.chunks(1600).enumerate() {
        if stop.load(Ordering::Relaxed) || audio_tx.try_send(block.to_vec()).is_err() {
            debug_line(&format!("debug wav: stopped at block {n}"));
            return;
        }
        if let Some(wait) = Duration::from_millis(100 * (n as u64 + 1)).checked_sub(t0.elapsed()) {
            thread::sleep(wait);
        }
    }
    debug_line("debug wav: finished");
}

/// [Claude] 1.0.9: the HWND of Salin's window (0 when it can't be read).
fn main_window(frame: &eframe::Frame) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
        _ => 0,
    }
}

/// [Claude] 1.0.11: a heading over a group of sections on the Live page.
fn group_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).size(15.0).strong());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::accent().gamma_multiply(0.5));
    ui.add_space(6.0);
}

fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn format_bytes(value: u64) -> String {
    if value >= 1_000_000_000 {
        format!("{:.2} GB", value as f64 / 1_000_000_000.0)
    } else {
        format!("{:.0} MB", value as f64 / 1_000_000.0)
    }
}

fn elapsed_label(value: Duration) -> String {
    let seconds = value.as_secs();
    format!("{:02}:{:02}:{:02}", seconds / 3600, (seconds % 3600) / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [Claude] 1.0.3: the whole window off screen. [Claude] 1.0.11: each
    /// of the three pages, every part under Media, with developer mode off
    /// and on and the overlay on and off, at a desktop, a maximized and the
    /// smallest window. Nothing panics and nothing is wider than the window.
    /// [Claude] 1.0.12: in the Wide and the Narrow layout.
    #[test]
    fn every_page_draws_headless() {
        let dir = std::env::temp_dir().join(format!("salin-app-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        let mut app = SalinApp::new(dir.clone());
        // [Claude] 1.0.13: these are the full app's pages.
        app.full_app = true;
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut time = 0.0;
        let mut pages: Vec<(MainTab, MediaView)> = vec![(MainTab::Live, MediaView::People), (MainTab::Guide, MediaView::People), (MainTab::Console, MediaView::People)];
        pages.extend(MediaView::ALL.iter().map(|(v, _, _)| (MainTab::Media, *v)));
        for (developer, layout) in [(false, tabs::PageLayout::Wide), (true, tabs::PageLayout::Wide), (false, tabs::PageLayout::Narrow), (true, tabs::PageLayout::Narrow)] {
            app.developer_mode = developer;
            app.layout = layout;
            if let Ok(mut overlay) = app.overlay.lock() {
                overlay.settings.enabled = !developer;
            }
            for (tab, view) in &pages {
                app.tab = *tab;
                app.media_view = *view;
                for size in [Vec2::new(1280.0, 800.0), Vec2::new(1920.0, 1080.0), Vec2::new(760.0, 480.0)] {
                    for frame in 0..3 {
                        time += 0.05;
                        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(time), ..Default::default() };
                        let _ = ctx.run(input, |ctx| {
                            app.show_top_bar(ctx);
                            app.show_bottom_bar(ctx);
                            app.show_main(ctx);
                        });
                        // used_rect is the frame before's, so look after the first.
                        let used = ctx.used_rect();
                        if frame > 0 && used.right().is_finite() {
                            assert!(used.right() <= size.x + 1.0, "{tab:?}/{view:?} at {size:?} reaches {}", used.right());
                        }
                    }
                }
            }
        }
        // [Claude] 1.0.19: each engine's own set of settings, the overlay off
        // with only the spoken line, and the switches that reveal more.
        app.tab = MainTab::Live;
        app.music_switch = MusicSwitch::On;
        app.speech.enabled = true;
        for engine in [EngineChoice::Whisper, EngineChoice::Gemini, EngineChoice::Race] {
            app.engine = engine;
            assert_eq!(app.uses_whisper(), engine != EngineChoice::Gemini);
            assert_eq!(app.uses_gemini(), engine != EngineChoice::Whisper);
            assert_eq!(app.offers_gemini_key(), engine != EngineChoice::Whisper, "no Gemini key row with Whisper picked");
            for (enabled, live_only) in [(true, false), (false, true), (false, false)] {
                if let Ok(mut overlay) = app.overlay.lock() {
                    overlay.settings.enabled = enabled;
                    overlay.settings.live_only = live_only;
                }
                for _ in 0..2 {
                    time += 0.05;
                    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 800.0))), time: Some(time), ..Default::default() };
                    let _ = ctx.run(input, |ctx| {
                        app.show_main(ctx);
                    });
                }
            }
        }
        // The running engine follows a language picked while it runs.
        app.mode = TranslationMode::Manual;
        app.manual_language = "ja".to_owned();
        app.sync_language_choice();
        assert_eq!(*app.language_choice.lock().unwrap(), (TranslationMode::Manual, "ja".to_owned()));
        app.engine = EngineChoice::Whisper;
        assert!(app.heard_text().contains("picked by you"));

        // Race is only offered in developer mode; a saved Race outside it runs Automatic.
        app.developer_mode = false;
        app.engine = EngineChoice::Race;
        assert_ne!(app.active_engine(), EngineChoice::Race);
        app.developer_mode = true;
        assert_eq!(app.active_engine(), EngineChoice::Race);
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// [Claude] 1.0.13: Simple mode (the default for a new settings file),
    /// with the overlay on and off, in both layouts, and every step of the
    /// Install model and Set up Gemini popups. Nothing panics and nothing is
    /// wider than the window. [Claude] 1.0.15: Simple mode runs the engine
    /// picked (Automatic, Whisper or Gemini), never the race.
    #[test]
    fn simple_mode_and_popups_draw_headless() {
        let dir = std::env::temp_dir().join(format!("salin-simple-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models")).unwrap();
        let mut app = SalinApp::new(dir.clone());
        assert!(!app.full_app, "a new install opens in Simple mode");
        app.engine = EngineChoice::Gemini;
        assert_eq!(app.active_engine(), EngineChoice::Gemini, "Simple mode runs the engine picked");
        assert!(app.can_start(), "Gemini starts without the Whisper model");
        app.developer_mode = true;
        app.engine = EngineChoice::Race;
        assert_ne!(app.active_engine(), EngineChoice::Race, "no race in Simple mode");
        app.developer_mode = false;
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut time = 0.0;
        let mut draw = |app: &mut SalinApp, size: Vec2| {
            for frame in 0..3 {
                time += 0.05;
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), time: Some(time), ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    app.show_top_bar(ctx);
                    if app.full_app {
                        app.show_bottom_bar(ctx);
                        app.show_main(ctx);
                    } else {
                        app.show_simple(ctx);
                    }
                    app.popups(ctx);
                });
                let used = ctx.used_rect();
                if frame > 0 && used.right().is_finite() {
                    assert!(used.right() <= size.x + 1.0, "simple mode at {size:?} reaches {}", used.right());
                }
            }
        };
        let sizes = [Vec2::new(1280.0, 800.0), Vec2::new(760.0, 480.0)];
        for engine in [EngineChoice::Auto, EngineChoice::Whisper, EngineChoice::Gemini, EngineChoice::Race] {
            app.engine = engine;
            for layout in [tabs::PageLayout::Wide, tabs::PageLayout::Narrow] {
                app.layout = layout;
                for overlay_on in [false, true] {
                    if let Ok(mut overlay) = app.overlay.lock() {
                        overlay.settings.enabled = overlay_on;
                    }
                    for size in sizes {
                        draw(&mut app, size);
                    }
                }
            }
            assert_eq!(app.engine, engine, "drawing Simple mode leaves the engine as it was");
        }
        // [Claude] 1.0.14: Show only the line being spoken, with a line and without.
        if let Ok(mut overlay) = app.overlay.lock() {
            overlay.settings.enabled = false;
            overlay.settings.live_only = true;
        }
        for partial in ["", "The line being spoken right now"] {
            app.partial = partial.to_owned();
            for size in sizes {
                draw(&mut app, size);
            }
        }
        app.partial.clear();
        for step in [simple::ModelStep::Ask, simple::ModelStep::Folder] {
            let mut setup = simple::ModelSetup::new(&app.model_dir);
            setup.step = step;
            setup.problem = Some("A problem shown under the folder.".to_owned());
            app.model_setup = Some(setup);
            for size in sizes {
                draw(&mut app, size);
            }
            assert!(app.model_setup.is_some(), "the popup stays open until a button is pressed");
        }
        app.model_setup = None;
        app.full_app = true;
        for step in 0..4 {
            for result in [None, Some(Ok("The key works.".to_owned())), Some(Err("Google says this key is not valid.".to_owned()))] {
                let mut setup = gemini_setup::GeminiSetup::new(true);
                setup.step = step;
                setup.key = if step >= 2 { "AIzaSyD-abcdefghijklmnopqrstuvwxyz_0123".to_owned() } else { String::new() };
                setup.result = result;
                app.gemini_setup = Some(setup);
                for size in sizes {
                    draw(&mut app, size);
                }
            }
        }
        // Settings remember the mode and a picked models folder.
        app.model_dir = dir.join("elsewhere");
        let saved = app.current_settings();
        assert!(saved.full_app);
        assert_eq!(saved.model_folder, Some(dir.join("elsewhere")));
        app.model_dir = app.default_model_dir.clone();
        assert_eq!(app.current_settings().model_folder, None, "the suggested folder is not written out");
        drop(app);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
