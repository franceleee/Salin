//! [Claude] gemini-test: runs Whisper and Gemini side by side on the same
//! PC audio and measures how fast each one shows text.
//!
//! The audio is copied to both engines. Silero VAD (the same speech detector
//! Whisper's engine uses) marks when each stretch of speech starts and ends.
//! For every engine two delays are measured per stretch of speech:
//! - First words: speech starts → the engine's first text of a new line
//!   (a live line or a finished one).
//! - Caught up: speech ends → the engine's last text for it (text that
//!   arrives after the speech ended and before the next speech starts).
//!   0 when everything was already shown while the person was talking.

use crate::events::UiEvent;
use crate::vad::{self, SileroVad};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Racer {
    Whisper,
    Gemini,
}

impl Racer {
    pub const BOTH: [Racer; 2] = [Racer::Whisper, Racer::Gemini];
    pub fn name(self) -> &'static str {
        match self {
            Racer::Whisper => "Whisper",
            Racer::Gemini => "Gemini",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TextEvent {
    pub engine: Racer,
    pub at: Instant,
    pub starts_line: bool,
    pub finished: bool,
    pub text: String,
}

#[derive(Debug)]
pub struct RaceLog {
    pub t0: Instant,
    /// Stretches of speech: start, end.
    pub speech: Vec<(Instant, Instant)>,
    pub texts: Vec<TextEvent>,
    /// Per engine: a line is open (live text shown, not finished yet).
    open: [bool; 2],
    /// The speech detector could not be used: no timing.
    pub vad_problem: Option<String>,
}

pub type SharedRace = Arc<Mutex<RaceLog>>;

impl RaceLog {
    pub fn new(t0: Instant) -> Self {
        Self { t0, speech: Vec::new(), texts: Vec::new(), open: [false; 2], vad_problem: None }
    }

    pub fn text(&mut self, engine: Racer, at: Instant, text: &str, finished: bool) {
        let slot = engine as usize;
        if text.trim().is_empty() {
            if !finished { self.open[slot] = false; }
            return;
        }
        let starts_line = !self.open[slot];
        self.open[slot] = !finished;
        self.texts.push(TextEvent { engine, at, starts_line, finished, text: text.to_owned() });
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub median: f32,
    pub p90: f32,
}

fn stats(mut values: Vec<f32>) -> Option<Stats> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let at = |q: f32| values[((values.len() - 1) as f32 * q).round() as usize];
    Some(Stats { count: values.len(), median: at(0.5), p90: at(0.9) })
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EngineSummary {
    pub first_words: Option<Stats>,
    pub caught_up: Option<Stats>,
    pub lines: usize,
}

pub fn summary(log: &RaceLog, engine: Racer) -> EngineSummary {
    let mine: Vec<&TextEvent> = log.texts.iter().filter(|t| t.engine == engine).collect();
    let mut first = Vec::new();
    let mut caught = Vec::new();
    for (k, (start, end)) in log.speech.iter().enumerate() {
        if let Some(t) = mine.iter().find(|t| t.starts_line && t.at > *start && t.at <= *start + Duration::from_secs(15)) {
            first.push(t.at.duration_since(*start).as_secs_f32());
        }
        let window_end = log.speech.get(k + 1).map(|next| next.0).unwrap_or(*end + Duration::from_secs(10)).min(*end + Duration::from_secs(10));
        if let Some(last) = mine.iter().filter(|t| t.at > *end && t.at <= window_end).last() {
            caught.push(last.at.duration_since(*end).as_secs_f32());
        } else if mine.iter().any(|t| t.at > *start && t.at <= *end) {
            caught.push(0.0);
        }
    }
    EngineSummary { first_words: stats(first), caught_up: stats(caught), lines: mine.iter().filter(|t| t.finished).count() }
}

/// Everything recorded, one row per event, seconds from the start.
pub fn csv(log: &RaceLog) -> String {
    let at = |i: Instant| i.saturating_duration_since(log.t0).as_secs_f64();
    let mut rows: Vec<(f64, String)> = Vec::new();
    for (start, end) in &log.speech {
        rows.push((at(*start), format!("{:.3},speech,start,", at(*start))));
        rows.push((at(*end), format!("{:.3},speech,end,", at(*end))));
    }
    for t in &log.texts {
        let kind = if t.finished { "line" } else if t.starts_line { "first live" } else { "live" };
        rows.push((at(t.at), format!("{:.3},{},{},\"{}\"", at(t.at), t.engine.name(), kind, t.text.replace('"', "\"\""))));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = String::from("seconds,source,event,text\r\n");
    for (_, row) in rows {
        out.push_str(&row);
        out.push_str("\r\n");
    }
    for engine in Racer::BOTH {
        let s = summary(log, engine);
        let f = |s: Option<Stats>| s.map(|s| format!("median {:.2} s / 90% {:.2} s / {} stretches", s.median, s.p90, s.count)).unwrap_or_else(|| "no data".to_owned());
        out.push_str(&format!(",summary,{},\"first words {}; caught up {}; {} lines\"\r\n", engine.name(), f(s.first_words), f(s.caught_up), s.lines));
    }
    out
}

/// Copies the captured audio to both engines and marks speech.
pub fn spawn_fanout(audio_rx: Receiver<Vec<f32>>, outputs: Vec<SyncSender<Vec<f32>>>, vad_path: PathBuf, log: SharedRace, events: Sender<UiEvent>) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name("salin-race-audio".to_owned()).spawn(move || {
        let mut detector = match SileroVad::load(&vad_path) {
            Ok(vad) => Some(vad),
            Err(error) => {
                let message = format!("The race cannot time the engines (the speech detector could not be loaded): {error}");
                let _ = events.send(UiEvent::Warning(message.clone()));
                if let Ok(mut log) = log.lock() { log.vad_problem = Some(message); }
                None
            }
        };
        let mut pending: Vec<f32> = Vec::new();
        let mut in_speech = false;
        let mut started = Instant::now();
        let mut last_speech = Instant::now();
        let mut silent = 0_usize;
        let mut full_reported = false;
        while let Ok(block) = audio_rx.recv() {
            let arrived = Instant::now();
            for out in &outputs {
                match out.try_send(block.clone()) {
                    Ok(()) => {}
                    Err(TrySendError::Full(_)) => {
                        if !full_reported {
                            let _ = events.send(UiEvent::Warning("One engine stopped taking audio during the race; its times are not fair".to_owned()));
                            full_reported = true;
                        }
                    }
                    Err(TrySendError::Disconnected(_)) => {}
                }
            }
            let Some(vad) = detector.as_mut() else { continue };
            pending.extend_from_slice(&block);
            while pending.len() >= vad::CHUNK {
                let chunk: Vec<f32> = pending.drain(..vad::CHUNK).collect();
                let chunk_end = arrived.checked_sub(Duration::from_secs_f64(pending.len() as f64 / vad::SAMPLE_RATE as f64)).unwrap_or(arrived);
                let p = match vad.probability(&chunk) {
                    Ok(p) => p,
                    Err(error) => {
                        let _ = events.send(UiEvent::Warning(format!("The race stopped timing the engines: {error}")));
                        detector = None;
                        break;
                    }
                };
                if !in_speech {
                    if p > vad::START_THRESHOLD {
                        in_speech = true;
                        started = chunk_end.checked_sub(Duration::from_millis(32)).unwrap_or(chunk_end);
                        last_speech = chunk_end;
                        silent = 0;
                    }
                } else if p >= vad::KEEP_THRESHOLD {
                    last_speech = chunk_end;
                    silent = 0;
                } else {
                    silent += vad::CHUNK;
                    if silent >= vad::SAMPLE_RATE / 2 {
                        in_speech = false;
                        if let Ok(mut log) = log.lock() { log.speech.push((started, last_speech)); }
                    }
                }
            }
        }
        if in_speech {
            if let Ok(mut log) = log.lock() { log.speech.push((started, last_speech)); }
        }
    })
}

/// Both engines must be ready before capture starts, and both must stop
/// before the session ends.
#[derive(Default)]
pub struct Gate {
    ready: AtomicU8,
    stopped: AtomicU8,
    backends: Mutex<Vec<String>>,
    failed: AtomicBool,
}

/// Passes one engine's events on to the window, timing its text and marking
/// its lines with the engine's name.
pub fn spawn_relay(engine: Racer, rx: Receiver<UiEvent>, out: Sender<UiEvent>, log: SharedRace, gate: Arc<Gate>) -> std::io::Result<JoinHandle<()>> {
    std::thread::Builder::new().name(format!("salin-race-{}", engine.name().to_lowercase())).spawn(move || {
        for event in rx.iter() {
            let now = Instant::now();
            let forward = match event {
                UiEvent::Transcript(mut entry) => {
                    if let Ok(mut log) = log.lock() { log.text(engine, now, &entry.text, true); }
                    entry.text = format!("[{}] {}", engine.name(), entry.text);
                    Some(UiEvent::Transcript(entry))
                }
                UiEvent::Partial(text) => {
                    if let Ok(mut log) = log.lock() { log.text(engine, now, &text, false); }
                    // Only Gemini's live line is shown; two would fight over it.
                    (engine == Racer::Gemini).then(|| UiEvent::Partial(if text.is_empty() { text } else { format!("[Gemini] {text}") }))
                }
                UiEvent::EngineReady { backend } => {
                    if let Ok(mut list) = gate.backends.lock() { list.push(format!("{} {}", engine.name(), backend)); }
                    if gate.ready.fetch_add(1, Ordering::SeqCst) + 1 == 2 {
                        if let Ok(mut log) = log.lock() { *log = RaceLog::new(Instant::now()); }
                        let backend = gate.backends.lock().map(|l| l.join(" + ")).unwrap_or_default();
                        Some(UiEvent::EngineReady { backend })
                    } else {
                        Some(UiEvent::Status(format!("{} is ready; waiting for the other engine", engine.name())))
                    }
                }
                UiEvent::SessionStopped => (gate.stopped.fetch_add(1, Ordering::SeqCst) + 1 == 2).then_some(UiEvent::SessionStopped),
                UiEvent::Error(error) => {
                    gate.failed.store(true, Ordering::SeqCst);
                    Some(UiEvent::Error(format!("{}: {error}", engine.name())))
                }
                UiEvent::Status(text) => Some(UiEvent::Status(format!("{}: {text}", engine.name()))),
                UiEvent::Warning(text) => Some(UiEvent::Warning(format!("{}: {text}", engine.name()))),
                other => Some(other),
            };
            if let Some(event) = forward {
                if out.send(event).is_err() { break; }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_are_measured_per_stretch_of_speech() {
        let t0 = Instant::now();
        let s = |x: f32| t0 + Duration::from_secs_f32(x);
        let mut log = RaceLog::new(t0);
        log.speech = vec![(s(1.0), s(4.0)), (s(6.0), s(9.0))];
        // Whisper: finished lines only, 2 s after each stretch ends.
        log.text(Racer::Whisper, s(6.0), "one", true);
        log.text(Racer::Whisper, s(11.0), "two", true);
        // Gemini: live text during speech, done 0.5 s after.
        log.text(Racer::Gemini, s(2.0), "o", false);
        log.text(Racer::Gemini, s(4.5), "one", true);
        log.text(Racer::Gemini, s(7.0), "t", false);
        log.text(Racer::Gemini, s(9.5), "two", true);
        let w = summary(&log, Racer::Whisper);
        let g = summary(&log, Racer::Gemini);
        assert_eq!(w.lines, 2);
        assert!((w.first_words.unwrap().median - 5.0).abs() < 0.01, "{w:?}");
        assert!((w.caught_up.unwrap().median - 2.0).abs() < 0.01, "{w:?}");
        assert!((g.first_words.unwrap().median - 1.0).abs() < 0.01, "{g:?}");
        assert!((g.caught_up.unwrap().median - 0.5).abs() < 0.01, "{g:?}");
        let table = csv(&log);
        assert!(table.contains("Gemini,first live"));
        assert!(table.contains("summary,Whisper"));
    }

    #[test]
    fn a_live_line_counts_once() {
        let t0 = Instant::now();
        let mut log = RaceLog::new(t0);
        log.text(Racer::Gemini, t0, "a", false);
        log.text(Racer::Gemini, t0, "a b", false);
        log.text(Racer::Gemini, t0, "a b c", true);
        log.text(Racer::Gemini, t0, "d", false);
        let starts: Vec<bool> = log.texts.iter().map(|t| t.starts_line).collect();
        assert_eq!(starts, vec![true, false, false, true]);
    }
}
