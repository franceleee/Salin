//! Salin Setup: installs Salin into one folder the person picks, with the speech model, so the
//! first start translates at once. Program files come inside this exe. Running it again
//! updates the program and keeps settings, VoiceID cards and models.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod setup_core;

use eframe::egui;
use setup_core::*;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

const APP: &str = "Salin";
static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zip"));

/// The same files and checks Salin itself uses (src/model.rs): (file, name, url, SHA-256).
const MODELS: [(&str, &str, &str, &str); 2] = [
    ("ggml-medium.bin", "Whisper Medium speech model",
     "https://huggingface.co/ggerganov/whisper.cpp/resolve/fb5ed9369c26eaf08392504d8446da431e0fffb9/ggml-medium.bin",
     "6c14d5adee5f86394037b4e4e8b59f1673b6cee10e3cf0b11bbdbee79c156208"),
    ("silero_vad.onnx", "speech detector",
     "https://raw.githubusercontent.com/snakers4/silero-vad/5cd7945676eb32225748052e2e6a0580e4686a08/src/silero_vad/data/silero_vad.onnx",
     "1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3"),
];

struct Setup {
    folder: String,
    need: u64,
    /// Off only for unattended test installs (--no-shortcuts): no shortcuts, folder not remembered.
    shortcuts: bool,
    sh: Shared,
}

impl Setup {
    fn new() -> Self {
        let need = 2_000_000_000;
        Self { folder: suggest_folder(APP, need).display().to_string(), need, shortcuts: true, sh: new_shared() }
    }

    fn start(&mut self) {
        let dir = PathBuf::from(self.folder.trim().trim_matches('"'));
        if let Err(e) = prepare_folder(&dir) {
            let mut p = self.sh.lock().unwrap();
            p.state = State::Failed;
            p.error = e;
            return;
        }
        self.folder = dir.display().to_string();
        let make_shortcuts = self.shortcuts;
        let d = dir.clone();
        let mut steps = vec![Step { name: "Program files", run: Box::new(move |_| program_files(&d)) }];
        let d = dir.clone();
        steps.push(Step { name: "Microsoft Visual C++ runtime", run: Box::new(move |sh| vc_runtime(sh, &d)) });
        let d = dir.clone();
        steps.push(Step { name: "Speech model", run: Box::new(move |sh| models(sh, &d)) });
        let d = dir.clone();
        steps.push(Step { name: "Shortcuts", run: Box::new(move |_| {
            if !make_shortcuts {
                return Ok((Mark::Skipped, "No shortcuts (asked not to).".into()));
            }
            shortcuts(APP, &d.join("salin.exe"), &d, "Live English subtitles for anything your PC plays")?;
            remember_folder(APP, &d)?;
            Ok((Mark::Done, "Start menu and desktop shortcuts made.".into()))
        }) });
        run_steps(self.sh.clone(), steps);
    }
}

fn program_files(dir: &Path) -> Result<(Mark, String), String> {
    let n = unzip_reader(std::io::Cursor::new(PAYLOAD), |rel| Some(dir.join(rel)))?;
    Ok((Mark::Done, format!("Salin's program files written ({n} files).")))
}

fn sha256(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn models(sh: &Shared, dir: &Path) -> Result<(Mark, String), String> {
    let to = dir.join("models");
    let mut got = 0;
    for (file, name, url, hash) in MODELS {
        let dest = to.join(file);
        if dest.is_file() {
            continue;
        }
        let part = to.join(format!("{file}.setup"));
        download(sh, name, url, &part)?;
        set_label(sh, format!("Checking the {name}"));
        if sha256(&part)? != hash {
            std::fs::remove_file(&part).map_err(|e| format!("{}: {e}", part.display()))?;
            return Err(format!("The {name} download was damaged. Press Try again."));
        }
        std::fs::rename(&part, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        got += 1;
    }
    if got == 0 {
        Ok((Mark::Skipped, "The speech model is already there.".into()))
    } else {
        Ok((Mark::Done, "Speech model downloaded and checked.".into()))
    }
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        match window(ctx, APP, &mut self.folder, self.need, &self.sh) {
            Action::Install => self.start(),
            Action::Open => {
                let d = PathBuf::from(&self.folder);
                if let Err(e) = open(&d.join("salin.exe"), &d) {
                    self.sh.lock().unwrap().error = e;
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Action::Close => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::None => {}
        }
    }
}

fn main() -> eframe::Result<()> {
    // Unattended: salin_setup.exe --folder <folder> [--report <file>] [--no-shortcuts] installs
    // without a window and writes the result lines to the report file (exit code 0 = installed).
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--folder") {
        let mut s = Setup::new();
        s.folder = args.get(i + 1).cloned().unwrap_or_default();
        s.shortcuts = !args.iter().any(|a| a == "--no-shortcuts");
        s.start();
        let report = args.iter().position(|a| a == "--report").and_then(|j| args.get(j + 1)).map(PathBuf::from);
        std::process::exit(wait_and_report(&s.sh, report.as_deref()));
    }
    let mut viewport = egui::ViewportBuilder::default().with_title("Salin Setup").with_inner_size([680.0, 520.0]).with_min_inner_size([520.0, 400.0]);
    if std::env::var_os("SETUP_OFFSCREEN").is_some() {
        viewport = viewport.with_position([-4000.0, -4000.0]).with_active(false);
    }
    eframe::run_native(
        "Salin Setup",
        eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(|cc| {
            style(&cc.egui_ctx);
            Ok(Box::new(Setup::new()))
        }),
    )
}
