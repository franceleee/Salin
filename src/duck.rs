//! [Claude] 1.0.24 (Franz): while the Gemini voice speaks, the other programs'
//! sound is lowered (dipped) in the Windows volume mixer, and raised again
//! when the voice stops. Only each program's own mixer volume is touched,
//! never the Windows master volume, so the voice keeps its full loudness.
//!
//! Nothing may stay quiet: each program's volume is saved before it is
//! lowered (also in dipped-volumes.json in Salin's folder). It is put back
//! when the voice stops, when translating stops, when Salin closes, and at
//! the next start if Salin crashed while the sound was lowered. A program
//! whose volume the user changes while it is lowered is left alone.
//!
//! Lowering a program also lowers what Salin hears of it, so the capture
//! (audio.rs) divides by the gain applied here (`gain_out`).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

/// How low the other sound goes by default (30 %).
pub const DEFAULT_LEVEL: f32 = 0.3;
/// The lowest level offered (the capture divides by it).
pub const MIN_LEVEL: f32 = 0.1;
const FILE: &str = "dipped-volumes.json";
/// From full volume to the lowest level.
const DOWN: Duration = Duration::from_millis(250);
/// From the lowest level back to full volume.
const UP: Duration = Duration::from_millis(800);
/// The sound stays lowered this long after the voice's last sound, so it
/// doesn't pump between words.
pub const HOLD: Duration = Duration::from_millis(600);
/// How often programs that started playing are looked for while lowered.
#[cfg(windows)]
const REFRESH: Duration = Duration::from_millis(500);

static STATE_FILE: OnceLock<PathBuf> = OnceLock::new();

/// At start: remembers where the saved volumes go and puts back any left
/// lowered by a crash. Runs on its own thread: the main thread must not
/// start COM before the window opens (file drops need it, see file_drop.rs).
pub fn init(app_dir: &Path) {
    let path = app_dir.join(FILE);
    let _ = STATE_FILE.set(path.clone());
    if path.exists() {
        let _ = std::thread::Builder::new().name("salin-dip-restore".to_owned()).spawn(move || restore_saved(&path)).map(|t| t.join());
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Saved {
    /// The session's Windows instance id.
    id: String,
    /// Its volume before Salin lowered it.
    original: f32,
}

/// The level to move toward: lowered while the voice spoke within HOLD.
pub fn target(since_voice: Option<Duration>, level: f32) -> f32 {
    match since_voice {
        Some(ago) if ago < HOLD => level.clamp(MIN_LEVEL, 1.0),
        _ => 1.0,
    }
}

/// One step of the fade toward `target`.
pub fn step(gain: f32, target: f32, dt: Duration) -> f32 {
    if target < gain {
        (gain - dt.as_secs_f32() / DOWN.as_secs_f32()).max(target)
    } else {
        (gain + dt.as_secs_f32() / UP.as_secs_f32()).min(target)
    }
}

/// The user moved this program's volume since Salin last set it.
pub fn user_changed(current: f32, last_set: f32) -> bool {
    (current - last_set).abs() > 0.02
}

/// After a crash: the volume to put back, if the program is still quieter
/// than it was.
fn restore_to(current: f32, original: f32) -> Option<f32> {
    (current < original - 0.005).then_some(original)
}

fn save(list: &[Saved]) {
    let Some(path) = STATE_FILE.get() else { return };
    if list.is_empty() {
        let _ = std::fs::remove_file(path);
    } else if let Ok(text) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(windows)]
fn restore_saved(path: &Path) {
    use crate::console::{self, Part};
    let list: Vec<Saved> = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if wasapi::initialize_mta().is_err() {
        return;
    }
    let mut restored = 0;
    if let Ok(sessions) = win::sessions() {
        for session in &sessions {
            if let Some(saved) = list.iter().find(|s| s.id == session.id) {
                let current = unsafe { session.volume.GetMasterVolume() }.unwrap_or(saved.original);
                if let Some(volume) = restore_to(current, saved.original) {
                    if unsafe { session.volume.SetMasterVolume(volume, std::ptr::null()) }.is_ok() {
                        restored += 1;
                    }
                }
            }
        }
    }
    wasapi::deinitialize();
    let _ = std::fs::remove_file(path);
    if restored > 0 {
        console::warn(Part::Voice, format!("Salin closed while other sound was lowered; {restored} program(s) set back to their volume."));
    }
}

#[cfg(not(windows))]
fn restore_saved(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(windows)]
pub mod win {
    use windows::Win32::Foundation::S_OK;
    use windows::Win32::Media::Audio::{
        DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
    use windows::core::Interface;

    pub struct Session {
        pub id: String,
        pub volume: ISimpleAudioVolume,
    }

    /// Every program's sound session on every connected output, except
    /// Salin's own and the Windows system sounds. COM must be started.
    pub fn sessions() -> windows::core::Result<Vec<Session>> {
        let own = std::process::id();
        let mut out = Vec::new();
        unsafe {
            let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let devices = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..devices.GetCount()? {
                let Ok(device) = devices.Item(i) else { continue };
                let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                let Ok(list) = manager.GetSessionEnumerator() else { continue };
                for j in 0..list.GetCount().unwrap_or(0) {
                    let Ok(control) = list.GetSession(j) else { continue };
                    let Ok(control2) = control.cast::<IAudioSessionControl2>() else { continue };
                    if control2.IsSystemSoundsSession() == S_OK {
                        continue;
                    }
                    let pid = control2.GetProcessId().unwrap_or(0);
                    if pid == 0 || pid == own {
                        continue;
                    }
                    let Ok(raw) = control2.GetSessionInstanceIdentifier() else { continue };
                    let id = raw.to_string().unwrap_or_default();
                    CoTaskMemFree(Some(raw.0 as *const _));
                    let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
                    if !id.is_empty() {
                        out.push(Session { id, volume });
                    }
                }
            }
        }
        Ok(out)
    }
}

/// Lowers and raises the other programs. Lives on the voice player's thread
/// (COM started there); dropping it puts every volume back.
#[cfg(windows)]
pub struct Dipper {
    gain: f32,
    entries: std::collections::HashMap<String, Entry>,
    /// Changed by the user while lowered: not touched until the next dip.
    released: std::collections::HashSet<String>,
    last_refresh: Option<std::time::Instant>,
    gain_out: std::sync::Arc<std::sync::atomic::AtomicU32>,
}

#[cfg(windows)]
struct Entry {
    volume: windows::Win32::Media::Audio::ISimpleAudioVolume,
    original: f32,
    last_set: f32,
}

#[cfg(windows)]
impl Dipper {
    pub fn new(gain_out: std::sync::Arc<std::sync::atomic::AtomicU32>) -> Self {
        Self { gain: 1.0, entries: Default::default(), released: Default::default(), last_refresh: None, gain_out }
    }

    pub fn tick(&mut self, target: f32, dt: Duration) {
        use std::sync::atomic::Ordering;
        let next = step(self.gain, target, dt);
        let moved = next != self.gain;
        self.gain = next;
        if self.gain >= 1.0 {
            self.restore_all();
            self.gain_out.store(1.0f32.to_bits(), Ordering::Relaxed);
            return;
        }
        let mut list_changed = false;
        if self.last_refresh.is_none_or(|at| at.elapsed() >= REFRESH) {
            self.last_refresh = Some(std::time::Instant::now());
            if let Ok(sessions) = win::sessions() {
                for session in sessions {
                    if self.entries.contains_key(&session.id) || self.released.contains(&session.id) {
                        continue;
                    }
                    let Ok(original) = (unsafe { session.volume.GetMasterVolume() }) else { continue };
                    self.entries.insert(session.id, Entry { volume: session.volume, original, last_set: original });
                    list_changed = true;
                }
            }
        }
        if moved || list_changed {
            let gain = self.gain;
            let mut dropped = Vec::new();
            for (id, entry) in self.entries.iter_mut() {
                let current = unsafe { entry.volume.GetMasterVolume() }.unwrap_or(entry.last_set);
                if user_changed(current, entry.last_set) {
                    dropped.push(id.clone());
                    continue;
                }
                let want = entry.original * gain;
                if unsafe { entry.volume.SetMasterVolume(want, std::ptr::null()) }.is_ok() {
                    entry.last_set = want;
                }
            }
            for id in dropped {
                self.entries.remove(&id);
                self.released.insert(id);
                list_changed = true;
            }
        }
        if list_changed {
            self.save();
        }
        self.gain_out.store(self.gain.to_bits(), Ordering::Relaxed);
    }

    fn save(&self) {
        let list: Vec<Saved> = self.entries.iter().map(|(id, e)| Saved { id: id.clone(), original: e.original }).collect();
        save(&list);
    }

    fn restore_all(&mut self) {
        if self.entries.is_empty() && self.released.is_empty() {
            return;
        }
        for entry in self.entries.values() {
            let current = unsafe { entry.volume.GetMasterVolume() }.unwrap_or(entry.last_set);
            if !user_changed(current, entry.last_set) {
                let _ = unsafe { entry.volume.SetMasterVolume(entry.original, std::ptr::null()) };
            }
        }
        self.entries.clear();
        self.released.clear();
        self.gain = 1.0;
        save(&[]);
    }
}

#[cfg(windows)]
impl Drop for Dipper {
    fn drop(&mut self) {
        self.restore_all();
        self.gain_out.store(1.0f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowered_while_the_voice_speaks_and_a_moment_after() {
        assert_eq!(target(None, 0.3), 1.0, "no voice yet");
        assert_eq!(target(Some(Duration::ZERO), 0.3), 0.3);
        assert_eq!(target(Some(HOLD / 2), 0.3), 0.3, "held between words");
        assert_eq!(target(Some(HOLD), 0.3), 1.0);
        assert_eq!(target(Some(Duration::ZERO), 0.0), MIN_LEVEL, "never below the lowest level");
    }

    #[test]
    fn fades_down_fast_and_up_slowly() {
        let mut gain = 1.0;
        gain = step(gain, 0.3, Duration::from_millis(100));
        assert!((gain - 0.6).abs() < 1e-4, "{gain}");
        gain = step(gain, 0.3, Duration::from_millis(500));
        assert_eq!(gain, 0.3, "stops at the level");
        gain = step(gain, 1.0, Duration::from_millis(400));
        assert!((gain - 0.8).abs() < 1e-4, "{gain}");
        assert_eq!(step(gain, 1.0, Duration::from_secs(1)), 1.0);
    }

    #[test]
    fn a_volume_the_user_moved_is_left_alone() {
        assert!(!user_changed(0.30, 0.3));
        assert!(user_changed(0.5, 0.3));
        assert_eq!(restore_to(0.3, 1.0), Some(1.0), "still lowered after a crash");
        assert_eq!(restore_to(1.0, 1.0), None);
        assert_eq!(restore_to(0.9, 0.8), None, "turned up since: left as it is");
    }

    /// On a real PC, changes nothing: lists the programs' mixer volumes.
    /// cargo test duck::tests::lists_the_mixer -- --ignored --nocapture
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn lists_the_mixer() {
        assert!(wasapi::initialize_mta().is_ok());
        let sessions = win::sessions().expect("the mixer could be read");
        for session in &sessions {
            let volume = unsafe { session.volume.GetMasterVolume() }.unwrap();
            println!("{volume:.2}  {}", session.id);
        }
        println!("{} sessions", sessions.len());
    }
}
