use crate::events::{EngineChoice, MusicSwitch, TranslationMode};
use crate::overlay::OverlaySettings;
use crate::voiceid::MatchSettings;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SETTINGS_FILE: &str = "settings.json";

/// Everything Salin remembers between launches. Missing fields (an older or
/// hand-edited file) fall back to their defaults.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: TranslationMode,
    pub manual_language: String,
    pub panel_right: bool,
    pub overlay: OverlaySettings,
    /// Overlay window position and size in screen points, once it was moved
    /// or resized.
    pub overlay_position: Option<[f32; 2]>,
    pub overlay_size: Option<[f32; 2]>,
    /// [Claude] 1.0.0: VoiceID matching and label settings.
    pub voiceid: MatchSettings,
    /// [Claude] 1.0.5: the Whisper model (Medium when missing, as before).
    pub whisper_model: crate::model::WhisperModel,
    /// [Claude] 1.0.2: the main window's size in points (while not
    /// maximized) and whether it was maximized. Salin never resizes its window
    /// itself; it opens the way it was left.
    pub window_size: Option<[f32; 2]>,
    pub window_maximized: bool,
    /// [Claude] 1.0.11: the tab in front (Live, Media or Guide) and the part
    /// shown under the Media player. A 1.0.3–1.0.10 "dock" layout in the file
    /// is ignored (and dropped on the next save); a value that can't be read
    /// gives the default instead of failing the whole file.
    #[serde(deserialize_with = "lenient")]
    pub tab: crate::tabs::MainTab,
    #[serde(deserialize_with = "lenient")]
    pub media_view: crate::voiceid_page::MediaView,
    /// [Claude] 1.0.6: Music mode (Off when missing, as before).
    pub music: MusicSwitch,
    /// [Claude] 1.0.9: minimizing takes Salin off the taskbar into the
    /// tray (on when missing).
    pub minimize_to_tray: bool,
    /// [Claude] gemini-test: Whisper (when missing), Gemini or both.
    /// [Claude] 1.0.11: Automatic is the default for new settings; Race only
    /// in developer mode.
    #[serde(deserialize_with = "lenient")]
    pub engine: EngineChoice,
    /// [Claude] 1.0.11 (Franz): shows the Whisper vs Gemini race (off when missing).
    pub developer_mode: bool,
    /// [Claude] 1.0.12 (Franz): Wide (panels side by side, the default) or
    /// Narrow (one column), and where the Live and Media dividers are (the
    /// left panel's share of the width).
    #[serde(deserialize_with = "lenient")]
    pub layout: crate::tabs::PageLayout,
    pub live_split: f32,
    pub media_split: f32,
    /// [Claude] 1.0.13 (Franz): Salin opens in Simple mode until "Open the
    /// full app" is pressed; from then on it opens the full app (off when
    /// missing, so an older settings file opens Simple mode once).
    pub full_app: bool,
    /// [Claude] 1.0.13 (Franz): the folder the person picked for the speech
    /// models (all of Salin's models go there). None: <Salin's folder>\models.
    pub model_folder: Option<PathBuf>,
    /// [Claude] 1.0.17 (Franz): Live > Voice, the Gemini engine's spoken
    /// translation (off when missing).
    pub speech: crate::speech::SpeechSettings,
    /// [Claude] 1.0.23 (Franz): the language Gemini translates into
    /// (BCP-47, "en" when missing, as before).
    pub gemini_target: String,
}

/// [Claude] 1.0.11: a value this Salin can't read gives its default.
fn lenient<'de, D: serde::Deserializer<'de>, T: Default + serde::de::DeserializeOwned>(d: D) -> Result<T, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: TranslationMode::AutoNonEnglish,
            manual_language: "ms".to_owned(),
            panel_right: false,
            overlay: OverlaySettings::default(),
            overlay_position: None,
            overlay_size: None,
            voiceid: MatchSettings::default(),
            whisper_model: crate::model::WhisperModel::default(),
            window_size: None,
            window_maximized: false,
            tab: crate::tabs::MainTab::Live,
            media_view: crate::voiceid_page::MediaView::People,
            music: MusicSwitch::Off,
            minimize_to_tray: true,
            engine: EngineChoice::Auto,
            developer_mode: false,
            layout: crate::tabs::PageLayout::Wide,
            live_split: crate::tabs::LIVE_SPLIT,
            media_split: crate::tabs::MEDIA_SPLIT,
            full_app: false,
            model_folder: None,
            speech: crate::speech::SpeechSettings::default(),
            gemini_target: "en".to_owned(),
        }
    }
}

pub fn settings_path(app_dir: &Path) -> PathBuf {
    app_dir.join(SETTINGS_FILE)
}

pub enum Loaded {
    Missing,
    Ok(Settings),
    /// The file could not be read or parsed. It was copied aside so the next
    /// save does not destroy it.
    Damaged { error: String, kept_as: Option<PathBuf> },
}

pub fn load(path: &Path) -> Loaded {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Loaded::Missing,
        Err(error) => return damaged(path, format!("could not read {}: {error}", path.display())),
    };
    match serde_json::from_str::<Settings>(&text) {
        Ok(settings) => Loaded::Ok(settings),
        Err(error) => damaged(path, format!("{} is not valid settings JSON: {error}", path.display())),
    }
}

fn damaged(path: &Path, error: String) -> Loaded {
    let backup = path.with_extension("damaged.json");
    let kept_as = fs::copy(path, &backup).ok().map(|_| backup);
    Loaded::Damaged { error, kept_as }
}

/// Writes to a temporary file first, then replaces settings.json, so a crash
/// during the write never leaves a half-written file.
pub fn save(path: &Path, settings: &Settings) -> Result<()> {
    let json = serde_json::to_string_pretty(settings).context("could not encode the settings")?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, json).with_context(|| format!("could not write {}", temporary.display()))?;
    fs::rename(&temporary, path).with_context(|| format!("could not replace {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("salin-settings-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_keeps_every_setting() {
        let dir = temp_dir("round");
        let path = settings_path(&dir);
        let mut settings = Settings::default();
        settings.mode = TranslationMode::Manual;
        settings.manual_language = "ja".to_owned();
        settings.panel_right = true;
        settings.overlay.text_size = 44.0;
        settings.overlay.locked = true;
        settings.overlay_position = Some([120.0, 840.0]);
        settings.overlay_size = Some([900.0, 150.0]);
        settings.minimize_to_tray = false;
        settings.layout = crate::tabs::PageLayout::Narrow;
        settings.live_split = 0.6;
        settings.media_split = 0.5;
        settings.overlay.hide_controls = false;
        settings.full_app = true;
        settings.overlay.fixed_size = true;
        settings.model_folder = Some(PathBuf::from("D:/Speech models"));
        settings.speech = crate::speech::SpeechSettings { enabled: true, voice: "Kore".to_owned(), device: Some("{0.0.0.00000000}.{test}".to_owned()), volume: 0.5, dip: false, dip_level: 0.5 };
        settings.gemini_target = "es".to_owned();
        save(&path, &settings).unwrap();
        match load(&path) {
            Loaded::Ok(loaded) => assert_eq!(loaded, settings),
            _ => panic!("settings did not load"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let dir = temp_dir("partial");
        let path = settings_path(&dir);
        fs::write(&path, r#"{ "panel_right": true, "overlay": { "text_size": 40.0 } }"#).unwrap();
        match load(&path) {
            Loaded::Ok(loaded) => {
                assert!(loaded.panel_right);
                assert_eq!(loaded.overlay.text_size, 40.0);
                assert_eq!(loaded.overlay.max_lines, OverlaySettings::default().max_lines);
                assert_eq!(loaded.mode, TranslationMode::AutoNonEnglish);
                // [Claude] 1.0.9: older files: minimizing goes to the tray.
                assert!(loaded.minimize_to_tray);
                // [Claude] 1.0.11: older files keep developer mode off.
                assert!(!loaded.developer_mode);
                // [Claude] 1.0.12: older files open in the Wide layout with
                // the dividers at their defaults and the overlay's controls
                // hidden until hovered.
                assert_eq!(loaded.layout, crate::tabs::PageLayout::Wide);
                assert_eq!(loaded.live_split, crate::tabs::LIVE_SPLIT);
                assert_eq!(loaded.media_split, crate::tabs::MEDIA_SPLIT);
                assert!(loaded.overlay.hide_controls);
                // [Claude] 1.0.13: older files open Simple mode, with the
                // models in Salin's own folder.
                assert!(!loaded.full_app);
                assert_eq!(loaded.model_folder, None);
                // [Claude] 1.0.17: older files have the voice off.
                assert_eq!(loaded.speech, crate::speech::SpeechSettings::default());
                // [Claude] 1.0.23: older files translate into English.
                assert_eq!(loaded.gemini_target, "en");
            }
            _ => panic!("partial settings did not load"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// [Claude] 1.0.11: a 1.0.10 file with the old dock layout and the Race
    /// engine loads; the layout is ignored and the tab starts on Live.
    #[test]
    fn file_from_1_0_10_loads() {
        let dir = temp_dir("old");
        let path = settings_path(&dir);
        fs::write(&path, r#"{ "dock": {"panels":[["Media"],["People"],["Translate"]],"active":[0,0,0],"split":0.5}, "engine": "race", "tab": "nonsense", "minimize_to_tray": false }"#).unwrap();
        match load(&path) {
            Loaded::Ok(loaded) => {
                assert_eq!(loaded.engine, EngineChoice::Race);
                assert_eq!(loaded.tab, crate::tabs::MainTab::Live);
                assert!(!loaded.minimize_to_tray);
                assert!(!loaded.developer_mode);
            }
            _ => panic!("a 1.0.10 settings file did not load"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_file_is_kept_aside() {
        let dir = temp_dir("damaged");
        let path = settings_path(&dir);
        fs::write(&path, "{ not json").unwrap();
        match load(&path) {
            Loaded::Damaged { kept_as: Some(backup), .. } => {
                assert_eq!(fs::read_to_string(backup).unwrap(), "{ not json");
            }
            _ => panic!("damaged settings were not reported"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_is_not_an_error() {
        let dir = temp_dir("missing");
        assert!(matches!(load(&settings_path(&dir)), Loaded::Missing));
        let _ = fs::remove_dir_all(&dir);
    }
}
