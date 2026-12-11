//! [Claude] gemini-test: Gemini Live Translate as a second, cloud engine,
//! to compare its speed with Whisper. Throwaway test branch only.
//!
//! The PC audio (16 kHz mono, 100 ms blocks) is streamed as 16-bit PCM over
//! the Gemini Live API WebSocket to `gemini-4-live-translate`. The model
//! sends back translated speech and a text transcript of it
//! (outputTranscription), which becomes Salin's lines. Unlike Whisper, the
//! audio leaves this PC.
//!
//! [Claude] 1.0.17 (Franz): the translated speech is played when Live > Voice
//! is on (speech.rs); otherwise it is ignored, as before.
//!
//! [Claude] 1.0.13: the key is the one saved by the Gemini setup
//! (gemini_key.rs), else the GEMINI_API_KEY environment variable; it is
//! never written to settings, logs or messages.

use crate::console::{self, Part};
use crate::events::{TranscriptEntry, UiEvent};
use anyhow::{Result, anyhow, bail};
use base64::Engine as _;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

pub const MODEL: &str = "models/gemini-4-live-translate";
pub const KEY_VARIABLE: &str = "GEMINI_API_KEY";
const ENDPOINT: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
/// A line with no new words for this long is finished.
/// Gemini sends a piece about once a second, so this is a real pause.
const IDLE_FINISH: Duration = Duration::from_millis(2000);
/// A line longer than this is finished at its last sentence end.
const LONG_LINE: usize = 90;
/// Reconnects in a row that may fail before the engine gives up.
const MAX_RECONNECTS: u32 = 3;

/// The key from the environment (user or system variable), if set.
/// [Claude] 1.0.13: or the key saved by the Gemini setup (used first).
pub fn api_key() -> Option<String> {
    crate::gemini_key::key()
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// [Claude] 1.0.23 (Franz): Gemini can translate into any language. The
/// language list comes from Whisper, whose codes are BCP-47 except Javanese.
pub fn gemini_code(code: &str) -> String {
    match code {
        "jw" => "jv".to_owned(),
        other => other.to_owned(),
    }
}

/// Two language codes name the same language (the region is ignored, and
/// Filipino is Tagalog).
pub fn same_language(a: &str, b: &str) -> bool {
    let base = |code: &str| {
        let base = code.split(['-', '_']).next().unwrap_or(code).trim().to_ascii_lowercase();
        match base.as_str() {
            "fil" => "tl".to_owned(),
            "jw" => "jv".to_owned(),
            _ => base,
        }
    };
    !a.trim().is_empty() && base(a) == base(b)
}

/// Removes the key from a message before it is shown anywhere.
fn scrub(message: String, key: &str) -> String {
    if key.is_empty() { message } else { message.replace(key, "***") }
}

fn setup_message(target: &str, voice: &str, no_interruption: bool, handle: Option<&str>, resumption: bool) -> Value {
    let mut setup = json!({
        "model": MODEL,
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "translationConfig": { "targetLanguageCode": gemini_code(target), "echoTargetLanguage": true }
        },
        "inputAudioTranscription": {},
        "outputAudioTranscription": {}
    });
    // [Claude] 1.0.17: a preset voice; without one Gemini copies each speaker's voice.
    if !voice.is_empty() {
        setup["generationConfig"]["speechConfig"] = json!({ "voiceConfig": { "prebuiltVoiceConfig": { "voiceName": voice } } });
    }
    // [Claude] 1.0.18 (Franz): new speech must not stop the voice mid-sentence.
    if no_interruption {
        setup["realtimeInputConfig"] = json!({ "activityHandling": "NO_INTERRUPTION" });
    }
    if resumption {
        setup["sessionResumption"] = match handle {
            Some(handle) => json!({ "handle": handle }),
            None => json!({}),
        };
    }
    json!({ "setup": setup })
}

/// 16 kHz float samples to the base64 of little-endian 16-bit PCM.
pub fn pcm_base64(block: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(block.len() * 2);
    for sample in block {
        let value = (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// [Claude] 1.0.26: reads return at once ("nothing yet") instead of waiting
/// with a timeout. On Windows a read that times out can leave the connection
/// broken (and is reported as os error 997), which stopped translation after
/// a few minutes. Writes that can't go out yet stay queued in tungstenite and
/// go out on the next read or send.
fn set_nonblocking(socket: &Socket) {
    let result = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream.set_nonblocking(true),
        MaybeTlsStream::Rustls(stream) => stream.get_ref().set_nonblocking(true),
        _ => Ok(()),
    };
    if let Err(error) = result {
        console::warn(Part::Gemini, format!("Could not make the Gemini connection non-blocking: {error}"));
    }
}

fn is_timeout(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(e) if is_timeout_io(e))
}

/// "Nothing yet" from the non-blocking connection. Anything else (such as
/// os error 997 from Franz's log, 05:41:39) is a broken connection, which is
/// reconnected (see `may_reconnect_after_break`).
fn is_timeout_io(error: &std::io::Error) -> bool {
    matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut)
}

/// [Claude] 1.0.26: a connection that breaks unexpectedly is reconnected,
/// but not more than this many times a minute (then translation stops).
const MAX_BREAKS_PER_MINUTE: usize = 3;

/// Counts a break; true while it may still be reconnected.
fn may_reconnect_after_break(breaks: &mut std::collections::VecDeque<Instant>, now: Instant) -> bool {
    while breaks.front().is_some_and(|at| now.duration_since(*at) > Duration::from_secs(60)) {
        breaks.pop_front();
    }
    breaks.push_back(now);
    breaks.len() <= MAX_BREAKS_PER_MINUTE
}

/// Tests only: SALIN_GEMINI_DEBUG=1 prints each server message, audio left out.
fn debug_print(text: &str) {
    if cfg!(test) && std::env::var("SALIN_GEMINI_DEBUG").is_ok() {
        let mut value: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        if let Some(parts) = value.pointer_mut("/serverContent/modelTurn/parts").and_then(Value::as_array_mut) {
            for part in parts {
                if let Some(data) = part.pointer_mut("/inlineData/data") {
                    *data = Value::String("<audio>".to_owned());
                }
            }
        }
        println!("    << {}", value.to_string().chars().take(300).collect::<String>());
    }
}

/// What one server message means for the line being built.
#[derive(Debug, Default, PartialEq)]
pub struct Parsed {
    pub setup_complete: bool,
    /// New words of the translated transcript.
    pub output_text: Option<String>,
    /// The language heard (BCP-47), when the model says.
    pub language: Option<String>,
    /// The model finished a turn: the line is done.
    pub turn_done: bool,
    /// [Claude] 1.0.18: the model stopped its own output (new speech came in).
    pub interrupted: bool,
    pub go_away: bool,
    pub new_handle: Option<String>,
    pub error: Option<String>,
    /// [Claude] 1.0.17: pieces of the translated speech: (base64 PCM, mimeType).
    pub audio: Vec<(String, String)>,
}

pub fn parse(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        out.error = Some("Gemini sent a message Salin could not read".to_owned());
        return out;
    };
    if value.get("setupComplete").is_some() {
        out.setup_complete = true;
    }
    if let Some(content) = value.get("serverContent") {
        if let Some(t) = content.pointer("/outputTranscription/text").and_then(Value::as_str) {
            if !t.is_empty() {
                out.output_text = Some(t.to_owned());
            }
        }
        if let Some(code) = content.pointer("/inputTranscription/languageCode").and_then(Value::as_str) {
            if !code.is_empty() {
                out.language = Some(code.to_owned());
            }
        }
        if let Some(parts) = content.pointer("/modelTurn/parts").and_then(Value::as_array) {
            for part in parts {
                let Some(inline) = part.get("inlineData") else { continue };
                let mime = inline.get("mimeType").and_then(Value::as_str).unwrap_or("audio/pcm");
                if let Some(data) = inline.get("data").and_then(Value::as_str) {
                    if mime.starts_with("audio/") && !data.is_empty() {
                        out.audio.push((data.to_owned(), mime.to_owned()));
                    }
                }
            }
        }
        let flag = |name: &str| content.get(name).and_then(Value::as_bool).unwrap_or(false);
        out.interrupted = flag("interrupted");
        out.turn_done = flag("turnComplete") || flag("generationComplete") || out.interrupted;
    }
    if value.get("goAway").is_some() {
        out.go_away = true;
    }
    if let Some(update) = value.get("sessionResumptionUpdate") {
        let resumable = update.get("resumable").and_then(Value::as_bool).unwrap_or(false);
        if let Some(handle) = update.get("newHandle").and_then(Value::as_str) {
            if resumable && !handle.is_empty() {
                out.new_handle = Some(handle.to_owned());
            }
        }
    }
    if let Some(error) = value.get("error") {
        out.error = Some(format!("Gemini reported an error: {}", error.get("message").and_then(Value::as_str).unwrap_or("no details")));
    }
    out
}

/// Builds lines out of the transcript pieces.
#[derive(Default)]
pub struct LineBuilder {
    pub text: String,
    pub started: Option<Instant>,
    pub last_piece: Option<Instant>,
}

impl LineBuilder {
    /// Adds a piece. Handles both new-words-only pieces and pieces that
    /// repeat the whole line so far.
    pub fn add(&mut self, piece: &str, now: Instant) {
        if self.text.is_empty() {
            self.started = Some(now);
        }
        if piece.len() > self.text.len() && !self.text.is_empty() && piece.starts_with(self.text.as_str()) {
            self.text = piece.to_owned();
        } else {
            self.text.push_str(piece);
        }
        self.last_piece = Some(now);
    }

    pub fn shown(&self) -> String {
        self.text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Takes the finished part: the whole line, or (for a long line) up to
    /// its last sentence end.
    pub fn take_finished(&mut self, now: Instant, force: bool) -> Option<String> {
        if self.shown().is_empty() {
            self.text.clear();
            return None;
        }
        let idle = self.last_piece.is_some_and(|at| now.duration_since(at) >= IDLE_FINISH);
        if force || idle {
            let line = self.shown();
            *self = Self::default();
            return Some(line);
        }
        if self.text.len() > LONG_LINE {
            let cut = self.text.char_indices().filter(|(i, c)| matches!(c, '.' | '?' | '!' | '。' | '？' | '！') && *i > 10).map(|(i, c)| i + c.len_utf8()).last();
            if let Some(cut) = cut.filter(|cut| *cut < self.text.len()) {
                let line = self.text[..cut].split_whitespace().collect::<Vec<_>>().join(" ");
                self.text = self.text[cut..].to_owned();
                self.started = Some(now);
                return Some(line);
            }
        }
        None
    }
}

fn connect(key: &str, target: &str, voice: &str, no_interruption: bool, handle: Option<&str>, resumption: bool) -> Result<Socket> {
    let url = format!("{ENDPOINT}?key={key}");
    let (mut socket, _) = tungstenite::connect(url.as_str()).map_err(|e| anyhow!(scrub(format!("could not connect to Gemini: {e}"), key)))?;
    socket
        .send(Message::Text(setup_message(target, voice, no_interruption, handle, resumption).to_string().into()))
        .map_err(|e| anyhow!(scrub(format!("could not send the setup to Gemini: {e}"), key)))?;
    set_nonblocking(&socket);
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        match socket.read() {
            Ok(Message::Text(text)) => {
                let parsed = parse(text.as_str());
                if let Some(error) = parsed.error {
                    bail!(error);
                }
                if parsed.setup_complete {
                    return Ok(socket);
                }
            }
            Ok(Message::Binary(bytes)) => {
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    if parse(text).setup_complete {
                        return Ok(socket);
                    }
                }
            }
            Ok(Message::Close(frame)) => bail!(close_reason(frame.as_ref())),
            Ok(_) => {}
            Err(e) if is_timeout(&e) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => bail!(scrub(format!("Gemini closed the connection during setup: {e}"), key)),
        }
    }
    bail!("Gemini did not answer the setup within 15 s")
}

fn close_reason(frame: Option<&tungstenite::protocol::CloseFrame>) -> String {
    match frame {
        Some(frame) if !frame.reason.is_empty() => format!("Gemini closed the connection: {} ({})", frame.reason, u16::from(frame.code)),
        Some(frame) => format!("Gemini closed the connection (code {})", u16::from(frame.code)),
        None => "Gemini closed the connection".to_owned(),
    }
}

fn language_name(code: &str) -> String {
    let base = code.split('-').next().unwrap_or(code);
    if base == "fil" {
        return "Filipino".to_owned();
    }
    whisper_rs::get_lang_id(base).and_then(whisper_rs::get_lang_str_full).map(|n| {
        let mut chars = n.chars();
        chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
    }).unwrap_or_else(|| code.to_owned())
}

/// [Claude] 1.0.17: where the translated speech goes, and the voice asked for.
pub struct VoiceOut {
    pub voice: String,
    pub audio: Sender<Vec<f32>>,
    /// [Claude] 1.0.18: counts the times Gemini stopped its own speech.
    pub interruptions: Arc<std::sync::atomic::AtomicU32>,
}

/// Streams the audio to Gemini until stop is set or the audio ends.
pub fn run_gemini_worker(key: String, target: String, audio_rx: Receiver<Vec<f32>>, events: Sender<UiEvent>, stop: Arc<AtomicBool>, speech: Option<VoiceOut>) -> Result<()> {
    // [Claude] 1.0.23: the key never reaches the console or the log file.
    console::hide_secret(&key);
    let _ = events.send(UiEvent::Status("Connecting to Gemini".to_owned()));
    console::info(Part::Gemini, format!("Connecting to Gemini ({MODEL}), translating into {}, voice {}", gemini_code(&target), match &speech {
        Some(out) if out.voice.is_empty() => "on (like the speaker)".to_owned(),
        Some(out) => format!("on ({})", out.voice),
        None => "off".to_owned(),
    }));
    let voice = speech.as_ref().map(|s| s.voice.clone()).unwrap_or_default();
    // [Claude] 1.0.18: with the voice on, ask Gemini to finish speaking when
    // new speech starts. The translate model may not take that or session
    // resumption; each is dropped in turn if the setup is refused.
    let quiet = speech.is_some();
    let mut attempts = vec![(true, quiet), (false, quiet)];
    if quiet {
        attempts.extend([(true, false), (false, false)]);
    }
    let mut failures = Vec::new();
    let mut connected = None;
    for (with_resumption, no_interruption) in attempts {
        match connect(&key, &target, &voice, no_interruption, None, with_resumption) {
            Ok(socket) => { connected = Some((socket, with_resumption, no_interruption)); break; }
            Err(e) => {
                console::warn(Part::Gemini, format!("Gemini refused the setup (session resumption {}, finish speaking {}): {e:#}", if with_resumption { "on" } else { "off" }, if no_interruption { "on" } else { "off" }));
                failures.push(format!("{e:#}"));
            }
        }
    }
    let Some((mut socket, resumption, no_interruption)) = connected else {
        bail!(failures.join("; then: "));
    };
    console::info(Part::Gemini, format!("Connected to Gemini (session resumption {}, finish speaking {})", if resumption { "on" } else { "off" }, if no_interruption { "on" } else { "off" }));
    if speech.is_some() && !no_interruption {
        let message = "Gemini did not accept \"finish speaking when new speech starts\", so it may still stop its own voice mid-sentence.".to_owned();
        console::warn(Part::Gemini, message.clone());
        let _ = events.send(UiEvent::Warning(message));
    }
    let _ = events.send(UiEvent::EngineReady { backend: "Gemini (cloud)".to_owned() });
    let session_start = Instant::now();
    let mut handle: Option<String> = None;
    let mut line = LineBuilder::default();
    let mut language: Option<String> = None;
    let mut reconnects = 0_u32;
    let mut breaks = std::collections::VecDeque::<Instant>::new();
    let mut audio_open = true;
    let mut sent_seconds = 0.0_f64;

    let target_code = target.clone();
    let finish = |line: &mut LineBuilder, language: &Option<String>, now: Instant, force: bool, events: &Sender<UiEvent>| {
        let started = line.started;
        if let Some(text) = line.take_finished(now, force) {
            let code = language.clone().unwrap_or_else(|| "und".to_owned());
            let start = started.map(|s| s.duration_since(session_start)).unwrap_or_default();
            let end = now.duration_since(session_start);
            let _ = events.send(UiEvent::Transcript(TranscriptEntry {
                start,
                end: end.max(start),
                source_name: language_name(&code),
                // [Claude] 1.0.23: translated unless it was already in the target language.
                translated: !same_language(&code, &target_code),
                source_code: code,
                text,
                speaker: None,
            }));
            let _ = events.send(UiEvent::Partial(line.shown()));
        }
    };

    while !stop.load(Ordering::Relaxed) {
        let mut send_broke = false;
        // Send the audio waiting.
        if audio_open {
            let mut blocks = Vec::new();
            match audio_rx.recv_timeout(Duration::from_millis(20)) {
                Ok(block) => blocks.push(block),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => audio_open = false,
            }
            while let Ok(block) = audio_rx.try_recv() {
                blocks.push(block);
            }
            for block in blocks {
                sent_seconds += block.len() as f64 / 16_000.0;
                let message = json!({ "realtimeInput": { "audio": { "data": pcm_base64(&block), "mimeType": "audio/pcm;rate=16000" } } });
                if let Err(e) = socket.send(Message::Text(message.to_string().into())) {
                    if is_timeout(&e) { continue; }
                    // [Claude] 1.0.26: a broken connection is reconnected, not the end.
                    let problem = scrub(format!("could not send audio to Gemini: {e}"), &key);
                    if !may_reconnect_after_break(&mut breaks, Instant::now()) {
                        bail!("{problem} (the connection broke {} times within a minute)", MAX_BREAKS_PER_MINUTE + 1);
                    }
                    console::warn(Part::Gemini, format!("{problem}; reconnecting"));
                    send_broke = true;
                    break;
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(20));
        }

        // Read what came back.
        let mut reconnect = send_broke;
        while !reconnect {
            let incoming = match socket.read() {
                // Gemini sends its JSON in binary frames as well as text ones.
                Ok(Message::Text(text)) => Ok(Some(text.as_str().to_owned())),
                Ok(Message::Binary(bytes)) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
                Ok(Message::Ping(_)) | Ok(Message::Pong(_)) | Ok(Message::Frame(_)) => Ok(None),
                other => Err(other),
            };
            match incoming {
                Ok(None) => {}
                Ok(Some(text)) => {
                    debug_print(&text);
                    let parsed = parse(&text);
                    if let Some(error) = parsed.error {
                        bail!(error);
                    }
                    let now = Instant::now();
                    if let Some(code) = parsed.language {
                        if language.as_deref() != Some(code.as_str()) {
                            console::info(Part::Gemini, format!("Gemini hears {} ({code})", language_name(&code)));
                            let _ = events.send(UiEvent::LanguageDetected { name: language_name(&code), code: code.clone(), confidence: 1.0 });
                            language = Some(code);
                        }
                    }
                    // [Claude] 1.0.17: the translated speech, unless the speaker was already speaking English.
                    if let Some(out) = &speech {
                        if crate::speech::speak_language(language.as_deref(), &target) {
                            for (data, mime) in &parsed.audio {
                                if let Some(samples) = crate::speech::decode_pcm16(data) {
                                    let _ = out.audio.send(crate::speech::to_rate(samples, crate::speech::rate_of(mime)));
                                }
                            }
                        }
                    }
                    if let Some(piece) = parsed.output_text {
                        line.add(&piece, now);
                        let _ = events.send(UiEvent::Partial(line.shown()));
                        finish(&mut line, &language, now, false, &events);
                    }
                    if parsed.interrupted {
                        if let Some(out) = &speech {
                            let times = out.interruptions.fetch_add(1, Ordering::Relaxed) + 1;
                            console::info(Part::Gemini, format!("Gemini stopped its own voice (time {times} this session)"));
                        }
                    }
                    if parsed.turn_done {
                        finish(&mut line, &language, now, true, &events);
                    }
                    if let Some(new) = parsed.new_handle {
                        handle = Some(new);
                    }
                    if parsed.go_away {
                        console::info(Part::Gemini, "Gemini asked Salin to reconnect (goAway)");
                        reconnect = true;
                    }
                }
                Err(Ok(Message::Close(frame))) => {
                    console::warn(Part::Gemini, format!("{} after {:.0} s of audio{}", close_reason(frame.as_ref()), sent_seconds, if handle.is_some() { "; reconnecting" } else { "" }));
                    if handle.is_some() && !stop.load(Ordering::Relaxed) {
                        reconnect = true;
                        break;
                    }
                    bail!(close_reason(frame.as_ref()));
                }
                Err(Ok(_)) => {}
                Err(Err(e)) if is_timeout(&e) => break,
                Err(Err(tungstenite::Error::ConnectionClosed)) | Err(Err(tungstenite::Error::AlreadyClosed)) => {
                    console::warn(Part::Gemini, format!("The Gemini connection closed after {:.0} s of audio{}", sent_seconds, if handle.is_some() { "; reconnecting" } else { "" }));
                    if handle.is_some() { reconnect = true; break; }
                    bail!("Gemini closed the connection");
                }
                Err(Err(e)) => {
                    // [Claude] 1.0.26: reconnect instead of stopping translation.
                    let problem = scrub(format!("the Gemini connection failed: {e}"), &key);
                    if !may_reconnect_after_break(&mut breaks, Instant::now()) {
                        bail!("{problem} (the connection broke {} times within a minute)", MAX_BREAKS_PER_MINUTE + 1);
                    }
                    console::warn(Part::Gemini, format!("{problem} after {sent_seconds:.0} s of audio; reconnecting"));
                    reconnect = true;
                    break;
                }
            }
            if reconnect { break; }
        }
        finish(&mut line, &language, Instant::now(), false, &events);

        if reconnect && !stop.load(Ordering::Relaxed) {
            finish(&mut line, &language, Instant::now(), true, &events);
            let _ = socket.close(None);
            let _ = events.send(UiEvent::Status("Gemini asked to reconnect; reconnecting".to_owned()));
            loop {
                match connect(&key, &target, &voice, no_interruption, handle.as_deref(), resumption) {
                    Ok(next) => {
                        console::info(Part::Gemini, "Reconnected to Gemini");
                        socket = next;
                        reconnects = 0;
                        break;
                    }
                    Err(e) => {
                        reconnects += 1;
                        console::warn(Part::Gemini, format!("Reconnecting to Gemini failed (try {reconnects} of {MAX_RECONNECTS}): {e:#}"));
                        if reconnects >= MAX_RECONNECTS {
                            return Err(e.context("could not reconnect to Gemini"));
                        }
                        std::thread::sleep(Duration::from_millis(500));
                    }
                }
            }
            let _ = events.send(UiEvent::Status("Listening to PC audio (Gemini)".to_owned()));
        }
        if !audio_open && line.text.is_empty() {
            break;
        }
    }
    finish(&mut line, &language, Instant::now(), true, &events);
    let _ = socket.close(None);
    let _ = events.send(UiEvent::Status(format!("{:.0} s of audio sent", sent_seconds)));
    console::info(Part::Gemini, format!("Gemini session ended: {:.0} s of audio sent", sent_seconds));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_connection_is_reconnected_a_few_times_a_minute() {
        assert!(!is_timeout_io(&std::io::Error::from_raw_os_error(997)), "os error 997 is a broken connection: reconnect");
        assert!(is_timeout_io(&std::io::Error::from(std::io::ErrorKind::WouldBlock)));
        assert!(!is_timeout_io(&std::io::Error::from(std::io::ErrorKind::ConnectionReset)));
        let mut breaks = std::collections::VecDeque::new();
        let start = Instant::now();
        assert!((0..MAX_BREAKS_PER_MINUTE).all(|i| may_reconnect_after_break(&mut breaks, start + Duration::from_secs(i as u64))));
        assert!(!may_reconnect_after_break(&mut breaks, start + Duration::from_secs(10)), "too many breaks in a minute");
        assert!(may_reconnect_after_break(&mut breaks, start + Duration::from_secs(200)), "old breaks are forgotten");
    }

    #[test]
    fn setup_puts_transcription_beside_generation_config() {
        let setup = setup_message("en", "", false, None, true);
        assert_eq!(setup["setup"]["model"], MODEL);
        assert_eq!(setup["setup"]["generationConfig"]["translationConfig"]["targetLanguageCode"], "en");
        // [Claude] 1.0.23 (Franz): any target language; Javanese gets its BCP-47 code.
        assert_eq!(setup_message("es", "", false, None, true)["setup"]["generationConfig"]["translationConfig"]["targetLanguageCode"], "es");
        assert_eq!(setup_message("jw", "", false, None, true)["setup"]["generationConfig"]["translationConfig"]["targetLanguageCode"], "jv");
        assert!(same_language("en-US", "en"));
        assert!(same_language("ES", "es-419"));
        assert!(same_language("fil", "tl"));
        assert!(!same_language("en", "es"));
        assert!(!same_language("", "en"), "an unknown language is not the target");
        assert!(setup["setup"]["outputAudioTranscription"].is_object());
        assert!(setup["setup"]["sessionResumption"].is_object());
        assert!(setup_message("en", "", false, None, false)["setup"].get("sessionResumption").is_none());
        assert_eq!(setup_message("en", "", false, Some("h1"), true)["setup"]["sessionResumption"]["handle"], "h1");
        // [Claude] 1.0.17: no voice named: Gemini copies the speaker's; a preset sits beside translationConfig.
        assert!(setup["setup"]["generationConfig"].get("speechConfig").is_none());
        let kore = setup_message("en", "Kore", false, None, true);
        // [Claude] 1.0.18: "don't stop for new speech" only when asked.
        assert!(setup["setup"].get("realtimeInputConfig").is_none());
        assert_eq!(setup_message("en", "", true, None, true)["setup"]["realtimeInputConfig"]["activityHandling"], "NO_INTERRUPTION");
        assert_eq!(kore["setup"]["generationConfig"]["speechConfig"]["voiceConfig"]["prebuiltVoiceConfig"]["voiceName"], "Kore");
    }

    #[test]
    fn pcm_is_16_bit_little_endian() {
        let encoded = pcm_base64(&[0.0, 1.0, -1.0]);
        let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).unwrap();
        assert_eq!(bytes, vec![0, 0, 0xFF, 0x7F, 0x01, 0x80]);
    }

    #[test]
    fn server_messages_are_read() {
        assert!(parse(r#"{"setupComplete":{}}"#).setup_complete);
        let p = parse(r#"{"serverContent":{"outputTranscription":{"text":" Hello"},"inputTranscription":{"text":"Kumusta","languageCode":"fil"}}}"#);
        assert_eq!(p.output_text.as_deref(), Some(" Hello"));
        assert_eq!(p.language.as_deref(), Some("fil"));
        assert!(parse(r#"{"serverContent":{"turnComplete":true}}"#).turn_done);
        assert!(parse(r#"{"goAway":{"timeLeft":"10s"}}"#).go_away);
        assert_eq!(parse(r#"{"sessionResumptionUpdate":{"newHandle":"abc","resumable":true}}"#).new_handle.as_deref(), Some("abc"));
        assert!(parse("not json").error.is_some());
        // [Claude] 1.0.17: the translated speech is read from modelTurn.
        let a = parse(r#"{"serverContent":{"modelTurn":{"parts":[{"inlineData":{"mimeType":"audio/pcm;rate=24000","data":"AAD/fw=="}},{"text":"x"}]}}}"#);
        assert_eq!(a.audio, vec![("AAD/fw==".to_owned(), "audio/pcm;rate=24000".to_owned())]);
        assert!(parse(r#"{"serverContent":{"turnComplete":true}}"#).audio.is_empty());
        let stopped = parse(r#"{"serverContent":{"interrupted":true}}"#);
        assert!(stopped.interrupted && stopped.turn_done);
        assert!(!parse(r#"{"serverContent":{"turnComplete":true}}"#).interrupted);
    }

    #[test]
    fn lines_build_from_new_words_or_whole_lines() {
        let now = Instant::now();
        let mut line = LineBuilder::default();
        line.add("Good", now);
        line.add(" morning", now);
        assert_eq!(line.shown(), "Good morning");
        line.add("Good morning everyone", now);
        assert_eq!(line.shown(), "Good morning everyone");
        assert_eq!(line.take_finished(now, false), None);
        assert_eq!(line.take_finished(now + IDLE_FINISH, false).as_deref(), Some("Good morning everyone"));
        assert!(line.text.is_empty());
    }

    #[test]
    fn long_lines_are_cut_at_a_sentence_end() {
        let now = Instant::now();
        let mut line = LineBuilder::default();
        line.add("This is the first sentence of a rather long stretch of talk. And this is the second one that goes on and", now);
        let first = line.take_finished(now, false).unwrap();
        assert_eq!(first, "This is the first sentence of a rather long stretch of talk.");
        assert_eq!(line.shown(), "And this is the second one that goes on and");
    }

    #[test]
    fn the_key_never_shows() {
        assert_eq!(scrub("failed at wss://x?key=SECRET123".to_owned(), "SECRET123"), "failed at wss://x?key=***");
    }

    /// Real connection: GEMINI_API_KEY set and SALIN_TEST_WAV a 16 kHz mono
    /// 16-bit WAV of speech. cargo test --release gemini_on_a_real_clip -- --ignored --nocapture
    #[test]
    #[ignore]
    fn gemini_on_a_real_clip() {
        let key = api_key().expect("GEMINI_API_KEY");
        let wav = std::fs::read(std::env::var("SALIN_TEST_WAV").expect("SALIN_TEST_WAV")).unwrap();
        let at = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let samples: Vec<f32> = wav[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let (audio_tx, audio_rx) = std::sync::mpsc::sync_channel(600);
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = stop.clone();
        // [Claude] 1.0.17: SALIN_TEST_VOICE (a preset name, or empty) asks for the voice; the speech that comes back is counted.
        let (voice_tx, voice_rx) = std::sync::mpsc::channel::<Vec<f32>>();
        let interruptions = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let speech = std::env::var("SALIN_TEST_VOICE").ok().map(|voice| VoiceOut { voice, audio: voice_tx, interruptions: interruptions.clone() });
        let worker = std::thread::spawn(move || run_gemini_worker(key, "en".to_owned(), audio_rx, events_tx, worker_stop, speech));
        let t0 = Instant::now();
        let feeder = std::thread::spawn(move || {
            for (i, block) in samples.chunks(1600).enumerate() {
                let due = t0 + Duration::from_millis(100 * i as u64);
                if let Some(wait) = due.checked_duration_since(Instant::now()) { std::thread::sleep(wait); }
                if audio_tx.send(block.to_vec()).is_err() { break; }
            }
            // Some silence so the last words come back.
            for _ in 0..50 { std::thread::sleep(Duration::from_millis(100)); let _ = audio_tx.send(vec![0.0; 1600]); }
        });
        for event in events_rx.iter() {
            match event {
                UiEvent::Transcript(e) => println!("{:>6.2} s  LINE  {}", t0.elapsed().as_secs_f32(), e.text),
                UiEvent::Partial(p) if !p.is_empty() => println!("{:>6.2} s  live  {p}", t0.elapsed().as_secs_f32()),
                UiEvent::LanguageDetected { code, .. } => println!("{:>6.2} s  lang  {code}", t0.elapsed().as_secs_f32()),
                UiEvent::Error(e) => println!("error {e}"),
                other => println!("{:>6.2} s  {other:?}", t0.elapsed().as_secs_f32()),
            }
        }
        feeder.join().unwrap();
        worker.join().unwrap().unwrap();
        let spoken: usize = voice_rx.try_iter().map(|b| b.len()).sum();
        println!("speech received: {:.1} s, Gemini stopped its own speech {} times", spoken as f32 / crate::speech::RATE as f32, interruptions.load(Ordering::Relaxed));
        let _ = stop;
    }
}
