use crate::console::{self, Part};
use crate::events::UiEvent;
use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, mpsc};

const TARGET_RATE: usize = 16_000;
// 100 ms blocks keep the pause detector and the level meter responsive.
const BLOCK_SAMPLES: usize = TARGET_RATE / 10;

#[cfg(windows)]
/// [Claude] 1.0.17: `leave_out_salin` (while the Gemini voice is on): capture
/// every program but Salin, so the voice is never heard and translated again.
/// If Windows can't do that (it needs Windows 10 2004 or newer), the flag is
/// cleared (the voice is muted), a warning is shown and the whole PC is
/// captured as before.
///
/// [Claude] 1.0.24: `dip_gain`: how far the voice has lowered the other
/// programs (duck.rs). What Salin hears of them is divided by it, so the
/// translation hears them as loud as before.
pub fn run_system_loopback(
    stop: Arc<AtomicBool>,
    audio_tx: SyncSender<Vec<f32>>,
    events: mpsc::Sender<UiEvent>,
    leave_out_salin: Option<Arc<AtomicBool>>,
    dip_gain: Option<Arc<AtomicU32>>,
) -> Result<()> {
    use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat, initialize_mta};

    let com_result = initialize_mta();
    if com_result.is_err() {
        anyhow::bail!(
            "could not initialize Windows audio (HRESULT 0x{:08X})",
            com_result.0 as u32
        );
    }
    struct ComApartmentGuard;
    impl Drop for ComApartmentGuard {
        fn drop(&mut self) {
            wasapi::deinitialize();
        }
    }
    // Declared before all WASAPI objects so those objects are dropped first.
    let _com_apartment = ComApartmentGuard;

    let format = WaveFormat::new(32, 32, SampleType::Float, TARGET_RATE, 1, None);
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: 500_000,
    };
    // [Claude] 1.0.17: every process except Salin's own (and its children).
    let mut client = None;
    if let Some(voice_on) = &leave_out_salin {
        let attempt = AudioClient::new_application_loopback_client(std::process::id(), false)
            .map_err(anyhow::Error::from)
            .and_then(|mut c| c.initialize_client(&format, Direction::Capture, mode.clone(), None).map(|_| c).map_err(anyhow::Error::from));
        match attempt {
            Ok(c) => {
                console::info(Part::Audio, "Capturing every program's sound except Salin's own (the voice is on)");
                client = Some(c);
            }
            Err(error) => {
                voice_on.store(false, Ordering::Relaxed);
                let message = format!(
                    "The translated voice is muted for this session: Windows could not leave Salin's own sound out of what Salin listens to ({error}), so the voice would be translated again. This needs Windows 10 version 2004 or newer."
                );
                console::warn(Part::Audio, message.clone());
                let _ = events.send(UiEvent::Warning(message));
            }
        }
    }
    let client = match client {
        Some(c) => c,
        None => {
            let device = DeviceEnumerator::new()
                .context("could not enumerate Windows audio devices")?
                .get_default_device(Direction::Render)
                .context("could not find the default playback device")?;
            console::info(Part::Audio, format!("Capturing the sound of {} (the Windows default output)", device.get_friendlyname().unwrap_or_else(|_| "an output without a name".to_owned())));
            let mut c = device.get_iaudioclient().context("could not open the playback audio endpoint")?;
            // A render endpoint plus Capture direction tells WASAPI to use system loopback.
            c.initialize_client(&format, Direction::Capture, mode, None)
                .context("could not start shared-mode system audio loopback")?;
            c
        }
    };
    let event = client.set_get_eventhandle().context("could not create the audio event handle")?;
    let capture = client.get_audiocaptureclient().context("could not open the audio capture stream")?;
    client.start_stream().context("could not start capturing system audio")?;
    let _ = events.send(UiEvent::Status("Listening to PC audio".to_owned()));

    let mut pending = Vec::<f32>::with_capacity(BLOCK_SAMPLES * 2);
    let mut queue_warning_sent = false;
    while !stop.load(Ordering::Relaxed) {
        // Timeouts are expected when no sound is playing; other capture errors are
        // discovered by get_next_packet_size/read_from_device_to_deque below.
        let _ = event.wait_for_event(250);
        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let packet_frames = capture
                .get_next_packet_size()
                .context("could not inspect the next Windows audio packet")?;
            let Some(frames) = packet_frames else { break };
            if frames == 0 {
                break;
            }
            let gain = dip_gain.as_ref().map_or(1.0, |g| f32::from_bits(g.load(Ordering::Relaxed))).clamp(crate::duck::MIN_LEVEL, 1.0);
            let mut bytes = VecDeque::<u8>::new();
            capture
                .read_from_device_to_deque(&mut bytes)
                .context("could not read a Windows audio packet")?;
            while bytes.len() >= 4 {
                let sample = f32::from_le_bytes([
                    bytes.pop_front().unwrap_or(0),
                    bytes.pop_front().unwrap_or(0),
                    bytes.pop_front().unwrap_or(0),
                    bytes.pop_front().unwrap_or(0),
                ]);
                pending.push(if sample.is_finite() { (sample / gain).clamp(-1.0, 1.0) } else { 0.0 });
            }
        }

        while pending.len() >= BLOCK_SAMPLES {
            let block: Vec<f32> = pending.drain(..BLOCK_SAMPLES).collect();
            let rms = (block.iter().map(|sample| sample * sample).sum::<f32>() / block.len() as f32).sqrt();
            let _ = events.send(UiEvent::AudioLevel(rms.clamp(0.0, 1.0)));
            match audio_tx.try_send(block) {
                Ok(()) => queue_warning_sent = false,
                Err(mpsc::TrySendError::Full(_)) => {
                    if !queue_warning_sent {
                        console::warn(Part::Audio, "The audio queue is full: the translation engine stopped taking sound (sound is dropped until it catches up)");
                        let _ = events.send(UiEvent::Status(
                            "Audio queue is full; the translation engine has stopped reading audio".to_owned(),
                        ));
                        queue_warning_sent = true;
                    }
                }
                Err(mpsc::TrySendError::Disconnected(_)) => {
                    let _ = client.stop_stream();
                    return Ok(());
                }
            }
        }
    }

    let _ = client.stop_stream();
    drop(audio_tx);
    console::info(Part::Audio, "Stopped capturing sound");
    Ok(())
}

#[cfg(not(windows))]
pub fn run_system_loopback(
    _stop: Arc<AtomicBool>,
    _audio_tx: SyncSender<Vec<f32>>,
    _events: mpsc::Sender<UiEvent>,
    _leave_out_salin: Option<Arc<AtomicBool>>,
    _dip_gain: Option<Arc<AtomicU32>>,
) -> Result<()> {
    anyhow::bail!("Salin's system-audio capture currently requires Windows 10 or 11")
}



/// [Claude] 1.0.17: on a real PC: Salin plays a quiet 1 kHz tone through the
/// voice player for about 1.5 s. Capturing the whole PC hears it; capturing
/// with Salin left out does not. Makes a short beep (at the PC's own volume).
/// cargo test --release salins_own_sound_is_left_out -- --ignored --nocapture
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::time::Duration;

    fn tone_level(leave_out: Option<Arc<AtomicBool>>) -> f32 {
        let stop = Arc::new(AtomicBool::new(false));
        let (audio_tx, audio_rx) = mpsc::sync_channel(600);
        let (events_tx, events_rx) = mpsc::channel();
        let (voice_tx, voice_rx) = mpsc::channel();
        let live = crate::speech::Live::new(true, 1.0);
        let player = crate::speech::spawn_player(None, live, voice_rx, stop.clone(), events_tx.clone()).unwrap();
        let capture_stop = stop.clone();
        let capture = std::thread::spawn(move || run_system_loopback(capture_stop, audio_tx, events_tx, leave_out, None));
        std::thread::sleep(Duration::from_millis(300));
        let tone: Vec<f32> = (0..crate::speech::RATE * 3 / 2).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 1000.0 / crate::speech::RATE as f32).sin()).collect();
        voice_tx.send(tone).unwrap();
        std::thread::sleep(Duration::from_millis(1200));
        stop.store(true, Ordering::Relaxed);
        drop(voice_tx);
        player.join().unwrap();
        capture.join().unwrap().unwrap();
        for event in events_rx.try_iter() {
            if let UiEvent::Warning(w) = event { println!("warning: {w}"); }
        }
        let blocks: Vec<Vec<f32>> = audio_rx.try_iter().collect();
        let samples: Vec<f32> = blocks.into_iter().flatten().collect();
        // The loudest 100 ms while the tone played.
        samples.chunks(1600).map(|b| (b.iter().map(|s| s * s).sum::<f32>() / b.len().max(1) as f32).sqrt()).fold(0.0, f32::max)
    }

    #[test]
    #[ignore]
    fn salins_own_sound_is_left_out() {
        let whole = tone_level(None);
        let allowed = Arc::new(AtomicBool::new(true));
        let left_out = tone_level(Some(allowed.clone()));
        println!("loudest 100 ms: whole PC {whole:.6}, Salin left out {left_out:.6}");
        assert!(allowed.load(Ordering::Relaxed), "Windows could not leave Salin out");
        // Windows captures after the PC's volume, so a low volume gives a faint tone.
        assert!(whole > 0.0001, "the tone was not heard at all (volume at 0 or muted?), so this proves nothing");
        assert!(left_out < whole * 0.1, "Salin's own tone was still captured");
    }
}
