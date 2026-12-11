# Salin 1.0.26 — Gemini reconnects instead of stopping; builds keep Whisper

## What changed in 1.0.26 (Franz, 2026-12-11)

Requests: translation stopped at 05:41:39 with "the Gemini connection failed: IO error: Overlapped I/O operation is in progress. (os error 997)"; the autobuilder's full build (05:44:43) failed in Salin's step and then wiped and rebuilt Whisper's CUDA twice.

- **Branch**: 1.0.26, made from 1.0.25.
- **`gemini.rs`**: the connection is non-blocking (`set_nonblocking`, was 200/15 ms read timeouts). On Windows a timed-out read can leave the socket broken and was reported as os error 997, which `is_timeout` didn't know, so translation stopped. A send or read error that isn't "nothing yet" now reconnects (resuming the session when Gemini gave a handle), at most `MAX_BREAKS_PER_MINUTE` (3) times a minute, then stops with the reason. Each break is a Console warning. The approach (non-blocking instead of treating 997 as a timeout) came from a second Claude session's analysis.
- **`Build-Salin.ps1`**: `Assert-OnlyWhisperFailed` after every CUDA attempt. If the log has no "custom build command for whisper-rs-sys" failure, the script prints the last 60 lines and stops without cleaning Whisper or falling back to CPU (which would also rebuild Whisper).
- **Version**: 1.0.26.

Validation (desktop, 2026-12-11):
- `cargo check` / `cargo test` (debug, 4 jobs, below normal): 135 passed, 0 failed, 15 ignored. New: `a_broken_connection_is_reconnected_a_few_times_a_minute`.
- `gemini_on_a_real_clip` (ignored; a 15 s Windows text-to-speech clip, written to a file, nothing played): connected, every line translated, session ended normally.
- `Assert-OnlyWhisperFailed` with sample logs: a whisper-rs-sys failure lets the retry run; a Rust error stops with its lines; exit 0 passes. The script parses.
- **Not tested**: a real 997 or a real dropped connection (can't be caused on purpose); a full `Build-Salin.ps1` run (the autobuilder runs it after the pull). The cause of the 05:44 failure in Salin's step is unknown: its log was overwritten by the retries. With this change the next failure shows its real error.

# Salin 1.0.25 — working copy, explanations in tooltips

## What changed in 1.0.25 (Franz, 2026-12-11)

Requests: move the verbose text into tooltips (as everywhere else in Franz's apps); Refresh outputs on the right; hide the Gemini key once set up; the Console's Copy copied the translation, and right-click Copy was gone.

- **Branch**: 1.0.25, made from 1.0.24.
- **Copy** (`controls::copy_checked`, `copy_notice`, `notice_color`): every copy reads the clipboard back and shows "✓ Copied …" (green) or "✗ Not copied: …" (red). Bottom bar on the Console tab: Copy copies the console lines (`ConsolePage::copy_shown`); Clear/TXT/SRT hidden there. Right-click menus: console lines, caption lines (`transcript_tab`; Simple mode shows the ✓ in the Captions header), song lyric lines, VoiceID Test lines.
- **Tooltips** (`controls::section_title_tip`): the notes under Race, Translate, Music, Overlay, Engine (+ why Automatic picked its engine, now in the Engine dropdown's tooltip), Voice, Tray, Developer, Layout, Simple mode, Set up Gemini, song lyrics (song name), Speaker lanes, Voice map, Test, Matching tip.
- **Gemini key**: `gemini_key_row(manage=true)` moved from Engine to Live > App > Audio and models; Engine shows only Set up Gemini when there is no key.
- **Refresh outputs**: `controls::dropdown_row_button`, ↻ at the right end of the Output row.
- **Version**: 1.0.25.

Validation (desktop, 2026-12-11):
- `cargo check` (4 jobs, below-normal priority): compiles; only the older warnings.
- `cargo test` (debug, CPU): 134 passed, 0 failed, 15 ignored.
- **Not tested on screen**: the right-click menus, the ✓/✗ lines, the tooltips, the ↻ button's place, the key under App. Check: Console tab > bottom Copy, paste somewhere; right-click a console line > Copy this line.

# Salin 1.0.24 — a louder voice, other sound lowered while it speaks

## What changed in 1.0.24 (Franz, 2026-12-11)

Request: the live translation voice was too quiet even at 100 % in a quiet room. Franz chose: lower the other sound while the voice speaks (safer than a big boost), plus a slight boost.

- **Branch**: 1.0.24, made from 1.0.23.
- **Boost** (`speech.rs`): Volume 0..=200 % (`MAX_VOLUME` 2.0); `limit` rounds off peaks above 0.8 with tanh (unchanged below, never past 1). The slider is `controls::slider_percent_upto`; an amber note shows above 100 %.
- **Dipping** (`duck.rs`, new): `Dipper` runs on the voice player's thread. While the voice plays (and 600 ms after), every other program's mixer session on every connected output (not Salin's own, not system sounds) fades to `dip_level` (250 ms down, 800 ms up), through ISimpleAudioVolume (windows 0.62, already used by wasapi; no new crate build). New sessions are picked up every 500 ms. Originals are saved in `dipped-volumes.json` in Salin's folder and put back when the voice stops, on Stop, when the player ends, and by `duck::init` at the next start (on its own thread: the main thread must not start COM before the window). A session the user changes while dipped is released and left alone.
- **Capture make-up** (`audio.rs`): the capture divides by the applied dip gain (`Live::dip_gain`), so the translation hears the same level.
- **Settings**: `speech.dip` (on), `speech.dip_level` (0.3, 10-100 %). **UI**: Live > Voice, "Lower other sound while the voice speaks" and "Other sound".
- **Docs**: GUIDE.md (Voice), README 1.0.24. **Version**: Cargo.toml / Cargo.lock 1.0.24.

Validation (desktop, 2026-12-11):
- `cargo check` (CPU, 4 jobs, below-normal priority): compiles; only the 7 older warnings.
- `cargo test` (debug, CPU): 134 passed, 0 failed, 15 ignored. New: 3 `duck` tests (fade, hold, release/restore rules), `a_boosted_voice_is_limited_not_clipped`.
- `duck::tests::lists_the_mixer` (ignored, changes nothing) on this PC: read 6 sessions (Firefox, mpv.net, Lalim, Salin, SoundKeeper), all at 100 %.
- **Not tested**: dipping with real sound (it would have played sound at 5 am), and whether Windows' application-loopback capture really gets quieter when a program is lowered (the make-up assumes it does). Check: play a video, turn the voice on, watch Firefox's slider in the Windows volume mixer drop and come back; watch Live's level meter stay steady while the voice speaks.
- **Not run**: the CUDA release build; the autobuilder does it after the pull.

# Salin 1.0.23 — Console and log file, Translate to, one-click tray

## What changed in 1.0.23 (Franz, 2026-12-11)

- **Branch**: 1.0.23, made from 1.0.22.
- **`console.rs`** (new): writes a log file in `logs\\` (kept 7 days), records crashes, hides API keys in what it writes. **`console_page.rs`** (new): the Console tab (Ctrl+4, only in developer mode; `tabs.rs`, `app.rs`).
- **Logging** added to gemini.rs, audio.rs, engine.rs, speech.rs, model.rs, race.rs, overlay.rs, voiceid_page.rs, app/gemini_setup.rs, gemini_key.rs, main.rs.
- **Translate to**: new `gemini_target` setting (`settings.rs`), used by gemini.rs, speech.rs, app.rs and app/simple.rs.
- **Tray** (`tray.rs` rewritten): a click opens Salin; the right-click menu has Start/Stop live translate, Show Salin and Close. The old tray panel is gone.
- **Docs**: GUIDE.md, README.md. **Version**: Cargo.toml / Cargo.lock 1.0.23, three new windows-sys features.

Validation (desktop, 2026-12-11):
- `cargo check` (CPU, 4 jobs, below-normal priority): compiles, 7 warnings, all in older code (5 "falling back to f32" in theme.rs/app.rs, 2 unread fields in events.rs).
- `cargo test` (debug, CPU): 130 passed, 0 failed, 14 ignored.
- **Not run**: the CUDA release build (`Build-Salin.ps1`); the autobuilder does it after the pull. The window on screen: Console tab, log file, tray click and menu, Translate to with Gemini, a real crash record.

# Salin 1.0.22 — drag a video or sound file onto Salin

## What changed in 1.0.22 (Franz, 2026-12-11)

Request: a video or sound file dragged from File Explorer onto the window opens like Media > Open…; every drop says what was opened or why nothing was; a drop overlay while dragging; check that audio capture's COM set up can't silently stop drops.

- **Branch**: 1.0.22, made from 1.0.21.
- **Which pickers open media**: only Media > Open… (`voiceid_page.rs`). The other file dialogs save (race CSV, TXT, SRT, song lyrics) or pick the models folder, so drops don't touch them.
- **`voiceid_page.rs`**: `open_dialog` now only picks the file; `open_path` (new, public) does the opening steps it had (cancel the old read, stop the player, clear marks, Test and added clips, read the new file's sound). Open… and a drop both use `open_path`. The dialog's type list is `file_drop::MEDIA_EXTENSIONS`.
- **`file_drop.rs`** (new, no window code): `plan` decides what a drop does from the dropped paths (folder or not), the items that came without a file, and where it landed (`Place`: Media, another full-app page, Simple mode, a popup). The first video or sound file opens; on Live or Guide Salin switches to Media first (it is the only page with a player); Simple mode only says to press Open the full app (switching to the full app is a saved setting, too big for a drop); with Install model or Set up Gemini open it says to close it first. A wrong type, a folder or a link names the types Salin opens; several items open the first media file and say how many were dropped. `hover_text` gives the two lines of the drop box. 7 unit tests.
- **`app/dropped.rs`** (new): takes `raw.dropped_files` each frame before the page is drawn and acts on the plan; messages go to the amber warning line at the top (Simple mode and the full app), the file's own progress and "Opened <name>" or the error to the Media page's line, as with Open…. While files are dragged over the window (`raw.hovered_files`), the window dims (black 160), an accent outline runs round it and a square panel-coloured box with an accent edge says e.g. "Drop a video or sound file to open it" / "Salin shows the Media page and opens it there." When Windows gives the dragged names and none can be opened, it says so before the drop. One headless test (Simple mode, Live -> Media with two files, a picture, a popup, the box on every page).
- **COM check**: Windows delivers Explorer drops only to a window whose thread started OLE (winit calls OleInitialize when the window opens). All of Salin's WASAPI calls that start COM in multi-thread mode run on their own threads (capture, the voice player, the output list, which is listed on a spawned thread), and nothing touches COM on the main thread before the window opens; rfd's dialogs use single-thread mode, which is compatible. If something did start multi-thread mode first, winit 0.30.13 would panic when the window opens (so Salin would not start, rather than lose drops silently). Still, like Bakal, `file_drop::explorer_drop_problem` (CoGetApartmentType, windows-sys `Win32_System_Com`) runs on the first frame and shows a warning if the window's thread is not ready for drops.
- **Docs**: GUIDE.md (VoiceID > Opening a file, Troubleshooting), README 1.0.22 (and the missing 1.0.21 line). **Version**: Cargo.toml / Cargo.lock 1.0.22.

Validation (desktop, 2026-12-11):
- `Build-Salin.ps1`: built with NVIDIA CUDA, 8 warnings, all in older code (5 "falling back to f32" in theme.rs/app.rs, 2 unread fields in events.rs, 1 linker LNK4098 note); none in the new code.
- `cargo test --release` (CPU): 124 passed, 0 failed, 14 ignored. New: the 7 `file_drop` tests and `app::dropped::dropped_files_open_on_media_or_say_why_not`.
- **Not tested**: a real drag from File Explorer onto the window on screen (headless only), and the start-up COM check on a real window. Check on the desktop: drag a video onto Live, Media and Guide, a picture, several files, and a file in Simple mode.

# Salin 1.0.21 — a Gemini key of any shape is accepted

## What changed in 1.0.21 (Franz, 2026-12-09)

Request: Set up Gemini would not accept the key Franz copied ("the same key I used before"); why it asked for set up again.

- **Branch**: 1.0.21, made from main (1.0.20 plus a `/songs` line in .gitignore).
- **Cause**: `gemini_key::from_clipboard` only allowed letters, digits, - and _ (keys "AIza…"). Google's newer keys start "AQ." and contain a dot, so Salin turned them away before asking Google. The key in Franz's GEMINI_API_KEY variable is such a key (53 characters); Google answered 200 for it.
- **Fix** (`gemini_key.rs`): the shape of a key is no longer checked. Only what can never be a key is refused: nothing, text with spaces, a web address or other text with / : \ quotes < >, a length outside 20-300. Google's own check (the next step) decides whether the key works. New test for an "AQ." key.
- **Why the setup came back**: not found. Nothing in Salin deletes the saved key except the Remove key button, and no script touches it. On 2026-12-09 Credential Manager held no "Salin/Gemini API key" entry. Most likely Gemini had been working from the GEMINI_API_KEY variable (a key that the old check could not save), and this Salin copy was started without that variable. Not proven.
- **Version**: Cargo.toml 1.0.21.

Validation (desktop, 2026-12-09):
- `Build-Salin.ps1`: the code compiled (same 7 warnings as before); the final step failed because Salin was running and locked `target\release\salin.exe`. Salin was not closed, so the exe in target is still the 1.0.20 build.
- `cargo test --release gemini_key` (with CMake on PATH): 3 passed, 0 failed.
- **Not run**: the full test suite, the window on screen, a real paste of the key in Set up Gemini. Close Salin, run `Build-Salin.ps1`, then paste the key in Set up Gemini.

# Salin 1.0.20 — one build script

## What changed in 1.0.20 (Franz, 2026-12-09)

Request: Salin builds the same way for everyone, with `Build-Salin.ps1` as its one build.

- **Branch**: 1.0.20, made from 1.0.19 (main has 1.0.19 plus a `/songs` line in .gitignore).
- **Build-Salin.ps1**: always the release build (`cargo build --release`, CUDA first, CPU fallback), as `Install-Salin.ps1` and Salin Setup expect. Its second, lighter build mode is gone, with its Cargo profile and the check for it in `installer/build.rs`.
- Removed four scripts that only Franz's PC used; README and these notes no longer describe them.
- No change to the app. **Version**: Cargo.toml 1.0.20.

# Salin 1.0.19 — songs in other languages, status line, only what applies

## What changed in 1.0.19 (Franz, 2026-12-08)

Request: the language shown for a song only said English, refreshed every 30 s, "nothing seems to happen"; make language manual or detect it much sooner; the goal is auto-translating songs from one language to English. Also: hide settings that don't apply to the current set up (the voice when Whisper is chosen, Set up Gemini once Google is set up, etc.).

- **Branch**: 1.0.19, made from 1.0.18 (it contained all of main).
- **Language** (`engine.rs`): `LANGUAGE_REFRESH` 30 s -> 0 (every finished line) in a CUDA build, 5 s on the processor (a check is an extra Whisper pass). Always English now re-checks too: it passed its first guess back as the language, so it never changed. The live line only needs a language to exist (it was blocked whenever a re-check was due). The language mode and language are one shared `LanguageChoice` that the window updates, so a change applies while running (`run_translation_worker` takes it instead of `mode` + `manual_language`).
- **Status** (`events::Activity`, `UiEvent::Activity`): Quiet, Listening, NoSpeech (sound with no speech for 6 s), Speech, Writing, NoWords, Song. Shown under Start (Simple) and under Detected language, with how long ago the language was checked. The NoSpeech text points at Song lyrics when it is Off (the default, and not in Simple mode before now).
- **Simple mode**: Song lyrics under Translate; the language mode/spoken language/Song lyrics only with Whisper.
- **Hidden, not greyed** (`app.rs`, `simple.rs`, `gemini_setup.rs`): `uses_whisper`/`uses_gemini`/`offers_gemini_key`. Gemini: no model list or download, language mode, Song lyrics, Speaker names. Whisper: no Voice. Voice details only while Speak the translation is on. Gemini key row only for Gemini or Automatic on a PC without NVIDIA; in Simple mode gone once a key exists; full app keeps Change/Remove key (the env-variable case says Change key…). Simple Install model only until installed. Overlay: only the first section while off (plus Lines > Keep for when only the spoken line is shown), colours only with their box/outline/shadow on, Lines/Line gap/Show the line being spoken not with Show only the line being spoken. Also fixed the stale line "Simple mode always uses Whisper".
- **Docs**: GUIDE.md, README 1.0.19. **Version**: Cargo.toml 1.0.19.

Validation (laptop, 2026-12-08, CPU build):
- `Build-Salin.ps1` (full release): built; the same 7 warnings as before (older code). Needed LIBCLANG_PATH=E:\dev\toolchains\tmp\libclang\libclang-18.1.1.data\platlib\clang\native (this shell had none).
- `cargo test --release`: 115 passed, 0 failed, 14 ignored. New: activity text rules, the language is not kept 30 s, the engines' settings and the overlay states draw headless, a language picked while running reaches the engine.
- Real engine (Whisper Medium, CPU) on the English test song: the status events came as expected (Listening, Speech, Writing, Quiet); the language was checked on each line, every ~5 s. `music_mode_live_twice` writes the first play the same as on 1.0.18; its last check ("the second play shows saved lines") fails the same way on 1.0.18 on this CPU (lines too slow for its time limit), so that is not new.
- Failures on the way: a compile error (an unbalanced brace), and one music test run that was slowed by a second copy I had started by mistake.
- **Not tested**: a real non-English song (no non-English audio or voice on this PC), the window on screen (headless only), the NVIDIA build, Gemini. Check on the desktop: a Japanese/Spanish song with Song lyrics On, Automatic and then Manual.

# Salin 1.0.18 — the voice finishes every sentence

## What changed in 1.0.18 (Franz, 2026-12-07)

Request: the voice "tends to simply cut it off instead of completing the sentence"; "I'd rather it be delayed than be cut off", "use more cache if needed".

- **Branch**: 1.0.18, made from 1.0.17 (it contained all of main).
- **`speech.rs`**: `MAX_BACKLOG` 4 s → 10 minutes (about 60 MB at most). The 4 s catch-up dropped the oldest audio mid-sentence whenever the English took longer to say than the original: the likely cause of the cut-offs. Now only a safety limit; reaching it shows a warning once per session.
- **`gemini.rs`**: with the voice on, the setup asks `realtimeInputConfig.activityHandling = NO_INTERRUPTION` (Gemini should not stop its own speech when new speech starts). Connect tries with/without it and with/without session resumption; if the model refuses NO_INTERRUPTION, Salin connects without it and shows a warning. With the voice off the setup is unchanged. `Parsed.interrupted` is counted into `Live.interruptions`; Live > Voice shows "Gemini stopped its own voice N times this session" when it happens (to tell whether Gemini also cuts itself off).
- **Docs**: GUIDE.md Voice, README 1.0.18, the Voice note. **Version**: Cargo.toml 1.0.18.

Validation (laptop, 2026-12-07):
- `cargo test --release`: 113 passed, 0 failed, 14 ignored. New: `a_long_delay_is_kept_not_cut` (two minutes behind: nothing dropped), realtimeInputConfig only when asked, `interrupted` read.
- `Build-Salin.ps1` (full release, CPU, 1.0.18): built; warnings only in older code.
- **Not tested**: a real Gemini session (no Salin Gemini key on the laptop): whether gemini-4-live-translate accepts NO_INTERRUPTION, and whether the cut-offs are gone. Check on the desktop: a warning about "finish speaking" means it was refused; the stop count under Voice says whether Gemini still cuts itself off.

# Salin 1.0.17 — Voice: Gemini reads the translation aloud

## What changed in 1.0.17 (Franz, 2026-12-07)

Request: a panel for live translation with a real-time voice using Google's voices. Agreed in chat: Gemini only (no voice for Whisper, "keep it simple"), and Gemini's voice must not be heard and translated again. Lowering the original sound while the voice speaks was left out.

- **Branch**: 1.0.17, made from 1.0.16 (it contained all of main).
- **`src/speech.rs`** (new): `SpeechSettings` (saved as `speech` in settings.json: `enabled`, `voice`, `device`, `volume`; off when missing), `VOICES` (Like the speaker = no speechConfig, so Gemini's instant voice replication; Kore, Aoede, Leda, Zephyr, Puck, Charon, Fenrir, Orus), `Live` (switch, volume and `allowed` shared with the player), `decode_pcm16`, `rate_of`/`to_rate` (24 kHz expected), `trim_backlog` (MAX_BACKLOG 4 s, oldest dropped), `speak_language` (no voice for speech already in English: echoTargetLanguage makes Gemini repeat it), `output_devices`, `spawn_player` (WASAPI shared render, 24 kHz mono float with autoconvert, on the picked output or the default; a missing output falls back to the default with a warning; a failure is a warning, the subtitles go on).
- **`gemini.rs`**: `run_gemini_worker` takes `Option<VoiceOut>` (voice name + sender); `setup_message` adds `generationConfig.speechConfig.voiceConfig.prebuiltVoiceConfig.voiceName` for a named voice; `parse` reads `serverContent.modelTurn.parts[].inlineData` audio. Race and tests pass None (no voice).
- **`audio.rs`**: `run_system_loopback(…, leave_out_salin)`: while the voice is on, capture uses Windows process loopback with Salin's own process tree excluded (`AudioClient::new_application_loopback_client(pid, false)`). If Windows refuses (older than Windows 10 2004), `allowed` is cleared (voice muted for the session), a warning says why, and the whole PC is captured as before. With the voice off nothing changes. Side effect while the voice is on: Salin's own Media player is not heard by the capture either (stated in the Guide).
- **UI**: Live > Translation > **Voice** (`voice_section`: Speak the translation, Voice, Output + Refresh outputs, Volume, notes), and **Voice** in Simple mode (the switch only, `voice_switch`). The switch and Volume apply at once (`update` pushes them to `Live`); Voice and Output from the next Start. Notes for Whisper ("needs the Gemini engine") and for switching on mid-session ("starts at the next Start").
- **Docs**: GUIDE.md (Simple mode list, new "Voice" under Engine, Privacy line), README 1.0.17. **Version**: Cargo.toml 1.0.17.
- **Not confirmed**: one user report (Google AI forum, on the older 3.5 preview model) says a named voice was accepted but ignored. Google's current docs for gemini-4-live-translate say it works. Not tried here.

Validation (laptop, 2026-12-07):
- `cargo test --release`: 112 passed, 0 failed, 14 ignored. New: speech (PCM reading, mimeType rate, backlog trimming, no voice for English, switch/volume/allowed, old settings have the voice off), gemini (speechConfig only with a named voice, audio parts read), settings round trip with speech. The Voice section and the Simple mode switch draw in the existing headless page tests.
- `audio::tests::salins_own_sound_is_left_out` (ignored, real PC): Salin plays a 1 kHz tone through the voice player. Loudest 100 ms with the whole PC captured 0.005644, with Salin left out 0.000000: passed. The laptop's volume is at 4 % (Windows captures after the volume), so the first run's 0.01 threshold failed as inconclusive; the tone was made louder inside Salin and the threshold lowered.
- `Build-Salin.ps1` (full release, CPU, 1.0.17): built. 7 compiler warnings, all in older code (theme.rs, events.rs, app.rs start button).
- Two earlier runs failed: a compile error (`saved` used after move) and the inconclusive threshold above.
- **Not tested**: a real Gemini session with the voice (no Salin Gemini key on the laptop): whether audio arrives at 24 kHz as documented, whether a named voice is honoured, how it sounds. Run on the desktop: `SALIN_TEST_VOICE=Kore SALIN_TEST_WAV=clip.wav cargo test --release gemini_on_a_real_clip -- --ignored --nocapture` (prints the seconds of speech received; the clip must not be English). The app on screen, the CUDA build.

# Salin 1.0.16 — dropdowns sit with their names

## What changed in 1.0.16 (Franz, 2026-12-06)

Request: dropdowns look neat, consistent and symmetrical and sit with their names; no "name: huge gap: dropdown", no dropdown stretched across the row, no long name pushing the dropdown far right. The old "dropdown at the right edge" rule is replaced.

- **Branch**: 1.0.16, made from 1.0.15 (it contained all of main).
- **`controls::dropdown_row`** (`src/controls.rs`, new `dropdown_beside_name` and `dropdown_column_pad`): every dropdown of a section starts at the same x, one gap after the longest name there (a name takes at most 40 % of the row; a longer one is cut with "…" and its full name is in the tooltip); the dropdown is as wide as its longest choice (min 70, the number box width; it is cut with "…" if room is short); only when it would end within one number box of the right edge does it stretch to that edge, otherwise it keeps its own width. The column is measured one frame late. Sliders, number boxes and reset buttons are unchanged. Used by every dropdown row (Live, Settings, Simple mode, Media > Speakers, VoiceID).
- Checked and left alone: the right_to_left layouts in `app.rs` hold only text labels and buttons, no dropdowns. The VoiceID "Add the marked part to" picker (`voiceid_page.rs`) is a lone selector already next to its name at a fixed width.
- **Version**: Cargo.toml 1.0.16.

Validation (laptop, 2026-12-06): `cargo test --release`: 102 passed, 0 failed, 13 ignored. Not tested: the dropdowns on screen (headless only, nothing opened on screen).

# Salin 1.0.15 — new icon, Gemini in Simple mode, Log in or Create a Google account

## What changed in 1.0.15 (Franz, 2026-12-06)

Requests: the Google step of Set up Gemini says "log in to an existing account or create one", then leads to the API key URL; Franz's new icon (his "Gemini_Generated_Image_xdep…jpg", green, yellow and orange sound bars) on the desktop, and the tray icon too (in colour while translating, grey when off); Gemini in Simple mode, for PCs without an NVIDIA card; the cloud notice said once, calmly ("one warning is enough"), not repeated.

- **Branch**: 1.0.15, made from 1.0.14 (it contained all of main).
- **Icon** (`icons/salin.png` 256 px, `icons/salin.ico` 16–256 px): cut from Franz's JPG (the checkerboard was painted in; it and the faint grey line were removed by colour: alpha from how coloured a pixel is). `build.rs` puts the .ico into salin.exe with the `winresource` build dependency (as Lalim). `src/icon.rs`: `window_icon` (main.rs `with_icon`; a failure is shown as a warning in the window) and `pixels(size, lit)` for the tray: shrunk with premultiplied alpha, the strongest pixel made solid (at 16 px a bar is thinner than a pixel; Franz picked "make them solid"), grey when off. The round gold badge (`tray::icon_pixels`' drawing) is gone; a failure falls back to Windows' program icon and is reported through the tray's problem line. New dependency: `image` (png only).
- **Set up Gemini** (`gemini_setup.rs`, `gemini_key.rs`): step 1 "Your Google account": what Gemini is, one plain sentence that it runs in Google's cloud and the sound is sent to Google (no longer amber), then "Do you have a Google account?" with **Log in to my Google account** (`LOGIN_PAGE`: accounts.google.com/ServiceLogin?continue=aistudio.google.com/apikey) and **Create a Google account** (`ACCOUNT_PAGE`: accounts.google.com/signup?continue=…apikey). Either opens the browser and moves to step 2, which has **Open the key page again**.
- **One notice**: the amber "Cloud: while it runs…" line under Engine and the "Cloud engine in use / Local processing" line under App > Tray are removed.
- **Simple mode** (`simple.rs`): an **Engine** part first (`engine_picker`, shared with the full app: Automatic, Whisper, Gemini, the Automatic note) and `gemini_key_row`. `active_engine` no longer forces Whisper in Simple mode; Race runs Automatic there. Install model comes first only when Whisper is the engine and its model is missing; with Gemini it says it is only needed for Whisper. The Full app note no longer lists Gemini.
- **Version**: Cargo.toml 1.0.15.

Validation (laptop, 2026-12-06):
- `cargo test --release`: 102 passed, 0 failed, 13 ignored. New: icon::window_icon_is_salins_and_loads, icon::tray_icon_is_grey_when_off_and_coloured_when_on (16–64 px: corners clear, a solid bar, coloured when on, all grey when off); tray::icon_changes_with_live; Simple mode drawn headless with each engine (Automatic, Whisper, Gemini, Race) in both layouts, overlay on and off, at 1280×800 and 760×480; Simple mode runs the engine picked, Gemini starts without the Whisper model, no race in Simple mode. Three earlier test runs failed (a missing `use`; the 16 px tray icon was at most 69% solid) before Franz picked solid bars.
- `Build-Salin.ps1` (full release, CPU, 1.0.15): built; the icon read back from target/release/salin.exe is the new one. 7 compiler warnings, all in older code (theme.rs, events.rs, app.rs start button).
- **Not tested**: the app on screen (headless only), the tray icon on a real taskbar, the Google links in a browser (log in / sign up going on to the key page), the installer build, the CUDA build, the desktop.

# Salin 1.0.14 — one colour for every line, only the line being spoken

## What changed in 1.0.14 (Franz, 2026-12-05)

Requests: "it should just be the same color to avoid confusion" (the live line and the finished lines) and "add the live line only as well".

- **Branch**: 1.0.14, made from 1.0.13 (it contained all of main).
- **One colour** (`overlay.rs`): `live_color` removed from OverlaySettings (an old file with it still loads; the value is ignored); the live line is drawn in `text_color`. The **Live line** colour row is gone from Live > Subtitle overlay > Text. In the Captions panel (`app.rs` `transcript_tab`) the live line is normal text, no longer grey italic.
- **Show only the line being spoken** (`overlay.live_only`, off when missing): `visible_lines` returns only the line being spoken; with none, the last finished line while it is within Keep for. It shows even with Show the line being spoken off (that checkbox is greyed while it is on). Captions panel: `live_only_caption` (the line being spoken, else the last finished line for Keep for, larger text; `last_final_at` is set when a line arrives). `entries` still holds every line, so Copy, TXT and SRT are complete. Checkbox in Live > Subtitle overlay > Overlay (outside the overlay-on group, since it also applies to the captions) and in Simple mode.

Validation (laptop, 2026-12-05):
- `cargo test --release`: 100 passed, 0 failed, 13 ignored. New: live_only (finished lines hidden while a line is spoken, shown with the live line switched off, the finished line kept then dropped after its time); an old file with live_color loads; Simple mode drawn with live_only on, with and without a line.
- `overlay_preview` at 900×260: the live line is the same white as the finished line.
- `Build-Salin.ps1` (full release, CPU, version 1.0.14): built.
- **Not tested**: on screen (headless only), the CUDA build, the desktop.

# Salin 1.0.13 — Simple mode, guided model install, guided Gemini setup

## What changed in 1.0.13 (Franz, 2026-12-05)

Requests:
- Setup: launch the exe, it asks where to install (default shown), it installs.
- First launch shows a simple mode: Start, the caption panel, limited overlay settings and simple settings, enough to get live transcription going quickly, with hover tooltips on every element. An "Install model" section asks whether to install Whisper automatically and which folder (default shown).
- A "full app" section: clicking it shows the full app from then on; otherwise Simple mode is always shown.
- Whisper is the default (Simple mode); Gemini is set up in the full app, as simply as possible: a step-by-step popup, "A Google account is needed", the link to where the key is made, and an empty box that pastes the copied key when clicked.
- A "constant box size" option for the overlay.
- Agreed in chat: Install model gets the chosen Whisper model (Medium by default); the folder picked holds all of Salin's models; the full app has a "Back to Simple mode" switch; only Salin's installer changes (`setup_core.rs`, shared with Bakal and Lalim, is untouched).

- **Branch**: 1.0.13, made from 1.0.12 (it contained all of main).
- **Setup** (`installer/src/main.rs`): the Speech model step, its model list and SHA-256 check are gone (sha2 dropped from installer/Cargo.toml). Steps: program files, Visual C++ runtime, shortcuts. Space needed: about 400 MB.
- **Settings** (`settings.rs`): `full_app` (false when missing, so a 1.0.12 file opens Simple mode once) and `model_folder` (None: `<Salin>\models`). `overlay.fixed_size` (false when missing).
- **Simple mode** (`src/app/simple.rs`): `show_simple` replaces the tabs and the bottom bar while `full_app` is false. Wide (≥ 900 px, overlay off): captions panel left, parts right; otherwise one column. Parts: Install model (first while the model is missing, last once installed), Start, Captions, Subtitle overlay, Translate, Full app. `active_engine` is Whisper while in Simple mode.
  - Install model popup: Ask (Yes, install it / Not now), then Folder (box, Browse…, Use it for the suggested folder, Back, Install, Cancel). `prepare_model_folder`: whole path, folder made, a test file written and removed, free space ≥ the download + 200 MB. Then `set_model_dir` (Whisper, VAD, voiceprint, speaker finding, isolation all follow) and `begin_download`.
  - Popups (`simple::popup`) dim and block the window behind them.
- **Gemini key** (`src/gemini_key.rs`): Windows Credential Manager generic credential "Salin/Gemini API key" (CredReadW/CredWriteW/CredDeleteW, CRED_PERSIST_LOCAL_MACHINE), read once and cached. `gemini::api_key()` = saved key, else `GEMINI_API_KEY`. `check`: GET generativelanguage.googleapis.com/v1beta/models with the key in the x-goog-api-key header (not the URL); 200 works, 429 works but over its limit, API_KEY_INVALID → "not valid". The key is scrubbed from every message and shown masked (first 4 and last 4).
- **Set up Gemini** (`src/app/gemini_setup.rs`): four steps (What Gemini is, Get your key, Paste your key, Check the key). Opens when Gemini is picked without a key, from **Set up Gemini…** under Engine, or on Start with Gemini and no key. A click on the empty box reads the clipboard (arboard). **Done** picks Gemini when the setup was opened by picking it. If saving fails, the key is used for this session only and the popup says so.
- **Overlay** (`overlay.rs`): `fixed_size`: the window is always the user's rectangle (no `grown_rect`); with a background (per line or one box) one box fills the whole window, text or not. Checkbox in Live > Subtitle overlay and in Simple mode.
- **Tooltips**: every Simple mode part, the top bar, and `controls::dropdown_row`'s dropdown itself (it was only on the label).
- **Version**: Cargo.toml 1.0.13.

Validation (laptop, 2026-12-05):
- `cargo test --release`: 99 passed, 0 failed, 13 ignored. New: Simple mode with the overlay on and off in both layouts, both Install model steps and every Set up Gemini step drawn headless at 1280×800 and 760×480 (nothing wider than the window); Simple mode runs Whisper; settings keep `full_app`, `model_folder` and `fixed_size`; older files open Simple mode with the default folder; the model folder check (no path, no drive, made, test file removed, not enough room); key shape and masking.
- `Build-Salin.ps1` (full release, CPU): built. `installer` `cargo build --release`: built (2 dead-code warnings in the shared setup_core.rs, as before).
- Unattended install (`salin_setup.exe --folder target\setup-test --no-shortcuts`): program files written, VC++ runtime already there, no model downloaded, `result: installed`.
- `overlay_preview` with SALIN_PREVIEW_FIXED at 900×90 and 900×260: the box fills the overlay; at 90 px only the newest line shows.
- **Not tested**: the app on screen (headless only), a real model download into a picked folder, Credential Manager save/read on a real key and the Google key check (no Gemini key on the laptop), the browser links opening, the CUDA build, the desktop.

# Salin 1.0.12 — Wide layout, an easier floating overlay

## What changed in 1.0.12 (Franz, 2026-12-05)

Requests:
- "Bring the panels back": on **Live** the captions on the left and the current panel on the right; on **Media** the player on the left and the rest on the right. Guide stays as it is. The 1.0.11 setup becomes the **narrow** mode and this the **wide** mode.
- "The caption panel should disappear when the user chooses floating mode."
- "Make the floating caption easier to use", with a mode where all its controls are invisible unless hovered.
- "The divider can be movable but have a reset button similar to Bakal's."

- **Branch**: 1.0.12, made from 1.0.11 (main had nothing 1.0.11 lacked).
- **Layout** (`src/tabs.rs`): `PageLayout` (Wide, the default, or Narrow), `is_wide` (Wide and the page at least 900 px wide) and `split`.
  - `split` draws a 12 px divider that can be dragged. Neither panel goes under 300 px.
  - **↺** at the divider's top is `controls::slider_reset_button`, Bakal's reset button, greyed while at the default. It and a double-click put the default back.
  - Settings saves `layout`, `live_split` (default 0.45) and `media_split` (default 0.6). Older files get Wide and the defaults.
- **Live** (`app.rs`):
  - In Wide, while the overlay is off, `captions_panel` (the transcript, full height) is on the left and `live_settings` on the right.
  - With the overlay on, or in Narrow, the 1.0.11 one-column page is shown.
  - New section **App > Window > Layout**.
- **Media** (`voiceid_page.rs` `media_tab`, new `split` argument):
  - Wide: the video (column width, at most 60 % of the height) and the player area, scrolling, on the left; the view switch and its part, scrolling, on the right.
  - Narrow: unchanged.
- **Floating overlay** (`src/overlay.rs`):
  - The bar is 30 px. Its buttons, left to right: A−, A+, lock, × (`buttons`). Hit-testing is in `zone`: buttons first, then the edges (6 px) and corners (18 px) that resize, then the bar that moves.
  - Double-click on the bar (`WM_NCLBUTTONDBLCLK`): `reset_place` puts the overlay at the bottom centre of its monitor, keeping its size.
  - New setting `hide_controls` (on when missing). The controls fade in or out (0.25 per 50 ms tick) while the mouse is over the window. The lines then no longer keep clear of the bar, so the overlay doesn't change height on hover.
  - Locked: hovering shows only the lock, which is the one spot that is not click-through.
  - Unlocked with hide off: as before, 0.6 idle and 0.85 on a handle.
- GUIDE.md: The window (Wide and Narrow), Overlay (buttons, hover mode, unlocking), Transcript, Settings and Troubleshooting. README has 1.0.12 notes.

## Verification (laptop, 2026-12-05, CPU build, no CUDA)

- `Build-Salin.ps1` builds 1.0.12 (LIBCLANG_PATH set as in earlier notes).
- `cargo test --release`: 95 passed, 0 failed, 13 ignored.
  - New tests: `wide_layout_and_divider_limits`, `divider_drags_and_resets` (drag by 120 px, then a double-click puts it back) and `overlay_zones` (buttons, edges, corners, bar, locked, 200 %).
  - Extended tests: `every_page_draws_headless` (now in Wide and Narrow, overlay on and off), `page_tabs_draw_headless` (Media in Wide where it fits) and the old-settings tests.
- `overlay_preview` with `SALIN_PREVIEW_CONTROLS`: the bar, buttons, frame and grip when unlocked, and only the lock when locked.
- The app on screen, from the test folder (`target\uitest`, own settings), at 1280 × 800:
  - Live in Wide with the overlay off: captions left, settings right.
  - Live with the overlay on: one column.
  - Media in Wide: player left, Speakers right.
- **Not tested by hand** (it needs the mouse on Franz's screen): hovering over the real overlay window, the fade, clicking its buttons, resizing by its edges, the double-click reset, and dragging the divider with the mouse (the drag and the double-click are covered by the headless test).

# Salin 1.0.11 — one page at a time, Gemini built in

## What changed in 1.0.11 (Franz, 2026-12-05)

Requests:
- "Redo the app so it's just one panel … the tab stays … narrow it down to 2 or 3."
- "Three tabs but only one panel presentation at all times."
- "Make the gemini branch the main branch, hide the Whisper vs race under developer mode, and write the results of the test into the feature."

- **Branch**: 1.0.11, made from gemini-test (which holds all of 1.0.10 plus Gemini). `main` still has only the initial commit and was not touched; the numbered branches are the release line.
- **One page per tab** (new `src/tabs.rs`; `src/dock.rs` removed): Live, Media, Guide (Ctrl+1/2/3).
  - Live (`app.rs` `live_page`) has the transcript box (or a note while the overlay is on), then flow sections grouped as Translation, Subtitle overlay and App.
  - Media (`voiceid_page.rs` `media_tab`) has the video at most 45 % high, then one scroll: player area, a `MediaView` switch (People, Speakers, Map, Matching, Songs) and that part.
  - Settings saves `tab`, `media_view` and `developer_mode`. The old `dock` key is ignored, and unreadable values fall back to their defaults.
  - UI text and GUIDE.md now name places as "Media > Speakers" and "Live > Engine". The "→" arrow shows as a box in Salin's font, so the Guide's arrows became ">".
- **Engine**: new `EngineChoice::Auto` (default for new settings), settled at Start by `events::automatic(cuda build, whisper ready, key set)`. Race is offered only in developer mode; a saved Race outside it runs as Automatic.
- **Race verdict** (`race::phrase_lead` / `race::verdict`): every three-word phrase both engines showed (live or finished) and which showed it first. The median and count are shown, with a verdict from 20 shared phrases on, and **Use Whisper / Use Gemini**. The First words and Caught up columns were dropped from the window (they stay in the CSV), because they did not compare like with like.

## Verification (laptop, 2026-12-05, CPU build, no CUDA)

- Build-Salin.ps1 (full): builds. `cargo test --release`: 92 passed, 0 failed, 13 ignored.
  - New tests: tabs, a 1.0.10 settings file, `automatic`, phrase verdict, and every page and Media part drawn headless.
  - Removed: the 5 dock tests.
- The app on screen, from a test folder (`target\uitest`, own settings): the Live and Media pages, drawn correctly.
- **Not tested**:
  - Gemini or Race in the new layout with real audio.
  - Dragging a lane piece onto a card on the new Media page by hand.

# Salin gemini-test — Gemini Live Translate trial (throwaway branch, not for merging)

## What this branch adds (Franz, 2026-12-05: see whether Gemini is faster than Whisper)

- **Settings → Engine → Engine**: Whisper (on this PC, as before), **Gemini Live Translate (cloud)**, or **Race: both side by side**. Saved as `Settings.engine` (Whisper when missing). While a cloud choice is picked, the panel says in amber that the PC's audio is sent to Google.
- **API key**: read only from the `GEMINI_API_KEY` environment variable (user or system); never saved, logged or shown. Errors have the key replaced with ***.
- **Gemini engine** (`src/gemini.rs`): WebSocket to `gemini-4-live-translate` (v1beta BidiGenerateContent), 100 ms blocks of 16 kHz 16-bit PCM, target English. The translated speech is ignored; its text (outputTranscription) is the live line, and a line is finished on turnComplete/generationComplete/interrupted, after 1.2 s with no new words, or at a sentence end once it is over 90 characters. Session resumption is asked for (retried without it if the setup is refused); goAway or a closed connection reconnects with the handle (3 tries). No VoiceID names on Gemini lines.
- **Race** (`src/race.rs`): the captured audio is copied to both engines; capture starts only when both are ready. Lines show as `[Whisper] …` / `[Gemini] …`; only Gemini's live line is shown. Silero VAD marks stretches of speech; per engine the Translate tab shows **First words** (speech starts → first text of a new line) and **Caught up** (speech ends → last text for it, before the next speech), median and 90 %, plus **Save race CSV…** (every event with its time).
- New dependencies: tungstenite 0.30 (rustls, webpki roots), base64 0.22.
- Verification (laptop, 2026-12-05, CPU build): Build-Salin.ps1 builds; `cargo test --release`: 93 passed, 0 failed, 12 ignored (new: setup message shape, PCM encoding, server message reading, line building, key scrubbing, race delays). **Not tested: a real Gemini connection** (no API key on the laptop), the app on screen. The message format comes from Google's docs; whether transcript pieces are new words or the whole line so far was not documented, so both are handled. Real-clip test: `GEMINI_API_KEY=… SALIN_TEST_WAV=clip.wav cargo test --release gemini_on_a_real_clip -- --ignored --nocapture`.
- Fair race: on the laptop Whisper runs on the CPU at 3–4× real time, so its times there are not meaningful; race on the NVIDIA desktop.
- **Fix (2026-12-05, after the first desktop test showed no Gemini text):** Gemini sends its JSON in **binary** WebSocket frames; they were ignored after the setup, so no text ever came. Now read as text. `echoTargetLanguage` is on, so English speech is shown too (as Whisper does) instead of Gemini staying silent.
- **First real Gemini run (laptop, key set):** an 11 s English TTS clip came back as two lines, each piece about 1 s behind the speech; the last words arrived 1.3 s after the clip ended. Pieces are new words only (not the whole line). No turnComplete was sent during continuous speech, so lines end at a sentence end (long lines) or after 1.2 s with no new words.
- **Race wiring checked** (new ignored test `race_plumbing_with_real_whisper`: real Whisper Medium on the CPU and the real speech detector, a stand-in for Gemini): all 4 Whisper lines came through with their [Whisper] marks. Franz saw no Whisper lines in Race on the desktop; not reproduced here.
- **Race in the real app (laptop, 2026-12-05):** salin.exe from a test folder (target\racetest, own settings) with debug switches: Race, real Gemini, Whisper Medium on the CPU, a 11 s speech WAV fed in place of the PC's sound. Gemini's first text 4.5 s after start, its lines done 0.5 s after the speech; all 4 Whisper lines came (CPU, 20–28 s). The desktop's blank Race was most likely the build before the binary-frame fix. Gemini lines now end after 2 s without new words (1.2 s cut them mid-sentence, as pieces come about once a second).
- **Debug switches** (environment variables, this branch only): SALIN_DEBUG_AUTOSTART=1 starts on the first frame; SALIN_DEBUG_WAV=<16 kHz mono WAV> is used instead of the PC's sound; SALIN_DEBUG_EVENTS=<file> writes every event the window gets (with the lines' text) to that file.

# Salin 1.0.10 — Salin Setup

## What changed in 1.0.10

- **Salin Setup** (new `installer/`, Franz: one-click installers for a regular user; the only choice is the folder; nothing specific to his drives). `salin_setup.exe` packs salin.exe and libmpv-2.dll, downloads ggml-medium.bin and silero_vad.onnx into `<folder>\models` from the same pinned URLs and SHA-256 as src/model.rs, installs the Visual C++ runtime when missing (Windows asks permission once; the setup exe has its own C runtime built in, installer/.cargo/config.toml), makes shortcuts and remembers the folder (HKCU\Software\Salin). Salin keeps settings, models and VoiceID beside salin.exe, so the folder holds everything; Setup never touches settings.json or voiceid. Unattended: `salin_setup.exe --folder <folder> [--report file] [--no-shortcuts]`. installer/src/setup_core.rs is the same file as in Bakal's and Lalim's installers. Install-Salin.ps1 / Uninstall-Salin.ps1 (the build-from-source path) are kept unchanged.
- **The packed salin.exe is the laptop's CPU-only build** (no CUDA Toolkit on the laptop): live translation lags on any PC. A CUDA build packed on a PC with the CUDA Toolkit fixes that (build Salin with Build-Salin.ps1 there, then the installer).
- Verification (laptop, 2026-12-05, CPU build): Build-Salin.ps1 builds 1.0.10; the installer builds. Unattended test install into a scratch folder: program files, speech model and speech detector downloaded and SHA-256 checked (Visual C++ runtime already there, shortcuts off for the test). The installed salin.exe was started on a separate hidden desktop and was still running after 15 s (it wrote its settings.json beside itself). Not tested: the GUI's Install button by hand, shortcuts, an NVIDIA PC. cargo test not run (Salin's app code unchanged).

# Salin 1.0.9 — tray icon

## What changed in 1.0.9

- **Tray icon** (new `src/tray.rs`, Franz: on/off for live translate in the tray, minimize to the tray, right-click closes everything). Built on Windows' own tray support (Shell_NotifyIconW, windows-sys feature `Win32_UI_Shell`); no new library. `raw-window-handle` 0.6 (already in Cargo.lock through eframe) is now a direct dependency, used to read the main window's HWND.
- **Left-click** opens a GDI-drawn panel beside the icon, on the taskbar's side, inside the work area of the icon's monitor and at its DPI: a **Live translate** switch (Off → Start, Starting/On → Stop, Stopping does nothing; disabled without a model), the status line, and **Show full app**. It closes when it loses the focus or on Esc; a click on the icon right after it closed leaves it closed. **Right-click** shows one item, **Close**: it stops translation and sends `ViewportCommand::Close`, so `on_exit` saves settings and removes the icon, as the window's × does. The icon is gold while live/starting and grey while off; the tooltip says which.
- **Minimize to the tray** (Settings → Tray, `Settings.minimize_to_tray`, on when missing). "In the tray" means minimized with `WS_EX_TOOLWINDOW` (no taskbar button, not in Alt+Tab), not hidden: a hidden eframe window stops calling update(), and subtitles reach the overlay through update(). Checked first with an off-screen eframe 0.29.1 probe: about 24 updates per 2 s normal, minimized and minimized as a tool window; 0 when hidden.
- Threads: "salin-tray" (icon, panel, menu) never waits for the main window; "salin-window" polls `IsIconic` every 150 ms, swaps the style (hide, change, show minimized) and brings the window back for Show full app (hide, remove the style, SW_RESTORE, SetForegroundWindow while Salin's panel is in front). The app writes the live state into `TrayState` every frame and takes the switch and Close requests. If the icon can't be added, minimizing keeps the taskbar button and the window shows a warning.
- GUIDE (new section "Tray icon", in `guide_has_the_main_sections`), README 1.0.9 notes.
- Verification (laptop, 2026-11-29, CPU build): `Build-Salin.ps1` builds 1.0.9. `cargo test --release`: 85 passed, 0 failed, 11 ignored (new: panel parts fit and don't overlap at 100–200 %, icon picture, switch rules, panel placement for a taskbar at the bottom, left, top and hidden; settings: an old file gets minimize_to_tray on). Launched salin.exe on a separate hidden desktop (not on Franz's screen): main window, overlay, tray window and panel created; minimizing kept the taskbar button there (that desktop has no taskbar to put an icon in, so this is the fallback); WM_CLOSE while minimized exited cleanly (exit code 0). settings.json was put back afterwards.
- Not tested here (needs Franz's real screen): clicking the icon, the panel, the switch, Show full app, Close in the menu, and the window leaving and coming back to the taskbar. First check on the desktop.

# Salin 1.0.8 — captions keep their size

## What changed in 1.0.8

- **Caption text never shrinks** (`src/overlay.rs`, Franz: text was much smaller with many lines and much bigger with few). The shrink-to-fit in `draw_lines` is gone; lines are always laid out at the chosen size.
- **The overlay grows instead**, and shrinks back when the room is no longer needed. `BASE` is the size and place the user gave it (this is what is saved); `LAST_SET` is the rectangle the overlay last gave its window, so `follow_user` can tell a move by the bar (the user's rectangle moves with it) from a resize by the grip or a DPI change (that becomes the user's rectangle). `needed_height` lays the lines out against a bottom edge at 0; `grown_rect` grows downwards when the user's rectangle is centred in the top third of its monitor's work area, upwards in the bottom third and both ways in the middle, clamped to the work area. While a move or resize is under way the window keeps its size. Place, size and picture are set together by `UpdateLayeredWindow` (`pptDst` + `psize`).
- When even the whole work-area height is not enough, the oldest lines reaching past the top are left out; the newest line always stays.
- Overlay tab hint, Size tooltip, GUIDE and README updated.
- Verification (laptop, 2026-11-29, CPU build): `Build-Salin.ps1` builds 1.0.8 (LIBCLANG_PATH pointed at a libclang.dll already under E:\dev\toolchains, as Visual Studio's Clang tools are not installed). `cargo test --release`: 81 passed, 0 failed, 11 ignored. `overlay_preview` at 900×300 and 900×90: the same text size in both. Not tested here: the live window growing and shrinking on screen (no test windows on Franz's screen); first check on the desktop.

# Salin 1.0.7 — overlay handle

## What changed in 1.0.7

- **Overlay handle back** (`src/overlay.rs`, Franz: the unlocked overlay was in the way all the time). Unlocked, the overlay no longer catches the mouse everywhere (the full-window alpha-1 fill is gone). Only a 22 px move bar along the top and an 18 px resize grip in the bottom-right corner (both × display scale, from `GetDpiForWindow`) catch it; the rest passes clicks through. Resizing from the four edges is gone; the grip resizes width and height.
- How: `tick()` (50 ms timer) sets `WS_EX_TRANSPARENT` unless the cursor is on a handle or a move/resize is under way (`MOVING` between WM_ENTERSIZEMOVE/WM_EXITSIZEMOVE, or the grip drag). HTTRANSPARENT alone only passes clicks to windows of the same thread. WM_CAPTURECHANGED ends a grip drag; locking during a drag ends it. Unlocked, the text shrinks to stay clear of the bar.
- Known limits: the hover check runs every 50 ms, so a click in the first 50 ms after the cursor reaches a handle can go through to the window underneath, and a click in the first 50 ms after it leaves a handle can be caught by the overlay instead of the video. The minimum size (240 × 60 px) does not grow with display scale, so at 200 % the bar and grip fill a minimum-height overlay.
- Branch: 1.0.7 is 1.0.6's commits plus this change. The uncommitted 1.0.6 work in progress (see below) was set aside with git stash while building and put back on 1.0.6 afterwards; it is not on 1.0.7. Merging 1.0.7 and 1.0.6 later will conflict in README.md, GUIDE.md, src/app.rs and this file.
- Not changed (seen while working): `initial_rect` uses `GetDpiForSystem`, so the default size is off on a second monitor with a different scale.

# Salin 1.0.6 — work in progress (handed off 2026-11-29)

Not finished. Franz asked to save the work here and continue in a new thread that uses the subagents (audit, advisor).

## What 1.0.6 is (agreed with Franz)

- **Music switch** Off / On / Auto (Translate tab, saved as `Settings.music`, shared with the engine through an `AtomicU8` so a change applies at once). Auto: voice isolation judges how much of the last 4 s is music, every 3 s; a song already in the library also switches it on. The top bar shows "♪ Music mode · Song N".
- **Music mode** (`src/engine.rs` `MusicWorker`): the last 45 s of sound are kept; the singing is separated from the music in 5 s blocks (`music::VocalStream`), cut into lines by Silero VAD on the voices, and written out by Whisper Large-v3 when installed (else the model in use). Lines start with ♪. Speech phrases are dropped while it is on. Sung lines: no-speech limit 0.85, ♪ notes stripped (`clean_lyric`), whole looped lines (up to 24 words) kept once, at most 8 tokens a second + 24 (stops loops and their retries).
- **Song library** (`src/songs.rs`): one file per song, `songs\song-N.json`: landmark fingerprint (6 bytes a number, base64) and the lines with their times and takes. No sound. "Song N" names. A line shows the wording heard most often; two agreeing takes = settled; a hand edit is always shown and never replaced. Damaged files are renamed `.damaged.json` and reported.
- **Live tracking** (`src/music.rs` `SongTracker`): records a new song (kept after 2 lines with words and 20 s), recognises a known song from 5–8 s of sound (checked every 2 s), shows its saved lines on time, re-hears unsettled lines when idle, joins a recording into a known song when it turns out to be one, ends a song after 4 s of silence.
- **Get lyrics** (`src/lyrics.rs`): for a file open under Media, in the background without playing it: fingerprint, isolate, find lines (the library's own lines first), 3 decode passes (GPU: beam full window / greedy / beam with some music; CPU: greedy / greedy with some music / beam), save to the library.
- **Songs tab + lyrics row under Media** (`src/songs_page.rs`): list (settled count, heard count), rename, edit lines (double-click, ↺ undoes an edit), delete with Undo, Save LRC/SRT. Under Media: Get lyrics with progress/Stop, "Save beside the file" (.lrc for audio, .srt for video; asks inline before replacing), "Write into the file" (lofty; MP3/FLAC/M4A/OGG/Opus/AAC; the original is copied to `<file>.salin-original` first unless one is already there).
- Dock: new `PanelTab::Songs` (bottom quarter). Layouts saved before 1.0.6 get it; a 1.0.6 layout with it closed stays closed (`songs_tab` marker).
- New dependency: `lofty 0.25.5` (MIT OR Apache-2.0) for writing lyrics tags.

## Verified so far (laptop, CPU build, no CUDA)

- `cargo test --release`: 81 passed, 0 failed, 10 ignored (before the last edits to the engine test; rerun).
- New unit tests: fingerprint finds a song and its place from an 8 s noisy, quieter clip; other music, hiss and silence do not match; 4 min fingerprint under 150 KB; part-of-song prints equal the whole song's; takes settle, edits win; joining a later recording; library save/load/damaged file/delete/Undo; LRC/SRT; tracker records a song then recognises it within 8 s and shows the due line on time with plays = 1; short music not kept; Auto detector on/off; vocal blocks in order; dock layouts; Songs tab and lyrics row draw headless at 3 sizes.
- Real models (ignored test `lyrics::tests::get_lyrics_on_a_real_song`): a made-up 26 s "song" (Windows TTS voice over synthetic chords and beat), Whisper Medium on the CPU, isolation and Silero: all 4 lines word-perfect and settled; 79 s for 26 s of song (about 3× its length); a second run found the same song (offset 0) and finished in about 2 s. Found and fixed on the way: a release-build u64 underflow in the first recognition check, a self-match during recording that counted an extra play, and Whisper looping a 10-word line 18 times (66 s for one line) before the token limit.

## Not done yet

- **Live Music mode FAILS its end-to-end test** (`engine::tests::music_mode_live_twice`, Medium on the laptop CPU): the first play wrote out 2 of 4 lines correctly, but each sung line took about 26 s (7.6× real time, against about 5.5 s a line in Get lyrics with the same decoding; cause not found yet). While Whisper works, the worker loop is blocked, so the tracker missed the 6 s of silence between the two plays and did not recognise the second play: it was recorded into the same song as new lines (Song 1: 3 lines, plays 0). To fix: find why live lyric decoding is so slow; let silence detection and recognition look at all the sound since the last check (or run the tracker outside the Whisper loop) so long decodes cannot hide a song's end or start. Run it: SALIN_TEST_MODEL (ggml-medium.bin), SALIN_TEST_SONG (16 kHz mono WAV), SALIN_TEST_MODELS (folder with silero_vad.onnx and both spleeter files), optional SALIN_TEST_MUSIC=auto.
- **Advisor review of 598d763 (not fixed yet; fix these first):**
  1. Undo can lose a deleted song: `Library::create` reuses the highest id, so a new song can take a deleted song's number and `restore` fails after `deleted.pop()`. Use an id counter that only goes up (count Undo songs and song-N files too); push the song back if restore fails.
  2. Two different known songs can be merged and one file deleted: the `Some(_)` arm in `SongTracker::recognise` joins even when the current song is itself known (crossfade A to B). Join only when `!c.known` and the recording's own prints line up at that offset; else finish and `start_known`.
  3. A repeated chorus can make it resync to the earlier chorus and store takes on the wrong lines; it also sets `known` on a recording matching itself. Prefer the offset nearest the current origin; resync only after two checks agree; never set `known` there.
  4. A kept recording matches itself, so joining into a known song rarely triggers: pass `skip = c.id` while `!c.known`.
  5. Save LRC/SRT opens the blocking file dialog while the Songs tab holds the library lock, so live translation stops: drop the lock first.
  6. A hand edit is remembered by line index; lines inserted meanwhile make it land on another line. Remember (start, end).
  7. Auto can stay in Music mode after a known song ends (place past the covered end, "expected" false), and all speech is dropped meanwhile. Count past-the-end or 2×LOST_AFTER misses as lost.
  8. **Needs Franz's decision:** lines are stored translated (Auto/Always English), so a Japanese song is saved, exported and written into tags in English, and takes from different modes never agree. Option: transcribe for the library, translate only on screen, store the language per take.
  9. Write into the file: `save_to_path` on the whole file rewrites every tag lofty read (unknown frames can drop); saving only the primary tag changes less. When an old .salin-original exists, no new copy is made: say so before writing. It runs on the UI thread (freezes on big files). The tag text includes [ti:Song N].
  10. Smaller: a failed isolation on a retake is not reported; one Whisper error on a sung line ends the session (report and skip instead); status forced back to "Listening" after loading Large-v3; the Media row needs a repaint when the match result arrives; `media_file` was inserted under `cleanup`'s doc comment.
  - Still to do after fixing: audit, then advisor, on the final diff.
- Docs: GUIDE.md section "Songs and lyrics" (and add it to `guide_has_the_main_sections`), README 1.0.6 notes, THIRD_PARTY.md (lofty). Version line in README/Cargo.
- Not checked: on screen, a real song, Large-v3 (not on the laptop), the CUDA build, Write into the file on real MP3/FLAC/M4A files, Auto on real content (talk shows with background music).
- Local build note: the laptop needs LIBCLANG_PATH=E:\dev\toolchains\tmp\libclang\libclang-18.1.1.data\platlib\clang\native (no Visual Studio Clang tools installed).

# Salin 1.0.5 — build status

## What changed in 1.0.5

- **Model choice** (`src/model.rs`): `WhisperModel` (Medium, LargeV2, LargeV3; saved as `Settings.whisper_model`, Medium when missing). `WHISPER_LARGE_V2` / `WHISPER_LARGE_V3` are the full-precision GGML files from the same pinned `ggerganov/whisper.cpp` revision as Medium, with their SHA-256 from the Hugging Face listing. `start_download` now fetches whatever is missing of the chosen model and `VAD` through `start_models_download`. `model_path`, `model_is_ready`, `MODEL_FILE` and `MODEL_SIZE_LABEL` are gone; `SalinApp::new` takes only the data folder. Settings → Engine → Model is a `controls::dropdown_row` (disabled while downloading); a change applies at the next Start.
- **Speech detector** (`src/vad.rs`, new): Silero VAD v6.2.3 (MIT) through ONNX Runtime on the CPU, stateful, 512-sample chunks with 64 samples of context, start at 0.5 and keep at 0.35. `PhraseSplitter` has a `Detector` (Loudness as before, or Silero) and frames of the detector's size; a detector error switches to loudness and the worker shows a warning. The worker warns when the detector file can't be loaded. Existing installs see the 2.3 MB file as missing and press Download model once (the Whisper file already there is skipped).
- **Decoding** (`src/engine.rs`): finished lines use beam search (5) in the CUDA build; greedy on the CPU and for live lines. Live lines: every max(0.5 s, 2 × the last live pass) instead of 1.2 s, from 1 s of speech instead of 1.5 s, while finished lines run below 0.6× real time (was 0.45×); in the CUDA build live lines use the short audio window too (finished lines keep the full 30 s window).
- **Loops**: `collapse_repeats` keeps once any run of the same 1–8 words repeated 4+ times; a segment equal to the one before is dropped.
- Docs: GUIDE.md **Speech model** section, Speed and Troubleshooting notes; THIRD_PARTY.md (Large models, Silero VAD).
- Tests: `repeated_loops_are_kept_once`; ignored real-model tests `vad::tests::silero_runs_on_real_model` and `engine::tests::vad_splitter_on_real_model` (`SALIN_TEST_VAD`, optional `SALIN_TEST_WAV`); `wav_end_to_end_at_real_time` uses `SALIN_TEST_VAD` when set. `guide_has_the_main_sections` expects Speech model.
- Verification (laptop, 2026-11-28, CPU build; the laptop has no CUDA): `Build-Salin.ps1` built 1.0.5 (CPU only); `cargo test --release`: 67 passed, 0 failed, 9 ignored. Real models: `silero_runs_on_real_model` (silence ≤ 0.009, steady tone ≤ 0.135, a TTS speech recording 202 of 295 chunks speech) and `vad_splitter_on_real_model` (tone and silence: no phrases; the recording: three phrases at its sentence ends) passed; `wav_end_to_end_at_real_time` with Whisper Medium on the CPU and added noise gave three correct lines cut at sentence ends with the detector, two lines cut mid-sentence without it. Not checked: the CUDA build, beam search on the GPU, Large-v2/v3 (not downloaded on the laptop), non-English speech, on screen.

# Salin 1.0.4

## What changed in 1.0.4

- **The half and two quarters** (`src/dock.rs`, Franz): `DockState.panels` is now three panels (0 the half, 1 the top quarter, 2 the bottom quarter), with `split` (the half's width), `split_quarters` (the top quarter's height) and `half_right` (which side the half is on). `rects` lays them out; two dividers (`one_divider`); ⇄ after the half's + and a right-click item swap the sides. `PanelTab::home`: Media → half, People/Speakers/Map/Matching → top, the rest → bottom. Default split 0.5.
- **Old layouts**: `DockState` deserializes through `SavedDock`, so 1.0.3's two halves load (left half → the half, right half's tabs → the quarter each belongs in, front tab and divider kept). `Settings.dock` uses `dock::lenient`: an unreadable layout gives the default, never a damaged settings.json.
- Tests: `two_halves_from_1_0_3_load`, `half_and_quarters_split_swap_and_fill`; `dock_draws_and_wraps_headless` draws all three panels with the half on each side; `every_tab_draws_in_both_halves_headless` puts every tab in each panel, half on the left and the right.
- Verification (laptop, 2026-11-28): `Build-Salin.ps1` (CPU build; no CUDA toolkit on the laptop; LIBCLANG_PATH set to an existing libclang.dll); `cargo test --release`: 66 passed, 0 failed, 7 ignored. Not checked: on screen.

## What changed in 1.0.3

- **Two halves** (`src/dock.rs`, new): Lalim 1.0.15's dock (`src/dock.rs` there) cut to two panels split by one vertical divider. `PanelTab` (Media, People, Speakers, Map, Matching, Translate, Overlay, Transcript, Settings, Guide), `DockState` (tabs per half, front tab, divider as a part of the width, focus; saved as `Settings.dock`; a half filling the window is not saved). Tab rows wrap instead of hiding tabs. Drag a tab to the other half's row, right-click Move to / Fill window / Close, + menu, double-click to fill. Transcript is left out of the rows while the overlay is on. The old tab bar, `Tab`, `COLUMN_WIDTH` and the 1.0.2 wide/narrow VoiceID switch are gone. Window: 1280 × 800 by default, at least 760 × 480 (a saved size below that, such as 1.0.2's 400 × 640, falls back to the default).
- **Scaling** (`controls::flow_sections`, `column_count`, `split_columns`): a page's sections go into as many columns of at least 320 points as fit (up to 4), split in order so the tallest column is as short as possible (by the heights drawn last frame). Used by Translate, Overlay, Settings, Speakers and Matching. People: card grid (cards at least 190 wide) with the details 340 wide beside it when there is room. Map: as big as the panel allows (up to 900). Guide: contents column beside the text (text at most 820 wide) from 620 wide.
- **VoiceID page** (`src/voiceid_page.rs`): `show()` is split into `tick()` (jobs, finder, play queue, keys; every frame) and `media_tab`, `people_tab`, `speakers_tab`, `map_tab`, `matching_tab`. Keys (`Keys { media, people }`): Ctrl+Z, Delete/Backspace, C, F2, 1–9, Esc, plus the player keys while Media shows. Number n gives the selection to card n (a new card past the last one); with only a marked part, adds the part. Cards are deleted at once with an undo step (no confirm). Collections are chips (drop a card to move it, double-click to rename, right-click Rename/Delete). Cards: drag to a collection, double-click/F2/✎ rename in place, 🗑 delete, right-click menu; drop pieces or a speaker on a card to give/pair; "Drop here for a new person" while dragging.
- **Lanes** (`src/speakers.rs`): one selection (`selected`, also the map's circle) replaces `selected_piece` and `map_selected`. Click selects and seeks, Shift/Ctrl adds, double-click plays, drag a piece body = `PieceDrag` (to a lane: move; to a card: assign), drag a lane name = `SpeakerDrag` (to a card: pair; to a lane: merge), edges resize as before. `toolbar()` over the lanes. New `cut` (at the playhead, 0.1 s from either edge; the selected pieces under it, else all under it), `delete_chosen`, `assign` (to the card's lane, pairs a whole speaker, else a new lane), `pair` (joins the card's lane if there is one), `rename_group` (renames the card when paired), `give`. Speech given to a card is queued while another clip is being made. `Undo` steps (lanes snapshot, deleted card, card name, deleted collection, collection name), 60 kept. `new_group` never reuses an id in use. Speakers tab sections use `flow_sections`; group rows get rename, Give to, 🗑.
- `controls::rename_box`: the in-place name box (Enter or click away keeps, Esc cancels).
- Tests: `dock` (move/close/reveal, sanitize and JSON, split and fill, headless draw with wrapping rows and a hidden front tab), `sections_flow_into_balanced_columns`, `cut_delete_and_undo`, `assign_and_pair`, `drag_piece_to_another_lane_headless`, `page_tabs_draw_headless` (all five VoiceID tabs from 300 × 200 to 1920 × 1080, nothing wider than its panel from 380 up), `numbers_give_pieces_and_undo_brings_cards_back`, `every_tab_draws_in_both_halves_headless` (the whole window, every tab in each half, 760 × 480 to 1920 × 1080). The lanes test now expects click = select and seek, double-click = play.

# Salin 1.0.2

## What changed in 1.0.2

- **The window never changes size or shape by itself.** The VoiceID tab no longer grows the window and shrinks it back (`fit_window_to_tab` and `VOICEID_WINDOW` are gone). Leaving VoiceID still pauses its player.
- **The window opens the way it was left**: `Settings.window_size` (points, while not maximized) and `Settings.window_maximized`, read in `main.rs` before the window opens. A missing or unreasonable size falls back to 400 × 640. The minimum is still 340 × 420.
- **Translate, Overlay, Settings and Guide** keep a 560-point column at the same left edge (`COLUMN_WIDTH`), so a maximized window no longer stretches them.
- **VoiceID adapts to the window**: from 900 points wide the side panel sits beside the player; below 860 the video stays on top and the controls, timeline, lanes and side tools scroll under it at full width. The 40-point gap stops it flickering between the two. In the narrow layout the transport wraps (volume under the file name, speeds on their own row) and the wheel over the timeline or lanes zooms without scrolling the page.
- **Subtitle overlay**: no dashed outline and no "drag to move" hint text. Only the subtitles are drawn, so an empty unlocked overlay can't be seen, but it can still be dragged.
- Tests: the headless page test now also draws 880 × 600, 400 × 560 and 340 × 340, checks nothing is wider than the window, and checks the wide/narrow switch and its gap. New `saved_window_size_is_used_only_when_sensible`.


# Salin 1.0.1

## Build speed (1.0.2, 2026-11-27)

- [Claude] `Build-Salin.ps1` remembers which CMake generator built CUDA on this PC (`target\salin-cuda-generator.txt`) and goes straight to it next time. On the desktop the Visual Studio generator always fails (no CUDA Visual Studio integration) and Ninja works; before, every build tried Visual Studio first and cleaned Whisper twice, so each build compiled Whisper's CUDA code from scratch (10+ minutes). Now the Ninja-built Whisper is kept. If Ninja fails later, the marker is removed and the old order runs (Visual Studio, then Ninja, then CPU).
- Checked on the desktop in a separate clone: first build 8.5 min (Visual Studio failed, Ninja built, marker written), second build after a source change 1.0 min, both "Backend: NVIDIA CUDA".

## What changed in 1.0.1

- **Find speakers** (`src/diarize.rs`): pyannote segmentation 3.0 (MIT, ONNX by sherpa-onnx, 6 MB, SHA-256 checked) on 10 s windows (step 5 / 2.5 / 1 s for Fast / Normal / Fine), WeSpeaker voiceprints per local speaker (overlap frames left out when ≥ 1 s of clean speech remains), average-linkage clustering on cosine distance with a nearest-neighbour chain (merge tree made once; cut at a distance from Strictness or at a fixed speaker count; more than 3000 voiceprints are grouped from an even sample), frame-by-frame stitching as in sherpa-onnx's `speaker-diarization-onnx.py`, then pieces with Fill gaps / Shortest / Padding / Smallest (small speakers go to Unsorted). Overlaps are reported separately.
- **Voice isolation** (`src/isolation.rs`, `src/dsp.rs`): Deezer Spleeter 2-stems (MIT, ONNX by sherpa-onnx, two 39 MB files, SHA-256 checked). 16 kHz → 44.1 kHz windowed-sinc resampling, 4096/1024 STFT, both networks, soft mask v²/(v²+m²), inverse STFT, back to 16 kHz, in 20 s blocks with 1 s margins. Strength blends the rest back. Used for Find speakers, clips (marked parts and speakers), Test, the "Voices only" preview and, with **Remove music before naming** (Matching, on by default, needs the models), live naming in the engine.
- **VoiceID page** (`src/speakers.rs`, `src/voiceid_page.rs`): new **Speakers** and **Map** side tabs; **Find speakers** button under the timeline; speaker lanes under the timeline (own waves, striped overlaps, "same voice?" links with Merge, click to play, drag edges, right-click menu: play / move to / add to VoiceID / delete; wheel zooms like the timeline); wave badges on the video; voice map (principal components of the pieces' voiceprints, lasso, click to play); speakers list (play all pieces in turn, Add to VoiceID / New VoiceID up to 2 min of speech, Merge into, "sounds like" hints). A play queue plays a speaker's pieces one after another.
- **Warnings** (`src/voiceid.rs`): odd clips (under 35% like the rest of the card; ⚠ on the card and the clip row), similar cards (over 70%), odd pieces (under 30% like their speaker).
- Settings: `MatchSettings.find` (Find speakers and isolation) and `MatchSettings.clean_live`; older settings files load with the defaults. Settings tab: rows for the two new model groups.
- "Hear: Voices only" writes the cleaned sound to `voiceid\voices-preview-*.wav` and plays it as an extra mpv sound track (`VideoPlayer::add_sound_track` / `select_sound_track` / `remove_sound_track`); deleted when the file closes, on exit, and at start-up if left behind.
- Version 1.0.1 (Cargo.toml / Cargo.lock).

Verification (laptop, 2026-11-27): `cargo test --release`: see the handoff for the counts. Headless UI tests (off-screen egui, simulated pointer events inside egui only): the whole VoiceID page with a file, speakers and cards, every side tab at four window sizes; lanes (click plays a piece, dragging an edge moves its mark, right-click opens the menu); map (a lasso selects the dots). Real-model checks run by hand: isolation of speech over a loud chord (distance to the clean speech 0.147 → 0.034, 0.03× real time); Find speakers on a made-up two-voice conversation with an overlap (2 groups, every turn to the right voice, the overlap found, at Fast / Normal / Fine: 0.018× / 0.030× / 0.065× real time); the finder's own background jobs on a 4:44 live video (sound read 0.7 s, voices cleaned 6.3 s, speakers found 10.5 s, piece voiceprints 0.9 s, regroup 5 ms). Not checked: the new UI on screen (headless testing only), real idol / variety content accuracy, the "Voices only" sound track switching in mpv, the CUDA build, the desktop.

## What changed in 1.0.0

- **VoiceID** (`src/voiceid.rs`, `src/voiceid_page.rs`, `src/voiceprint.rs`): names the speaker of each translated line. VoiceID tab with a media player ported from Itsurang Bakal 1.2.18 (`src/video_player.rs`, libmpv loaded at run time), a waveform timeline (click to seek, drag to mark, drag the I/O markers, wheel zoom, Shift+wheel/middle-drag scroll), Bakal-style person cards with collections, live matching settings, and Test (the whole file through VoiceID, with a coloured band on the timeline). Keys: Space, ←/→ frame, Shift+←/→ 5 s, I, O, P, Esc.
- Voiceprints: WeSpeaker ResNet34 (CC BY 4.0, 27 MB, downloaded from the VoiceID tab, SHA-256 checked) through ONNX Runtime (`ort` 2.0.0-rc.13, the version Bakal uses) on the CPU. Kaldi filter banks computed in Rust (`rustfft`). Only voiceprints are saved (`voiceid\voiceid.json`); a file's sound is read with a second, silent mpv into a temporary WAV in `voiceid\` that is deleted straight away.
- The engine names each finished line (`engine::VoiceSetup`); the overlay draws each line in its speaker's colour; Copy/TXT/SRT write `Name: text`. Translate tab: Speaker names on/off and the collection in use. Settings tab: VoiceID model and card count. VoiceID problems that don't stop translation show in an amber box.
- **Guide tab** and `GUIDE.md` (built into the exe): the full user guide with clickable sections.
- `build.rs`: delay-loads `DirectML.dll` (linked by ONNX Runtime's Windows build, never used) so salin.exe starts without it. `ort`'s `copy-dylibs` is off: with Cargo 1.100's new build folder layout it fails to copy DLLs.
- `Uninstall-Salin.ps1` keeps the `voiceid` folder like the settings (it would have deleted the cards). `.gitignore`: `/voiceid/`, `/mpv/`.

Verification (laptop, 2026-11-27): `cargo test --release`: 34 pass, 4 ignored. Real-model checks run by hand: voiceprints of one Windows voice 0.89–0.91 alike, of two different voices 0.20, about 50–65 ms each on the CPU; mpv sound reading of a WAV, a 44.1 kHz stereo WAV and a 4:44 WebM video (0.8 s). In the running app: VoiceID tab (window grows and shrinks back), Open… dialog, video and waveform, drag-marking, New VoiceID from part, naming, Test (47 lines on a live-performance video), Matching side, Guide tab. **End to end:** two VoiceIDs made from two Windows voices, Start, a clip with both voices played through the speakers: the transcript read "David: Hello everyone, …" and "Zira: Thank you so much, …", and the overlay showed each line in that person's colour. Not checked: real human voices / idol content accuracy, the CUDA build with VoiceID (no NVIDIA GPU here), libmpv on the desktop.


## What changed in 0.1.6

- The overlay is now a native Windows layered window drawn with GDI+ (`src/overlay.rs`), so text and background have real per-pixel transparency and any installed font works. No top bar: drag anywhere to move, drag the edges to resize; a dashed outline shows on hover while unlocked. New settings: overall opacity, font, bold, italic, alignment, text colour and opacity, live-line colour, background style/colour/opacity, outline width/colour/opacity, shadow colour/opacity, line gap. Boxes hug their text; a small overlay shrinks the text to fit. Settings from 0.1.5 still load.
- Compact main window (400 × 640): one column with Translate, Overlay and Settings tabs. While the overlay is on the text is shown only there; with it off, a Transcript tab shows it.
- `src/controls.rs`: Itsurang Bakal 1.2.16's slider row, number box, ↺ reset, dropdown and divider, ported. Every slider and dropdown uses them.

Verification (laptop): `cargo test --release` 17 pass, 2 ignored (real-model test; overlay preview). The overlay drawing was checked with the off-screen preview test (default, no background with outline, one box in Georgia italic, a 320 × 70 overlay). Not checked on screen: dragging/resizing the overlay, lock click-through, the compact window's look.


## What changed in 0.1.5

- Settings are saved in `settings.json` (mode, Manual language, panel side, overlay options, overlay position and size). See README → Settings.
- No console window: release builds are Windows GUI programs. A startup failure is shown in a message box.
- `Uninstall-Salin.ps1` keeps `settings.json`, never deletes the source or `.git` of a Git checkout, stops when Salin is running, and refuses a folder that is not Salin's.
- The version shown by the app, the installer and the build script comes from `Cargo.toml`.

Verification (laptop): `cargo test --release` 15 pass, 1 ignored (the real-model test). `Uninstall-Salin.ps1` tested on throwaway folders (Git checkout, plain install, unrelated folder). Not tested: the settings save/restore in the running app (only the unit tests for load/save, defaults and damaged files).


## What changed in 0.1.4

- **Text was being thrown away (main reason nothing translated).** 0.1.3 decoded overlapping 8 s windows and kept only text that ended inside the first 6 s. Whisper usually returns one segment for the whole window, so almost every line was discarded. 0.1.4 splits the audio into phrases at natural pauses (or at the quietest point once a phrase reaches 7 s) and keeps all of each phrase's text.
- **Speed.** Language detection is no longer a separate full pass on every window; Whisper detects the language inside the translation pass and Salin re-checks it every 30 s. Threads follow the CPU (2 to 8). On the CPU backend the encoder only covers the phrase's own length (`audio_ctx`), about 3× faster. When the engine still falls behind, the oldest waiting audio is skipped so subtitles stay current, and the status line says how much was skipped.
- **Whisper was compiled without optimisation on Windows.** cmake-rs (used by whisper-rs-sys) replaces CMake's Release flags and drops `/O2` with the Visual Studio generator. `Build-Salin.ps1` now sets `CMAKE_C_FLAGS_RELEASE` / `CMAKE_CXX_FLAGS_RELEASE` with `/O2` and rebuilds whisper-rs-sys once (marker: `target\salin-whisper-flags.txt`).
- **CUDA build fixes.** The 0.1.3 script cleared `CMAKE_CUDA_FLAGS` with `''`, which deletes the variable in PowerShell, so the GCC-only `-Xcompiler=-fPIC` still reached MSVC. It now sets a valid MSVC value. `CUDA_PATH` is set from `nvcc.exe` when missing (whisper-rs-sys panics without it). If the CUDA build with the Visual Studio generator fails, the script retries CUDA with the Ninja generator bundled with Visual Studio before falling back to the CPU. Build output is kept in `build-cuda.log` / `build-cuda-vs.log` / `build-cpu.log`, and the last 40 lines of a failed CUDA build are printed. The final line says which backend was built.
- **Subtitle overlay.** An always-on-top, borderless subtitle window at the bottom of the screen, outside the main window. It is see-through using a Windows layered-window colour key (OpenGL window transparency does not work on Windows with this setup). Unlocked: a move bar, border and resize grip. Locked: clicks pass through. Settings → Subtitle overlay: on/off, lock, live line, text size, number of lines, dark box or outlined text, how long text stays.
- **Live line.** While a phrase is still being spoken, its text is shown in grey and replaced by the final line, only when the PC processes audio at under 0.45× real time.
- The top bar shows the backend and speed, for example `CPU · 4.5× real time — too slow`.
- `.gitignore` added (`target/`, `models/`, logs). Without it GitHub Desktop listed thousands of build files as changes.

## Verification (laptop, 2026-11-27)

- `cargo test --release`: 11 unit tests pass, plus 1 ignored real-model test run by hand (phrase splitting, no audio dropped on steady loud audio, click rejection, text cleanup, overlay line handling, existing tests).
- `Build-Salin.ps1` CPU path builds end to end. The Ninja generator build was also checked on the CPU.
- Real model, real time: a 30 s English speech clip produced correct text ("Good evening, and welcome to the news.", "That is all for tonight.", "Thank you, and good night."). On this laptop's Ryzen 7 4700U CPU, Whisper Medium runs at about 3 to 4× real time, so Salin skipped audio to keep up, as designed. The CPU is not fast enough for live Medium; a CUDA GPU is needed.
- Full app with WASAPI loopback: the clip played through the speakers appeared in the transcript and in the overlay over other windows. Overlay transparency was checked against a bright window.
- **Not verified here:** the CUDA build and GPU speed (no NVIDIA GPU or CUDA Toolkit on the laptop), non-English translation (only English Windows voices were available to generate test speech), lock-mode click-through (not tested: Franz closed the test windows).

## Windows build requirements

- Windows 10 or 11, 64-bit.
- Rust 1.85 or newer (edition 2024).
- Visual Studio 2022 Build Tools with **Desktop development with C++**.
- The **C++ Clang tools for Windows** optional component, including the x64 libclang.dll runtime (or `LIBCLANG_PATH` pointing at a libclang.dll).
- CMake available on PATH or bundled with Visual Studio.
- CUDA Toolkit and nvcc for the NVIDIA CUDA build.

## Known limits

- Overlay settings are not saved between launches.
- Capture listens to the default Windows playback mix, not one application.
- No per-application capture, imported media-file transcription, speaker identification or SeamlessStreaming backend yet.

## Installation and local files

- Program: E:\dev\programs\Salin
- Whisper model: E:\dev\programs\Salin\models\ggml-medium.bin
- Normal uninstall preserves models; Uninstall-Salin.ps1 -RemoveModel removes it too.

## License

Salin's original source is MIT licensed. Third-party dependencies and the Whisper model retain their own licenses. See THIRD_PARTY.md.
