# Salin Guide

Salin listens to what your PC is playing and shows live English subtitles over your screen. With Whisper, everything runs on this PC: no audio or text is sent anywhere. This guide covers every part of Salin and grows as new features are added.

> Salin gives you the gist of what is being said, live. Machine translation makes mistakes, mixes up names and misses jokes and context. It is not a replacement for official captions: when the creator releases those, use them.

## Getting started

1. Install Salin with **Salin Setup** (`salin_setup.exe`). It asks only where to install Salin, with a suggested folder filled in. It doesn't download the speech model.
2. Open Salin. It opens in **Simple mode** (see below). Press **Install model…**. Salin asks whether to install Whisper (**Whisper Medium**, about 1.53 GB, plus the small speech detector, about 2.3 MB), then which folder to keep it in, with a suggested folder (`models` inside Salin's folder) filled in. Press **Install** and wait for it to finish. Each file is checked after download, so a broken download is never used.
3. Press **Start**.
4. Play any video or audio on your PC: YouTube, a streaming site, a video file, a call.
5. English subtitles appear in the see-through overlay at the bottom of your screen, a moment after each sentence ends.
6. Press **Stop** when you are done.

The top bar shows whether Salin is listening (**LIVE**), how loud the sound is, and how fast this PC translates (see **Speed**).

## Simple mode

Salin opens in Simple mode until you press **Open the full app**. It is one page with only what live subtitles need, and every part of it explains itself when you point at it:

- **Engine**: Automatic, Whisper (on this PC) or Gemini (Google's cloud), the same choice as the full app's Engine (see **Engine**). Without an NVIDIA graphics card Whisper is slow (about 20 seconds a line on a laptop processor), so **Set up Gemini…** is here too. With Gemini, **Start** works without the Whisper model.
- **Install model**: shown near the top only while Whisper is the engine and its speech model isn't installed yet (it is gone once installed, and with Gemini). **Install model…** asks whether to install Whisper automatically, then which folder to keep it in (the suggested folder is filled in; type another or press **Browse…**). Salin checks that it can save files there and that the drive has room, then downloads the model.
- **Voice**: only with the Gemini engine. **Speak the translation**, Gemini reading the translation aloud (see **Voice** under Engine). The voice, output and volume are picked in the full app, and shown only while the switch is on.
- **Start**: starts and stops the live subtitles.
- **Captions**: every English line, newest at the bottom. With room (the Wide layout, a window at least 900 px wide) they sit on the left and the settings on the right. While the floating overlay is on, the subtitles show there instead.
- **Subtitle overlay**: **Show subtitles over other windows**, **Show only the line being spoken**, **Lock it in place**, **Hide its buttons until I point at it**, **Keep the box the same size**, and **Text size**.
- **Translate**: with Whisper: Automatic, Always English, or a language you pick (a change applies at once, no Stop and Start), the language Salin hears and how long ago it checked, and **Song lyrics** (Off, On, Auto). With Gemini: **Translate to** (the language Gemini translates into, English unless you pick another; see **Translate to** under Engine) and the language heard, because Gemini works the spoken language out itself.
- Under **Start**, a line says what Salin is doing: listening, hearing speech, writing the line, or why nothing shows (for example "Sound is playing, but no speech is heard. For a song, set Song lyrics to On.").

**Only what applies is shown.** Settings that don't apply to the way Salin is set up are hidden, not greyed out: Whisper's model, language mode, Song lyrics and Speaker names with the Gemini engine; the Voice with Whisper; the voice, output and volume while Speak the translation is off; the overlay's settings while the overlay is off; a colour when its box, outline or shadow is off; **Set up Gemini** once a key is saved (Simple mode shows nothing then; **Change key…** and **Remove key** are under Live > App > Audio and models) and while Whisper is picked.
- **Full app**: **Open the full app** switches to the full app (Live, Media and Guide), and Salin opens in it from then on. **Live > App > Simple mode > Back to Simple mode** brings Simple mode back.

Race (developer mode) is only in the full app; in Simple mode a saved Race runs Automatic.

The speech model folder you pick is used for all of Salin's models (VoiceID, speaker finding, voice isolation too). **Live > App > Audio and models > Models folder** shows it.

## The window

Salin shows one page at a time. Three tabs across the top pick the page, and the page always fills the window.

**Wide and Narrow** (**Live > App > Window > Layout**). **Wide** is the default:
- **Live** has two panels side by side: the **Captions** on the left (every line, newest at the bottom) and the settings on the right. While the floating subtitle overlay is on, the subtitles show there instead, so the captions panel goes away and the settings fill the page. Turn the overlay off (or hide it with its **×**) and the captions panel comes back.
- **Media** has the player on the left (the video, its controls, the timeline and the speaker lanes) and **People**, **Speakers**, **Map**, **Matching** and **Songs** on the right.
- Drag the line between the two panels to make one wider. **↺** at the top of the line, or a double-click on it, puts it back where it started. Salin remembers where you left it.
- In a window narrower than 900 px, Wide shows each page in one column, like Narrow.
- **Guide** is always one panel.

**Narrow** stacks each page in one column:

- **Live** (**Ctrl+1**): everything for live translation, on one page:
  - **Transcript** at the top (while the overlay is off).
  - **Translation**: Translate (mode and language), Detected language, Engine, Music and Speaker names.
  - **Subtitle overlay**: the overlay's text, background, outline and lines.
  - **App**: audio and models, Tray, Window (Wide or Narrow) and Developer.
- **Media** (**Ctrl+2**): the VoiceID player. The video is at the top, and under it are the controls, the timeline, the speaker lanes and Test. Below those, on the same page, a row of buttons picks **People**, **Speakers**, **Map**, **Matching** or **Songs**. Because the cards and the lanes are on one page, you can still drag a piece from a lane onto a person's card.
- **Guide** (**Ctrl+3**): this guide.
- **Console** (**Ctrl+4**, only while developer mode is on): every error, warning and step Salin recorded (see **Console** under Developer mode).
- When the page is wide, settings spread out into columns side by side. When it is narrow, they stack. Cards fill the width in a grid.
- Salin never changes the window's size or shape by itself. It opens at the size you left it (maximized if it was), on the tab and Media part you left it on.
- Before 1.0.11 the window had movable panels and ten tabs; 1.0.11 had only the one-column pages (now **Narrow**). A layout saved by an older Salin is ignored; nothing else in `settings.json` is lost.

## Tray icon

Salin has an icon in the system tray, by the clock (it may be under the **^** arrow at first; drag it onto the taskbar to keep it in view).

- **Minimize** Salin and it leaves the taskbar: only the tray icon is left. It keeps translating, and the overlay keeps showing subtitles.
- **Click the icon** and Salin's window opens at once (maximized again if it was). Before 1.0.23 a click opened a small panel first, with **Show full app** on it.
- **Right-click the icon** for a menu:
  - **Start live translate** / **Stop live translate**: the same as **Start** / **Stop** in the window. It is greyed out while Salin is stopping, and when no speech model is installed (open Salin to download one).
  - **Show Salin**: the same as clicking the icon.
  - **Close**: quits Salin completely, the window, the overlay and the icon, the same as the window's **×**. Settings are saved first.
- The icon (Salin's sound bars) is in colour while live translation is on and grey while it is off; hovering over it says which.
- **Live > App > Tray > Minimize to the tray**: turn it off to keep Salin on the taskbar when minimized. The icon and its menu stay either way.
- If Windows doesn't let Salin add its icon, minimizing keeps Salin on the taskbar, and the window says so.

## Translate

**Live > Translation > Translate** sets what language Salin listens for.

- **Automatic**: Salin works out the language from the speech. With an NVIDIA card it checks every finished line; without one, every 5 seconds (each check costs an extra pass). It was every 30 seconds before 1.0.19, so one wrong guess (singing over music is often taken for English) left lines untranslated for half a minute. English speech is written down as it is; other languages are translated to English.
- **Always English**: everything is translated to English, even when the language is detected wrongly. It re-checks the language the same way.
- **Manual language**: you pick the spoken language. Use this when Automatic keeps guessing wrong, for example with short clips, music or mixed languages. A change applies at once while Salin runs.
- **Detected language** shows what Salin thinks is being spoken and how long ago it checked, and below it what Salin is doing now (listening, hearing speech, writing the line, no speech heard, a song). With Gemini it shows the language Gemini hears.
- **Songs in another language**: set **Song lyrics** to **On** (Live > Translation > Music, or in Simple mode under Translate) and pick the language with Manual language, or leave Automatic: with Song lyrics on, every sung line is checked for its language. Song lyrics is Whisper's; voice isolation (Media > Speakers) and Whisper Large-v3 make the lyrics better.
- **Speaker names** (VoiceID) can be turned on here, together with the collection of people to use. See **VoiceID**.

## Engine

**Live > Translation > Engine** picks what does the translating. A new choice is used the next time you press **Start**.

- **Automatic** (the default for new installs): picks the faster engine for this PC, from the Whisper vs Gemini race (below):
  - With an NVIDIA graphics card (a CUDA build of Salin), it uses **Whisper**. In the race on an NVIDIA desktop, Whisper showed the same words 1.4 to 1.9 seconds sooner than Gemini.
  - Without one, it uses **Gemini** when its API key is set. Whisper on a laptop processor took about 20 seconds a line; Gemini took about 1 second.
  - With no API key it uses Whisper. If the Whisper model isn't installed yet but a key is set, it uses Gemini.
  - The line under Engine says which one Automatic will use and why.
- **Whisper (on this PC)**: nothing leaves the PC. Pick the model under **Whisper model** (see **Speech model**).
- **Gemini Live Translate (cloud)**: Google's live translation. While it runs, the PC's sound is sent to Google. It needs a key from Google: picking Gemini without one opens **Set up Gemini** (below). Simple mode has the same Engine choice. Salin never logs or shows the whole key. Its text grows word by word and rarely rewrites itself, so the live line is steadier, but on an NVIDIA PC it is slower than Whisper. VoiceID names are not added to Gemini lines.
- **Race** appears only in developer mode (below).

### Set up Gemini

Picking **Gemini** without a key, pressing **Set up Gemini…** under Engine, or pressing **Start** with Gemini and no key opens a step-by-step popup:

1. **Your Google account**: what Gemini is (Google's live translation; it runs in Google's cloud, so the sound Salin translates is sent to Google while it runs), then **Do you have a Google account?** **Log in to my Google account** opens Google's sign-in page; **Create a Google account** opens Google's free sign-up page. Either way, once you are in, Google goes on to the page where the key is made (Google AI Studio, aistudio.google.com/apikey), and the popup moves to the next step.
2. **Get your key**: in your browser, log in or finish making your account, click **Create API key** (if Google asks for a project, the one it suggests is fine), then click the copy button next to your key. **Open the key page again** opens the key page if it was closed.
3. **Paste your key**: click in the empty box. Salin pastes the key you copied, so you don't need Ctrl+V. If what you copied isn't a key, it says so and asks you to copy it again.
4. **Check the key**: Salin asks Google whether the key works and says so plainly (for example "Google says this key is not valid"). A key that works is saved in **Windows Credential Manager** for your Windows account, not in `settings.json`. **Done** picks Gemini as the engine.

Under Engine, **Change key…** pastes a new key and **Remove key** deletes the saved one from this PC. A `GEMINI_API_KEY` environment variable still works too; a key saved with Set up Gemini is used first. Google sets the key's limits and any charges; AI Studio shows them.

### Translate to

**Live > Translation > Translate > Translate to** (and **Translate** in Simple mode; shown only with the **Gemini** engine): the language Gemini translates into. English unless you pick another, for example English speech into Spanish.

- The subtitles and the spoken voice (Voice) are both in that language.
- Gemini still works out the spoken language by itself. Speech already in the language picked is written down as it is (and not spoken again).
- Used from the next Start: while Salin runs, a change waits until you Stop and Start, and Salin says so.
- Whisper always translates into English, so Translate to is only there with Gemini. Race always compares the two engines in English.

### Voice

**Live > Translation > Voice** (and **Voice** in Simple mode; shown only with the **Gemini** engine): Salin can read the translation aloud in one of Google's voices, about a second behind the speaker. Gemini makes the speech together with the subtitles, so it costs no extra step. Whisper writes subtitles only, so with Whisper the Voice is not shown.

- **Speak the translation**: on or off. It changes at once while Salin runs (when it was on at Start).
- **Voice**: **Like the speaker** (Gemini copies each speaker's own voice; it can drift after long pauses or when people talk over each other) or a named Google voice (Kore, Aoede, Leda, Zephyr, Puck, Charon, Fenrir, Orus), the same for everyone. Used from the next Start.
- **Output**: the Windows default output, or any speakers or headphones on the PC (**Refresh outputs** after plugging some in). Used from the next Start. If the saved output isn't connected, the default output is used and Salin says so.
- **Volume**: how loud the voice is, up to 200 %. Above 100 % the voice is boosted and its loudest peaks are rounded off so it doesn't crackle (an amber note says it is boosted). Changes at once.
- **Lower other sound while the voice speaks** (on by default): while the voice talks, every other program's sound (browser, video player, games…) is turned down in the Windows volume mixer, and turned back up about half a second after the voice stops, so it doesn't pump between words. **Other sound** sets how low it goes (10 % to 100 %, 30 % by default). Only each program's own mixer volume changes, never the Windows volume, so the voice stays at full loudness. Salin makes up for the lowered sound in what it listens to, so the translation isn't affected. Each program's volume is saved before it is lowered and put back when the voice stops, when you press Stop, when Salin closes, and at the next start if Salin crashed. If you change a program's volume yourself while it is lowered, Salin leaves it as you set it. Changes at once.
- Speech that is already in the language it is translated into (English, unless **Translate to** says otherwise) is not spoken again.
- Every sentence is spoken to the end, never cut off. During long nonstop talk the voice falls behind and catches up in the pauses. Salin also asks Gemini to finish speaking when new speech starts; if Gemini still stops its own voice, Voice shows how many times it did this session. Only if the voice fell 10 minutes behind would the oldest part be skipped, with a message.

While the voice is on, Salin listens to every program on the PC except itself, so its own voice is never translated again. That also leaves out the sound of Salin's own Media player for that session. This needs Windows 10 version 2004 or newer; if Windows can't do it, the voice is muted for that session and Salin says why.

## Developer mode

**Live > App > Developer > Developer mode** (off by default) adds the **Console** tab and the Whisper vs Gemini race.

### Console

The **Console** tab (**Ctrl+4**) lists everything Salin recorded this session, one line each: the time, **INFO**, **WARN** or **ERROR**, and the part of Salin it came from, for example `14:02:11.348  ERROR  [Gemini]  Gemini closed the connection (code 1011)`.

- Every part reports to it: App, Settings, Models (downloads), Audio (capture), Whisper, Gemini (connecting, reconnecting, disconnects), Voice (the spoken translation and its output), Race, Overlay, Media, Player (mpv), VoiceID, Speakers (Find speakers, voice isolation), Songs, Tray, and Crash.
- **Show** picks everything, warnings and errors, or errors only; **Every part** picks one part; **Search** keeps the lines with that text. **Follow new lines** keeps the newest line in view.
- **Copy** copies the lines shown. Clicking a line copies that line. **Clear** empties the page (the log file keeps every line). **Open log folder** opens the log files in File Explorer.
- The tab's name shows how many errors there are, for example **Console (2)**.

**The log file** is written all the time, whether developer mode is on or not, so turning developer mode on later shows the whole session: `logs\salin-YYYY-MM-DD.log` in Salin's folder, one file per day. Log files older than 7 days are deleted when Salin starts.

- **Crashes**: if Salin crashes, the reason is written to the log before it closes: a crash in Salin's own code with the file and line, or a crash in native code (Whisper, ONNX Runtime, mpv, a graphics driver) with the Windows error and the DLL it happened in. Open the log afterwards to see the last lines before the crash.
- Keys are never written: the Gemini key, and anything that looks like a Google key, shows as `[key hidden]`.
- What is recorded: errors and warnings (including the ones that used to only flash by in the window, or none at all), what Salin did (starting and stopping, the engine and device, the language heard, model downloads, Gemini's connection), the status line and the messages on Media and Songs. The subtitles themselves are not recorded.

### Race

- **Engine > Race: both side by side** runs both engines on the same sound. Lines show as `[Whisper] …` and `[Gemini] …`.
- **Race: Whisper vs Gemini** (under Developer) gives the answer: which engine showed the same words sooner, by how much, and on how many phrases. It matches every three-word phrase both engines showed, live or finished, and checks which showed it first. It needs at least 20 shared phrases, so let it run a few minutes on a video with plenty of talking.
- **Use Whisper / Use Gemini** sets Engine to the winner (stop the race first).
- **Save race CSV…** saves every line with its time, plus the summary.
- Turning developer mode off while Race is picked sets Engine back to Automatic. A Race saved by an older Salin opens as Automatic too.

## Overlay

The overlay is the subtitle window that floats over everything, outside Salin's own window.

The overlay's settings are under **Live > Subtitle overlay**.

- **Show overlay** turns it on or off. While it is on, subtitles are shown only there.
- **Lock**: clicks go through the overlay to the video underneath. Unlock it to move or resize it: drag the dark bar along its top to move it, and drag any edge or corner (or the grip in the bottom-right corner) to resize it. A double-click on the bar puts the overlay back at the bottom centre of its screen. Everywhere else, clicks still go through to what is underneath, so the overlay is never in the way.
- **Buttons on the bar**, so you don't have to go back to Salin: **A−** and **A+** make the text smaller or bigger, the **lock** locks the overlay, and **×** hides it (turn it back on with **Show subtitles over other windows**).
- **Keep the box the same size** (off at first): the overlay stays the size you gave it and never grows. When the lines don't fit, the oldest goes first. With a background (**Box per line** or **One box**), the box fills the whole overlay, whether or not a line is showing, so it never changes size.
- **Hide the controls until I hover** (on at first): the bar, its buttons and the frame are invisible until the mouse is over the overlay, so only the subtitles show. They fade in when you point at the overlay and fade out when you move away. Turn it off to keep the bar showing while the overlay is unlocked.
- **Unlocking from the overlay**: while it is locked, point at the overlay and a lock button appears in its top-right corner. Click it to unlock. That button is the only part of a locked overlay that takes a click.
- **Live line** shows the sentence still being spoken, in the same colour as the finished lines (since 1.0.14; before, it had its own colour). It only appears when the PC is fast enough.
- **Show only the line being spoken** (off at first): the overlay and the Captions panel show only the sentence being spoken. When it ends, it stays until the next one starts (or for **Keep for**). Every line is still kept, so Copy, TXT and SRT still save them all. This setting works even while the overlay is off.
- **Text**: font (any installed Windows font), size, bold, italic, alignment, colour and opacity. The colour is used for every line, the live one too (VoiceID names keep their own colours).
- **Background**: a box behind each line, one box behind all lines, or none, with its colour and opacity.
- **Outline and shadow**: an edge around the letters and a drop shadow, each with colour and opacity.
- **Lines**: how many lines are shown, how long each stays, and the gap between them.
- The text always keeps the size you set. Unless **Keep the box the same size** is on, when the lines need more room than the overlay has, the overlay grows: downwards when it is near the top of the screen, upwards when it is near the bottom, and both ways when it is in the middle. It goes back to the size you gave it once the room is no longer needed. It never grows past the edge of the screen; if even that is not enough, the oldest lines are left out.
- Every slider has ‹ › step arrows, a number box (click it, then use the mouse wheel) and ↺ to go back to the default.

## Transcript and exports

- With the overlay off, the **Captions** panel (Wide) or the **Transcript** at the top of **Live** (Narrow) shows every line with its time and language. With it on, Live says how many lines there are so far.
- **Copy** puts the whole transcript on the clipboard. **TXT** saves it as text, **SRT** as a subtitle file.
- With VoiceID names on, exported lines start with the person's name, for example `Ana: Thank you.`
- **Clear** empties the transcript and the overlay.

> Exports are for your own use. Sharing translations of shows you don't own the rights to may break copyright.

## VoiceID

VoiceID adds the name of the person speaking to each subtitle, for example `Ana: Thank you so much.` It is made for following a group of people, such as the members of an idol group in variety shows and interviews that have no captions.

VoiceID does not change anyone's voice. It only recognises voices: for each person you make a **VoiceID card**, give it a few clips of that person talking, and Salin compares every translated line with the cards.

The first time, **Media > People** offers to download the voiceprint model (about 27 MB). Finding speakers automatically needs one more small model, and voice isolation two more; **Media > Speakers** offers them.

VoiceID has five tabs: **Media** (the player, the timeline and the speaker lanes), **People** (the cards), **Speakers** (voice isolation and Find speakers), **Map** (the voice map) and **Matching** (when a line gets a name). Put Media in one half and the one you are working with in the other.

### Opening a file

1. Show the **Media** tab. The video is at the top of the page; the controls, the timeline and the speaker lanes are under it, then the People / Speakers / Map / Matching / Songs buttons (everything under the video scrolls).
2. Press **Open…** and choose a video or audio file, or drag one from File Explorer onto Salin's window (see below). Only its sound is used.
3. Salin reads the file's sound (a bar shows the progress), then the video appears with the sound's waveform underneath.

**Dragging a file onto Salin.** Drag a video or sound file from File Explorer and drop it anywhere on Salin's window. While you drag over the window, it dims and a box in the middle says what the drop will do. A dropped file opens exactly as if you had picked it with **Open…**:

- On **Media**, it opens there. On **Live** or **Guide**, Salin shows **Media** and opens it there (Media is the only page with a player).
- In **Simple mode** nothing opens, because Simple mode has no player: the line at the top says to press **Open the full app** first, then drop the file again. Nothing opens either while **Install model** or **Set up Gemini** is open; close it first.
- Several files at once: the first video or sound file is opened, and the line at the top says how many were dropped.
- Other files (a picture, a document, a folder, a link from a web page) are not opened, and the line at the top says which types Salin opens: .mp4, .mkv, .webm, .mov, .avi, .m4v, .ts, .flv, .wmv, .mp3, .m4a, .aac, .wav, .flac, .ogg, .opus and .wma.

### Player and keys

- **▶ Play / ⏸ Pause** (Space), **◀|** and **|▶** one frame back or forward (← and →), **⏮** and **⏭** 5 seconds back or forward (Shift+← and Shift+→).
- Speed buttons from 0.25× to 2×, a volume slider and a mute button.
- The time shows hundredths of a second.
- If Translate is running, the player's sound is translated too, like any other sound on the PC.

### Marking a part

The timeline under the video shows the sound as a waveform. The white line is where the player is.

- **Click** the timeline to go there.
- **Drag** across it to mark a part. The marked part is shaded, with **I** (in) and **O** (out) markers.
- **Drag a marker** to adjust it. **Set in** (I) and **Set out** (O) set them at the player's position.
- **Play part** (P) plays only the marked part. **Clear** (Esc) removes the marks.
- **Mouse wheel** zooms in and out around the mouse. **Shift+wheel** or dragging with the middle button scrolls. **Fit** shows the whole file again.

Mark a part where **only one person** talks: no one else speaking at the same time, as little music and laughter as possible. 3 to 15 seconds is a good length. Silence inside the part is left out automatically.

### People

Each person you want named gets a **card** under **Media > People**.

- Each card shows its **number** (#1, #2 …), name, colour, clip count and seconds of speech, with a meter: red is weak, amber fair, green good. 30 seconds of speech or more, from several different videos, works best.
- **New person** makes an empty card and puts the cursor in its name. **New person from part** (under the timeline) makes one from the marked part.
- **Rename**: double-click a card, press **F2**, or click **✎** on the card. Enter keeps the name, Esc cancels.
- **Delete**: click **🗑** on the card, press **Delete** with the card selected, or right-click it. **Ctrl+Z** brings it back.
- **Right-click** a card to rename it, delete it, move it to a collection, or switch it off for live names.
- Click a card to select it. Its details (name, colour, collection, live names on or off, its clips) show beside the cards when the window is wide, or under them.
- To add more speech to someone, give them pieces from the lanes (see **Editing the lanes**), or mark a part, choose them under **Add the marked part to** and press **Add clip**.
- Clips added from the open file are shown in the card's colour along the bottom of the timeline.

### Collections

A collection is a group of people, for example one idol group. The collections are the chips at the top of **People**: **All**, one chip per collection with how many people are in it, and **Not in a collection**.

- Click a chip to show only those people. New people go into the collection shown.
- **New collection** makes one and puts the cursor in its name. **Double-click** a chip to rename it.
- **Drag a card** onto a chip to move it into that collection.
- **Right-click** a chip to rename or delete it. Deleting keeps its people; **Ctrl+Z** brings the collection back.
- In **Matching > Use** (or **Translate > Speaker names**) pick the collection you are watching. Salin then only considers those people, which means fewer mix-ups.

### Matching settings

**Media > Matching** decides when a line gets a name and how it looks.

- **Name who is speaking** turns VoiceID names on or off.
- **Use**: all VoiceIDs, or one collection.
- **Show as**: name and colour, name only (`Ana: text`), or colour only (the line in Ana's colour).
- **Show how sure (%)** adds the match percentage, for example `Ana (82%): text`. Handy while tuning.
- **Needed**: how alike a line's voice and a card must be. Higher gives fewer wrong names but more lines without a name.
- **Lead**: how much better the best card must be than the second best. Raise it when two people who sound alike get mixed up.
- **Shortest**: lines with less speech than this get no name. Short lines like "yes" or a laugh are hard to tell apart.
- **When unsure**: show no name, or show the best guess with a question mark (`Ana?: text`). **Guess range** sets how far below Needed a guess may be.
- **Remove music before naming**: cleans each line's sound (music, laughter, effects) before comparing its voice, with the Strength from **Media > Speakers**. It needs the voice isolation models and adds about 0.2 seconds per line.

### Test

**Test** (under the timeline) runs the whole open file through VoiceID, cut into lines the same way live translation cuts them.

- Each line shows the name it would get, the best and next-best card, and their percentages. Lines too short to judge are marked.
- The coloured band along the top of the timeline shows the same result: one colour per person, faded for guesses, grey for no name.
- Move the Matching sliders and the results change straight away. Click a line to hear it.
- Test uses only VoiceID; it does not translate.

### Voice isolation

Variety shows are full of background music, laughter and sound effects. **Voice isolation** removes them so only voices are left, before Salin finds speakers or makes voiceprints. It is under **Media > Speakers**.

- **Remove music and background sound** turns it on (it is on by default). The first time, press **Download** for its two models (about 79 MB).
- When a file is opened, Salin cleans its voices in the background (about 1 to 3 minutes per hour of video). "Voices cleaned." shows when it is done.
- **Strength**: how much of the non-voice sound is removed. Lower it if voices start to sound thin or robotic.
- **Hear**: switch the player between the **Original** sound and **Voices only**, to hear what the cleaning does. Changing Strength switches back to Original; pick Voices only again to hear the new strength.
- Clips you add, Test and Find speakers all use the cleaned voices while isolation is on. Live naming can clean each line too (**Matching > Remove music before naming**).
- Only the naming uses the cleaned sound. Translation always hears the normal sound.

### Find speakers

**Find speakers** listens to the whole file and works out who speaks when: every stretch of speech gets a start and an end mark, grouped by voice into **Speaker A**, **Speaker B** and so on. It works the way Bakal finds faces and groups them.

1. Open a file and press **Find speakers** (under the timeline, or under **Media > Speakers**). The first time, download the speaker-finding model (about 6 MB).
2. A bar shows the progress. An hour of video takes roughly 2 to 5 minutes on the processor; Fine scan detail takes longer.
3. The speakers appear as lanes under the timeline and as a list under **Media > Speakers**.

The settings, each with its ↺ reset:

- **Speakers**: **Automatic** finds out how many people talk, or pick an exact number (for example 4 members + 1 host = 5). An exact number groups much more accurately.
- **Strictness** (Automatic only): higher keeps similar voices apart but may split one person into two speakers; lower joins them but may merge two people.
- **Shortest**: pieces shorter than this are left out ("eh?", laughs).
- **Fill gaps**: a silence shorter than this inside one person's speech doesn't split it.
- **Padding**: a little extra before and after each piece so words aren't clipped.
- **Overlaps**: where two people talk at once. **Leave out** (recommended) keeps that speech out of voiceprints; **Use** keeps it.
- **Smallest**: speakers with less speech than this go to **Unsorted** (often laughter or noise).
- **Scan detail**: Fast, Normal or Fine. Fine catches quick back-and-forth best but takes about twice as long as Normal.
- **Same voice?**: speakers at least this alike get a link on the lanes.
- **Wave badges on the video**: see below.

Changing Speakers, Strictness, Shortest, Fill gaps, Padding or Smallest regroups straight away; the file is not listened to again. Changing Scan detail or isolation needs **Find speakers** again. Once you have edited the lanes, a changed setting waits for **Apply**, because applying it replaces your edits.

Each speaker in the list shows its pieces and seconds of speech, and:

- Click its name to select the speaker; double-click it (or **✎**, or **F2**) to rename it. Renaming a speaker that is paired with a person renames the person.
- **▶ Play** plays its pieces one after another.
- **Give to** pairs it with a person (or a **New person**): the lane takes their name and colour and its speech (up to 2 minutes) is added to their card. You can also drag the speaker's name onto the person's card in **People**, or select it and press their number.
- **Merge into** joins it with another speaker. **🗑** deletes its pieces (**Ctrl+Z** brings them back).
- **Sounds like Ana (78%)** appears when a speaker sounds like one of your cards, with a button to give it to that card.
- A warning appears when some of its pieces may be someone else.

### Speaker lanes

Under the timeline, each speaker gets a lane with its own wave, in its colour, on the same time scale as the timeline.

- **Overlaps** (two people at once) are shaded with stripes across all lanes, and both lanes show a wave there.
- **Same voice?** links above the lanes show speakers that sound alike (`Speaker A ↔ 82% Speaker C`) with a **Merge** button.
- **Click** a piece to select it (and move the playhead there); **Shift** or **Ctrl** + click adds more. **Double-click** a piece to hear it.
- **Drag** a piece's left or right edge to adjust its marks.
- **Click** a lane's name to select that speaker; double-click it to rename. **Click** an empty part of a lane to go there.
- **Right-click** a piece to play it, cut it there, give it to a person, move it to another lane, rename its speaker, or delete it.
- A piece with an amber outline and **!** doesn't sound like the rest of its speaker; it was probably given to the wrong one.
- **Mouse wheel** zooms like on the timeline (with more than six lanes it scrolls the lanes instead).

### Editing the lanes

The bar above the lanes says what is selected and has a button for each change, with its key:

- **▶ Play**: the selected pieces one after another.
- **✂ Cut** (**C**): cuts in two at the playhead, so a piece where two people talk one after the other can be split. It cuts the selected pieces; with none of them under the playhead, every piece under it.
- **🗑 Delete** (**Delete**): deletes the selected pieces, or the selected speaker's.
- **Give to** (or the person's number, **1** to **9**): gives the selection to that person. Pieces move to that person's lane (made if there is none) and their speech is added to the card; a whole selected speaker is paired with them. A number with no card yet makes a new person. With nothing selected but a marked part, the number adds the part to that person.
- **↶ Undo** (**Ctrl+Z**): takes back the last change: cuts, deletes, moves, merges, pairings, renames and deleted cards or collections.

Drag and drop:

- Drag pieces onto another lane to move them there, or onto a person's card in **People** to give them to that person.
- Drag a speaker's name onto a person's card to pair them, or onto another lane to merge them.
- While dragging, **People** shows **Drop here for a new person**.

**Esc** clears the selection and the marks. The keys work while Media or People is showing and you are not typing in a box.

### Wave badges

While a file plays, a small badge with a moving wave sits in the top-left corner of the video for whoever is talking: their name if they were added to a VoiceID, otherwise "Speaker B". When two people talk at once, two badges show. This helps you match a voice to the face on screen. Turn them off under **Media > Speakers**.

### Voice map

**Media > Map** shows every piece as a dot, coloured by speaker. Pieces that sound alike sit close together.

- Two colours mixed together: probably one person split in two, or two very alike voices. Merge them, or add more clips for both.
- A dot far from its own colour (amber ring): probably given to the wrong speaker.
- **Click** a dot to hear it (Shift or Ctrl + click adds it to the selection). **Drag** to draw a circle around dots; then **Give to** a person, **Move to lane**, **Delete**, **Play** them, or **Clear**.
- The map and the lanes share one selection: dots circled here are selected in the lanes too, so the keys work on them.

### Warnings on cards

- A card with a **⚠** has a clip that doesn't sound like the rest of the card. The card's clip list marks it with how alike it is. It was probably given to the wrong person: remove it.
- **Media > People** warns when two cards **sound very alike**. Add clips from other videos to both, and raise **Lead**.

### Tips for idol groups and variety shows

- Make one collection per group, and one card per member.
- Take clips from interviews, solo talking parts and lives: calm speech without music works best.
- Add clips from different videos, days and moods. One long clip helps less than several short ones from different places.
- Pick the group's collection in **Use** before you start, so members of other groups are not considered.
- If two members keep getting mixed up, add more clips for both and raise **Lead**.
- The quickest way to build cards: open an episode, set **Speakers** to the number of people, **Find speakers**, listen to each lane, then drag each lane's name onto the member's card (or select it and press the member's number).

### What VoiceID can't do

- Live, it names whole lines. When two people talk in one line (a quick back-and-forth), the line gets one name, or none. Find speakers on a file does split them.
- Talking over each other, loud music, laughter and sound effects make matching less reliable. Voice isolation helps with music and effects; overlapping voices are found and left out, not separated.
- Find speakers may split one person into two speakers or join two similar voices. Set the exact number of speakers when you know it, and fix the rest with Merge, Cut, dragging pieces between lanes, and the voice map.
- Very short lines get no name.
- Dubbed videos give the voice actor's voice, not the person on screen.
- It is not 100% right. Treat names as a helpful hint.

### What is saved

- VoiceID keeps only **voiceprints**: lists of numbers made from the clips. The sound itself is never saved. The file's sound is read into memory while it is open, through a temporary file in Salin's `voiceid` folder that is deleted straight away.
- Cards and collections are saved in `voiceid\voiceid.json` in Salin's folder. The matching settings are in `settings.json`.
- Clips can't be played back later, because their sound is not kept.
- The cleaned voices and the speakers found are kept in memory only while the file is open. **Hear: Voices only** writes the cleaned sound to a temporary file in the `voiceid` folder so the player can play it; it is deleted when the file is closed or Salin quits (and at the next start if Salin was stopped abruptly).

## Speech model

Pick the model in **Live > Engine > Whisper model**. Each one is its own download, and switching back to a model you already have does not download it again. A new choice is used the next time you press **Start**.

- **Whisper Medium** (about 1.53 GB): the fastest. Use it on a PC without an NVIDIA graphics card, or when a large model can't keep up.
- **Whisper Large-v2** (about 3.09 GB): usually the most accurate translation into English. Recommended with an NVIDIA graphics card (it needs about 4 GB of its memory).
- **Whisper Large-v3** (about 3.10 GB): writes down speech more accurately than Large-v2, but its translation into English is often weaker. Try it if Large-v2 gets names or words wrong in your language.

Salin also uses a **speech detector** (Silero VAD, about 2.3 MB, runs on the processor). It tells speech apart from music, noise and silence, so lines start and end on real speech, quiet words are kept, and music alone is never "translated". If it can't be used, Salin says so and listens for loudness instead, as before 1.0.5.

On an NVIDIA graphics card, finished lines are worked out with beam search (Whisper weighs five versions of each line and keeps the best), which translates noticeably better than taking the first guess. The line being spoken is refreshed as often as the PC allows, about every half second on a fast card. When Whisper gets stuck repeating the same word or phrase, Salin keeps it once.

## Settings

Salin's settings are on the **Live** page; there is no separate Settings tab. **App > Audio and models** shows the audio source (the PC's whole sound output), whether the engine runs on the graphics card (CUDA) or the processor (CPU), and which models are installed. **App > Tray** has **Minimize to the tray** (see **Tray icon**). **App > Developer** has developer mode.

Salin remembers the window's size (and whether it was maximized), the tab and Media part you were on, the layout (Wide or Narrow) and where the dividers are, the translation mode, the manual language, the engine, developer mode, every overlay option, the overlay's position and size, the VoiceID matching settings, whether minimizing goes to the tray, Simple mode or the full app, the models folder you picked, and the language Gemini translates into. A damaged settings file is copied to `settings.damaged.json` and the defaults are used; Salin says so in the window. The same goes for `voiceid.json`.

## Speed

- The top bar shows the speed, for example `NVIDIA CUDA · 0.2× real time`. 0.2× means one second of speech takes 0.2 seconds to translate.
- Above 1.0× the PC can't keep up. Salin then skips the oldest waiting sound so subtitles stay close to what is playing, and says how much it skipped.
- Whisper Medium needs an NVIDIA graphics card (CUDA) for live subtitles. On the processor alone it is usually too slow. The Large models are about twice as slow as Medium; on the graphics card they should still keep up (check the speed in the top bar). If they don't, go back to Medium.
- VoiceID adds very little: about 50 ms per line on the processor, plus about 0.2 seconds when **Remove music before naming** is on.
- On a VoiceID file, voice isolation takes about 1 to 3 minutes per hour of video and Find speakers about 2 to 5 (Normal scan detail), on the processor.

## Privacy and files

- With **Whisper** (and with **Automatic** when it picks Whisper), no cloud service is used. With **Gemini**, the PC's sound is sent to Google while Salin runs (Set up Gemini says so once); the spoken translation (Voice) comes back from Google with the subtitles. The only downloads are the models, each checked before use: the speech model and speech detector, the voiceprint model, and for VoiceID's automatic features the speaker-finding model and the two voice isolation models.
- Salin's files are in its own folder: `models` (all the models, unless you picked another folder in **Install model**), `settings.json`, `voiceid` (VoiceID cards) and `logs` (the log files, deleted after 7 days; they say what Salin did and what went wrong, never the subtitles or the Gemini key). A Gemini key saved with **Set up Gemini** is in Windows Credential Manager, under "Salin/Gemini API key".
- Uninstalling with `Uninstall-Salin.ps1` keeps the models, settings and VoiceID cards. Add `-RemoveModel` to remove them too.

## Troubleshooting

- **No subtitles appear**: check that Salin says **LIVE** and the sound meter moves while something plays. Salin listens to the default Windows playback device; sound sent to another device is not heard.
- **Wrong language**: switch to **Manual language** and pick the language; it applies at once.
- **A file dropped on Salin doesn't open**: the line at the top of the window says why (the file type, Simple mode, an open popup). If the window doesn't dim while you drag over it, Windows isn't letting the drop through: when Salin or File Explorer runs as administrator and the other doesn't, Windows blocks dragging between them. Use **Open…** on Media then. If Salin said when it started that dragging from File Explorer can't work, use **Open…** too.
- **A song shows nothing or "English"**: set **Song lyrics** to **On** (it is Off by default, and then singing is treated as speech or ignored). The line under Start says what Salin hears. Use the Whisper engine; Gemini has no song lyrics.
- **Subtitles lag behind**: look at the speed in the top bar. Above 1.0× the PC is too slow for live translation (see **Speed**). With a Large model, try Whisper Medium.
- **Lines appear for music or silence, or words are made up**: make sure the speech detector is installed (no warning about it in the window). Large-v2 makes things up less often than Medium.
- **The overlay is gone**: turn on **Show subtitles over other windows** under **Live > Subtitle overlay**. If its bar is hidden, point at the overlay: the controls show while the mouse is over it. If it is off-screen (a monitor was unplugged), it comes back to the bottom centre on the next start.
- **The player says it can't load libmpv-2.dll**: VoiceID's player uses mpv. Put `libmpv-2.dll` in an `mpv` folder inside Salin's folder, or next to salin.exe, or set the `SALIN_MPV_DLL` environment variable to its full path.
- **A file won't open in VoiceID**: Salin uses mpv to read it; a file mpv can't play can't be used.
- **Names are often wrong**: add more clips to the cards, pick one collection in **Use**, raise **Needed** or **Lead**, and check with **Test**.
- **Names rarely appear**: lower **Needed**, lower **Shortest**, or set **When unsure** to Guess.
- **Find speakers makes too many speakers**: set **Speakers** to the exact number, or lower **Strictness**, or raise **Smallest**.
- **Find speakers joins two people**: raise **Strictness**, or set the exact number of speakers; then check the voice map.
- **Voices sound robotic in Voices only**: lower **Strength**.
- **Something went wrong and you don't know what**: turn on developer mode and look at the **Console**, or open `logs` in Salin's folder. The log keeps the last 7 days, also after a crash.

## How VoiceID works (for contributors)

Salin is open source. VoiceID is a starting point; better models and smarter matching are welcome.

- **Voiceprints**: the WeSpeaker ResNet34 model (trained on VoxCeleb2, CC BY 4.0) turns speech into 256 numbers through ONNX Runtime on the CPU. Its input is 80 Kaldi log mel filter banks (25 ms frames every 10 ms, Hamming window, mean removed), computed in `src/voiceprint.rs`.
- **Clips**: silence is removed with a simple loudness check, then the speech is cut into pieces of about 3 seconds; each piece gets a voiceprint.
- **Cards**: a card's voice is the average direction of all its voiceprints.
- **Matching** (`src/voiceid.rs`): each finished line's speech gets one voiceprint, compared with every card in use by cosine similarity. The best card wins when it reaches **Needed** and beats the next one by **Lead**.
- **Saved data**: `voiceid/voiceid.json` holds the cards and the model id the voiceprints were made with. Voiceprints from another model can't be compared; Salin then asks for new clips.
- **Voice isolation** (`src/isolation.rs`): Deezer's Spleeter 2-stems model (MIT; ONNX export by the sherpa-onnx project). Salin's 16 kHz sound is raised to 44.1 kHz in 20 s blocks (with 1 s margins), a 4096-point STFT goes through the voices and music networks, and the voices keep v² / (v² + m²) of each bin. **Strength** blends back the rest: voices + (1 − strength) × (original − voices). Resampling and the STFT are in `src/dsp.rs`.
- **Find speakers** (`src/diarize.rs`) follows the pyannote 3 pipeline as the sherpa-onnx reference implements it: the pyannote segmentation 3.0 model (MIT) marks up to three local speakers in each 10 s window (17 ms frames, two at once for overlaps); each local speaker gets a WeSpeaker voiceprint (overlapping frames left out when there is enough clean speech); the voiceprints are grouped by average-linkage clustering on cosine distance (the merge tree is made once and cut at **Strictness** or the fixed number); the windows are stitched back frame by frame, and each speaker's frames become pieces (**Fill gaps**, **Shortest**, **Padding**, **Smallest**).
- **Lanes and the map** (`src/speakers.rs`): every piece also gets its own voiceprint; a speaker's voice is the average of its pieces. The map places pieces by the two strongest directions of their voiceprints (principal components). "Same voice?" links compare speakers' voices; odd pieces are under 30% alike to their speaker, odd clips under 35% alike to the rest of their card, and similar cards over 70% alike.
- **Ideas**: separating two overlapping voices from each other, splitting live lines with two speakers, running the models on the graphics card, and better models as they appear.
