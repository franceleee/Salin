//! [Claude] 1.0.17 (Franz): the Gemini engine's translated voice.
//!
//! Gemini Live Translate sends back spoken English (16-bit PCM, 24 kHz,
//! mono) along with the text. This plays it on the output picked in Live >
//! Voice, at the volume picked there. Salin's capture leaves Salin's own
//! sound out while the voice is on (audio.rs), so the voice is never heard
//! and translated again. Whisper has no voice.
//!
//! [Claude] 1.0.18 (Franz: "getting cut off is infinitely more annoying than a
//! delay"): every sentence is played to the end. The voice may fall behind
//! during long nonstop talk and catches up in the pauses. Only past
//! MAX_BACKLOG (10 minutes, about 60 MB) is the oldest part dropped, with a
//! warning.

use crate::console::Part;
use crate::events::UiEvent;
use anyhow::{Context, Result, bail};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

/// Gemini's output rate.
pub const RATE: usize = 24_000;
/// A safety limit only: speech waiting longer than this is dropped (oldest
/// first, with a warning). [Claude] 1.0.18: was 4 s, which cut sentences off.
pub const MAX_BACKLOG: Duration = Duration::from_secs(10 * 60);

/// Google's preset voices offered in Live > Voice. Gemini has many more; these
/// are the Live API's long-standing ones. "" (the first choice) lets Gemini
/// copy each speaker's own voice.
pub const VOICES: &[(&str, &str)] = &[
    ("", "Like the speaker (Gemini copies each voice)"),
    ("Kore", "Kore (female, firm)"),
    ("Aoede", "Aoede (female, light)"),
    ("Leda", "Leda (female, youthful)"),
    ("Zephyr", "Zephyr (female, bright)"),
    ("Puck", "Puck (male, upbeat)"),
    ("Charon", "Charon (male, informative)"),
    ("Fenrir", "Fenrir (male, excitable)"),
    ("Orus", "Orus (male, firm)"),
];

/// What Live > Voice remembers (saved in settings.json).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SpeechSettings {
    /// Speak the translation (Gemini engine only).
    pub enabled: bool,
    /// A preset voice name, or "" for the speaker's own voice.
    pub voice: String,
    /// The output device's Windows id; None: the Windows default output.
    pub device: Option<String>,
    /// 0..=MAX_VOLUME. [Claude] 1.0.24 (Franz): above 1 the voice is boosted
    /// (with a limiter, see `limit`).
    pub volume: f32,
    /// [Claude] 1.0.24 (Franz): lower the other programs while the voice speaks (duck.rs).
    pub dip: bool,
    /// How low they go, duck::MIN_LEVEL..=1.
    pub dip_level: f32,
}

impl Default for SpeechSettings {
    fn default() -> Self {
        Self { enabled: false, voice: String::new(), device: None, volume: 1.0, dip: true, dip_level: crate::duck::DEFAULT_LEVEL }
    }
}

/// Shared with the player while a session runs: the volume and the switch
/// apply at once.
#[derive(Clone)]
pub struct Live {
    /// The Voice switch.
    pub on: Arc<AtomicBool>,
    /// [Claude] 1.0.18: how often Gemini stopped its own speech this session.
    pub interruptions: Arc<AtomicU32>,
    /// Cleared when the capture could not leave Salin's sound out (audio.rs).
    pub allowed: Arc<AtomicBool>,
    volume: Arc<AtomicU32>,
    /// [Claude] 1.0.24: how low the other programs go while the voice speaks (1: not lowered).
    dip_level: Arc<AtomicU32>,
    /// The level they are at now (read by the capture, audio.rs).
    pub dip_gain: Arc<AtomicU32>,
}

/// [Claude] 1.0.24 (Franz: at 100 % in a quiet room the voice was still too
/// quiet): the voice can be boosted to 200 %.
pub const MAX_VOLUME: f32 = 2.0;

/// Peaks above the knee are rounded off instead of clipped, so a boosted
/// voice stays clean. Below the knee the sound is unchanged; the output never
/// passes 1.
pub fn limit(sample: f32) -> f32 {
    const KNEE: f32 = 0.8;
    let size = sample.abs();
    if size <= KNEE {
        return sample;
    }
    sample.signum() * (KNEE + (1.0 - KNEE) * ((size - KNEE) / (1.0 - KNEE)).tanh())
}

impl Live {
    pub fn new(on: bool, volume: f32) -> Self {
        Self {
            on: Arc::new(AtomicBool::new(on)),
            interruptions: Arc::new(AtomicU32::new(0)),
            allowed: Arc::new(AtomicBool::new(true)),
            volume: Arc::new(AtomicU32::new(volume.clamp(0.0, MAX_VOLUME).to_bits())),
            dip_level: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            dip_gain: Arc::new(AtomicU32::new(1.0f32.to_bits())),
        }
    }
    /// `dip`: how low the other programs go while the voice speaks (1: not lowered).
    pub fn set(&self, on: bool, volume: f32, dip: f32) {
        self.on.store(on, Ordering::Relaxed);
        self.volume.store(volume.clamp(0.0, MAX_VOLUME).to_bits(), Ordering::Relaxed);
        self.dip_level.store(dip.clamp(crate::duck::MIN_LEVEL, 1.0).to_bits(), Ordering::Relaxed);
    }
    pub fn dip_level(&self) -> f32 {
        f32::from_bits(self.dip_level.load(Ordering::Relaxed))
    }
    /// Heard now: switched on and allowed.
    pub fn audible(&self) -> bool {
        self.on.load(Ordering::Relaxed) && self.allowed.load(Ordering::Relaxed)
    }
    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }
}

/// Gemini's base64 16-bit little-endian PCM to samples. None: not readable.
pub fn decode_pcm16(data: &str) -> Option<Vec<f32>> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data.trim()).ok()?;
    Some(bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect())
}

/// The rate in a mimeType like "audio/pcm;rate=24000" (RATE when it says none).
pub fn rate_of(mime: &str) -> usize {
    mime.split(';').find_map(|part| part.trim().strip_prefix("rate=")).and_then(|r| r.trim().parse().ok()).filter(|r: &usize| *r > 0).unwrap_or(RATE)
}

/// Simple linear resampling to RATE (Gemini already sends 24 kHz; this is
/// only for a different rate in the mimeType).
pub fn to_rate(samples: Vec<f32>, from: usize) -> Vec<f32> {
    if from == RATE || samples.is_empty() {
        return samples;
    }
    let out_len = ((samples.len() as u64 * RATE as u64) / from as u64).max(1) as usize;
    (0..out_len)
        .map(|i| {
            let at = i as f64 * from as f64 / RATE as f64;
            let j = at.floor() as usize;
            let frac = (at - j as f64) as f32;
            let a = samples[j.min(samples.len() - 1)];
            let b = samples[(j + 1).min(samples.len() - 1)];
            a + (b - a) * frac
        })
        .collect()
}

/// Keeps at most `max` samples waiting, dropping the oldest. Returns how
/// many were dropped.
pub fn trim_backlog(queue: &mut VecDeque<f32>, max: usize) -> usize {
    let extra = queue.len().saturating_sub(max);
    queue.drain(..extra);
    extra
}

/// No voice for speech already in the language Gemini translates into:
/// Gemini repeats it (the transcript needs that), and Salin would talk over
/// the speaker. [Claude] 1.0.23 (Franz): the target can be any language, not
/// only English.
pub fn speak_language(code: Option<&str>, target: &str) -> bool {
    !code.is_some_and(|c| crate::gemini::same_language(c, target))
}

/// The PC's output devices: (Windows id, name). The default is not listed
/// (it is the None choice).
#[cfg(windows)]
pub fn output_devices() -> Result<Vec<(String, String)>> {
    use wasapi::{DeviceEnumerator, Direction};
    let _ = wasapi::initialize_mta();
    let collection = DeviceEnumerator::new().context("could not list the audio devices")?.get_device_collection(Direction::Render).context("could not list the outputs")?;
    let mut out = Vec::new();
    for i in 0..collection.get_nbr_devices().context("could not count the outputs")? {
        let device = collection.get_device_at_index(i).context("could not read an output")?;
        let id = device.get_id().context("could not read an output's id")?;
        let name = device.get_friendlyname().unwrap_or_else(|_| "Output".to_owned());
        out.push((id, name));
    }
    Ok(out)
}

#[cfg(not(windows))]
pub fn output_devices() -> Result<Vec<(String, String)>> {
    Ok(Vec::new())
}

/// Plays what arrives on `audio` (RATE samples) until it closes or `stop`
/// is set. A failure is reported as a warning: the subtitles go on.
pub fn spawn_player(device: Option<String>, live: Live, audio: Receiver<Vec<f32>>, stop: Arc<AtomicBool>, events: Sender<UiEvent>) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new().name("salin-voice".to_owned()).spawn(move || {
        match play(device, live, audio, stop, &events) {
            Ok(()) => crate::console::info(Part::Voice, "The voice player stopped"),
            Err(error) => {
                let message = format!("The translated voice stopped (the subtitles go on): {error:#}");
                crate::console::error(Part::Voice, message.clone());
                let _ = events.send(UiEvent::Warning(message));
            }
        }
    })
}

#[cfg(windows)]
fn play(device: Option<String>, live: Live, audio: Receiver<Vec<f32>>, stop: Arc<AtomicBool>, events: &Sender<UiEvent>) -> Result<()> {
    use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat, initialize_mta};
    if initialize_mta().is_err() {
        bail!("could not initialize Windows audio");
    }
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            wasapi::deinitialize();
        }
    }
    let _com = Com;
    let enumerator = DeviceEnumerator::new().context("could not list the audio devices")?;
    let output = match &device {
        Some(id) => match enumerator.get_device(id) {
            Ok(found) => found,
            Err(error) => {
                crate::console::warn(Part::Voice, format!("The output picked for the voice ({id}) is not connected ({error}), so the Windows default output is used."));
                let _ = events.send(UiEvent::Warning("The output picked for the voice is not connected, so the Windows default output is used.".to_owned()));
                enumerator.get_default_device(Direction::Render).context("could not find the default output")?
            }
        },
        None => enumerator.get_default_device(Direction::Render).context("could not find the default output")?,
    };
    crate::console::info(Part::Voice, format!("The voice plays on {}", output.get_friendlyname().unwrap_or_else(|_| "an output without a name".to_owned())));
    let mut client = output.get_iaudioclient().context("could not open the output")?;
    let format = WaveFormat::new(32, 32, SampleType::Float, RATE, 1, None);
    let (period, _) = client.get_device_period().context("could not read the output's period")?;
    client
        .initialize_client(&format, Direction::Render, StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: period.max(200_000) }, None)
        .context("could not open the output for 24 kHz sound")?;
    let event = client.set_get_eventhandle().context("could not create the output's event")?;
    let render = client.get_audiorenderclient().context("could not open the output stream")?;
    let mut queue = VecDeque::<f32>::new();
    let max = (MAX_BACKLOG.as_secs_f64() * RATE as f64) as usize;
    client.start_stream().context("could not start the output")?;
    let mut audio_open = true;
    let mut warned = false;
    // [Claude] 1.0.24: the other programs go down while the voice speaks.
    let mut dipper = crate::duck::Dipper::new(live.dip_gain.clone());
    let mut last_voice: Option<std::time::Instant> = None;
    let mut last_tick = std::time::Instant::now();
    while !stop.load(Ordering::Relaxed) && (audio_open || !queue.is_empty()) {
        loop {
            match audio.try_recv() {
                Ok(samples) => queue.extend(samples),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    audio_open = false;
                    break;
                }
            }
        }
        if trim_backlog(&mut queue, max) > 0 && !warned {
            warned = true;
            let message = format!("The translated voice fell {} minutes behind, so the oldest speech was skipped.", MAX_BACKLOG.as_secs() / 60);
            crate::console::warn(Part::Voice, message.clone());
            let _ = events.send(UiEvent::Warning(message));
        }
        let free = client.get_available_space_in_frames().context("could not read the output's free space")? as usize;
        if free > 0 {
            let on = live.audible();
            let volume = live.volume();
            if on && !queue.is_empty() {
                last_voice = Some(std::time::Instant::now());
            }
            let mut bytes = Vec::with_capacity(free * 4);
            for _ in 0..free {
                let sample = queue.pop_front().unwrap_or(0.0);
                let sample = if on { limit(sample * volume) } else { 0.0 };
                bytes.extend_from_slice(&sample.to_le_bytes());
            }
            render.write_to_device(&bytes, None).context("could not write to the output")?;
        }
        let now = std::time::Instant::now();
        let level = if live.audible() { live.dip_level() } else { 1.0 };
        dipper.tick(crate::duck::target(last_voice.map(|at| now - at), level), now - last_tick);
        last_tick = now;
        let _ = event.wait_for_event(100);
    }
    let _ = client.stop_stream();
    Ok(())
}

#[cfg(not(windows))]
fn play(_: Option<String>, _: Live, _: Receiver<Vec<f32>>, _: Arc<AtomicBool>, _: &Sender<UiEvent>) -> Result<()> {
    bail!("the voice needs Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_is_read_as_16_bit_little_endian() {
        use base64::Engine as _;
        let data = base64::engine::general_purpose::STANDARD.encode([0u8, 0, 0xFF, 0x7F, 0x00, 0x80]);
        let samples = decode_pcm16(&data).unwrap();
        assert_eq!(samples.len(), 3);
        assert_eq!(samples[0], 0.0);
        assert!((samples[1] - 1.0).abs() < 0.001);
        assert_eq!(samples[2], -1.0);
        assert!(decode_pcm16("not base64!").is_none());
    }

    #[test]
    fn the_rate_comes_from_the_mime_type() {
        assert_eq!(rate_of("audio/pcm;rate=24000"), 24_000);
        assert_eq!(rate_of("audio/pcm; rate=16000"), 16_000);
        assert_eq!(rate_of("audio/pcm"), RATE);
        assert_eq!(to_rate(vec![0.5; 160], 16_000).len(), 240);
        assert_eq!(to_rate(vec![0.5; 240], RATE).len(), 240);
    }

    #[test]
    fn old_speech_is_dropped_to_stay_live() {
        let mut queue: VecDeque<f32> = (0..10).map(|i| i as f32).collect();
        assert_eq!(trim_backlog(&mut queue, 4), 6);
        assert_eq!(queue.iter().copied().collect::<Vec<_>>(), vec![6.0, 7.0, 8.0, 9.0]);
        assert_eq!(trim_backlog(&mut queue, 4), 0);
    }

    /// [Claude] 1.0.18: the voice waits instead of cutting sentences off.
    #[test]
    fn a_long_delay_is_kept_not_cut() {
        assert!(MAX_BACKLOG >= Duration::from_secs(600));
        let max = (MAX_BACKLOG.as_secs_f64() * RATE as f64) as usize;
        let mut queue: VecDeque<f32> = std::iter::repeat_n(0.1, RATE * 120).collect();
        assert_eq!(trim_backlog(&mut queue, max), 0, "two minutes behind: nothing is dropped");
        assert_eq!(queue.len(), RATE * 120);
    }

    #[test]
    fn english_speech_is_not_spoken_again() {
        assert!(!speak_language(Some("en"), "en"));
        assert!(!speak_language(Some("en-US"), "en"));
        assert!(speak_language(Some("fil"), "en"));
        assert!(speak_language(Some("ja-JP"), "en"));
        assert!(speak_language(None, "en"), "before Gemini names the language");
        // [Claude] 1.0.23: translating English into another language speaks
        // English speech, and leaves speech already in the target alone.
        assert!(speak_language(Some("en-US"), "es"));
        assert!(!speak_language(Some("es-MX"), "es"));
        assert!(!speak_language(Some("fil"), "tl"), "Filipino and Tagalog are one target");
    }

    #[test]
    fn live_switch_and_volume() {
        let live = Live::new(true, 3.0);
        assert_eq!(live.volume(), MAX_VOLUME, "volume is kept within 0..MAX_VOLUME");
        live.set(false, 0.25, 1.0);
        assert!(!live.audible());
        assert_eq!(live.volume(), 0.25);
        live.set(true, 0.25, 0.0);
        assert_eq!(live.dip_level(), crate::duck::MIN_LEVEL, "never below the lowest level");
        assert!(live.audible());
        live.allowed.store(false, Ordering::Relaxed);
        assert!(!live.audible(), "muted when Salin's sound could not be left out");
        live.set(true, 0.25, 1.0);
        assert!(!live.audible(), "the switch does not undo that");
    }

    #[test]
    fn a_boosted_voice_is_limited_not_clipped() {
        assert_eq!(limit(0.5), 0.5, "quiet sound is untouched");
        assert_eq!(limit(-0.8), -0.8);
        let a = limit(1.2);
        let b = limit(1.6);
        assert!(a > 0.8 && a < 1.0 && b > a && b < 1.0, "{a} {b}");
        assert_eq!(limit(-1.6), -b, "both sides alike");
        assert!(limit(10.0) <= 1.0);
    }

    #[test]
    fn older_settings_have_the_voice_off() {
        let s: SpeechSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(s, SpeechSettings::default());
        assert!(!s.enabled);
        assert_eq!(VOICES[0].0, "", "the first choice is the speaker's own voice");
    }
}
