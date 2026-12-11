//! [Claude] 1.0.9: Salin's icon in the system tray.
//!
//! - Minimizing Salin (with **Minimize to the tray** on) takes its button off
//!   the taskbar; only the tray icon is left.
//! - [Claude] 1.0.23 (Franz): left-clicking the icon opens Salin at once (it
//!   used to open a small panel first, with Show full app on it).
//! - Right-clicking it shows a menu: **Start live translate** / **Stop live
//!   translate**, **Show Salin**, and **Close**, which quits Salin completely
//!   (translation, overlay, icon).
//!
//! The icon and menu run on their own thread ("salin-tray"); it never waits
//! for the main window. The main window is moved to and from the tray by a
//! second small thread ("salin-window"), because Salin keeps working only while
//! its window is minimized, not hidden: a hidden eframe window stops calling
//! update(), and subtitles would stop. So "in the tray" means minimized with
//! WS_EX_TOOLWINDOW (no taskbar button, not in Alt+Tab).

use eframe::egui;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Live {
    #[default]
    Off,
    Starting,
    On,
    Stopping,
}

/// What the tray shows and what was asked from it. The app writes the first
/// part every frame and takes the requests.
#[derive(Debug, Default)]
pub struct TrayState {
    pub minimize_to_tray: bool,
    pub live: Live,
    /// Start can be pressed (a speech model is installed and not downloading).
    pub can_start: bool,
    /// The status line from the main window, shown under the switch.
    pub status: String,
    /// The icon is in the tray; until it is, Salin keeps its taskbar button.
    pub icon_shown: bool,
    pub toggle_requested: bool,
    pub close_requested: bool,
    /// The icon could not be made; the app shows it once.
    pub problem: Option<String>,
}

pub type SharedTray = Arc<Mutex<TrayState>>;

/// The tray thread and the window mover, started on the first frame.
#[derive(Default)]
pub struct Tray {
    pub shared: SharedTray,
    #[cfg(windows)]
    running: Option<native::Running>,
}

impl Tray {
    pub fn started(&self) -> bool {
        #[cfg(windows)]
        return self.running.is_some();
        #[cfg(not(windows))]
        return true;
    }

    /// main_window is the HWND of Salin's window (0 when unknown: then the
    /// icon and panel work but minimizing keeps the taskbar button).
    pub fn start(&mut self, ctx: egui::Context, main_window: isize) {
        #[cfg(windows)]
        {
            if self.running.is_none() {
                self.running = Some(native::start(self.shared.clone(), ctx, main_window));
            }
        }
        #[cfg(not(windows))]
        let _ = (ctx, main_window);
    }

    /// Removes the icon and ends the tray thread (waits up to a second).
    pub fn shutdown(&mut self) {
        #[cfg(windows)]
        if let Some(running) = self.running.take() {
            running.stop();
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.shutdown();
    }
}


/// [Claude] 1.0.15 (Franz): the tray icon's picture is Salin's sound-bars
/// icon, in colour while live translation is on, grey when off. RGBA,
/// size × size, straight alpha.
pub fn icon_pixels(size: u32, lit: bool) -> Result<Vec<u8>, String> {
    crate::icon::pixels(size, lit)
}

/// [Claude] 1.0.23: the menu item that starts or stops live translation.
pub fn menu_label(live: Live) -> &'static str {
    match live {
        Live::Off => "Start live translate",
        Live::Starting => "Stop live translate (starting…)",
        Live::On => "Stop live translate",
        Live::Stopping => "Stopping live translate…",
    }
}


/// What a click on the switch asks for: true when it asks for anything.
/// Off starts (when a model is installed), Starting and On stop, Stopping waits.
pub fn switch_does_something(live: Live, can_start: bool) -> bool {
    match live {
        Live::Off => can_start,
        Live::Starting | Live::On => true,
        Live::Stopping => false,
    }
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
        Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const ICON_ID: u32 = 1;
    /// Not in windows-sys: NIN_SELECT | NINF_KEY.
    const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
    const CALLBACK: u32 = WM_APP + 1;
    const QUIT: u32 = WM_APP + 2;
    const TIMER_ID: usize = 1;
    const MENU_CLOSE: usize = 1;
    const MENU_TOGGLE: usize = 2;
    const MENU_SHOW: usize = 3;

    pub struct Running {
        thread: Option<JoinHandle<()>>,
        tray_window: Arc<AtomicIsize>,
        // Dropping it ends the window mover.
        _mover: Sender<MoverCommand>,
    }

    impl Running {
        pub fn stop(mut self) {
            let hwnd = self.tray_window.load(Ordering::Acquire);
            if hwnd != 0 {
                unsafe { PostMessageW(hwnd as HWND, QUIT, 0, 0) };
            }
            if let Some(thread) = self.thread.take() {
                // The tray thread never waits for the main window, so this ends
                // quickly; the limit is only a safety net.
                let until = Instant::now() + Duration::from_secs(1);
                while !thread.is_finished() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(5));
                }
                if thread.is_finished() {
                    let _ = thread.join();
                }
            }
        }
    }

    pub enum MoverCommand {
        Show,
    }

    pub fn start(shared: SharedTray, ctx: egui::Context, main_window: isize) -> Running {
        let tray_window = Arc::new(AtomicIsize::new(0));
        let (mover_tx, mover_rx) = mpsc::channel();
        if main_window != 0 {
            let mover_shared = shared.clone();
            let spawned = std::thread::Builder::new().name("salin-window".to_owned()).spawn(move || mover(main_window, mover_shared, mover_rx));
            if let Err(error) = spawned {
                report(&shared, format!("Minimize to the tray is not available: its thread could not start ({error})."));
            }
        }
        let thread_shared = shared.clone();
        let thread_window = tray_window.clone();
        let thread_mover = mover_tx.clone();
        let thread = match std::thread::Builder::new()
            .name("salin-tray".to_owned())
            .spawn(move || unsafe { run(thread_shared, ctx, thread_window, thread_mover) })
        {
            Ok(handle) => Some(handle),
            Err(error) => {
                report(&shared, format!("The tray icon could not start: {error}"));
                None
            }
        };
        Running { thread, tray_window, _mover: mover_tx }
    }

    fn report(shared: &SharedTray, problem: String) {
        if let Ok(mut state) = shared.lock() {
            state.problem = Some(problem);
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    // ---- moving the main window to and from the tray -------------------

    /// Runs beside the UI thread: every 150 ms it looks whether Salin was
    /// minimized and takes its taskbar button away, and it brings the window
    /// back when asked. Its calls into the main window wait for the UI thread
    /// to read its messages; nothing ever waits for this thread.
    fn mover(main_window: isize, shared: SharedTray, commands: Receiver<MoverCommand>) {
        let hwnd = main_window as HWND;
        let mut in_tray = false;
        loop {
            match commands.recv_timeout(Duration::from_millis(150)) {
                Ok(MoverCommand::Show) => {
                    unsafe { bring_back(hwnd, in_tray) };
                    in_tray = false;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if unsafe { IsWindow(hwnd) } == 0 {
                return;
            }
            let (wanted, icon_shown) = shared.lock().map(|s| (s.minimize_to_tray, s.icon_shown)).unwrap_or((false, false));
            let minimized = unsafe { IsIconic(hwnd) } != 0;
            if minimized && wanted && icon_shown && !in_tray {
                unsafe { to_tray(hwnd) };
                in_tray = true;
            } else if in_tray && (!minimized || !wanted || !icon_shown) {
                // Restored some other way, the setting was turned off, or the
                // icon went away: give the taskbar button back.
                unsafe { taskbar_button(hwnd, true, minimized) };
                in_tray = false;
            }
        }
    }

    unsafe fn set_toolwindow(hwnd: HWND, on: bool) {
        let ex = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let next = if on { (ex | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize) } else { ex & !(WS_EX_TOOLWINDOW as isize) };
        if next != ex {
            unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next) };
        }
    }

    /// Minimized, without a taskbar button. The taskbar only notices the
    /// style when the window is shown again, hence hide, change, show.
    unsafe fn to_tray(hwnd: HWND) {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            set_toolwindow(hwnd, true);
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
        }
    }

    unsafe fn taskbar_button(hwnd: HWND, on: bool, minimized: bool) {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
            set_toolwindow(hwnd, !on);
            ShowWindow(hwnd, if minimized { SW_SHOWMINNOACTIVE } else { SW_SHOWNA });
        }
    }

    /// "Show full app": back on the taskbar, restored (maximized again if it
    /// was) and in front. The tray icon (or its menu) was just clicked, so
    /// Windows lets Salin take the focus.
    unsafe fn bring_back(hwnd: HWND, in_tray: bool) {
        unsafe {
            if in_tray {
                ShowWindow(hwnd, SW_HIDE);
                set_toolwindow(hwnd, false);
                ShowWindow(hwnd, SW_RESTORE);
            } else if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            SetForegroundWindow(hwnd);
        }
    }


    // ---- the tray thread: icon and menu -----------------------------------

    thread_local! {
        static SHARED: RefCell<Option<SharedTray>> = const { RefCell::new(None) };
        static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
        static MOVER: RefCell<Option<Sender<MoverCommand>>> = const { RefCell::new(None) };
        static TRAY: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
        static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
        static ICON: Cell<HICON> = const { Cell::new(std::ptr::null_mut()) };
        static SHOWN_LIT: Cell<Option<bool>> = const { Cell::new(None) };
        static SHOWN_TIP: RefCell<String> = const { RefCell::new(String::new()) };
    }

    fn shared() -> Option<SharedTray> {
        SHARED.with(|cell| cell.borrow().clone())
    }

    fn wake_app() {
        CTX.with(|cell| {
            if let Some(ctx) = cell.borrow().as_ref() {
                ctx.request_repaint();
            }
        });
    }

    /// (live, can_start)
    fn snapshot() -> (Live, bool) {
        shared().and_then(|s| s.lock().ok().map(|state| (state.live, state.can_start))).unwrap_or((Live::Off, false))
    }

    unsafe fn run(shared_state: SharedTray, ctx: egui::Context, tray_window: Arc<AtomicIsize>, mover: Sender<MoverCommand>) {
        SHARED.with(|cell| *cell.borrow_mut() = Some(shared_state.clone()));
        CTX.with(|cell| *cell.borrow_mut() = Some(ctx));
        MOVER.with(|cell| *cell.borrow_mut() = Some(mover));
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };

        let tray_class = wide("SalinTray");
        let mut class: WNDCLASSEXW = unsafe { std::mem::zeroed() };
        class.cbSize = std::mem::size_of::<WNDCLASSEXW>() as u32;
        class.hInstance = instance;
        class.lpfnWndProc = Some(tray_proc);
        class.lpszClassName = tray_class.as_ptr();
        unsafe { RegisterClassExW(&class) };

        // A hidden top-level window (not message-only: only top-level windows
        // hear "TaskbarCreated" when Explorer restarts).
        let title = wide("Salin tray");
        let tray = unsafe { CreateWindowExW(0, tray_class.as_ptr(), title.as_ptr(), WS_POPUP, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null()) };
        if tray.is_null() {
            report(&shared_state, "The tray icon could not be made (its window was refused).".to_owned());
            return;
        }
        TRAY.with(|cell| cell.set(tray));
        tray_window.store(tray as isize, Ordering::Release);
        let message_name = wide("TaskbarCreated");
        TASKBAR_CREATED.with(|cell| cell.set(unsafe { RegisterWindowMessageW(message_name.as_ptr()) }));

        unsafe { add_icon() };
        unsafe { SetTimer(tray, TIMER_ID, 150, None) };

        let mut message: MSG = unsafe { std::mem::zeroed() };
        while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        let icon = ICON.with(|cell| cell.replace(std::ptr::null_mut()));
        if !icon.is_null() {
            unsafe { DestroyIcon(icon) };
        }
    }

    fn icon_data() -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = TRAY.with(|cell| cell.get());
        data.uID = ICON_ID;
        data
    }

    fn tip_text(live: Live) -> String {
        match live {
            Live::Off => "Salin · Live translate off".to_owned(),
            Live::Starting => "Salin · Starting…".to_owned(),
            Live::On => "Salin · Live translate on".to_owned(),
            Live::Stopping => "Salin · Stopping…".to_owned(),
        }
    }

    unsafe fn make_icon(lit: bool) -> HICON {
        let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64);
        let pixels = match icon_pixels(size as u32, lit) {
            Ok(pixels) => pixels,
            Err(problem) => {
                // Windows' plain program icon is shown instead (add_icon).
                if let Some(s) = shared() {
                    report(&s, problem);
                }
                return std::ptr::null_mut();
            }
        };
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size;
        info.bmiHeader.biHeight = -size;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB as _;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = unsafe { CreateDIBSection(std::ptr::null_mut(), &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0) };
        if color.is_null() || bits.is_null() {
            return std::ptr::null_mut();
        }
        let dest = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, pixels.len()) };
        for (d, s) in dest.chunks_exact_mut(4).zip(pixels.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let mask_bits = vec![0u8; ((size as usize + 15) / 16 * 2) * size as usize];
        let mask = unsafe { CreateBitmap(size, size, 1, 1, mask_bits.as_ptr() as _) };
        let icon_info = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = unsafe { CreateIconIndirect(&icon_info) };
        unsafe {
            DeleteObject(color as _);
            DeleteObject(mask as _);
        }
        icon
    }

    fn fill_tip(data: &mut NOTIFYICONDATAW, tip: &str) {
        for (slot, unit) in data.szTip.iter_mut().zip(tip.encode_utf16().take(127).chain(std::iter::once(0))) {
            *slot = unit;
        }
    }

    /// Adds the icon (again after Explorer restarted).
    unsafe fn add_icon() {
        let (live, _) = snapshot();
        let lit = matches!(live, Live::On | Live::Starting);
        let icon = unsafe { make_icon(lit) };
        let old = ICON.with(|cell| cell.replace(icon));
        let mut data = icon_data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = CALLBACK;
        data.hIcon = if icon.is_null() { unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) } } else { icon };
        let tip = tip_text(live);
        fill_tip(&mut data, &tip);
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) } != 0;
        if added {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
        }
        if !old.is_null() {
            unsafe { DestroyIcon(old) };
        }
        SHOWN_LIT.with(|cell| cell.set(Some(lit)));
        SHOWN_TIP.with(|cell| *cell.borrow_mut() = tip);
        if let Some(s) = shared() {
            if let Ok(mut state) = s.lock() {
                state.icon_shown = added;
                if !added {
                    state.problem = Some("The tray icon could not be added, so minimizing keeps Salin on the taskbar.".to_owned());
                }
            }
        }
    }

    /// Follows the live state: picture and tooltip.
    unsafe fn refresh_icon() {
        let (live, _) = snapshot();
        let lit = matches!(live, Live::On | Live::Starting);
        let tip = tip_text(live);
        let same_tip = SHOWN_TIP.with(|cell| *cell.borrow() == tip);
        if SHOWN_LIT.with(|cell| cell.get()) == Some(lit) && same_tip {
            return;
        }
        let mut data = icon_data();
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        if SHOWN_LIT.with(|cell| cell.get()) != Some(lit) {
            let icon = unsafe { make_icon(lit) };
            if !icon.is_null() {
                data.uFlags |= NIF_ICON;
                data.hIcon = icon;
                let old = ICON.with(|cell| cell.replace(icon));
                if !old.is_null() {
                    unsafe { DestroyIcon(old) };
                }
            }
        }
        fill_tip(&mut data, &tip);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
        SHOWN_LIT.with(|cell| cell.set(Some(lit)));
        SHOWN_TIP.with(|cell| *cell.borrow_mut() = tip);
    }

    fn show_full_app() {
        MOVER.with(|cell| {
            if let Some(mover) = cell.borrow().as_ref() {
                let _ = mover.send(MoverCommand::Show);
            }
        });
    }

    unsafe extern "system" fn tray_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if message != 0 && message == TASKBAR_CREATED.with(|cell| cell.get()) {
            unsafe { add_icon() };
            return 0;
        }
        match message {
            CALLBACK => {
                let event = (lparam & 0xFFFF) as u32;
                if event == NIN_SELECT || event == NIN_KEYSELECT {
                    // [Claude] 1.0.23 (Franz): a click opens Salin right away.
                    // Windows lets the app whose icon was clicked take the
                    // focus; pass that on to the window mover's thread.
                    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                    show_full_app();
                } else if event == WM_CONTEXTMENU {
                    let x = (wparam & 0xFFFF) as i16 as i32;
                    let y = ((wparam >> 16) & 0xFFFF) as i16 as i32;
                    unsafe { tray_menu(hwnd, x, y) };
                }
                0
            }
            WM_TIMER => {
                unsafe { refresh_icon() };
                0
            }
            QUIT => {
                let data = icon_data();
                unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
                if let Some(s) = shared() {
                    if let Ok(mut state) = s.lock() {
                        state.icon_shown = false;
                    }
                }
                unsafe { DestroyWindow(hwnd) };
                0
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    /// Right-click: Start / Stop live translate, Show Salin, and Close (quits Salin).
    unsafe fn tray_menu(hwnd: HWND, x: i32, y: i32) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let (live, can_start) = snapshot();
            let toggle = wide(menu_label(live));
            let toggle_flags = if switch_does_something(live, can_start) { MF_STRING } else { MF_STRING | MF_GRAYED };
            AppendMenuW(menu, toggle_flags, MENU_TOGGLE, toggle.as_ptr());
            let show = wide("Show Salin");
            AppendMenuW(menu, MF_STRING, MENU_SHOW, show.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            let close = wide("Close");
            AppendMenuW(menu, MF_STRING, MENU_CLOSE, close.as_ptr());
            // Without this the menu would not close when clicking elsewhere.
            SetForegroundWindow(hwnd);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | menu_alignment();
            let chosen = TrackPopupMenuEx(menu, flags, x, y, hwnd, std::ptr::null());
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            match chosen as usize {
                MENU_CLOSE => {
                    if let Some(s) = shared() {
                        if let Ok(mut state) = s.lock() {
                            state.close_requested = true;
                        }
                    }
                    wake_app();
                }
                MENU_TOGGLE => {
                    if let Some(s) = shared() {
                        if let Ok(mut state) = s.lock() {
                            if switch_does_something(state.live, state.can_start) {
                                state.toggle_requested = true;
                            }
                        }
                    }
                    wake_app();
                }
                MENU_SHOW => show_full_app(),
                _ => {}
            }
        }
    }

    fn menu_alignment() -> u32 {
        let right = unsafe { GetSystemMetrics(SM_MENUDROPALIGNMENT) } != 0;
        if right { TPM_RIGHTALIGN } else { TPM_LEFTALIGN }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_changes_with_live() {
        for size in [16, 20, 24, 32] {
            let off = icon_pixels(size, false).unwrap();
            let on = icon_pixels(size, true).unwrap();
            assert_eq!(off.len(), (size * size * 4) as usize);
            assert_eq!(off[3], 0, "corners see-through");
            assert_ne!(off, on);
        }
    }

    #[test]
    fn switch_asks_only_when_it_can() {
        assert!(switch_does_something(Live::Off, true));
        assert!(!switch_does_something(Live::Off, false));
        assert!(switch_does_something(Live::Starting, false));
        assert!(switch_does_something(Live::On, true));
        assert!(!switch_does_something(Live::Stopping, true));
    }

    #[test]
    fn menu_names_the_switch() {
        assert_eq!(menu_label(Live::Off), "Start live translate");
        assert_eq!(menu_label(Live::On), "Stop live translate");
        assert!(menu_label(Live::Stopping).starts_with("Stopping"));
    }
}
