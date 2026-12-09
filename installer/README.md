# installer

This is the source of `salin_setup.exe`. Its build packs `..\target\release\salin.exe` and `libmpv-2.dll` into the exe.

What Setup does (one choice: the install folder):

- Writes Salin's program files.
- Installs Microsoft's Visual C++ runtime when the PC lacks it.
- Makes Start menu and desktop shortcuts and remembers the folder for next time.

Running it again updates the program and keeps settings, VoiceID cards and models.

1.0.13: Setup no longer downloads the speech model. Salin opens in Simple mode, and its **Install model** asks whether to install Whisper and which folder to put it in (suggested: `<folder>\models`).

Build:

```powershell
.\Build-Salin.ps1                # in the Salin folder; with the CUDA Toolkit this is the GPU build
cd installer
cargo build --release            # libmpv-2.dll: SALIN_MPV_DLL, ..\mpv, or E:\dev\toolchains\Media\mpv
```

Unattended install: `salin_setup.exe --folder D:\Salin [--report result.txt] [--no-shortcuts]`.

`src/setup_core.rs` is the same file in Bakal's and Lalim's installers; change all three together.