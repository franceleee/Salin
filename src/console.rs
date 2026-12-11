//! [Claude] 1.0.23 (Franz): Salin's console. Every part of Salin records its
//! errors, warnings and what it is doing here, so a problem that came and went
//! can still be looked at afterwards.
//!
//! - Every line goes to memory (the **Console** tab, shown in developer mode)
//!   and to a log file, `logs\salin-YYYY-MM-DD.log` in Salin's folder, one file
//!   per day. The file is written whether developer mode is on or not, so the
//!   Console shows the whole session when it is turned on later.
//! - Log files older than 7 days are deleted when Salin starts (and when a new
//!   day's file is begun while it runs).
//! - A crash is written before Salin closes: a Rust panic (any thread; release
//!   builds abort on one) with where it happened, and on Windows a crash in
//!   native code (whisper, ONNX Runtime, mpv, a driver) with the exception
//!   code and the DLL it happened in.
//! - Keys never reach the log: a key Salin uses is registered with
//!   `hide_secret`, and anything shaped like a Google key or a `key=` in a
//!   web address is hidden too.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, SystemTime};

pub const LOG_FOLDER: &str = "logs";
/// Log files older than this are deleted.
pub const KEEP_DAYS: u64 = 7;
/// Lines kept in memory for the Console tab (the file keeps everything).
const KEEP_LINES: usize = 20_000;
/// A message shown in the window that was already recorded (by the part it
/// came from) within this many lines is not recorded again.
const RECENT_LINES: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Info,
    Warning,
    Error,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Info => "INFO",
            Level::Warning => "WARN",
            Level::Error => "ERROR",
        }
    }
}

/// Which part of Salin a line came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    App,
    Settings,
    Models,
    Audio,
    Whisper,
    Gemini,
    Voice,
    Race,
    Overlay,
    Media,
    Player,
    VoiceId,
    Speakers,
    Songs,
    Tray,
    Crash,
}

impl Part {
    pub const ALL: [Part; 16] = [
        Part::App, Part::Settings, Part::Models, Part::Audio, Part::Whisper, Part::Gemini, Part::Voice, Part::Race,
        Part::Overlay, Part::Media, Part::Player, Part::VoiceId, Part::Speakers, Part::Songs, Part::Tray, Part::Crash,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::App => "App",
            Part::Settings => "Settings",
            Part::Models => "Models",
            Part::Audio => "Audio",
            Part::Whisper => "Whisper",
            Part::Gemini => "Gemini",
            Part::Voice => "Voice",
            Part::Race => "Race",
            Part::Overlay => "Overlay",
            Part::Media => "Media",
            Part::Player => "Player",
            Part::VoiceId => "VoiceID",
            Part::Speakers => "Speakers",
            Part::Songs => "Songs",
            Part::Tray => "Tray",
            Part::Crash => "Crash",
        }
    }
}

/// One console line.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Counts up from 1 for the whole session.
    pub seq: u64,
    /// Local time, "HH:MM:SS.mmm".
    pub time: String,
    pub level: Level,
    pub part: Part,
    pub text: String,
}

impl Line {
    /// The line as the log file and Copy write it.
    pub fn formatted(&self) -> String {
        format_line(&self.time, self.level, self.part, &self.text)
    }
}

fn format_line(time: &str, level: Level, part: Part, text: &str) -> String {
    let head = format!("{time}  {:<5}  [{}]  ", level.name(), part.name());
    let indent = " ".repeat(head.chars().count());
    let mut out = String::new();
    for (n, piece) in text.trim_end().lines().enumerate() {
        if n == 0 {
            out.push_str(&head);
        } else {
            out.push('\n');
            out.push_str(&indent);
        }
        out.push_str(piece);
    }
    if out.is_empty() {
        out.push_str(head.trim_end());
    }
    out
}

#[derive(Default)]
struct Console {
    lines: VecDeque<Line>,
    seq: u64,
    dir: Option<PathBuf>,
    /// The day of the open file ("YYYY-MM-DD") and the file.
    file: Option<(String, File)>,
    secrets: Vec<String>,
    /// The log file could not be written (said once).
    file_problem: Option<String>,
}

static CONSOLE: OnceLock<Mutex<Console>> = OnceLock::new();

fn console() -> MutexGuard<'static, Console> {
    CONSOLE.get_or_init(Default::default).lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// For the crash handlers: never waits for long, because the crash may have
/// happened while this very thread held the console.
fn console_for_crash() -> Option<MutexGuard<'static, Console>> {
    let cell = CONSOLE.get_or_init(Default::default);
    for _ in 0..50 {
        match cell.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    None
}

/// Starts the log file in `<app_dir>\logs`, deletes files older than 7 days
/// and installs the crash handlers. Lines recorded before this are kept and
/// written to the file now.
pub fn init(app_dir: &Path) {
    let dir = app_dir.join(LOG_FOLDER);
    let removed = {
        let mut c = console();
        c.dir = Some(dir.clone());
        let made = fs::create_dir_all(&dir).map_err(|e| format!("could not make {}: {e}", dir.display()));
        if let Err(problem) = made {
            c.file_problem = Some(problem);
        }
        let removed = remove_old_logs(&dir, SystemTime::now(), Duration::from_secs(KEEP_DAYS * 24 * 3600));
        let earlier: Vec<Line> = c.lines.iter().cloned().collect();
        for line in earlier {
            let stamp = now();
            write_to_file(&mut c, &stamp, &line.formatted());
        }
        removed
    };
    install_crash_handlers();
    info(Part::App, format!(
        "Salin {} started ({}, {}). Log: {}",
        env!("CARGO_PKG_VERSION"),
        if cfg!(feature = "cuda") { "NVIDIA CUDA build" } else { "processor build" },
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "exe path unknown".to_owned()),
        dir.display()
    ));
    if !removed.is_empty() {
        info(Part::App, format!("Deleted {} log file{} older than {KEEP_DAYS} days: {}", removed.len(), if removed.len() == 1 { "" } else { "s" }, removed.join(", ")));
    }
    if let Some(problem) = console().file_problem.clone() {
        warn(Part::App, format!("The log file can't be written, so the Console only keeps this session: {problem}"));
    }
}

pub fn info(part: Part, text: impl Into<String>) {
    record(Level::Info, part, text.into());
}

pub fn warn(part: Part, text: impl Into<String>) {
    record(Level::Warning, part, text.into());
}

pub fn error(part: Part, text: impl Into<String>) {
    record(Level::Error, part, text.into());
}

/// A message the window shows (a warning, the status line, a page's message
/// line). Skipped when the same text was recorded a moment ago, which is the
/// case when the part it came from already recorded it.
pub fn shown(level: Level, part: Part, text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let mut c = console();
    let hidden = hide_keys(text, &c.secrets);
    if c.lines.iter().rev().take(RECENT_LINES).any(|line| line.text == hidden) {
        return;
    }
    push(&mut c, level, part, hidden);
}

pub fn record(level: Level, part: Part, text: String) {
    let mut c = console();
    let hidden = hide_keys(&text, &c.secrets);
    push(&mut c, level, part, hidden);
}

fn push(c: &mut Console, level: Level, part: Part, text: String) {
    let stamp = now();
    c.seq += 1;
    let line = Line { seq: c.seq, time: stamp.time(), level, part, text };
    write_to_file(c, &stamp, &line.formatted());
    c.lines.push_back(line);
    while c.lines.len() > KEEP_LINES {
        c.lines.pop_front();
    }
}

fn write_to_file(c: &mut Console, stamp: &Stamp, text: &str) {
    let Some(dir) = c.dir.clone() else { return };
    let day = stamp.day();
    if c.file.as_ref().map(|(d, _)| d != &day).unwrap_or(true) {
        let path = dir.join(format!("salin-{day}.log"));
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(file) => {
                let new_day = c.file.is_some();
                c.file = Some((day, file));
                if new_day {
                    remove_old_logs(&dir, SystemTime::now(), Duration::from_secs(KEEP_DAYS * 24 * 3600));
                }
            }
            Err(e) => {
                c.file = None;
                if c.file_problem.is_none() {
                    c.file_problem = Some(format!("could not open {}: {e}", path.display()));
                }
                return;
            }
        }
    }
    if let Some((_, file)) = c.file.as_mut() {
        // One write per line and no buffer, so a crash right after keeps it.
        let _ = file.write_all(format!("{} {}\n", stamp.day(), text).as_bytes());
    }
}

/// Lines recorded after `after` (a Line's seq; 0 for all that are kept).
pub fn lines_after(after: u64) -> Vec<Line> {
    let c = console();
    let start = c.lines.partition_point(|line| line.seq <= after);
    c.lines.range(start..).cloned().collect()
}

/// The folder the log files are in (once `init` ran).
pub fn log_folder() -> Option<PathBuf> {
    console().dir.clone()
}

/// Why the log file can't be written, if it can't.
pub fn file_problem() -> Option<String> {
    console().file_problem.clone()
}

/// A key or password Salin uses: it is replaced in every line from now on.
pub fn hide_secret(secret: &str) {
    let secret = secret.trim();
    if secret.len() < 8 {
        return;
    }
    let mut c = console();
    if !c.secrets.iter().any(|s| s == secret) {
        c.secrets.push(secret.to_owned());
    }
}

pub const HIDDEN: &str = "[key hidden]";

/// Removes the registered secrets, anything shaped like a Google API key
/// ("AIza…", "AQ.…") and the value of a `key=` in a web address.
pub fn hide_keys(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_owned();
    for secret in secrets {
        if !secret.is_empty() {
            out = out.replace(secret.as_str(), HIDDEN);
        }
    }
    let key_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let mut result = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while !rest.is_empty() {
        let lower = rest.to_ascii_lowercase();
        let starts: [(Option<usize>, usize, usize); 3] = [
            (lower.find("key="), 4, 1),
            (rest.find("AIza"), 0, 30),
            (rest.find("AQ."), 0, 20),
        ];
        let next = starts.iter().filter_map(|(at, skip, least)| at.map(|at| (at, *skip, *least))).min_by_key(|(at, _, _)| *at);
        let Some((at, skip, least)) = next else {
            result.push_str(rest);
            break;
        };
        let value_start = at + skip;
        let value_len = rest[value_start..].find(|c: char| !key_char(c)).unwrap_or(rest.len() - value_start);
        let boundary = at == 0 || !rest[..at].ends_with(|c: char| c.is_ascii_alphanumeric());
        if value_len >= least && boundary && !rest[value_start..value_start + value_len].starts_with(HIDDEN) {
            result.push_str(&rest[..value_start]);
            result.push_str(HIDDEN);
            rest = &rest[value_start + value_len..];
        } else {
            let step = value_start.max(at + 1);
            let step = (step..=rest.len()).find(|i| rest.is_char_boundary(*i)).unwrap_or(rest.len());
            result.push_str(&rest[..step]);
            rest = &rest[step..];
        }
    }
    result
}

/// Deletes `salin-*.log` files in `dir` last written more than `keep` ago.
/// Returns the names deleted.
pub fn remove_old_logs(dir: &Path, now: SystemTime, keep: Duration) -> Vec<String> {
    let mut removed = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else { return removed };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if !(lower.starts_with("salin-") && lower.ends_with(".log")) {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else { continue };
        if now.duration_since(modified).map(|age| age > keep).unwrap_or(false) && fs::remove_file(entry.path()).is_ok() {
            removed.push(name);
        }
    }
    removed.sort();
    removed
}

// ---- time ------------------------------------------------------------------

/// A local date and time.
#[derive(Clone, Copy, Debug)]
struct Stamp {
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milli: u16,
}

impl Stamp {
    fn day(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    fn time(&self) -> String {
        format!("{:02}:{:02}:{:02}.{:03}", self.hour, self.minute, self.second, self.milli)
    }
}

#[cfg(windows)]
fn now() -> Stamp {
    let mut t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    Stamp { year: t.wYear, month: t.wMonth, day: t.wDay, hour: t.wHour, minute: t.wMinute, second: t.wSecond, milli: t.wMilliseconds }
}

/// Elsewhere: UTC (Salin is a Windows program; this only keeps it building).
#[cfg(not(windows))]
fn now() -> Stamp {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let days = (secs / 86_400) as i64;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u16;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u16;
    let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as u16;
    let of_day = secs % 86_400;
    Stamp { year, month, day, hour: (of_day / 3600) as u16, minute: (of_day / 60 % 60) as u16, second: (of_day % 60) as u16, milli: since.subsec_millis() as u16 }
}

// ---- crashes -----------------------------------------------------------------

fn crash_line(text: String) {
    if let Some(mut c) = console_for_crash() {
        let hidden = hide_keys(&text, &c.secrets);
        push(&mut c, Level::Error, Part::Crash, hidden);
    }
}

fn install_crash_handlers() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    if INSTALLED.set(()).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("unnamed").to_owned();
        let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
            (*text).to_owned()
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            text.clone()
        } else {
            "no message".to_owned()
        };
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_else(|| "an unknown place".to_owned());
        crash_line(format!("Salin crashed (panic) in thread \"{name}\" at {place}: {message}"));
        previous(info);
    }));
    #[cfg(windows)]
    native::install();
}

#[cfg(windows)]
mod native {
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
    use windows_sys::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};

    pub fn install() {
        unsafe { SetUnhandledExceptionFilter(Some(filter)) };
    }

    /// What a Windows exception code means, for the common ones.
    pub fn exception_name(code: u32) -> &'static str {
        match code {
            0xC000_0005 => "access violation (read or write of memory it may not use)",
            0xC000_00FD => "stack overflow",
            0xC000_001D => "illegal instruction (the processor lacks an instruction the code uses)",
            0xC000_0094 => "integer division by zero",
            0xC000_0409 => "fast fail / stack buffer overrun",
            0xC000_0374 => "heap corruption",
            0xC000_0006 => "in-page error (a file the program runs from could not be read)",
            0xE06D_7363 => "C++ exception not caught",
            0x8000_0003 => "breakpoint",
            _ => "Windows exception",
        }
    }

    /// The DLL or exe that holds this address.
    fn module_of(address: *const core::ffi::c_void) -> String {
        let mut module: HMODULE = std::ptr::null_mut();
        let found = unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, address as *const u16, &mut module) };
        if found == 0 || module.is_null() {
            return "an unknown module".to_owned();
        }
        let mut name = [0u16; 520];
        let len = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&name[..len.min(name.len())]);
        let offset = address as usize - module as usize;
        format!("{path} (+0x{offset:x})")
    }

    unsafe extern "system" fn filter(info: *const EXCEPTION_POINTERS) -> i32 {
        let text = unsafe {
            match info.as_ref().and_then(|i| i.ExceptionRecord.as_ref()) {
                Some(record) => {
                    let code = record.ExceptionCode as u32;
                    let thread = std::thread::current();
                    format!(
                        "Salin crashed in native code: {} (0x{code:08X}) in thread \"{}\", in {}",
                        exception_name(code),
                        thread.name().unwrap_or("unnamed"),
                        module_of(record.ExceptionAddress)
                    )
                }
                None => "Salin crashed in native code (no details)".to_owned(),
            }
        };
        super::crash_line(text);
        // Windows goes on as it would have (Salin closes).
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_hidden() {
        let secrets = vec!["my-secret-key-123".to_owned()];
        assert_eq!(hide_keys("failed with my-secret-key-123 here", &secrets), format!("failed with {HIDDEN} here"));
        let url = "could not connect to wss://example.com/ws?key=AIzaSyA1234567890abcdefghijklmnopqrstu&x=1: refused";
        let hidden = hide_keys(url, &[]);
        assert!(!hidden.contains("AIzaSy"), "{hidden}");
        assert!(hidden.contains("key=[key hidden]&x=1"), "{hidden}");
        let bare = hide_keys("key AIzaSyA1234567890abcdefghijklmnopqrstu in text", &[]);
        assert_eq!(bare, format!("key {HIDDEN} in text"));
        let new_style = hide_keys("a AQ.Ab8RN6Kq0abcdefghijklmnopqrstuvwxyz0123 b", &[]);
        assert_eq!(new_style, format!("a {HIDDEN} b"));
        // Ordinary text is left alone.
        let plain = "The key= setting is empty; AIza and AQ. alone are fine. Monkey=3";
        assert_eq!(hide_keys(plain, &[]), plain);
        assert_eq!(hide_keys("é key=ab ü", &[]), format!("é key={HIDDEN} ü"));
    }

    #[test]
    fn lines_are_formatted_with_time_level_and_part() {
        assert_eq!(format_line("12:00:01.002", Level::Error, Part::Gemini, "it failed"), "12:00:01.002  ERROR  [Gemini]  it failed");
        let two = format_line("12:00:01.002", Level::Info, Part::App, "one\ntwo");
        assert_eq!(two.lines().count(), 2);
        assert!(two.lines().nth(1).unwrap().ends_with("two"));
        assert!(two.lines().nth(1).unwrap().starts_with("    "));
    }

    #[test]
    fn old_log_files_are_deleted_after_seven_days() {
        let dir = std::env::temp_dir().join(format!("salin-console-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        let make = |name: &str, age_days: u64| {
            let path = dir.join(name);
            fs::write(&path, "x").unwrap();
            let file = File::options().write(true).open(&path).unwrap();
            file.set_modified(now - Duration::from_secs(age_days * 86_400)).unwrap();
        };
        make("salin-2026-12-01.log", 10);
        make("salin-2026-12-05.log", 8);
        make("salin-2026-12-09.log", 2);
        make("salin-2026-12-11.log", 0);
        make("other.log", 30);
        let removed = remove_old_logs(&dir, now, Duration::from_secs(KEEP_DAYS * 86_400));
        assert_eq!(removed, vec!["salin-2026-12-01.log".to_owned(), "salin-2026-12-05.log".to_owned()]);
        assert!(dir.join("salin-2026-12-09.log").exists());
        assert!(dir.join("salin-2026-12-11.log").exists());
        assert!(dir.join("other.log").exists(), "only Salin's own logs are deleted");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lines_are_kept_in_order_and_shown_messages_are_not_doubled() {
        error(Part::Gemini, "console test: Gemini closed the connection (code 1011)");
        let before = lines_after(0).last().map(|l| l.seq).unwrap_or(0);
        shown(Level::Warning, Part::App, "console test: Gemini closed the connection (code 1011)");
        // Other tests run at the same time and may record lines too.
        let ours = || lines_after(before).into_iter().filter(|l| l.text.starts_with("console test:")).collect::<Vec<_>>();
        assert!(ours().is_empty(), "an already recorded message is not recorded again");
        shown(Level::Warning, Part::Media, "console test: a new message");
        let new = ours();
        assert_eq!(new.len(), 1);
        assert_eq!(new[0].part, Part::Media);
        assert_eq!(new[0].level, Level::Warning);
        assert_eq!(new[0].time.len(), 12);
    }

    #[cfg(windows)]
    #[test]
    fn native_crash_codes_have_names() {
        assert!(native::exception_name(0xC000_0005).starts_with("access violation"));
        assert_eq!(native::exception_name(0x1234), "Windows exception");
    }
}
