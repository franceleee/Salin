//! Salin Setup: installs Salin into one folder the person picks. Program files come inside
//! this exe. Running it again updates the program and keeps settings, VoiceID cards and models.
//!
//! [Claude] 1.0.13 (Franz): Setup no longer downloads the speech model. Salin opens in Simple
//! mode, whose Install model asks whether to install Whisper and which folder to put it in.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod setup_core;

use eframe::egui;
use setup_core::*;
use std::path::{Path, PathBuf};

const APP: &str = "Salin";
static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zip"));

struct Setup {
    folder: String,
    need: u64,
    /// Off only for unattended test installs (--no-shortcuts): no shortcuts, folder not remembered.
    shortcuts: bool,
    sh: Shared,
}

impl Setup {
    fn new() -> Self {
        // [Claude] 1.0.13: the program files only (no speech model any more).
        let need = 400_000_000;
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