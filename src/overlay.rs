//! The subtitle overlay: a borderless, always-on-top window outside Salin's main
//! window. On Windows it is a layered window drawn with GDI+ into a 32-bit
//! bitmap, so text and background each have their own transparency and any
//! installed font can be used. Unlocked, it is moved by the bar along its top and
//! resized by the grip in its bottom-right corner; everywhere else clicks pass
//! through. Locked, every click passes through to what is under it.
//!
//! [Claude] 1.0.8: the text always has the chosen size. When the lines need more
//! room than the size the user gave the overlay, the window grows (downwards
//! near the top of the screen, upwards near the bottom, both ways in the
//! middle) and shrinks back once the room is no longer needed.
//!
//! [Claude] 1.0.12 (Franz): easier to use. The bar along the top has buttons
//! (A− and A+ for the text size, lock, ✕ to hide); any edge or corner resizes
//! it; a double-click on the bar puts it back at the bottom centre. With "Hide
//! the controls until I hover" (on by default) the bar, buttons and edges are
//! invisible until the mouse is over the overlay. Locked, hovering shows only
//! the lock, the one place that takes a click; every other click passes
//! through.
//!
//! [Claude] 1.0.13 (Franz): "Keep the box the same size" (fixed_size): the
//! overlay stays the size it was given and never grows; lines that don't fit
//! drop their oldest first, and the background is one box filling it.
//!
//! [Claude] 1.0.14 (Franz): the line being spoken has the same colour as the
//! finished lines (the separate live colour is gone), and "Show only the line
//! being spoken" (live_only) hides the finished lines.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundStyle {
    /// One box behind each line.
    PerLine,
    /// One box behind all lines together.
    Block,
    /// No box; rely on the outline and shadow.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlaySettings {
    pub enabled: bool,
    /// Locked: clicks pass through. Unlocked: the top bar moves it, the corner grip resizes it.
    pub locked: bool,
    /// [Claude] 1.0.12 (Franz): the bar, its buttons and the edges are
    /// invisible until the mouse is over the overlay (on when missing).
    pub hide_controls: bool,
    /// [Claude] 1.0.13 (Franz): the box keeps the size the user gave it: the
    /// window never grows for long lines, and with a background the box fills
    /// the whole overlay, with or without text (off when missing).
    pub fixed_size: bool,
    pub show_live_line: bool,
    /// [Claude] 1.0.14 (Franz): only the line being spoken shows (in the
    /// overlay and in the captions panel); a finished line stays until the
    /// next one starts or its time is up (off when missing).
    pub live_only: bool,
    pub max_lines: u32,
    pub hold_seconds: f32,
    /// Fades the whole overlay (0..1).
    pub opacity: f32,
    pub font_family: String,
    pub text_size: f32,
    pub bold: bool,
    pub italic: bool,
    pub text_color: [u8; 3],
    pub text_alpha: f32,
    pub background: BackgroundStyle,
    pub background_color: [u8; 3],
    pub background_alpha: f32,
    pub outline_width: f32,
    pub outline_color: [u8; 3],
    pub outline_alpha: f32,
    pub shadow_color: [u8; 3],
    /// 0 turns the shadow off.
    pub shadow_alpha: f32,
    pub align: TextAlign,
    pub line_spacing: f32,
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            locked: false,
            hide_controls: true,
            fixed_size: false,
            show_live_line: true,
            live_only: false,
            max_lines: 2,
            hold_seconds: 7.0,
            opacity: 1.0,
            font_family: "Segoe UI".to_owned(),
            text_size: 30.0,
            bold: true,
            italic: false,
            text_color: [255, 255, 255],
            text_alpha: 1.0,
            background: BackgroundStyle::PerLine,
            background_color: [16, 17, 21],
            background_alpha: 0.6,
            outline_width: 2.0,
            outline_color: [0, 0, 0],
            outline_alpha: 1.0,
            shadow_color: [0, 0, 0],
            shadow_alpha: 0.5,
            align: TextAlign::Center,
            line_spacing: 4.0,
        }
    }
}

#[derive(Default)]
pub struct OverlayState {
    pub settings: OverlaySettings,
    /// Finished lines, with the speaker colour VoiceID gave them.
    lines: VecDeque<(String, Option<[u8; 3]>, Instant)>,
    partial: String,
    closed_by_user: bool,
    /// Where the overlay window is (screen pixels), kept up to date by the
    /// overlay thread so it can be saved.
    pub position: Option<[f32; 2]>,
    pub size: Option<[f32; 2]>,
    /// Installed font families, filled in by the overlay thread.
    pub font_families: Vec<String>,
}

pub type SharedOverlay = Arc<Mutex<OverlayState>>;

/// A finished line and its VoiceID colour (None: the text colour).
pub type ShownLine = (String, Option<[u8; 3]>);

impl OverlayState {
    pub fn with_settings(settings: OverlaySettings) -> Self {
        Self { settings, ..Self::default() }
    }

    /// Adds a finished line; color (VoiceID) replaces the text colour.
    pub fn push_line(&mut self, text: &str, color: Option<[u8; 3]>) {
        self.lines.push_back((text.to_owned(), color, Instant::now()));
        while self.lines.len() > 8 {
            self.lines.pop_front();
        }
        self.partial.clear();
    }

    pub fn set_partial(&mut self, text: &str) {
        self.partial = text.to_owned();
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.partial.clear();
    }

    /// True once after the user closed the overlay window (Alt+F4).
    pub fn take_closed_by_user(&mut self) -> bool {
        std::mem::take(&mut self.closed_by_user)
    }

    fn visible_lines(&self) -> (Vec<ShownLine>, Option<String>) {
        let hold = Duration::from_secs_f32(self.settings.hold_seconds.max(1.0));
        let recent: Vec<ShownLine> = self
            .lines
            .iter()
            .filter(|(_, _, at)| at.elapsed() <= hold)
            .map(|(text, color, _)| (text.clone(), *color))
            .collect();
        let spoken = (!self.partial.trim().is_empty()).then(|| self.partial.clone());
        // [Claude] 1.0.14 (Franz): only the line being spoken; when it is
        // finished it stays until the next one starts or its time is up.
        if self.settings.live_only {
            return match spoken {
                Some(line) => (Vec::new(), Some(line)),
                None => (recent.last().cloned().into_iter().collect(), None),
            };
        }
        let keep = self.settings.max_lines.max(1) as usize;
        let finals = recent[recent.len().saturating_sub(keep)..].to_vec();
        let partial = spoken.filter(|_| self.settings.show_live_line);
        (finals, partial)
    }
}

/// Starts the overlay window on its own thread (once).
pub fn start(shared: SharedOverlay) {
    #[cfg(windows)]
    native::start(shared);
    #[cfg(not(windows))]
    let _ = shared;
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::Graphics::GdiPlus::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, GetDpiForWindow};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    // The GDI+ glob import brings a constant named Ok; keep Result's Ok usable.
    use std::result::Result::Ok;
    const GP_OK: Status = 0;
    const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;
    const HT_TRANSPARENT: isize = -1;
    const TIMER_ID: usize = 1;
    const MIN_WIDTH: i32 = 240;
    const MIN_HEIGHT: i32 = 60;
    /// [Claude] 1.0.7: the move bar's height and the resize grip's size at 96 DPI.
    /// [Claude] 1.0.12: a taller bar for its buttons, and edges that resize.
    const BAR_HEIGHT: f32 = 30.0;
    const GRIP_SIZE: f32 = 18.0;
    const EDGE: f32 = 6.0;
    const BUTTON: f32 = 22.0;
    /// How far the controls fade in or out per 50 ms tick.
    const FADE_STEP: f32 = 0.25;

    #[derive(Clone, Copy)]
    struct Drag {
        cursor: POINT,
        rect: RECT,
        left: bool,
        top: bool,
        right: bool,
        bottom: bool,
    }

    thread_local! {
        static HWND_CELL: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
        static SHARED: RefCell<Option<SharedOverlay>> = const { RefCell::new(None) };
        static DRAG: Cell<Option<Drag>> = const { Cell::new(None) };
        /// True while Windows moves the window by its bar (between
        /// WM_ENTERSIZEMOVE and WM_EXITSIZEMOVE).
        static MOVING: Cell<bool> = const { Cell::new(false) };
        static LAST_SIGNATURE: Cell<u64> = const { Cell::new(0) };
        static LAST_TOPMOST: Cell<Option<Instant>> = const { Cell::new(None) };
        /// [Claude] 1.0.8: the size and place the user gave the overlay; the
        /// window can be taller than this while the lines need the room.
        static BASE: Cell<Option<RECT>> = const { Cell::new(None) };
        /// The rectangle the overlay last gave its window, to tell the
        /// user's moves and resizes apart from its own growing.
        static LAST_SET: Cell<Option<RECT>> = const { Cell::new(None) };
        /// [Claude] 1.0.12: how visible the controls are now (0..1), faded
        /// towards what the mouse asks for.
        static CONTROLS_ALPHA: Cell<f32> = const { Cell::new(0.0) };
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn shared() -> Option<SharedOverlay> {
        SHARED.with(|cell| cell.borrow().clone())
    }

    pub fn start(shared_state: SharedOverlay) {
        let result = std::thread::Builder::new().name("salin-overlay".to_owned()).spawn(move || unsafe { run(shared_state) });
        if let Err(error) = result {
            crate::console::error(crate::console::Part::Overlay, format!("Salin could not start the subtitle overlay thread: {error}"));
        }
    }

    unsafe fn run(shared_state: SharedOverlay) {
        let mut token = 0usize;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        let started = unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
        if started != GP_OK {
            // [Claude] 1.0.23: this used to fail without a word.
            crate::console::error(crate::console::Part::Overlay, format!("The subtitle overlay could not start: GDI+ failed to start (status {started})"));
            return;
        }
        let families = unsafe { installed_font_families() };
        let (position, size) = {
            let Ok(mut state) = shared_state.lock() else {
                crate::console::error(crate::console::Part::Overlay, "The subtitle overlay could not start: its settings could not be read after an earlier crash");
                return;
            };
            state.font_families = families;
            (state.position, state.size)
        };
        SHARED.with(|cell| *cell.borrow_mut() = Some(shared_state));

        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        let class_name = wide("SalinSubtitleOverlay");
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_SIZEALL) },
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        unsafe { RegisterClassExW(&class) };

        let (x, y, w, h) = initial_rect(position, size);
        let title = wide("Salin subtitles");
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                x,
                y,
                w,
                h,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            )
        };
        if hwnd.is_null() {
            crate::console::error(crate::console::Part::Overlay, format!("The subtitle overlay could not start: Windows did not make its window (error {})", unsafe { windows_sys::Win32::Foundation::GetLastError() }));
            return;
        }
        crate::console::info(crate::console::Part::Overlay, "The subtitle overlay window is open");
        HWND_CELL.with(|cell| cell.set(hwnd));
        unsafe { SetTimer(hwnd, TIMER_ID, 50, None) };
        unsafe { tick(true) };

        let mut message: MSG = unsafe { std::mem::zeroed() };
        while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    /// The saved rectangle when it is still on a connected monitor, otherwise
    /// the bottom centre of the primary monitor's work area.
    fn initial_rect(position: Option<[f32; 2]>, size: Option<[f32; 2]>) -> (i32, i32, i32, i32) {
        let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let primary = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
        unsafe { GetMonitorInfoW(primary, &mut info) };
        let work = info.rcWork;
        let work_w = (work.right - work.left).max(MIN_WIDTH);
        let default_w = ((1100.0 * scale) as i32).min(work_w - 40).max(MIN_WIDTH);
        let default_h = ((170.0 * scale) as i32).max(MIN_HEIGHT);
        let (w, h) = match size {
            Some([w, h]) => ((w as i32).max(MIN_WIDTH), (h as i32).max(MIN_HEIGHT)),
            None => (default_w, default_h),
        };
        if let Some([x, y]) = position {
            let rect = RECT { left: x as i32, top: y as i32, right: x as i32 + w, bottom: y as i32 + h };
            if !unsafe { MonitorFromRect(&rect, MONITOR_DEFAULTTONULL) }.is_null() {
                return (x as i32, y as i32, w, h);
            }
        }
        let (x, y) = bottom_centre(work, w, h, scale);
        (x, y, w, h)
    }

    /// Where a w × h overlay sits at the bottom centre of a work area.
    fn bottom_centre(work: RECT, w: i32, h: i32, scale: f32) -> (i32, i32) {
        (work.left + ((work.right - work.left) - w) / 2, work.bottom - h - (80.0 * scale) as i32)
    }

    /// [Claude] 1.0.12: a double-click on the bar puts the overlay back at the
    /// bottom centre of the monitor it is on, keeping the size the user gave it.
    unsafe fn reset_place(hwnd: HWND) {
        let base = BASE.with(|c| c.get()).unwrap_or_else(|| window_rect(hwnd));
        let (w, h) = (base.right - base.left, base.bottom - base.top);
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let monitor = unsafe { MonitorFromRect(&base, MONITOR_DEFAULTTONEAREST) };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return;
        }
        let (x, y) = bottom_centre(info.rcWork, w, h, window_scale(hwnd));
        let rect = RECT { left: x, top: y, right: x + w, bottom: y + h };
        unsafe { SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
        BASE.with(|c| c.set(Some(rect)));
        LAST_SET.with(|c| c.set(Some(rect)));
        unsafe { tick(true) };
    }

    unsafe fn installed_font_families() -> Vec<String> {
        let mut collection = std::ptr::null_mut();
        if unsafe { GdipNewInstalledFontCollection(&mut collection) } != GP_OK {
            return Vec::new();
        }
        let mut count = 0;
        unsafe { GdipGetFontCollectionFamilyCount(collection, &mut count) };
        let mut families = vec![std::ptr::null_mut(); count.max(0) as usize];
        let mut found = 0;
        unsafe { GdipGetFontCollectionFamilyList(collection, count, families.as_mut_ptr(), &mut found) };
        let mut names = Vec::new();
        for family in families.into_iter().take(found.max(0) as usize) {
            let mut buffer = [0u16; 32];
            if unsafe { GdipGetFamilyName(family, buffer.as_mut_ptr(), 0) } == GP_OK {
                let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
                let name = String::from_utf16_lossy(&buffer[..end]);
                if !name.is_empty() && !name.starts_with('@') {
                    names.push(name);
                }
            }
        }
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    }

    fn window_rect(hwnd: HWND) -> RECT {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(hwnd, &mut rect) };
        rect
    }

    fn cursor() -> POINT {
        let mut point = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut point) };
        point
    }

    fn window_scale(hwnd: HWND) -> f32 {
        (unsafe { GetDpiForWindow(hwnd) }) as f32 / 96.0
    }

    /// The move bar's height and the resize grip's size in pixels at this scale.
    /// draw() and handle_at() both use it, so what is drawn is what is hit.
    fn handle_sizes(scale: f32) -> (f32, f32) {
        (BAR_HEIGHT * scale, GRIP_SIZE * scale)
    }

    /// [Claude] 1.0.12: the buttons on the bar.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub(super) enum Button {
        Smaller,
        Bigger,
        Lock,
        Close,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub(super) enum Handle {
        Move,
        /// Which sides a drag moves.
        Resize { left: bool, top: bool, right: bool, bottom: bool },
        Button(Button),
    }

    /// A rectangle in window pixels.
    #[derive(Clone, Copy, Debug)]
    pub(super) struct Area {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    }

    impl Area {
        fn contains(&self, x: f32, y: f32) -> bool {
            x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
        }
    }

    /// [Claude] 1.0.12: the bar's buttons, left to right A−, A+, lock, ✕,
    /// at its right end. Locked, only the lock (at the same place).
    pub(super) fn buttons(w: f32, scale: f32, locked: bool) -> Vec<(Button, Area)> {
        let (bar, _) = handle_sizes(scale);
        let size = BUTTON * scale;
        let gap = 4.0 * scale;
        let y = (bar - size) / 2.0;
        let order = [Button::Smaller, Button::Bigger, Button::Lock, Button::Close];
        let right = w - 6.0 * scale;
        order
            .iter()
            .enumerate()
            .map(|(i, b)| (*b, Area { x: right - (order.len() - i) as f32 * (size + gap) + gap, y, w: size, h: size }))
            .filter(|(b, _)| !locked || *b == Button::Lock)
            .collect()
    }

    /// [Claude] 1.0.12: what a point (window pixels) of a w × h overlay is
    /// on. Unlocked: the buttons, then the edges and corners (the corners
    /// grip-sized, the bottom-right grip all of it), then the bar. Locked:
    /// only the lock.
    pub(super) fn zone(w: f32, h: f32, scale: f32, locked: bool, x: f32, y: f32) -> Option<Handle> {
        if x < 0.0 || y < 0.0 || x >= w || y >= h {
            return None;
        }
        if let Some((button, _)) = buttons(w, scale, locked).into_iter().find(|(_, area)| area.contains(x, y)) {
            return Some(Handle::Button(button));
        }
        if locked {
            return None;
        }
        let (bar, grip) = handle_sizes(scale);
        let edge = EDGE * scale;
        let (near_l, near_r, near_t, near_b) = (x < edge, x >= w - edge, y < edge, y >= h - edge);
        let (in_l, in_r, in_t, in_b) = (x < grip, x >= w - grip, y < grip, y >= h - grip);
        if in_r && in_b {
            return Some(Handle::Resize { left: false, top: false, right: true, bottom: true });
        }
        let side = near_l || near_r;
        let end = near_t || near_b;
        let (left, right, top, bottom) = (near_l || (end && in_l), near_r || (end && in_r), near_t || (side && in_t), near_b || (side && in_b));
        if left || right || top || bottom {
            return Some(Handle::Resize { left, top, right, bottom });
        }
        if y < bar {
            return Some(Handle::Move);
        }
        None
    }

    /// What a screen point is on, if anything.
    fn handle_at(hwnd: HWND, point: POINT) -> Option<Handle> {
        let rect = window_rect(hwnd);
        let (x, y) = ((point.x - rect.left) as f32, (point.y - rect.top) as f32);
        let (w, h) = ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32);
        zone(w, h, window_scale(hwnd), is_locked(), x, y)
    }

    fn inside(hwnd: HWND, point: POINT) -> bool {
        let rect = window_rect(hwnd);
        point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
    }

    fn dragging() -> bool {
        DRAG.with(|d| d.get()).is_some() || MOVING.with(|m| m.get())
    }

    fn is_locked() -> bool {
        shared().and_then(|s| s.lock().ok().map(|state| state.settings.locked)).unwrap_or(false)
    }

    /// [Claude] 1.0.12: a click on one of the bar's buttons.
    unsafe fn press(hwnd: HWND, button: Button) {
        let Some(shared) = shared() else { return };
        if let Ok(mut state) = shared.lock() {
            let s = &mut state.settings;
            match button {
                Button::Smaller => s.text_size = (s.text_size - 2.0).round().clamp(12.0, 96.0),
                Button::Bigger => s.text_size = (s.text_size + 2.0).round().clamp(12.0, 96.0),
                Button::Lock => s.locked = !s.locked,
                Button::Close => {
                    s.enabled = false;
                    state.closed_by_user = true;
                }
            }
        }
        if button == Button::Close {
            unsafe { ShowWindow(hwnd, SW_HIDE) };
        } else {
            unsafe { tick(true) };
        }
    }

    unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match message {
            WM_TIMER => {
                unsafe { tick(false) };
                0
            }
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_NCHITTEST => {
                let point = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
                match handle_at(hwnd, point) {
                    Some(Handle::Move) => HTCAPTION as LRESULT,
                    Some(_) => HTCLIENT as LRESULT,
                    None => HT_TRANSPARENT,
                }
            }
            WM_SETCURSOR => {
                let shape = match handle_at(hwnd, cursor()) {
                    Some(Handle::Button(_)) => IDC_HAND,
                    Some(Handle::Resize { left, top, right, bottom }) => {
                        if (left && top) || (right && bottom) {
                            IDC_SIZENWSE
                        } else if (right && top) || (left && bottom) {
                            IDC_SIZENESW
                        } else if left || right {
                            IDC_SIZEWE
                        } else {
                            IDC_SIZENS
                        }
                    }
                    Some(Handle::Move) => IDC_SIZEALL,
                    None => IDC_ARROW,
                };
                unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), shape)) };
                1
            }
            WM_LBUTTONDOWN => {
                let point = cursor();
                match handle_at(hwnd, point) {
                    Some(Handle::Resize { left, top, right, bottom }) => {
                        DRAG.with(|d| d.set(Some(Drag { cursor: point, rect: window_rect(hwnd), left, top, right, bottom })));
                        unsafe { SetCapture(hwnd) };
                    }
                    Some(Handle::Button(button)) => unsafe { press(hwnd, button) },
                    _ => {}
                }
                0
            }
            WM_NCLBUTTONDBLCLK if wparam == HTCAPTION as WPARAM => {
                unsafe { reset_place(hwnd) };
                0
            }
            WM_CAPTURECHANGED => {
                // Alt-Tab or another window took the mouse: end the grip drag.
                DRAG.with(|d| d.set(None));
                0
            }
            WM_ENTERSIZEMOVE => {
                MOVING.with(|m| m.set(true));
                0
            }
            WM_EXITSIZEMOVE => {
                MOVING.with(|m| m.set(false));
                0
            }
            WM_MOUSEMOVE => {
                if let Some(drag) = DRAG.with(|d| d.get()) {
                    let now = cursor();
                    let (dx, dy) = (now.x - drag.cursor.x, now.y - drag.cursor.y);
                    let mut rect = drag.rect;
                    if drag.left {
                        rect.left = (rect.left + dx).min(rect.right - MIN_WIDTH);
                    }
                    if drag.right {
                        rect.right = (rect.right + dx).max(rect.left + MIN_WIDTH);
                    }
                    if drag.top {
                        rect.top = (rect.top + dy).min(rect.bottom - MIN_HEIGHT);
                    }
                    if drag.bottom {
                        rect.bottom = (rect.bottom + dy).max(rect.top + MIN_HEIGHT);
                    }
                    unsafe {
                        SetWindowPos(hwnd, std::ptr::null_mut(), rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top, SWP_NOZORDER | SWP_NOACTIVATE);
                        tick(true);
                    }
                }
                0
            }
            WM_LBUTTONUP => {
                if DRAG.with(|d| d.take()).is_some() {
                    unsafe { ReleaseCapture() };
                }
                0
            }
            WM_CLOSE => {
                if let Some(shared) = shared() {
                    if let Ok(mut state) = shared.lock() {
                        state.settings.enabled = false;
                        state.closed_by_user = true;
                    }
                }
                unsafe { ShowWindow(hwnd, SW_HIDE) };
                0
            }
            WM_DPICHANGED => {
                let suggested = unsafe { &*(lparam as *const RECT) };
                unsafe {
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    tick(true);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    /// Reads the shared state, keeps the window's style and place up to date and
    /// redraws when anything visible changed.
    unsafe fn tick(force: bool) {
        let hwnd = HWND_CELL.with(|cell| cell.get());
        let Some(shared) = shared() else { return };
        if hwnd.is_null() {
            return;
        }
        let rect = window_rect(hwnd);
        let base = follow_user(rect);
        let (settings, finals, partial) = {
            let Ok(mut state) = shared.lock() else { return };
            // The user's size and place are saved, not the grown window.
            state.position = Some([base.left as f32, base.top as f32]);
            state.size = Some([(base.right - base.left) as f32, (base.bottom - base.top) as f32]);
            let (finals, partial) = state.visible_lines();
            (state.settings.clone(), finals, partial)
        };

        let visible = unsafe { IsWindowVisible(hwnd) } != 0;
        if !settings.enabled {
            if visible {
                unsafe { ShowWindow(hwnd, SW_HIDE) };
            }
            return;
        }

        if settings.locked && DRAG.with(|d| d.take()).is_some() {
            unsafe { ReleaseCapture() };
        }
        // [Claude] 1.0.7: unlocked, only the move bar and the resize grip catch
        // the mouse. HTTRANSPARENT passes clicks only to windows of this thread,
        // so the window is made click-through (WS_EX_TRANSPARENT) except while
        // the cursor is on a handle or a move or resize is under way.
        // [Claude] 1.0.12: locked, only the lock button catches the mouse.
        let point = cursor();
        let over = handle_at(hwnd, point);
        let hovered = dragging() || over.is_some();
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let wanted = if hovered { style & !(WS_EX_TRANSPARENT as isize) } else { style | WS_EX_TRANSPARENT as isize };
        if wanted != style {
            unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted) };
        }

        // Other always-on-top windows (a fullscreen player) can cover it.
        let due = LAST_TOPMOST.with(|cell| cell.get().is_none_or(|at| at.elapsed() >= Duration::from_secs(1)));
        if due {
            unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            LAST_TOPMOST.with(|cell| cell.set(Some(Instant::now())));
        }

        // [Claude] 1.0.12: how visible the controls should be. With "hide
        // until I hover" (and always while locked) they show only while the
        // mouse is over the overlay; otherwise unlocked they always show,
        // brighter on a handle. They fade in and out.
        let target = controls_target(&settings, dragging() || inside(hwnd, point), hovered);
        let alpha = CONTROLS_ALPHA.with(|cell| {
            let now = cell.get();
            let next = if (target - now).abs() <= FADE_STEP { target } else { now + FADE_STEP * (target - now).signum() };
            cell.set(next);
            next
        });
        let hot = match over {
            Some(Handle::Button(button)) => Some(button),
            _ => None,
        };
        let controls = Controls { alpha, hot };

        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let mut hasher = DefaultHasher::new();
        format!("{settings:?}").hash(&mut hasher);
        finals.hash(&mut hasher);
        partial.hash(&mut hasher);
        (base.left, base.top, base.right, base.bottom, (alpha * 100.0).round() as i32, hot, dpi).hash(&mut hasher);
        let signature = hasher.finish();
        if !force && visible && LAST_SIGNATURE.with(|cell| cell.get()) == signature {
            return;
        }
        LAST_SIGNATURE.with(|cell| cell.set(signature));
        let scale = dpi as f32 / 96.0;
        // While the user moves or resizes it, the window keeps its size.
        // [Claude] 1.0.13: with a fixed size it never grows.
        let target = if dragging() {
            rect
        } else if settings.fixed_size {
            base
        } else {
            let needed = unsafe { needed_height((base.right - base.left) as f32, scale, &settings, &finals, partial.as_deref()) };
            grown_rect(base, needed)
        };
        LAST_SET.with(|cell| cell.set(Some(target)));
        let origin = POINT { x: target.left, y: target.top };
        unsafe { render(hwnd, origin, target.right - target.left, target.bottom - target.top, scale, &settings, &finals, partial.as_deref(), controls) };
        if !visible {
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
    }

    fn same_rect(a: RECT, b: RECT) -> bool {
        (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
    }

    /// [Claude] 1.0.8: keeps the user's rectangle up to date. A window moved by
    /// its bar moves the user's rectangle with it; a window resized by the user
    /// (or by a DPI change) becomes the user's new rectangle.
    fn follow_user(actual: RECT) -> RECT {
        let base = match (BASE.with(|c| c.get()), LAST_SET.with(|c| c.get())) {
            (Some(base), Some(set)) if !same_rect(actual, set) => {
                let same_size = actual.right - actual.left == set.right - set.left && actual.bottom - actual.top == set.bottom - set.top;
                if same_size {
                    let (dx, dy) = (actual.left - set.left, actual.top - set.top);
                    RECT { left: base.left + dx, top: base.top + dy, right: base.right + dx, bottom: base.bottom + dy }
                } else {
                    actual
                }
            }
            (Some(base), Some(_)) => base,
            _ => actual,
        };
        BASE.with(|c| c.set(Some(base)));
        LAST_SET.with(|c| c.set(Some(actual)));
        base
    }

    /// [Claude] 1.0.8: the window for lines that need `needed` pixels of
    /// height. Up to the user's height it is the user's rectangle. Taller, it
    /// grows downwards when the overlay is in the top third of its monitor,
    /// upwards in the bottom third and both ways in the middle, and it stays
    /// on the monitor's work area (at most as tall as it).
    fn grown_rect(base: RECT, needed: i32) -> RECT {
        let base_h = base.bottom - base.top;
        if needed <= base_h {
            return base;
        }
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let monitor = unsafe { MonitorFromRect(&base, MONITOR_DEFAULTTONEAREST) };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return base;
        }
        let work = info.rcWork;
        let work_h = work.bottom - work.top;
        let h = needed.min(work_h.max(base_h));
        let center = (base.top + base.bottom) / 2;
        let third = work_h / 3;
        let mut top = if center < work.top + third {
            base.top
        } else if center > work.bottom - third {
            base.bottom - h
        } else {
            base.top - (h - base_h) / 2
        };
        if top + h > work.bottom {
            top = work.bottom - h;
        }
        if top < work.top {
            top = work.top;
        }
        RECT { left: base.left, top, right: base.right, bottom: top + h }
    }

    /// [Claude] 1.0.8: the window height the lines need at the chosen text
    /// size, with the margins and (unlocked) the move bar.
    unsafe fn needed_height(w: f32, scale: f32, s: &OverlaySettings, finals: &[super::ShownLine], partial: Option<&str>) -> i32 {
        // Laid out against a bottom edge at 0, the lines go up into negative y.
        let lines = unsafe { layout_all(w, 0.0, scale, s, finals, partial) };
        let top = lines.iter().map(|l| l.rect.Y).reduce(f32::min);
        for line in lines {
            unsafe { GdipDeletePath(line.path) };
        }
        let Some(top) = top else { return 0 };
        let bar = if reserves_bar(s) { handle_sizes(scale).0 } else { 0.0 };
        (-top + 10.0 * scale + bar).ceil() as i32
    }

    /// Renders into memory (premultiplied BGRA) without a window; for the preview test.
    #[cfg(test)]
    pub fn preview(w: i32, h: i32, settings: &OverlaySettings, finals: &[super::ShownLine], partial: Option<&str>, controls: bool) -> Vec<u8> {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let mut token = 0usize;
            let input = GdiplusStartupInput { GdiplusVersion: 1, DebugEventCallback: 0, SuppressBackgroundThread: 0, SuppressExternalCodecs: 0 };
            GdiplusStartup(&mut token, &input, std::ptr::null_mut());
            let mut bitmap = std::ptr::null_mut();
            GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_FORMAT_32BPP_PARGB, pixels.as_mut_ptr(), &mut bitmap);
            let mut graphics = std::ptr::null_mut();
            GdipGetImageGraphicsContext(bitmap as *mut GpImage, &mut graphics);
            GdipGraphicsClear(graphics, 0);
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            let controls = Controls { alpha: if controls { 0.85 } else { 0.0 }, hot: None };
            draw(graphics, w as f32, h as f32, 1.0, settings, finals, partial, controls);
            GdipDeleteGraphics(graphics);
            GdipDisposeImage(bitmap as *mut GpImage);
        }
        pixels
    }

    fn argb(rgb: [u8; 3], alpha: f32) -> u32 {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
        (a << 24) | ((rgb[0] as u32) << 16) | ((rgb[1] as u32) << 8) | rgb[2] as u32
    }

    struct Line {
        path: *mut GpPath,
        rect: RectF,
        color: [u8; 3],
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render(hwnd: HWND, origin: POINT, w: i32, h: i32, scale: f32, settings: &OverlaySettings, finals: &[super::ShownLine], partial: Option<&str>, controls: Controls) {
        if w <= 0 || h <= 0 {
            return;
        }
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let screen = unsafe { GetDC(std::ptr::null_mut()) };
        let memory = unsafe { CreateCompatibleDC(screen) };
        let mut bits = std::ptr::null_mut();
        let dib = unsafe { CreateDIBSection(memory, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0) };
        if dib.is_null() || bits.is_null() {
            unsafe {
                DeleteDC(memory);
                ReleaseDC(std::ptr::null_mut(), screen);
            }
            return;
        }
        let previous = unsafe { SelectObject(memory, dib) };

        let mut bitmap = std::ptr::null_mut();
        unsafe { GdipCreateBitmapFromScan0(w, h, w * 4, PIXEL_FORMAT_32BPP_PARGB, bits as *const u8, &mut bitmap) };
        let mut graphics = std::ptr::null_mut();
        if !bitmap.is_null() {
            unsafe { GdipGetImageGraphicsContext(bitmap as *mut GpImage, &mut graphics) };
        }
        if !graphics.is_null() {
            unsafe {
                GdipGraphicsClear(graphics, 0);
                GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
                draw(graphics, w as f32, h as f32, scale, settings, finals, partial, controls);
                GdipDeleteGraphics(graphics);
            }
        }
        if !bitmap.is_null() {
            unsafe { GdipDisposeImage(bitmap as *mut GpImage) };
        }

        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (settings.opacity.clamp(0.05, 1.0) * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let size = SIZE { cx: w, cy: h };
        let source = POINT { x: 0, y: 0 };
        unsafe {
            // [Claude] 1.0.8: place, size and picture change together, so a
            // growing overlay never shows a stretched or misplaced frame.
            UpdateLayeredWindow(hwnd, screen, &origin, &size, memory, &source, 0, &blend, ULW_ALPHA);
            SelectObject(memory, previous);
            DeleteObject(dib);
            DeleteDC(memory);
            ReleaseDC(std::ptr::null_mut(), screen);
        }
    }

    unsafe fn font_family(name: &str) -> *mut GpFontFamily {
        let mut family = std::ptr::null_mut();
        let wanted = wide(name);
        if unsafe { GdipCreateFontFamilyFromName(wanted.as_ptr(), std::ptr::null_mut(), &mut family) } == GP_OK && !family.is_null() {
            return family;
        }
        let fallback = wide("Segoe UI");
        unsafe { GdipCreateFontFamilyFromName(fallback.as_ptr(), std::ptr::null_mut(), &mut family) };
        family
    }

    unsafe fn fill_rect(graphics: *mut GpGraphics, rect: RectF, color: u32) {
        let mut brush = std::ptr::null_mut();
        unsafe {
            GdipCreateSolidFill(color, &mut brush);
            GdipFillRectangle(graphics, brush as *mut GpBrush, rect.X, rect.Y, rect.Width, rect.Height);
            GdipDeleteBrush(brush as *mut GpBrush);
        }
    }

    unsafe fn translate(path: *mut GpPath, dx: f32, dy: f32) {
        let mut matrix = std::ptr::null_mut();
        unsafe {
            GdipCreateMatrix(&mut matrix);
            GdipTranslateMatrix(matrix, dx, dy, MatrixOrderAppend);
            GdipTransformPath(path, matrix);
            GdipDeleteMatrix(matrix);
        }
    }

    /// Builds one text path per line, bottom line first, stacked upwards from the
    /// window's bottom edge. Each line's box hugs its own text.
    #[allow(clippy::too_many_arguments)]
    unsafe fn layout_lines(
        texts: &[(String, [u8; 3])],
        family: *mut GpFontFamily,
        style: i32,
        format: *mut GpStringFormat,
        em: f32,
        spacing_ratio: f32,
        w: f32,
        h: f32,
        scale: f32,
        line_gap: f32,
    ) -> Vec<Line> {
        let line_height = em * spacing_ratio;
        let margin = 10.0 * scale;
        let pad = (em * 0.25).clamp(3.0 * scale, 10.0 * scale);
        let layout_width = (w - 2.0 * margin - 2.0 * pad).max(20.0);
        let gap = line_gap * scale;
        let mut bottom = h - margin;
        let mut lines: Vec<Line> = Vec::new();
        for (text, color) in texts.iter().rev() {
            let mut path = std::ptr::null_mut();
            unsafe { GdipCreatePath(FillModeWinding, &mut path) };
            let utf16: Vec<u16> = text.encode_utf16().collect();
            let layout = RectF { X: margin + pad, Y: 0.0, Width: layout_width, Height: 100_000.0 };
            unsafe { GdipAddPathString(path, utf16.as_ptr(), utf16.len() as i32, family, style, em, &layout, format) };
            let mut bounds = RectF { X: 0.0, Y: 0.0, Width: 0.0, Height: 0.0 };
            unsafe { GdipGetPathWorldBounds(path, &mut bounds, std::ptr::null(), std::ptr::null()) };
            if bounds.Width <= 0.0 {
                unsafe { GdipDeletePath(path) };
                continue;
            }
            // Rows from the font's line height, so boxes have the same height
            // whatever letters a line holds.
            let rows = ((bounds.Y + bounds.Height) / line_height).ceil().max(1.0);
            let text_height = rows * line_height;
            let top = bottom - pad - text_height;
            unsafe { translate(path, 0.0, top) };
            let rect = RectF { X: bounds.X - pad, Y: top - pad, Width: bounds.Width + 2.0 * pad, Height: text_height + 2.0 * pad };
            lines.push(Line { path, rect, color: *color });
            bottom = rect.Y - gap;
        }
        lines
    }

    #[allow(clippy::too_many_arguments)]
    /// [Claude] 1.0.12: how visible the controls are and the button under the mouse.
    #[derive(Clone, Copy)]
    struct Controls {
        alpha: f32,
        hot: Option<Button>,
    }

    /// [Claude] 1.0.12: the lines keep clear of the bar only while it always
    /// shows; when it shows only on hover it is drawn over them.
    fn reserves_bar(s: &OverlaySettings) -> bool {
        !s.locked && !s.hide_controls
    }

    /// How visible the controls should be: `over` is the mouse over the
    /// overlay, `on_handle` over something it can click or drag.
    fn controls_target(s: &OverlaySettings, over: bool, on_handle: bool) -> f32 {
        if s.locked || s.hide_controls {
            if over { 0.85 } else { 0.0 }
        } else if on_handle {
            0.85
        } else {
            0.6
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn draw(graphics: *mut GpGraphics, w: f32, h: f32, scale: f32, s: &OverlaySettings, finals: &[super::ShownLine], partial: Option<&str>, controls: Controls) {
        unsafe { draw_lines(graphics, w, h, scale, s, finals, partial) };
        if controls.alpha > 0.01 {
            unsafe { draw_controls(graphics, w, h, scale, s.locked, controls) };
        }
    }

    unsafe fn pen(color: u32, width: f32) -> *mut GpPen {
        let mut pen = std::ptr::null_mut();
        unsafe {
            GdipCreatePen1(color, width, UnitPixel, &mut pen);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipSetPenStartCap(pen, LineCapRound);
            GdipSetPenEndCap(pen, LineCapRound);
        }
        pen
    }

    /// Text centred in an area (the A of A− and A+).
    unsafe fn draw_label(graphics: *mut GpGraphics, text: &str, area: Area, em: f32, color: u32) {
        unsafe {
            let family = font_family("Segoe UI");
            if family.is_null() {
                return;
            }
            let mut format = std::ptr::null_mut();
            GdipCreateStringFormat(0, 0, &mut format);
            GdipSetStringFormatAlign(format, StringAlignmentCenter);
            GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
            let mut path = std::ptr::null_mut();
            GdipCreatePath(FillModeWinding, &mut path);
            let utf16: Vec<u16> = text.encode_utf16().collect();
            let layout = RectF { X: area.x, Y: area.y, Width: area.w, Height: area.h };
            GdipAddPathString(path, utf16.as_ptr(), utf16.len() as i32, family, FontStyleBold, em, &layout, format);
            let mut brush = std::ptr::null_mut();
            GdipCreateSolidFill(color, &mut brush);
            GdipFillPath(graphics, brush as *mut GpBrush, path);
            GdipDeleteBrush(brush as *mut GpBrush);
            GdipDeletePath(path);
            GdipDeleteStringFormat(format);
            GdipDeleteFontFamily(family);
        }
    }

    /// [Claude] 1.0.7: the move bar along the top and the resize grip in the
    /// bottom-right corner, drawn over the subtitles so they stay visible.
    /// [Claude] 1.0.12: with the buttons on the bar and a thin frame showing
    /// the edges that resize it. Locked, only the lock button.
    unsafe fn draw_controls(graphics: *mut GpGraphics, w: f32, h: f32, scale: f32, locked: bool, controls: Controls) {
        let (bar, grip) = handle_sizes(scale);
        let alpha = controls.alpha;
        let dark = argb([24, 26, 32], alpha);
        let light = argb([200, 204, 214], alpha);
        let buttons = buttons(w, scale, locked);
        unsafe {
            if !locked {
                fill_rect(graphics, RectF { X: 0.0, Y: 0.0, Width: w, Height: bar }, dark);
                // Three dots in the middle of the part that moves it.
                let move_right = buttons.first().map(|(_, a)| a.x).unwrap_or(w);
                let dot = (3.0 * scale).max(2.0);
                for i in -1..=1 {
                    let x = move_right / 2.0 + i as f32 * 3.0 * dot - dot / 2.0;
                    fill_rect(graphics, RectF { X: x, Y: (bar - dot) / 2.0, Width: dot, Height: dot }, light);
                }
                // A frame round the overlay: its edges resize it.
                let frame = pen(argb([200, 204, 214], alpha * 0.5), scale.max(1.0));
                let half = scale.max(1.0) / 2.0;
                GdipDrawRectangle(graphics, frame, half, half, w - 2.0 * half, h - 2.0 * half);
                GdipDeletePen(frame);
                fill_rect(graphics, RectF { X: w - grip, Y: h - grip, Width: grip, Height: grip }, dark);
                let inner = grip * 0.35;
                fill_rect(graphics, RectF { X: w - inner - 2.0 * scale, Y: h - inner - 2.0 * scale, Width: inner, Height: inner }, light);
            }
            for (button, a) in buttons {
                let hot = controls.hot == Some(button);
                let fill = if hot { argb([78, 84, 98], alpha.max(0.85)) } else if locked { argb([24, 26, 32], alpha) } else { argb([44, 48, 58], alpha) };
                fill_rect(graphics, RectF { X: a.x, Y: a.y, Width: a.w, Height: a.h }, fill);
                let ink = if hot { argb([255, 255, 255], 1.0_f32.min(alpha + 0.15)) } else { light };
                let stroke = 1.6 * scale;
                let (cx, cy) = (a.x + a.w / 2.0, a.y + a.h / 2.0);
                match button {
                    Button::Smaller | Button::Bigger => {
                        let letter = Area { x: a.x, y: a.y, w: a.w * 0.62, h: a.h };
                        draw_label(graphics, "A", letter, a.h * if button == Button::Bigger { 0.62 } else { 0.48 }, ink);
                        let p = pen(ink, stroke);
                        let (sx, sy, r) = (a.x + a.w * 0.76, cy, a.w * 0.13);
                        GdipDrawLine(graphics, p, sx - r, sy, sx + r, sy);
                        if button == Button::Bigger {
                            GdipDrawLine(graphics, p, sx, sy - r, sx, sy + r);
                        }
                        GdipDeletePen(p);
                    }
                    Button::Close => {
                        let p = pen(ink, stroke);
                        let r = a.w * 0.22;
                        GdipDrawLine(graphics, p, cx - r, cy - r, cx + r, cy + r);
                        GdipDrawLine(graphics, p, cx - r, cy + r, cx + r, cy - r);
                        GdipDeletePen(p);
                    }
                    Button::Lock => {
                        // A padlock: closed while locked, its shackle open while not.
                        let body = RectF { X: cx - a.w * 0.24, Y: cy - a.h * 0.02, Width: a.w * 0.48, Height: a.h * 0.34 };
                        fill_rect(graphics, body, ink);
                        let p = pen(ink, stroke);
                        let sw = a.w * 0.32;
                        let lift = if locked { 0.0 } else { a.h * 0.12 };
                        let top = body.Y - a.h * 0.26 - lift;
                        let sx = cx - sw / 2.0;
                        GdipDrawArc(graphics, p, sx, top, sw, sw, 180.0, 180.0);
                        let leg = top + sw / 2.0;
                        GdipDrawLine(graphics, p, sx, leg, sx, body.Y);
                        GdipDrawLine(graphics, p, sx + sw, leg, sx + sw, if locked { body.Y } else { leg + a.h * 0.04 });
                        GdipDeletePen(p);
                    }
                }
            }
        }
    }

    /// [Claude] 1.0.8: every line laid out at the chosen text size, newest
    /// (bottom) line first. The caller deletes the paths.
    unsafe fn layout_all(w: f32, h: f32, scale: f32, s: &OverlaySettings, finals: &[super::ShownLine], partial: Option<&str>) -> Vec<Line> {
        let mut texts: Vec<(String, [u8; 3])> = finals.iter().map(|(t, color)| (t.clone(), color.unwrap_or(s.text_color))).collect();
        if let Some(partial) = partial {
            // [Claude] 1.0.14 (Franz): the live line has the text colour too.
            texts.push((partial.to_owned(), s.text_color));
        }

        if texts.is_empty() {
            return Vec::new();
        }

        let family = unsafe { font_family(&s.font_family) };
        if family.is_null() {
            return Vec::new();
        }
        let style = (if s.bold { FontStyleBold } else { 0 }) | (if s.italic { FontStyleItalic } else { 0 });
        let mut format = std::ptr::null_mut();
        unsafe {
            GdipCreateStringFormat(0, 0, &mut format);
            GdipSetStringFormatAlign(
                format,
                match s.align {
                    TextAlign::Left => StringAlignmentNear,
                    TextAlign::Center => StringAlignmentCenter,
                    TextAlign::Right => StringAlignmentFar,
                },
            );
        }
        let mut em_height = 0u16;
        let mut line_spacing = 0u16;
        unsafe {
            GdipGetEmHeight(family, style, &mut em_height);
            GdipGetLineSpacing(family, style, &mut line_spacing);
        }
        let spacing_ratio = if em_height > 0 { line_spacing as f32 / em_height as f32 } else { 1.2 };

        let em = (s.text_size * scale).max(6.0);
        let lines = unsafe { layout_lines(&texts, family, style, format, em, spacing_ratio, w, h, scale, s.line_spacing) };
        unsafe {
            GdipDeleteStringFormat(format);
            GdipDeleteFontFamily(family);
        }
        lines
    }

    unsafe fn draw_lines(graphics: *mut GpGraphics, w: f32, h: f32, scale: f32, s: &OverlaySettings, finals: &[super::ShownLine], partial: Option<&str>) {
        // [Claude] 1.0.8: the text is never shrunk. The window grows to fit the
        // lines; when even the whole screen height is not enough, the oldest
        // lines that reach past the top are left out (the newest always stays).
        let mut lines = unsafe { layout_all(w, h, scale, s, finals, partial) };
        // Unlocked, the lines stay clear of the move bar (while it always shows).
        let bar = if reserves_bar(s) { handle_sizes(scale).0 } else { 0.0 };
        let top_limit = 10.0 * scale + bar;
        if let Some(cut) = lines.iter().skip(1).position(|l| l.rect.Y < top_limit - 0.5) {
            for line in lines.drain(cut + 1..) {
                unsafe { GdipDeletePath(line.path) };
            }
        }

        let background = argb(s.background_color, s.background_alpha);
        // [Claude] 1.0.13 (Franz): a fixed-size overlay is one box the size of
        // the overlay, there whether or not a line is showing.
        if s.fixed_size && s.background_alpha > 0.0 && s.background != BackgroundStyle::None {
            unsafe { fill_rect(graphics, RectF { X: 0.0, Y: 0.0, Width: w, Height: h }, background) };
        } else if s.background_alpha > 0.0 {
            match s.background {
                BackgroundStyle::PerLine => {
                    for line in &lines {
                        unsafe { fill_rect(graphics, line.rect, background) };
                    }
                }
                BackgroundStyle::Block => {
                    if !lines.is_empty() {
                        let left = lines.iter().map(|l| l.rect.X).fold(f32::MAX, f32::min);
                        let top = lines.iter().map(|l| l.rect.Y).fold(f32::MAX, f32::min);
                        let right = lines.iter().map(|l| l.rect.X + l.rect.Width).fold(f32::MIN, f32::max);
                        let bottom = lines.iter().map(|l| l.rect.Y + l.rect.Height).fold(f32::MIN, f32::max);
                        unsafe { fill_rect(graphics, RectF { X: left, Y: top, Width: right - left, Height: bottom - top }, background) };
                    }
                }
                BackgroundStyle::None => {}
            }
        }

        let shadow_offset = 2.0 * scale;
        for line in &lines {
            unsafe {
                if s.shadow_alpha > 0.0 {
                    let mut brush = std::ptr::null_mut();
                    GdipCreateSolidFill(argb(s.shadow_color, s.shadow_alpha * s.text_alpha.max(0.2)), &mut brush);
                    translate(line.path, shadow_offset, shadow_offset);
                    GdipFillPath(graphics, brush as *mut GpBrush, line.path);
                    translate(line.path, -shadow_offset, -shadow_offset);
                    GdipDeleteBrush(brush as *mut GpBrush);
                }
                if s.outline_width > 0.0 && s.outline_alpha > 0.0 {
                    let mut pen = std::ptr::null_mut();
                    GdipCreatePen1(argb(s.outline_color, s.outline_alpha), s.outline_width * 2.0 * scale, UnitPixel, &mut pen);
                    GdipSetPenLineJoin(pen, LineJoinRound);
                    GdipDrawPath(graphics, pen, line.path);
                    GdipDeletePen(pen);
                }
                let mut brush = std::ptr::null_mut();
                GdipCreateSolidFill(argb(line.color, s.text_alpha), &mut brush);
                GdipFillPath(graphics, brush as *mut GpBrush, line.path);
                GdipDeleteBrush(brush as *mut GpBrush);
                GdipDeletePath(line.path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws the overlay into an off-screen bitmap and writes it as a BMP, so
    /// the look can be checked without opening a window. Run with:
    /// SALIN_OVERLAY_PREVIEW=out.bmp cargo test --release overlay_preview -- --ignored
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn overlay_preview() {
        let path = std::env::var("SALIN_OVERLAY_PREVIEW").expect("SALIN_OVERLAY_PREVIEW");
        let mut settings = OverlaySettings::default();
        settings.locked = std::env::var("SALIN_PREVIEW_LOCKED").is_ok();
        if let Ok(style) = std::env::var("SALIN_PREVIEW_STYLE") {
            match style.as_str() {
                "none" => {
                    settings.background = BackgroundStyle::None;
                    settings.text_color = [255, 230, 90];
                    settings.outline_width = 3.0;
                }
                "block" => {
                    settings.background = BackgroundStyle::Block;
                    settings.background_color = [20, 40, 90];
                    settings.background_alpha = 0.45;
                    settings.font_family = "Georgia".to_owned();
                    settings.italic = true;
                    settings.align = TextAlign::Left;
                }
                _ => {}
            }
        }
        let width: i32 = std::env::var("SALIN_PREVIEW_W").ok().and_then(|v| v.parse().ok()).unwrap_or(900);
        let height: i32 = std::env::var("SALIN_PREVIEW_H").ok().and_then(|v| v.parse().ok()).unwrap_or(170);
        // [Claude] 1.0.12: SALIN_PREVIEW_CONTROLS draws the bar, its buttons and the frame.
        let controls = std::env::var("SALIN_PREVIEW_CONTROLS").is_ok();
        // [Claude] 1.0.13: SALIN_PREVIEW_FIXED draws a fixed-size box.
        settings.fixed_size = std::env::var("SALIN_PREVIEW_FIXED").is_ok();
        let pixels = native::preview(width, height, &settings, &[("Ana: Good evening, and welcome to the news.".to_owned(), Some([255, 138, 128])), ("Heavy rain is expected in the north tonight.".to_owned(), None)], Some("The south stays dry and"), controls);
        // Composite over a checkerboard so transparency is visible.
        let mut bmp = Vec::new();
        let row = (width * 3 + 3) & !3;
        let size = 54 + row * height;
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&(size as u32).to_le_bytes());
        bmp.extend_from_slice(&[0; 4]);
        bmp.extend_from_slice(&54u32.to_le_bytes());
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&width.to_le_bytes());
        bmp.extend_from_slice(&height.to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&24u16.to_le_bytes());
        bmp.extend_from_slice(&[0; 24]);
        for y in (0..height).rev() {
            let mut written = 0;
            for x in 0..width {
                let i = ((y * width + x) * 4) as usize;
                let (b, g, r, a) = (pixels[i] as f32, pixels[i + 1] as f32, pixels[i + 2] as f32, pixels[i + 3] as f32 / 255.0);
                let checker = if ((x / 16) + (y / 16)) % 2 == 0 { 235.0 } else { 120.0 };
                for c in [b, g, r] {
                    bmp.push((c + checker * (1.0 - a)).min(255.0) as u8);
                }
                written += 3;
            }
            while written % 4 != 0 {
                bmp.push(0);
                written += 1;
            }
        }
        std::fs::write(path, bmp).unwrap();
    }

    /// [Claude] 1.0.12: what each part of the overlay does under the mouse.
    #[cfg(windows)]
    #[test]
    fn overlay_zones() {
        use native::{zone, Button, Handle};
        let (w, h) = (900.0, 170.0);
        // Unlocked: four buttons at the bar's right end, left to right.
        let buttons = native::buttons(w, 1.0, false);
        assert_eq!(buttons.iter().map(|(b, _)| *b).collect::<Vec<_>>(), vec![Button::Smaller, Button::Bigger, Button::Lock, Button::Close]);
        let close = zone(w, h, 1.0, false, w - 15.0, 15.0);
        assert_eq!(close, Some(Handle::Button(Button::Close)));
        let lock_x = (0..900).map(|x| x as f32).find(|&x| zone(w, h, 1.0, false, x, 15.0) == Some(Handle::Button(Button::Lock))).unwrap();
        // The bar moves it; the middle passes clicks through.
        assert_eq!(zone(w, h, 1.0, false, 300.0, 15.0), Some(Handle::Move));
        assert_eq!(zone(w, h, 1.0, false, 300.0, 100.0), None);
        // Edges and corners resize it.
        assert_eq!(zone(w, h, 1.0, false, 2.0, 100.0), Some(Handle::Resize { left: true, top: false, right: false, bottom: false }));
        assert_eq!(zone(w, h, 1.0, false, w - 2.0, 100.0), Some(Handle::Resize { left: false, top: false, right: true, bottom: false }));
        assert_eq!(zone(w, h, 1.0, false, 300.0, h - 2.0), Some(Handle::Resize { left: false, top: false, right: false, bottom: true }));
        assert_eq!(zone(w, h, 1.0, false, 300.0, 2.0), Some(Handle::Resize { left: false, top: true, right: false, bottom: false }));
        assert_eq!(zone(w, h, 1.0, false, 2.0, 10.0), Some(Handle::Resize { left: true, top: true, right: false, bottom: false }));
        assert_eq!(zone(w, h, 1.0, false, w - 10.0, h - 10.0), Some(Handle::Resize { left: false, top: false, right: true, bottom: true }));
        // Locked: only the lock, at the same place; everything else passes through.
        assert_eq!(zone(w, h, 1.0, true, lock_x + 2.0, 15.0), Some(Handle::Button(Button::Lock)));
        assert_eq!(zone(w, h, 1.0, true, w - 15.0, 15.0), None);
        assert_eq!(zone(w, h, 1.0, true, 300.0, 15.0), None);
        assert_eq!(zone(w, h, 1.0, true, 2.0, 100.0), None);
        // At 200 % everything is twice the size.
        assert_eq!(zone(w * 2.0, h * 2.0, 2.0, false, w * 2.0 - 30.0, 30.0), Some(Handle::Button(Button::Close)));
        // Outside the window: nothing.
        assert_eq!(zone(w, h, 1.0, false, -1.0, 15.0), None);
    }

    #[test]
    fn shows_only_the_newest_lines() {
        let mut state = OverlayState::default();
        state.settings.max_lines = 2;
        state.push_line("one", None);
        state.push_line("two", None);
        state.push_line("three", Some([1, 2, 3]));
        state.set_partial("four");
        let (finals, partial) = state.visible_lines();
        assert_eq!(finals, vec![("two".to_owned(), None), ("three".to_owned(), Some([1, 2, 3]))]);
        assert_eq!(partial.as_deref(), Some("four"));
    }

    #[test]
    fn final_line_replaces_live_line() {
        let mut state = OverlayState::default();
        state.set_partial("hello wor");
        state.push_line("Hello world.", None);
        let (_, partial) = state.visible_lines();
        assert!(partial.is_none());
    }

    #[test]
    fn old_settings_files_still_load() {
        // 0.1.5 wrote background_box and a usize max_lines.
        let old = r#"{ "enabled": true, "text_size": 36.0, "max_lines": 3, "background_box": false, "locked": true }"#;
        let loaded: OverlaySettings = serde_json::from_str(old).unwrap();
        assert_eq!(loaded.text_size, 36.0);
        assert_eq!(loaded.max_lines, 3);
        assert!(loaded.locked);
        assert_eq!(loaded.font_family, "Segoe UI");
        // [Claude] 1.0.12: older files hide the controls until hovered.
        assert!(loaded.hide_controls);
        // [Claude] 1.0.13: and let the overlay grow as before.
        assert!(!loaded.fixed_size);
        // [Claude] 1.0.14: a file with the old live line colour still loads.
        let with_live_colour: OverlaySettings = serde_json::from_str(r#"{ "live_color": [1, 2, 3], "text_size": 40.0 }"#).unwrap();
        assert_eq!(with_live_colour.text_size, 40.0);
        assert!(!with_live_colour.live_only);
    }

    /// [Claude] 1.0.14 (Franz): Show only the line being spoken.
    #[test]
    fn live_only_shows_just_the_line_being_spoken() {
        let mut state = OverlayState::default();
        state.settings.live_only = true;
        state.settings.show_live_line = false;
        state.push_line("one", None);
        state.push_line("two", Some([1, 2, 3]));
        state.set_partial("three is still");
        let (finals, partial) = state.visible_lines();
        assert!(finals.is_empty(), "finished lines are hidden while a line is spoken");
        assert_eq!(partial.as_deref(), Some("three is still"), "shown even with the live line switched off");
        state.push_line("Three is still going.", None);
        let (finals, partial) = state.visible_lines();
        assert_eq!(finals, vec![("Three is still going.".to_owned(), None)], "the finished line stays until the next one starts");
        assert!(partial.is_none());
        state.settings.hold_seconds = 0.0;
        state.lines.iter_mut().for_each(|line| line.2 = Instant::now() - Duration::from_secs(5));
        let (finals, _) = state.visible_lines();
        assert!(finals.is_empty(), "and goes when its time is up");
    }
}
