//! One-folder setup engine shared by Bakal's and Lalim's installers (keep the two copies alike).
//! The person picks one folder; everything else is automatic. Nothing outside that folder is
//! written except the Start menu and desktop shortcuts and the remembered folder (HKCU\Software\<App>).

use eframe::egui::{self, Color32, RichText};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const BG: Color32 = Color32::from_rgb(25, 28, 35);
pub const EDGE: Color32 = Color32::from_rgb(72, 78, 90);
pub const OK_GREEN: Color32 = Color32::from_rgb(110, 200, 120);
pub const ERR_RED: Color32 = Color32::from_rgb(255, 120, 120);
pub const DIM: Color32 = Color32::from_rgb(150, 156, 168);

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Idle,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Done,
    Skipped,
    Failed,
}

/// What the window shows while Setup works. Filled from the worker thread.
pub struct Progress {
    pub state: State,
    pub step: usize,
    pub steps: usize,
    pub label: String,
    /// Bytes done and total of the download that is running.
    pub bytes: Option<(u64, u64)>,
    pub step_started: Instant,
    pub lines: Vec<(Mark, String)>,
    pub error: String,
}

pub type Shared = Arc<Mutex<Progress>>;

pub fn new_shared() -> Shared {
    Arc::new(Mutex::new(Progress {
        state: State::Idle,
        step: 0,
        steps: 0,
        label: String::new(),
        bytes: None,
        step_started: Instant::now(),
        lines: Vec::new(),
        error: String::new(),
    }))
}

/// One install step: a name shown to the person and the work. Ok(text) is a short result line;
/// Ok with Mark::Skipped means there was nothing to do.
pub struct Step {
    pub name: &'static str,
    pub run: Box<dyn FnOnce(&Shared) -> Result<(Mark, String), String> + Send>,
}

pub fn run_steps(sh: Shared, steps: Vec<Step>) {
    {
        let mut p = sh.lock().unwrap();
        p.state = State::Running;
        p.steps = steps.len();
        p.lines.clear();
        p.error.clear();
    }
    std::thread::spawn(move || {
        for (i, step) in steps.into_iter().enumerate() {
            {
                let mut p = sh.lock().unwrap();
                p.step = i + 1;
                p.label = step.name.to_string();
                p.bytes = None;
                p.step_started = Instant::now();
            }
            match (step.run)(&sh) {
                Ok((mark, text)) => sh.lock().unwrap().lines.push((mark, text)),
                Err(e) => {
                    let mut p = sh.lock().unwrap();
                    p.lines.push((Mark::Failed, format!("{}: {e}", step.name)));
                    p.error = e;
                    p.state = State::Failed;
                    return;
                }
            }
        }
        let mut p = sh.lock().unwrap();
        p.state = State::Done;
        p.bytes = None;
    });
}

/// Wait for the steps to end; write their lines to report (if given). Returns the exit code.
pub fn wait_and_report(sh: &Shared, report: Option<&Path>) -> i32 {
    loop {
        let state = sh.lock().unwrap().state;
        if state == State::Done || state == State::Failed {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let p = sh.lock().unwrap();
    let mut text = String::new();
    for (mark, line) in &p.lines {
        let sym = match mark {
            Mark::Done => "done",
            Mark::Skipped => "skip",
            Mark::Failed => "FAIL",
        };
        text += &format!("{sym}: {line}\r\n");
    }
    if !p.error.is_empty() {
        text += &format!("error: {}\r\n", p.error);
    }
    text += if p.state == State::Done { "result: installed\r\n" } else { "result: failed\r\n" };
    if let Some(r) = report {
        if let Err(e) = std::fs::write(r, &text) {
            eprintln!("could not write {}: {e}", r.display());
        }
    }
    if p.state == State::Done { 0 } else { 1 }
}

pub fn set_label(sh: &Shared, text: impl Into<String>) {
    let mut p = sh.lock().unwrap();
    p.label = text.into();
    p.bytes = None;
}

// ---------------------------------------------------------------------------------------------
// Folder: suggestion, remembering, free space, write check.

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Free bytes on the drive that holds path (or its nearest existing parent).
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        let mut p = path.to_path_buf();
        while !p.exists() {
            p = p.parent()?.to_path_buf();
        }
        let w = wide(&p.display().to_string());
        let mut free: u64 = 0;
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(w.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut())
        };
        if ok != 0 { Some(free) } else { None }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Fixed (local) drives other than the Windows drive, with their free space.
fn other_fixed_drives() -> Vec<(char, u64)> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_ascii_uppercase();
        let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let letter = (b'A' + i as u8) as char;
            if format!("{letter}:") == sys {
                continue;
            }
            let root = format!("{letter}:\\");
            let kind = unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(wide(&root).as_ptr()) };
            if kind != 3 {
                continue; // 3 = DRIVE_FIXED; skip USB sticks, DVD and network drives
            }
            if let Some(free) = free_space(Path::new(&root)) {
                out.push((letter, free));
            }
        }
    }
    out
}

fn reg_key(app: &str) -> String {
    format!(r"HKCU\Software\{app}")
}

/// The folder an earlier Setup installed app into, if Windows remembers one.
pub fn remembered_folder(app: &str) -> Option<PathBuf> {
    let out = hidden(Command::new("reg").args(["query", &reg_key(app), "/v", "InstallDir"])).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let line = text.lines().find(|l| l.contains("InstallDir"))?;
    let value = line.split("REG_SZ").nth(1)?.trim();
    if value.is_empty() { None } else { Some(PathBuf::from(value)) }
}

pub fn remember_folder(app: &str, dir: &Path) -> Result<(), String> {
    run(Command::new("reg").args(["add", &reg_key(app), "/v", "InstallDir", "/t", "REG_SZ", "/d", &dir.display().to_string(), "/f"]), "Remembering the folder")
        .map(|_| ())
}

/// The folder offered at first: the one used last time, else the other local drive with the
/// most free space (when it has room), else the person's own programs folder.
pub fn suggest_folder(app: &str, need: u64) -> PathBuf {
    if let Some(p) = remembered_folder(app) {
        return p;
    }
    let mut drives = other_fixed_drives();
    drives.sort_by(|a, b| b.1.cmp(&a.1));
    if let Some((letter, free)) = drives.first() {
        if *free > need + 5_000_000_000 {
            return PathBuf::from(format!("{letter}:\\{app}"));
        }
    }
    let local = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(r"C:\"));
    local.join("Programs").join(app)
}

/// Make the folder and prove Setup can write in it, in plain words when it cannot.
pub fn prepare_folder(dir: &Path) -> Result<(), String> {
    if !dir.is_absolute() {
        return Err("Pick a full folder path, with its drive letter (for example D:\\Apps).".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Setup could not make the folder {} ({e}). Pick another folder.", dir.display()))?;
    let probe = dir.join(".setup_write_test");
    std::fs::write(&probe, b"ok").map_err(|_| {
        format!("Windows does not let Setup write in {}. Pick a folder you own, for example on another drive or in your user folder.", dir.display())
    })?;
    std::fs::remove_file(&probe).map_err(|e| format!("Setup could not remove its test file in {} ({e}).", dir.display()))?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Processes, downloads, zips, shortcuts.

#[cfg(windows)]
pub fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000)
}
#[cfg(not(windows))]
pub fn hidden(cmd: &mut Command) -> &mut Command {
    cmd
}

pub fn run(cmd: &mut Command, what: &str) -> Result<String, String> {
    let out = hidden(cmd).output().map_err(|e| format!("{what} could not start: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).rev().take(6).collect();
        return Err(format!("{what} failed: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" | ")));
    }
    Ok(text)
}

/// Download url to dest, showing progress. A finished file is kept and not downloaded again.
pub fn download(sh: &Shared, what: &str, url: &str, dest: &Path) -> Result<(), String> {
    if dest.is_file() && std::fs::metadata(dest).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(());
    }
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    let part = dest.with_extension("part");
    let mut last = String::new();
    for attempt in 1..=3 {
        set_label(sh, format!("Downloading {what}"));
        match download_once(sh, url, &part) {
            Ok(()) => {
                std::fs::rename(&part, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
                sh.lock().unwrap().bytes = None;
                return Ok(());
            }
            Err(e) => {
                last = e;
                if attempt < 3 {
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        }
    }
    let _ = std::fs::remove_file(&part); // a half file is useless; the next try starts over
    Err(format!("Could not download {what}. Check the internet connection, then press Try again. ({last})"))
}

fn download_once(sh: &Shared, url: &str, part: &Path) -> Result<(), String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(None::<Duration>)
        .user_agent("setup")
        .build()
        .map_err(|e| e.to_string())?;
    let mut resp = client.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("the server answered {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(part).map_err(|e| format!("{}: {e}", part.display()))?;
    let mut buf = vec![0u8; 1 << 20];
    let mut done: u64 = 0;
    loop {
        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("{}: {e}", part.display()))?;
        done += n as u64;
        sh.lock().unwrap().bytes = Some((done, total));
    }
    file.flush().map_err(|e| e.to_string())?;
    if total > 0 && done != total {
        return Err(format!("the download stopped early ({done} of {total} bytes)"));
    }
    Ok(())
}

/// Unpack a zip. pick maps each file's path inside the zip to where it goes (None = leave it).
/// Returns how many files were written.
pub fn unzip(zip_file: &Path, pick: impl Fn(&Path) -> Option<PathBuf>) -> Result<usize, String> {
    let f = std::fs::File::open(zip_file).map_err(|e| format!("{}: {e}", zip_file.display()))?;
    unzip_reader(f, pick)
}

pub fn unzip_reader<R: Read + std::io::Seek>(reader: R, pick: impl Fn(&Path) -> Option<PathBuf>) -> Result<usize, String> {
    let mut z = zip::ZipArchive::new(reader).map_err(|e| format!("damaged archive: {e}"))?;
    let mut n = 0;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        if e.is_dir() {
            continue;
        }
        let Some(rel) = e.enclosed_name() else { continue };
        let Some(out) = pick(&rel) else { continue };
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        let mut buf = Vec::new();
        e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        std::fs::write(&out, buf).map_err(|e| {
            if e.raw_os_error() == Some(32) || e.kind() == std::io::ErrorKind::PermissionDenied {
                format!("{} is in use. Close the program, then press Try again.", out.display())
            } else {
                format!("{}: {e}", out.display())
            }
        })?;
        n += 1;
    }
    Ok(n)
}

/// Start menu and desktop shortcuts.
pub fn shortcuts(name: &str, exe: &Path, workdir: &Path, description: &str) -> Result<(), String> {
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    let ps = format!(
        "$s=New-Object -ComObject WScript.Shell; foreach($d in @([Environment]::GetFolderPath('Programs'),[Environment]::GetFolderPath('Desktop'))){{$l=$s.CreateShortcut((Join-Path $d '{name}.lnk'));$l.TargetPath='{}';$l.WorkingDirectory='{}';$l.Description='{}';$l.Save()}}",
        q(exe), q(workdir), description.replace('\'', "''"));
    run(Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps]), "Making shortcuts").map(|_| ())
}

/// Microsoft's Visual C++ runtime (vcruntime140.dll, msvcp140.dll). Most PCs have it, a fresh
/// Windows may not; the apps, ONNX Runtime and PyTorch need it. Installing it needs Windows'
/// permission once (it goes in the Windows folder, as every program's copy does).
pub fn vc_runtime(sh: &Shared, dir: &Path) -> Result<(Mark, String), String> {
    let sys = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32");
    if ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"].iter().all(|f| sys.join(f).is_file()) {
        return Ok((Mark::Skipped, "Microsoft Visual C++ runtime is already there.".into()));
    }
    let exe = dir.join("cache").join("vc_redist.x64.exe");
    download(sh, "Microsoft Visual C++ runtime", "https://aka.ms/vs/17/release/vc_redist.x64.exe", &exe)?;
    set_label(sh, "Installing Microsoft Visual C++ runtime (Windows asks for permission)");
    let ps = format!(
        "$p = Start-Process -FilePath '{}' -ArgumentList '/install','/quiet','/norestart' -Verb RunAs -Wait -PassThru; exit $p.ExitCode",
        exe.display().to_string().replace('\'', "''"));
    let out = hidden(Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps]))
        .output().map_err(|e| format!("The Microsoft Visual C++ runtime installer could not start: {e}"))?;
    std::fs::remove_file(&exe).map_err(|e| format!("{}: {e}", exe.display()))?;
    match out.status.code() {
        Some(0) | Some(1638) | Some(3010) => Ok((Mark::Done, "Microsoft Visual C++ runtime installed.".into())),
        _ => Err("The Microsoft Visual C++ runtime was not installed (Windows' permission was refused, or its installer failed). Press Try again and allow it.".into()),
    }
}

/// True when the PC has an NVIDIA graphics card (its driver puts nvidia-smi in System32).
pub fn has_nvidia() -> bool {
    let sys = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    if Path::new(&sys).join("System32").join("nvidia-smi.exe").is_file() {
        return true;
    }
    run(Command::new("powershell").args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name -join ';'"]), "GPU check")
        .map(|t| t.to_ascii_lowercase().contains("nvidia"))
        .unwrap_or(false)
}

pub fn mb(b: u64) -> String {
    if b >= 10_000_000_000 {
        format!("{:.0} GB", b as f64 / 1e9)
    } else if b >= 1_000_000_000 {
        format!("{:.1} GB", b as f64 / 1e9)
    } else {
        format!("{} MB", b / 1_000_000)
    }
}

// ---------------------------------------------------------------------------------------------
// The window.

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = BG;
    v.window_rounding = 0.0.into();
    v.menu_rounding = 0.0.into();
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = 0.0.into();
    }
    v.widgets.noninteractive.bg_stroke.color = EDGE;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(24.0));
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
    });
}

pub enum Action {
    None,
    Install,
    Open,
    Close,
}

/// The whole Setup window. need = about how many bytes the install takes.
pub fn window(ctx: &egui::Context, app: &str, folder: &mut String, need: u64, sh: &Shared) -> Action {
    let mut action = Action::None;
    let (state, step, steps, label, bytes, started, lines, error) = {
        let p = sh.lock().unwrap();
        (p.state, p.step, p.steps, p.label.clone(), p.bytes, p.step_started, p.lines.clone(), p.error.clone())
    };
    if state == State::Running {
        ctx.request_repaint_after(Duration::from_millis(150));
    }
    egui::CentralPanel::default().frame(egui::Frame::default().fill(BG).inner_margin(24.0)).show(ctx, |ui| {
        ui.heading(format!("{app} Setup"));
        ui.add_space(14.0);

        let busy = state == State::Running;
        ui.label(RichText::new("Install folder").strong());
        // Browse… first from the right edge, so it always shows; the box takes the rest.
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 30.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(!busy, egui::Button::new("Browse…")).on_hover_text("Browse\nPick the folder to install into.").clicked() {
                if let Some(p) = rfd::FileDialog::new().set_directory(existing_parent(folder)).pick_folder() {
                    let p = if p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case(app)).unwrap_or(false) { p } else { p.join(app) };
                    *folder = p.display().to_string();
                }
            }
            ui.add_enabled(!busy, egui::TextEdit::singleline(folder).desired_width(ui.available_width()))
                .on_hover_text(format!("Install folder\n{app}, its tools and its models all go in this one folder. Installing again into the same folder updates {app} and keeps your settings."));
        });
        let free = free_space(Path::new(folder.as_str()));
        let space = match free {
            Some(f) => format!("Needs about {} · {} free on this drive", mb(need), mb(f)),
            None => format!("Needs about {}", mb(need)),
        };
        let short = free.map(|f| f < need).unwrap_or(false);
        ui.label(RichText::new(space).color(if short { ERR_RED } else { DIM }));
        ui.add_space(10.0);

        match state {
            State::Idle | State::Failed => {
                let text = if state == State::Failed { "Try again" } else { "Install" };
                let b = ui.add_sized([160.0, 38.0], egui::Button::new(RichText::new(text).strong()));
                if b.on_hover_text(format!("{text}\nInstalls {app} and everything it needs into the folder above. Steps that are already done are skipped.")).clicked() {
                    action = Action::Install;
                }
            }
            State::Running => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(format!("Step {step} of {steps}: {label}")).strong());
                });
                let frac = match bytes {
                    Some((d, t)) if t > 0 => {
                        ui.label(RichText::new(format!("{} of {}", mb(d), mb(t))).color(DIM));
                        d as f32 / t as f32
                    }
                    _ => {
                        let secs = started.elapsed().as_secs();
                        ui.label(RichText::new(format!("{}:{:02} so far", secs / 60, secs % 60)).color(DIM));
                        (step.saturating_sub(1)) as f32 / steps.max(1) as f32
                    }
                };
                ui.add(egui::ProgressBar::new(frac).desired_height(10.0));
            }
            State::Done => {
                ui.label(RichText::new(format!("{app} is installed.")).color(OK_GREEN).strong().size(18.0));
                ui.horizontal(|ui| {
                    if ui.add_sized([160.0, 38.0], egui::Button::new(RichText::new(format!("Open {app}")).strong()))
                        .on_hover_text(format!("Open {app}\nStarts {app} and closes Setup. Next time, use the {app} shortcut on the desktop or in the Start menu.")).clicked() {
                        action = Action::Open;
                    }
                    if ui.add_sized([100.0, 38.0], egui::Button::new("Close")).on_hover_text("Close\nCloses Setup.").clicked() {
                        action = Action::Close;
                    }
                });
            }
        }
        if state == State::Failed && !error.is_empty() {
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(&error).color(ERR_RED)).wrap());
        }

        if !lines.is_empty() {
            ui.add_space(10.0);
            ui.separator();
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                for (mark, line) in &lines {
                    let (sym, color) = match mark {
                        Mark::Done => ("✔", OK_GREEN),
                        Mark::Skipped => ("–", DIM),
                        Mark::Failed => ("✖", ERR_RED),
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(sym).color(color));
                        ui.add(egui::Label::new(RichText::new(line).color(if *mark == Mark::Failed { ERR_RED } else { Color32::from_gray(215) })).wrap());
                    });
                }
            });
        }
    });
    action
}

fn existing_parent(folder: &str) -> PathBuf {
    let mut p = PathBuf::from(folder);
    while !p.exists() {
        match p.parent() {
            Some(q) => p = q.to_path_buf(),
            None => return PathBuf::from(r"C:\"),
        }
    }
    p
}

/// Start the installed program without a console window and without waiting for it.
pub fn open(exe: &Path, workdir: &Path) -> Result<(), String> {
    Command::new(exe).current_dir(workdir).spawn().map(|_| ()).map_err(|e| format!("Could not start {}: {e}", exe.display()))
}
