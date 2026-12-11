# Salin 1.0.26

A standalone Windows desktop app that listens to PC playback audio (YouTube, videos, anything your PC plays) and shows live English subtitles over your screen, translated locally. With VoiceID, each line can start with the name of the person speaking.

**Full user guide:** [GUIDE.md](GUIDE.md), also built into the app (Guide tab). It covers every feature and grows with each new one.

## 1.0.26: Gemini keeps going, builds don't restart Whisper

- **Gemini no longer stops after a few minutes** with "Overlapped I/O operation is in progress (os error 997)". Salin now reads Gemini's connection without waiting (non-blocking), and if the connection breaks it reconnects to the same session instead of stopping (at most 3 times a minute, then it stops and says why). Each break is in the Console.
- **Builds**: when `Build-Salin.ps1` fails in Salin's own code, it stops and shows the real error instead of wiping the compiled Whisper and rebuilding CUDA (20-30 minutes). Only a failure inside Whisper's own build (CMake/CUDA) still retries.

## 1.0.25: copy that works, and less text on screen

- **Copy on the Console tab** copies the console lines (the bottom bar's Copy used to copy the translation there). Clear, TXT and SRT are hidden on the Console.
- **Right-click Copy** on Console lines (this line or all lines shown), caption lines (this line or all), song lyric lines and VoiceID Test lines.
- **Every copy says whether it worked**: Salin reads the clipboard back, then shows a green "✓ Copied 12 console lines" or a red "✗ Not copied: why".
- **Explanations moved into tooltips**: hover a section title (Engine, Voice, Translate, Music, Overlay, Tray, Developer, Race, Test, Voice map) or a control to read them.
- **Gemini key**: once a key is set up, nothing about it shows under Engine. Change key… and Remove key are under Live > App > Audio and models.
- **Refresh outputs** is a small ↻ at the right end of Voice's Output row.

## 1.0.24: a louder voice, and other sound lowered while it speaks

- **Volume** (Live > Voice) goes up to **200 %**. Above 100 % the loudest peaks are rounded off, so the boosted voice doesn't crackle.
- **Lower other sound while the voice speaks** (on by default): while the voice talks, the other programs (browser, video player…) are turned down in the Windows volume mixer to **Other sound** (30 % by default), and back up about half a second after it stops. The Windows volume itself is never touched. What Salin translates is made up for, so the translation hears the sound as before. Volumes are put back when the voice stops, when translating stops, when Salin closes, and at the next start after a crash; a program whose volume you change meanwhile is left alone.

## 1.0.23: Console and log file, Gemini into any language, one-click tray

- **Console** (developer mode, Ctrl+4): every error, warning and step from every part of Salin (Audio, Whisper, Gemini, Voice, Overlay, Media, Player, VoiceID, Speakers, Songs, Models, Tray, Settings), with the time and the part, with filters, search, Copy and Open log folder.
- **Log file**: the same lines go to `logs\salin-YYYY-MM-DD.log` in Salin's folder all the time (developer mode or not). Files older than 7 days are deleted when Salin starts. A crash is written before Salin closes, with where it happened (for native crashes, the Windows error and the DLL). The Gemini key is never written.
- Problems that used to vanish are now recorded: the overlay failing to start, the audio queue overflowing, mpv's warnings, every Gemini disconnect and reconnect, model download failures.
- **Translate to** (Gemini): translate into any language, not only English, for example English speech into Spanish. The subtitles and the spoken voice use it; speech already in that language isn't spoken again.
- **Tray**: clicking Salin's icon opens the window at once. Start/Stop live translate moved to the right-click menu (with Show Salin and Close).

## 1.0.22: drag a video or sound file onto Salin

- **Drag and drop from File Explorer**: drop a video or sound file anywhere on Salin's window and it opens on **Media**, exactly as with **Open…**. Dropped on Live or Guide, Salin shows Media and opens it there. While a file is dragged over the window, it dims and says what the drop will do.
- Nothing is opened silently or dropped without a word: several files open the first video or sound file and say so; a picture, a document or a folder is not opened and Salin lists the types it opens; in Simple mode (no player) Salin says to open the full app first.
- At start Salin checks that Windows can deliver dropped files to its window, and says so if it can't.

## 1.0.21: a Gemini key of any shape

- **Set up Gemini** accepts Google's newer keys (they start "AQ." and contain a dot). Google's own check decides whether a key works.

## 1.0.20: one build script

- `Build-Salin.ps1` makes the release build that `Install-Salin.ps1` and Salin Setup use. No changes to the app itself.

## 1.0.19: songs in other languages, and only the settings that apply

- **Language checked far more often**: Automatic re-checks the language on every finished line with an NVIDIA card, every 5 s without (it was every 30 s, so a wrong "English" guess stopped translation for half a minute). Always English re-checks too (it kept its first guess all session).
- **Salin says what it is doing**: under Start and under Detected language: listening, hearing speech, writing the line, "Sound is playing, but no speech is heard. For a song, set Song lyrics to On", a song. The language line says how long ago it was checked.
- **Song lyrics switch in Simple mode** (under Translate). A new language mode or language applies at once while Salin runs.
- **Only what applies is shown**: Whisper's model, language mode, song lyrics and speaker names are hidden with Gemini; the Voice is hidden with Whisper and its details while it is off; Set up Gemini is hidden once a key is saved or Whisper is picked; Install model goes once installed; the overlay's settings are hidden while the overlay is off, and a colour while its box, outline or shadow is off.

## 1.0.18: the voice finishes every sentence

- The voice no longer skips ahead when it falls behind (1.0.17 dropped speech after 4 s, which cut sentences off). It finishes every sentence and catches up in the pauses; only 10 minutes behind would it skip, with a message.
- Salin asks Gemini to finish speaking when new speech starts. If Gemini refuses that setting, Salin connects without it and says so; **Voice** shows how often Gemini still stopped its own voice.

## 1.0.17: Voice, Gemini reads the translation aloud

- **Live > Translation > Voice** (and a switch in Simple mode): with the Gemini engine, **Speak the translation** plays Gemini's spoken English in a Google voice, about a second behind the speaker. Pick **Like the speaker** (Gemini copies each voice) or a named voice, the output (speakers, headphones) and the volume. Whisper stays subtitles only.
- **No echo**: while the voice is on, Salin listens to every program except itself, so its own voice is never translated again (Windows 10 version 2004 or newer; otherwise the voice is muted for that session, with a note).
- Speech already in English is not spoken again. (1.0.17 also skipped ahead when the voice fell 4 s behind; 1.0.18 removed that.)

## 1.0.15: new icon, Gemini in Simple mode, easier Google sign-in

- **New icon**: green, yellow and orange sound bars, on salin.exe (desktop and Start menu shortcuts, taskbar pins), the window and the taskbar. The tray icon is the same picture, in colour while live translation is on and grey while it is off.
- **Simple mode has Engine**: Automatic, Whisper or Gemini, with **Set up Gemini…**. PCs without an NVIDIA card can use Gemini (about 1 s a line) without opening the full app; with Gemini, Start works without the Whisper model.
- **Set up Gemini** asks "Do you have a Google account?": **Log in to my Google account** or **Create a Google account**. Either way Google then goes on to the page where the key is made.
- That first step is the one place that says Gemini runs in Google's cloud; the standing amber line under Engine is gone.

## 1.0.14: one colour for every line, only the line being spoken

- The line being spoken has the same colour as the finished lines, in the overlay and in the Captions panel (the separate **Live line** colour is gone).
- **Show only the line being spoken** (Subtitle overlay, in Simple mode and the full app): only the sentence being spoken shows, in the overlay and the Captions panel; a finished line stays until the next one starts. Copy, TXT and SRT still save every line.

## 1.0.13: Simple mode, guided model install, guided Gemini setup

- **Salin Setup** asks only where to install Salin (a suggested folder is filled in) and no longer downloads the speech model, so it finishes quickly.
- **Simple mode** is the page Salin opens on: **Start**, the captions, the overlay's main switches (on/off, lock, hide its buttons, **Keep the box the same size**, text size), Translate, **Install model** and **Full app**. Every part explains itself when pointed at. Simple mode always uses Whisper.
- **Install model** asks whether to install Whisper automatically, then which folder to keep it in (`models` in Salin's folder is suggested; any folder can be picked). All of Salin's models then use that folder.
- **Open the full app** switches to the full app for good; **Live > App > Back to Simple mode** goes back.
- **Set up Gemini** (full app): a step-by-step popup. A Google account is needed (with a link to make one), **Open Google AI Studio** opens the key page, clicking an empty box pastes the copied key, and Salin checks the key with Google. The key is saved in Windows Credential Manager, not in `settings.json`; **Change key** and **Remove key** are under Engine.
- **Keep the box the same size** (overlay, full app and Simple mode): the overlay never grows; with a background, the box fills the whole overlay all the time.

## 1.0.12: Wide layout, an easier floating overlay

- **Wide layout** (the default): **Live** shows the captions in a panel on the left and the settings on the right. While the floating overlay is on, the captions panel goes away and the settings fill the page. **Media** shows the player on the left and People, Speakers, Map, Matching and Songs on the right. Drag the line between the panels to resize them; **↺** at its top (or a double-click) puts it back. **Guide** stays one panel.
- **Narrow layout**: the 1.0.11 one-column pages. Pick it under **Live > App > Window**. Wide also shows one column in a window narrower than 900 px.
- **Floating overlay**:
  - The bar has **A− / A+** (text size), a **lock** and **×** (hide).
  - Any edge or corner resizes it, and a double-click on the bar puts it back at the bottom centre.
  - **Hide the controls until I hover** (on by default) keeps the bar, buttons and frame invisible until the mouse is over the overlay.
  - Locked, pointing at it shows only a lock button, which unlocks it.

## 1.0.11: one page at a time, Gemini built in

- **Three tabs, one page each**: **Live**, **Media** and **Guide** (Ctrl+1/2/3). The page in front fills the window; there are no panels, dividers or tabs to move. The ten old tabs are merged:
  - **Live** has the transcript, Translate, Detected language, Engine, Music, Speaker names, the subtitle overlay's settings, and the app settings (models, tray, developer mode).
  - **Media** has the VoiceID player and lanes, with **People**, **Speakers**, **Map**, **Matching** and **Songs** under it on the same page. Pieces can still be dragged from a lane onto a card.
- **Gemini Live Translate** (from the gemini-test branch) is now a regular engine, next to Whisper. It needs a `GEMINI_API_KEY` and sends the PC's sound to Google while it runs.
- **Automatic engine** (the default for new installs) uses the race results: **Whisper** with an NVIDIA card (in the race it showed the same words 1.4–1.9 s sooner) and **Gemini** without one (about 1 s, against about 20 s a line for Whisper on a laptop processor).
- **Developer mode** (Live → App → Developer) holds the Whisper vs Gemini race. The race now gives an answer: which engine showed the same three-word phrases sooner, by how much, plus **Use Whisper / Use Gemini**.

## 1.0.10: Salin Setup

- **One-click install** on any Windows 10/11 PC: `salin_setup.exe` (from this repository's newest GitHub release) asks only for the install folder, then puts Salin, the VoiceID player's library and the Whisper Medium speech model there, installs Microsoft's Visual C++ runtime if the PC lacks it, and makes desktop and Start menu shortcuts. Running it again updates Salin and keeps your settings, VoiceID cards and models.

## 1.0.9: tray icon

- **Minimize to the tray**: minimizing Salin takes it off the taskbar; it keeps translating, and the overlay keeps showing subtitles. **Settings → Tray** turns this off.
- **Click the tray icon** for a small panel with a **Live translate** on/off switch (the same as Start/Stop) and **Show full app**.
- **Right-click the tray icon** for **Close**, which quits Salin completely: window, overlay, panel and icon.
- The icon is gold while live translation is on and grey while it is off.

## 1.0.5: better translation, fewer made-up lines

- **Pick the speech model** in Settings → Engine: **Whisper Medium** (as before), **Whisper Large-v2** (best translation into English; recommended with an NVIDIA graphics card) or **Whisper Large-v3**. Each is its own checked download, used from the next Start.
- **Speech detector** (Silero VAD, about 2.3 MB, downloaded with the model): lines start and end on real speech instead of loudness, so music and noise are no longer sent to Whisper, quiet words are kept and lines break at real pauses. Salin falls back to loudness, and says so, if it can't be used.
- **Beam search on the graphics card** for finished lines (better translations); the line being spoken refreshes about every half second when the PC is fast enough (it was every 1.2 s), and starts after 1 s of speech instead of 1.5 s.
- **Loops removed**: a word or phrase Whisper repeats four or more times in a row is kept once, and a repeated segment is dropped.

## 1.0.4: one half and two quarters

- **Three panels**: one half fills one side (Media at first); the other side is split top and bottom into two quarters (People, Speakers, Map and Matching on top; Translate, Overlay, Transcript, Settings and Guide below).
- **⇄** beside the half's **+** (or **Put the half on the right/left** in any tab's right-click menu) switches which side gets the half. Both dividers can be dragged; the side and the sizes are saved.
- A layout saved by 1.0.3 opens as the nearest new layout; settings.json is never treated as damaged because of it.

## 1.0.3: two halves, and VoiceID editing you can find

- **Two halves side by side**, split by a vertical divider you can drag (based on Lalim's four-panel dock, with two panels). Every part of Salin is a tab: **Media** (the VoiceID player, timeline and speaker lanes) on the left; **People**, **Speakers**, **Map**, **Matching**, **Translate**, **Overlay**, **Transcript**, **Settings** and **Guide** on the right. Drag tabs between the halves, right-click to move them, close them into the **+** menu, double-click one to fill the window. The layout is saved; **Settings → Reset layout** puts it back.
- **Panels scale like a desktop app**: settings flow into side-by-side columns when a half is wide, cards fill the width in a grid with the selected person's details beside them, the voice map grows with its panel, and the Guide has its contents beside the text. The window opens at 1280 × 800 (or as you left it) and is never resized by Salin.
- **VoiceID editing in the open**: a bar over the lanes shows the selection with **▶ Play**, **✂ Cut** (C, at the playhead), **🗑 Delete** (Delete), **Give to** (or the person's number, 1–9) and **↶ Undo** (Ctrl+Z).
  - Click a piece to select it (Shift/Ctrl for more); double-click to hear it.
  - Drag pieces to another lane or onto a person's card; drag a speaker's name onto a card to pair them, or onto another lane to merge.
  - Double-click (or F2) renames people, speakers and collections in place. Cards have ✎ and 🗑 on hover and a right-click menu.
  - Collections are chips: drop a card on one to move it there.
  - Undo covers cuts, deletes, moves, merges, pairings, renames and deleted cards and collections.

## 1.0.1: VoiceID finds the speakers for you

- **Find speakers**: listens to a whole file and works out who speaks when. Every stretch of speech gets start and end marks, grouped by voice (Speaker A, B, …), like Bakal finds and groups faces. Settings (Bakal controls with ↺): number of speakers (Automatic or exact), Strictness, Shortest piece, Fill gaps, Padding, Overlaps (leave out / use), Smallest speaker, Scan detail (Fast / Normal / Fine), "Same voice?" level. The grouping settings apply straight away without listening again. Models: pyannote segmentation 3.0 (MIT, about 6 MB) plus the WeSpeaker voiceprint model.
- **Voice isolation**: removes music, laughter and sound effects before finding speakers, making clips, Test and (optionally) live naming. Strength slider and a **Hear: Original / Voices only** switch in the player. Model: Deezer Spleeter 2-stems (MIT, two files, about 79 MB).
- **Speaker lanes** under the timeline: one lane per speaker with its own wave, striped overlaps where two people talk at once, "same voice?" links with **Merge**. Click a piece to hear it, drag its edges, right-click to move it, add it to a VoiceID or delete it.
- **Speakers list** (Speakers side panel): play a speaker's pieces, **Add to VoiceID** (or New VoiceID), Merge into, and "Sounds like Ana (78%)" hints for your cards.
- **Wave badges** on the video for whoever is talking (two during overlaps).
- **Voice map** (Map side panel): every piece as a dot, coloured by speaker; alike voices sit close together. Circle dots to move them or add them to a VoiceID.
- **Warnings**: a clip that doesn't sound like the rest of its card (⚠ on the card and the clip), cards that sound very alike, and pieces that may belong to someone else (amber on the lanes and the map).
- All of it runs on the CPU. On this laptop: a 4:44 video's voices were cleaned in 6.3 s and its speakers found in 10.5 s; changing the number of speakers regrouped it in 5 ms.

## 1.0.0: VoiceID and the Guide

- **VoiceID tab**: a media player (Itsurang Bakal's libmpv player, ported) with play/pause, frame stepping, 5 s jumps, speed and volume, and a waveform timeline under the video. Drag on the timeline to mark a part where one person talks (I/O markers, adjustable), then **New VoiceID from part** or **Add clip** to an existing card. Only the file's sound is used.
- **VoiceID cards**: one card per person, Bakal-style (number badge, colour, blue outline when selected), with clip count, seconds of speech, a quality meter and hints. Rename, recolour, move to a collection, switch off for live names, remove clips, delete.
- **Collections**: group people (for example one idol group). Live naming can use one collection, so only those people are considered.
- **Live names**: each translated line is compared with the cards in use; the best match's name is added (`Ana: text`), in the person's colour, or both. Matching settings: Needed (how alike), Lead (over the second best), Shortest line, When unsure (no name / `Name?` guess, with a guess range), Show %. Copy, TXT and SRT exports include the names.
- **Test**: runs the open file through VoiceID like live translation would and lists who each line would be given to (best and next best with percentages), plus a coloured band on the timeline. Moving the Matching sliders updates it at once; click a line to hear it.
- **Guide tab** and `GUIDE.md`: the comprehensive user guide, with clickable sections.
- Voiceprints come from the WeSpeaker ResNet34 model (about 27 MB, downloaded once from the VoiceID tab, SHA-256 checked), run through ONNX Runtime on the CPU (about 50 ms per line). Only voiceprints are saved, in `voiceid\voiceid.json`; no audio is kept.

## First milestone

- Captures the default Windows playback mix through WASAPI loopback. YouTube, browser audio, media players and other desktop apps all use the same capture path.
- Whisper Medium multilingual model, with the model language list populated from Whisper itself.
- Three modes: **Automatic** (detect the source language; translate non-English speech to English and transcribe English speech), **Always English** (always use Whisper's English translation task), and **Manual language**.
- The destination is English. Malay (`ms`) is included in Whisper's multilingual language set.
- English transcript with timestamps, Copy, TXT export and SRT export.
- **Subtitle overlay**: a see-through, always-on-top subtitle window at the bottom of the screen, outside the Salin window, with no title bar. Unlocked: drag the small bar along its top to move it, the grip in its bottom-right corner to resize it; everywhere else clicks pass through. Locked: clicks pass through everywhere and only the subtitles are drawn. The Overlay tab sets overall opacity; font (any installed Windows font), size, bold, italic, alignment, text colour and opacity; live-line colour; background style (box per line, one box, none), colour and opacity; outline width, colour and opacity; shadow colour and opacity; number of lines, how long text stays and line gap. Each box hugs its own text. The text always keeps its size: when the lines need more room, the overlay grows (down near the top of the screen, up near the bottom, both ways in the middle) and goes back to its own size afterwards.
- **Compact window**: one narrow column with Translate, Overlay, VoiceID, Settings and Guide tabs (the window grows while the VoiceID tab is open and goes back afterwards). While the overlay is on, the text appears only there (Copy, TXT and SRT still export everything); with the overlay off, a Transcript tab shows it.
- All sliders, number boxes and dropdowns are Itsurang Bakal's controls (‹ track ›, number box with mouse wheel, ↺ reset).
- A live line shows the phrase being spoken while it is still being translated (only when the PC is fast enough; see below).
- No cloud speech service. Once the model is downloaded, the audio capture and translation run locally.
- Main window based on Bakal 1.2.16: a compact tab row, dockable/resizable side panel that moves left or right, and a central transcript area. It follows Bakal’s square corners, dark panel colors, compact spacing, raised buttons, sunken controls and low-profile scrollbars.

## Install on Windows 10/11

1. Download `salin_setup.exe` from this repository's newest release on GitHub and run it.
2. Check the install folder (or pick another with **Browse…**) and press **Install**. Setup downloads the speech model (about 1.5 GB) and makes **Salin** shortcuts on the desktop and in the Start menu.

Source: [installer/](installer/README.md).

## Build and install from source

1. Open the Salin source/repository folder in PowerShell.
2. Run:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\Install-Salin.ps1
   ```

   The default program folder is `E:\dev\programs\Salin`. To choose another folder, add `-InstallRoot 'D:\Apps\Salin'`.

3. The installer copies the source files to the install folder when needed, builds Salin there and creates Start Menu and Desktop shortcuts. The source project does not include a prebuilt EXE; the installer compiles Salin on your PC.
4. The first launch offers a one-time Whisper Medium model download (about 1.53 GB). The file is SHA-256 verified before installation.
5. VoiceID's player needs `libmpv-2.dll` (the same mpv library Itsurang Bakal uses). Salin looks for it in `SALIN_MPV_DLL`, beside `salin.exe`, in an `mpv` folder inside Salin's folder, and in `E:\dev\toolchains\Media\mpv`. The voiceprint model is downloaded from the VoiceID tab the first time.

## Settings

Salin remembers the translation mode, the Manual language, the panel side, every overlay option, where the overlay is and how big it is, and the VoiceID matching settings. They are saved in `settings.json` next to the `models` folder, one second after a change and when Salin closes. A damaged file is copied to `settings.damaged.json` and the defaults are used; Salin says so in the window. An overlay saved on a monitor that is no longer connected goes back to the bottom centre.

VoiceID cards and collections are saved in `voiceid\voiceid.json` (only voiceprints, no audio), each time they change. A damaged file is copied to `voiceid.damaged.json` and Salin says so.

## Build requirements

- Windows 10 or 11, 64-bit.
- Rust 1.85 or newer (edition 2024).
- Visual Studio 2022 Build Tools with **Desktop development with C++**.
- The **C++ Clang tools for Windows** optional component (provides `libclang.dll` for Whisper binding generation).
- CMake available on `PATH`.
- CUDA Toolkit and `nvcc` for the CUDA build (strongly recommended: Whisper Medium on the CPU is usually too slow for live subtitles). `Build-Salin.ps1` tries CUDA first when available; if that build fails, it prints the end of the error, keeps the full log in `build-cuda.log`, and builds the CPU version instead. The build result line says which backend was built, and the running app shows it in the top bar.

The first build downloads ONNX Runtime (used by VoiceID) through the `ort` crate, so it needs internet once. `build.rs` delay-loads `DirectML.dll`, which ONNX Runtime's Windows build links but Salin never uses, so `salin.exe` needs no extra DLLs beside it.

To rebuild after changing source files, run `Build-Salin.ps1` from the installed folder. It runs `cargo build --release` without `--locked`.

## Current behavior and known limits

- **How live it is.** Salin splits the audio into phrases at natural pauses (or at the quietest point once a phrase reaches 7 seconds) and translates each finished phrase. Text appears shortly after each phrase ends; the delay is the phrase's pause plus Whisper's processing time.
- The top bar shows the backend and speed, for example `NVIDIA CUDA · 0.2× real time`. Above 1.0× the PC cannot keep up: Salin then skips the oldest waiting audio so the subtitles stay close to what is playing, and says so in the status line.
- Automatic mode lets Whisper detect the language inside the translation pass and re-checks it every 30 seconds. Very short, noisy, musical or mixed-language clips may be misclassified.
- The current capture source is the default Windows playback device. It captures the system mix, not one chosen application, and may include notification sounds or other audio playing at the same time.
- The model is downloaded separately from the application source. The project does not include the 1.53 GB model file.
- CUDA is optional. A CPU build is used when the CUDA Toolkit is not available or the CUDA build cannot complete.
- VoiceID names whole lines: a line where two people speak gets one name or none. Overlapping speech, music, laughter and very short lines lower accuracy. Speakers are not separated automatically yet (planned: automatic speaker finding with start/end marks, voice isolation, speaker lanes on the timeline, a voice map).
- Not included yet: per-application capture, imported video/audio file transcription, a SeamlessStreaming backend.

## Local files

- Program: `E:\dev\programs\Salin`
- Whisper model: `E:\dev\programs\Salin\models\ggml-medium.bin`
- VoiceID voiceprint model: `models\wespeaker-voxceleb-resnet34-LM.onnx`; VoiceID cards: `voiceid\voiceid.json`
- The model is stored in the `models` folder beside Salin's project/install root, not in `%LOCALAPPDATA%`.
- Uninstall and keep the models, settings and VoiceID cards: run `Uninstall-Salin.ps1`. It removes the shortcuts and the application files and keeps `models`, `settings.json` and `voiceid`.
- Remove them too: run `Uninstall-Salin.ps1 -RemoveModel`.
- When the folder is a Git repository (it has `.git`), the script never deletes the source or `.git`: it removes the shortcuts and the build output (`target`), plus the models, settings and VoiceID cards with `-RemoveModel`.
- The script stops if Salin is running, or if the folder does not look like Salin's.

## License

Salin's original source is MIT licensed. Third-party dependencies and the Whisper model retain their own licenses. See `THIRD_PARTY.md`.
