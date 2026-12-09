use crate::voiceid::SpeakerLabel;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TranslationMode {
    AutoNonEnglish,
    AlwaysEnglish,
    Manual,
}

/// [Claude] gemini-test: which engine translates: Whisper on this PC,
/// Gemini Live Translate in the cloud, or both side by side (to compare).
/// [Claude] 1.0.11: Automatic picks one from the race results (see `automatic`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineChoice {
    #[default]
    Whisper,
    Gemini,
    Race,
    Auto,
}

/// [Claude] 1.0.11: what Automatic runs, from the race on Franz's desktop
/// (2026-12-05, two runs, the same three-word phrases matched in both
/// engines): with an NVIDIA card Whisper showed the words 1.4–1.9 s sooner
/// (median; Gemini first on only 26 of 100 phrases), so a CUDA build uses
/// Whisper. Without one Whisper took about 20 s a line on the laptop's
/// processor and Gemini about 1 s, so Gemini is used when its API key is
/// set. Whisper is the fallback when there is no key; Gemini when the
/// Whisper model isn't installed but a key is.
pub fn automatic(cuda: bool, whisper_ready: bool, gemini_key: bool) -> EngineChoice {
    match (cuda, whisper_ready, gemini_key) {
        (true, true, _) => EngineChoice::Whisper,
        (_, _, true) => EngineChoice::Gemini,
        _ => EngineChoice::Whisper,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_follows_the_race_results() {
        assert_eq!(automatic(true, true, true), EngineChoice::Whisper, "NVIDIA card: Whisper was faster");
        assert_eq!(automatic(false, true, true), EngineChoice::Gemini, "processor only: Gemini was faster");
        assert_eq!(automatic(false, true, false), EngineChoice::Whisper, "no key: Whisper");
        assert_eq!(automatic(true, false, true), EngineChoice::Gemini, "no Whisper model yet: Gemini works now");
        assert_eq!(automatic(true, false, false), EngineChoice::Whisper);
    }
}

/// [Claude] 1.0.6: Music mode: lyrics of songs (On), off (speech only), or
/// on by itself while a song plays (Auto).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicSwitch {
    #[default]
    Off,
    On,
    Auto,
}

/// [Claude] 1.0.19 (Franz): what Whisper is doing right now, so a quiet
/// screen is never a mystery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    /// The PC is playing nothing.
    Quiet,
    /// Sound is playing and Salin is waiting for words.
    Listening,
    /// Sound has been playing for a while with no speech found in it.
    NoSpeech,
    Speech,
    /// Whisper is working on a line.
    Writing,
    /// The last line had no words Salin could make out.
    NoWords,
    /// Song lyrics: waiting for the next sung line.
    Song,
}

#[derive(Clone, Debug)]
pub struct TranscriptEntry {
    pub start: Duration,
    pub end: Duration,
    pub source_code: String,
    pub source_name: String,
    pub text: String,
    pub translated: bool,
    /// [Claude] 1.0.0: who said it (VoiceID), when a card matched.
    pub speaker: Option<SpeakerLabel>,
}

#[derive(Debug)]
pub enum UiEvent {
    Status(String),
    ModelProgress { downloaded: u64, total: Option<u64> },
    ModelReady,
    ModelError(String),
    EngineReady { backend: String },
    LanguageDetected {
        code: String,
        name: String,
        confidence: f32,
    },
    Transcript(TranscriptEntry),
    /// The phrase being spoken right now (not final). Empty clears it.
    Partial(String),
    /// Seconds of processing per second of audio, and audio waiting.
    Performance { speed_ratio: f32, backlog_seconds: f32 },
    AudioLevel(f32),
    /// [Claude] 1.0.0: something went wrong that does not stop translation
    /// (for example VoiceID names could not be added).
    Warning(String),
    VoiceModelProgress { downloaded: u64, total: Option<u64> },
    VoiceModelReady,
    VoiceModelError(String),
    Error(String),
    SessionStopped,
    /// [Claude] 1.0.6: Music mode is on or off; the song heard now and
    /// whether it came from the library.
    Music { active: bool, song: Option<String>, known: bool },
    Activity(Activity),
}
