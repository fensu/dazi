//! Cross-platform global keyboard listener:
//! - Windows: `WH_KEYBOARD_LL` low-level hook (`windows-sys`) + foreground exe name
//! - macOS: `CGEventTapCreate` listen-only tap (CoreGraphics FFI) + `NSWorkspace` frontmost app
//! - Linux: Native Wayland/X11 `evdev` (`/dev/input/event*` when user is in `input` group)
//!   with automatic X11/XWayland fallback (`x11rb` `query_keymap`)
//!
//! Privacy-first: only canonical key IDs, shortcut names, and optional foreground
//! app names are emitted. No raw typed text, passwords, or window titles.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use cpui::Waker;

use crate::model::KeyEvent;

pub struct HookHandle {
    pub rx: Receiver<KeyEvent>,
    pub paused: Arc<AtomicBool>,
    /// True whenever we need foreground app resolution (either `track_apps` OR non-empty blacklist).
    pub resolve_app: Arc<AtomicBool>,
    waker: Arc<OnceLock<Waker>>,
}

impl HookHandle {
    pub fn set_waker(&self, waker: Waker) {
        let _ = self.waker.set(waker);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn set_resolve_app(&self, resolve: bool) {
        self.resolve_app.store(resolve, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn new_dummy(rx: Receiver<KeyEvent>) -> Self {
        Self {
            rx,
            paused: Arc::new(AtomicBool::new(false)),
            resolve_app: Arc::new(AtomicBool::new(true)),
            waker: Arc::new(OnceLock::new()),
        }
    }
}

pub fn start_keyboard_hook(initial_resolve_app: bool) -> HookHandle {
    let (tx, rx) = mpsc::channel();
    let paused = Arc::new(AtomicBool::new(false));
    let resolve_app = Arc::new(AtomicBool::new(initial_resolve_app));
    let waker: Arc<OnceLock<Waker>> = Arc::new(OnceLock::new());

    // Periodic heartbeat thread so pending events drain, rest reminders fire, and dirty files flush.
    let heartbeat_waker = Arc::clone(&waker);
    std::thread::Builder::new()
        .name("dazi-heartbeat".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(10));
            if let Some(w) = heartbeat_waker.get() {
                w.wake();
            }
        })
        .ok();

    let hook_paused = Arc::clone(&paused);
    let hook_resolve_app = Arc::clone(&resolve_app);
    let hook_waker = Arc::clone(&waker);

    #[cfg(windows)]
    {
        std::thread::Builder::new()
            .name("dazi-kbd-hook".into())
            .spawn(move || {
                win::run_hook_thread(tx, hook_paused, hook_resolve_app, hook_waker);
            })
            .expect("failed to spawn Windows keyboard hook thread");
    }

    #[cfg(target_os = "macos")]
    {
        std::thread::Builder::new()
            .name("dazi-kbd-hook".into())
            .spawn(move || {
                mac::run_hook_thread(tx, hook_paused, hook_resolve_app, hook_waker);
            })
            .expect("failed to spawn macOS event tap thread");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = hook_resolve_app;
        std::thread::Builder::new()
            .name("dazi-kbd-hook".into())
            .spawn(move || {
                linux::run_hook_thread(tx, hook_paused, hook_waker);
            })
            .expect("failed to spawn Linux keyboard listener thread");
    }

    HookHandle {
        rx,
        paused,
        resolve_app,
        waker,
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::Path;
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW,
        GetWindowThreadProcessId, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
        WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    use crate::keys::{format_shortcut, is_modifier_vk, vk_to_key_id};

    struct HookState {
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        resolve_app: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
        key_down: [bool; 256],
        last_wake: Instant,
        cached_hwnd: HWND,
        cached_app: Option<String>,
    }

    thread_local! {
        static STATE: RefCell<Option<HookState>> = const { RefCell::new(None) };
    }

    pub fn run_hook_thread(
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        resolve_app: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
    ) {
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(HookState {
                tx,
                paused,
                resolve_app,
                waker,
                key_down: [false; 256],
                last_wake: Instant::now() - Duration::from_secs(1),
                cached_hwnd: ptr::null_mut(),
                cached_app: None,
            });
        });

        unsafe {
            let hmod = GetModuleHandleW(ptr::null());
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod, 0);
            if hook.is_null() {
                return;
            }

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            UnhookWindowsHookEx(hook);
        }
    }

    fn is_vk_pressed(vk: u16) -> bool {
        unsafe { (GetAsyncKeyState(i32::from(vk)) as u16 & 0x8000) != 0 }
    }

    fn resolve_foreground_app(state: &mut HookState) -> Option<String> {
        if !state.resolve_app.load(Ordering::Relaxed) {
            return None;
        }
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            if hwnd == state.cached_hwnd {
                return state.cached_app.clone();
            }
            state.cached_hwnd = hwnd;

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                state.cached_app = None;
                return None;
            }

            let proc_handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if proc_handle.is_null() {
                state.cached_app = None;
                return None;
            }

            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(proc_handle, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(proc_handle);

            if ok != 0 && len > 0 {
                let path_os = OsString::from_wide(&buf[..len as usize]);
                let name = Path::new(&path_os)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_owned());
                state.cached_app = name.clone();
                name
            } else {
                state.cached_app = None;
                None
            }
        }
    }

    unsafe extern "system" fn low_level_keyboard_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 && lparam != 0 {
            let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let vk = kb.vkCode;
            let extended = (kb.flags & LLKHF_EXTENDED) != 0;
            let msg = wparam as u32;

            STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let Some(state) = guard.as_mut() else {
                    return;
                };

                let vk_idx = (vk as usize).min(255);
                match msg {
                    WM_KEYUP | WM_SYSKEYUP => {
                        state.key_down[vk_idx] = false;
                    }
                    WM_KEYDOWN | WM_SYSKEYDOWN => {
                        let was_down = state.key_down[vk_idx];
                        state.key_down[vk_idx] = true;

                        if state.paused.load(Ordering::Relaxed) {
                            return;
                        }

                        let is_mod = is_modifier_vk(vk);
                        if is_mod && was_down {
                            return;
                        }

                        let Some(key_id) = vk_to_key_id(vk, extended) else {
                            return;
                        };

                        let shortcut = if !is_mod && !was_down {
                            let ctrl = is_vk_pressed(VK_CONTROL);
                            let alt = is_vk_pressed(VK_MENU);
                            let shift = is_vk_pressed(VK_SHIFT);
                            let win = is_vk_pressed(VK_LWIN) || is_vk_pressed(VK_RWIN);
                            format_shortcut(ctrl, alt, shift, win, key_id)
                        } else {
                            None
                        };

                        let app_name = resolve_foreground_app(state);

                        let _ = state.tx.send(KeyEvent {
                            key_id,
                            shortcut,
                            app_name,
                        });

                        let now = Instant::now();
                        if now.duration_since(state.last_wake) >= Duration::from_millis(120) {
                            state.last_wake = now;
                            if let Some(w) = state.waker.get() {
                                w.wake();
                            }
                        }
                    }
                    _ => {}
                }
            });
        }

        unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::ffi::{CStr, c_char, c_void};
    use std::ptr;

    use crate::keys::{format_shortcut_with_meta, mac_keycode_to_key_id};

    type CFMachPortRef = *mut c_void;
    type CFRunLoopSourceRef = *mut c_void;
    type CFRunLoopRef = *mut c_void;
    type CFStringRef = *const c_void;
    type CGEventTapProxy = *mut c_void;
    type CGEventRef = *mut c_void;

    const K_CG_EVENT_KEY_DOWN: u32 = 10;
    const K_CG_EVENT_FLAGS_CHANGED: u32 = 12;
    const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;
    const K_CG_KEYBOARD_EVENT_AUTOREPEAT: u32 = 8;

    const FLAG_SHIFT: u64 = 1 << 17;
    const FLAG_CTRL: u64 = 1 << 18;
    const FLAG_ALT: u64 = 1 << 19;
    const FLAG_CMD: u64 = 1 << 20;

    type CGEventTapCallBack = unsafe extern "C" fn(
        proxy: CGEventTapProxy,
        event_type: u32,
        event: CGEventRef,
        user_info: *mut c_void,
    ) -> CGEventRef;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            events_of_interest: u64,
            callback: CGEventTapCallBack,
            user_info: *mut c_void,
        ) -> CFMachPortRef;
        fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
        fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
        fn CGEventGetFlags(event: CGEventRef) -> u64;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFRunLoopCommonModes: CFStringRef;
        fn CFMachPortCreateRunLoopSource(
            allocator: *const c_void,
            port: CFMachPortRef,
            order: isize,
        ) -> CFRunLoopSourceRef;
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopAddSource(rl: CFRunLoopRef, source: CFRunLoopSourceRef, mode: CFStringRef);
        fn CFRunLoopRun();
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(pool: *mut c_void);
    }

    /// Reads `NSWorkspace.sharedWorkspace.frontmostApplication.localizedName` via Obj-C runtime.
    fn query_frontmost_app() -> Option<String> {
        unsafe {
            let pool = objc_autoreleasePoolPush();
            let send_obj: unsafe extern "C" fn(*const c_void, *const c_void) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let send_cstr: unsafe extern "C" fn(*const c_void, *const c_void) -> *const c_char =
                std::mem::transmute(objc_msgSend as *const c_void);

            let mut out = None;
            let cls = objc_getClass(c"NSWorkspace".as_ptr());
            if !cls.is_null() {
                let ws = send_obj(cls, sel_registerName(c"sharedWorkspace".as_ptr()));
                if !ws.is_null() {
                    let app = send_obj(ws, sel_registerName(c"frontmostApplication".as_ptr()));
                    if !app.is_null() {
                        let name = send_obj(app, sel_registerName(c"localizedName".as_ptr()));
                        if !name.is_null() {
                            let cstr = send_cstr(name, sel_registerName(c"UTF8String".as_ptr()));
                            if !cstr.is_null()
                                && let Ok(s) = CStr::from_ptr(cstr).to_str()
                                && !s.is_empty()
                            {
                                out = Some(s.to_owned());
                            }
                        }
                    }
                }
            }
            objc_autoreleasePoolPop(pool);
            out
        }
    }

    struct TapContext {
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        resolve_app: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
        last_flags: u64,
        last_wake: Instant,
        last_app_check: Instant,
        cached_app: Option<String>,
    }

    impl TapContext {
        fn current_app(&mut self) -> Option<String> {
            if !self.resolve_app.load(Ordering::Relaxed) {
                return None;
            }
            let now = Instant::now();
            if now.duration_since(self.last_app_check) >= Duration::from_millis(400) {
                self.last_app_check = now;
                self.cached_app = query_frontmost_app();
            }
            self.cached_app.clone()
        }
    }

    unsafe extern "C" fn tap_callback(
        _proxy: CGEventTapProxy,
        event_type: u32,
        event: CGEventRef,
        user_info: *mut c_void,
    ) -> CGEventRef {
        if user_info.is_null() || event.is_null() {
            return event;
        }
        let ctx = unsafe { &mut *(user_info as *mut TapContext) };
        let flags = unsafe { CGEventGetFlags(event) };

        if ctx.paused.load(Ordering::Relaxed) {
            ctx.last_flags = flags;
            return event;
        }

        let keycode =
            unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) } as u16;
        let Some(key_id) = mac_keycode_to_key_id(keycode) else {
            ctx.last_flags = flags;
            return event;
        };

        let mut should_emit = false;
        let mut shortcut = None;

        if event_type == K_CG_EVENT_KEY_DOWN {
            should_emit = true;
            let autorepeat =
                unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_AUTOREPEAT) } != 0;
            if !autorepeat {
                let ctrl = (flags & FLAG_CTRL) != 0;
                let alt = (flags & FLAG_ALT) != 0;
                let shift = (flags & FLAG_SHIFT) != 0;
                let cmd = (flags & FLAG_CMD) != 0;
                shortcut = format_shortcut_with_meta(ctrl, alt, shift, cmd, "Cmd", key_id);
            }
        } else if event_type == K_CG_EVENT_FLAGS_CHANGED {
            let newly_pressed =
                (flags & !ctx.last_flags) & (FLAG_SHIFT | FLAG_CTRL | FLAG_ALT | FLAG_CMD);
            if newly_pressed != 0 {
                should_emit = true;
            }
        }
        ctx.last_flags = flags;

        if should_emit {
            let app_name = ctx.current_app();
            let _ = ctx.tx.send(KeyEvent {
                key_id,
                shortcut,
                app_name,
            });
            let now = Instant::now();
            if now.duration_since(ctx.last_wake) >= Duration::from_millis(120) {
                ctx.last_wake = now;
                if let Some(w) = ctx.waker.get() {
                    w.wake();
                }
            }
        }
        event
    }

    pub fn run_hook_thread(
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        resolve_app: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
    ) {
        let mut ctx = Box::new(TapContext {
            tx,
            paused,
            resolve_app,
            waker,
            last_flags: 0,
            last_wake: Instant::now() - Duration::from_secs(1),
            last_app_check: Instant::now() - Duration::from_secs(1),
            cached_app: None,
        });

        let mask = (1u64 << K_CG_EVENT_KEY_DOWN) | (1u64 << K_CG_EVENT_FLAGS_CHANGED);
        loop {
            unsafe {
                let tap = CGEventTapCreate(
                    0,
                    0,
                    1,
                    mask,
                    tap_callback,
                    (&mut *ctx as *mut TapContext) as *mut c_void,
                );
                if tap.is_null() {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
                let src = CFMachPortCreateRunLoopSource(ptr::null(), tap, 0);
                let rl = CFRunLoopGetCurrent();
                CFRunLoopAddSource(rl, src, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                CFRunLoopRun();
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    use super::*;
    use std::fs::File;
    use std::io::Read;
    use std::sync::Mutex;

    use x11rb::protocol::xproto::ConnectionExt;
    use x11rb::rust_connection::RustConnection;

    use crate::keys::{format_shortcut, x11_keycode_to_key_id};

    /// Discovers readable keyboard `/dev/input/event*` devices via `/proc/bus/input/devices`.
    /// Works on native Wayland (GNOME, KDE, Hyprland, Sway) and X11 when the user is in the
    /// `input` group, with zero `unsafe` code.
    fn open_evdev_keyboards() -> Vec<File> {
        let Ok(content) = std::fs::read_to_string("/proc/bus/input/devices") else {
            return Vec::new();
        };
        let mut files = Vec::new();
        for block in content.split("\n\n") {
            let Some(handlers_line) = block.lines().find(|l| l.starts_with("H: Handlers=")) else {
                continue;
            };
            let tokens: Vec<&str> = handlers_line["H: Handlers=".len()..]
                .split_whitespace()
                .collect();
            if !tokens.contains(&"kbd") {
                continue;
            }
            for tok in tokens {
                if tok.starts_with("event") {
                    let dev_path = format!("/dev/input/{tok}");
                    if let Ok(file) = File::open(&dev_path) {
                        files.push(file);
                    }
                }
            }
        }
        files
    }

    fn run_evdev_readers(
        files: Vec<File>,
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
    ) {
        // Shared modifier bitmask: bit0=ctrl, bit1=alt, bit2=shift, bit3=win
        let mods = Arc::new(Mutex::new([false; 8]));
        let last_wake = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1)));

        let mut handles = Vec::new();
        for mut file in files {
            let tx = tx.clone();
            let paused = Arc::clone(&paused);
            let waker = Arc::clone(&waker);
            let mods = Arc::clone(&mods);
            let last_wake = Arc::clone(&last_wake);

            let h = std::thread::spawn(move || {
                // Linux 64-bit `struct input_event` is 24 bytes:
                // [0..8] tv_sec, [8..16] tv_usec, [16..18] type, [18..20] code, [20..24] value
                // On 32-bit targets it is 16 bytes; detect via pointer size.
                let ev_size = if std::mem::size_of::<usize>() == 8 {
                    24
                } else {
                    16
                };
                let type_off = ev_size - 8;
                let mut buf = [0u8; 24];

                loop {
                    if file.read_exact(&mut buf[..ev_size]).is_err() {
                        break;
                    }
                    let ev_type = u16::from_ne_bytes([buf[type_off], buf[type_off + 1]]);
                    if ev_type != 1 {
                        // EV_KEY = 1
                        continue;
                    }
                    let code = u16::from_ne_bytes([buf[type_off + 2], buf[type_off + 3]]);
                    let value = i32::from_ne_bytes([
                        buf[type_off + 4],
                        buf[type_off + 5],
                        buf[type_off + 6],
                        buf[type_off + 7],
                    ]);
                    // value: 0 = release, 1 = press, 2 = autorepeat
                    let Some(x11_kc) = code.checked_add(8).and_then(|v| u8::try_from(v).ok()) else {
                        continue;
                    };

                    // Track modifier state even when paused so it never desyncs.
                    let mod_slot = match x11_kc {
                        37 => Some(0),  // LCtrl
                        105 => Some(1), // RCtrl
                        64 => Some(2),  // LAlt
                        108 => Some(3), // RAlt
                        50 => Some(4),  // LShift
                        62 => Some(5),  // RShift
                        133 => Some(6), // LWin
                        134 => Some(7), // RWin
                        _ => None,
                    };
                    if let Some(slot) = mod_slot
                        && let Ok(mut m) = mods.lock()
                    {
                        m[slot] = value != 0;
                    }

                    if paused.load(Ordering::Relaxed) {
                        continue;
                    }
                    // Skip release; skip autorepeat for modifiers.
                    if value == 0 || (value == 2 && mod_slot.is_some()) {
                        continue;
                    }

                    let Some(key_id) = x11_keycode_to_key_id(x11_kc) else {
                        continue;
                    };

                    let shortcut = if mod_slot.is_none() && value == 1 {
                        if let Ok(m) = mods.lock() {
                            let ctrl = m[0] || m[1];
                            let alt = m[2] || m[3];
                            let shift = m[4] || m[5];
                            let win = m[6] || m[7];
                            format_shortcut(ctrl, alt, shift, win, key_id)
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    let _ = tx.send(KeyEvent {
                        key_id,
                        shortcut,
                        app_name: None,
                    });

                    if let Ok(mut lw) = last_wake.lock() {
                        let now = Instant::now();
                        if now.duration_since(*lw) >= Duration::from_millis(120) {
                            *lw = now;
                            if let Some(w) = waker.get() {
                                w.wake();
                            }
                        }
                    }
                }
            });
            handles.push(h);
        }

        for h in handles {
            let _ = h.join();
        }
    }

    fn is_down(keys: &[u8; 32], kc: u8) -> bool {
        let byte = keys[(kc / 8) as usize];
        (byte & (1 << (kc % 8))) != 0
    }

    fn run_x11_poller(tx: Sender<KeyEvent>, paused: Arc<AtomicBool>, waker: Arc<OnceLock<Waker>>) {
        let Ok((conn, _)) = RustConnection::connect(None) else {
            return;
        };

        let mut prev = [0u8; 32];
        let mut last_wake = Instant::now() - Duration::from_secs(1);

        loop {
            std::thread::sleep(Duration::from_millis(15));
            let Ok(cookie) = conn.query_keymap() else {
                continue;
            };
            let Ok(reply) = cookie.reply() else {
                continue;
            };
            let cur = reply.keys;
            if cur == prev {
                continue;
            }

            if !paused.load(Ordering::Relaxed) {
                let ctrl = is_down(&cur, 37) || is_down(&cur, 105);
                let alt = is_down(&cur, 64) || is_down(&cur, 108);
                let shift = is_down(&cur, 50) || is_down(&cur, 62);
                let win = is_down(&cur, 133) || is_down(&cur, 134);

                for byte_idx in 0..32usize {
                    let newly_down = cur[byte_idx] & !prev[byte_idx];
                    if newly_down == 0 {
                        continue;
                    }
                    for bit in 0..8u8 {
                        if (newly_down & (1 << bit)) == 0 {
                            continue;
                        }
                        let kc = (byte_idx as u8) * 8 + bit;
                        let Some(key_id) = x11_keycode_to_key_id(kc) else {
                            continue;
                        };
                        let is_mod = matches!(kc, 37 | 50 | 62 | 64 | 105 | 108 | 133 | 134);
                        let shortcut = if !is_mod {
                            format_shortcut(ctrl, alt, shift, win, key_id)
                        } else {
                            None
                        };
                        let _ = tx.send(KeyEvent {
                            key_id,
                            shortcut,
                            app_name: None,
                        });
                        let now = Instant::now();
                        if now.duration_since(last_wake) >= Duration::from_millis(120) {
                            last_wake = now;
                            if let Some(w) = waker.get() {
                                w.wake();
                            }
                        }
                    }
                }
            }
            prev = cur;
        }
    }

    pub fn run_hook_thread(
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
    ) {
        let evdev_files = open_evdev_keyboards();
        if !evdev_files.is_empty() {
            run_evdev_readers(evdev_files, tx, paused, waker);
        } else {
            run_x11_poller(tx, paused, waker);
        }
    }
}
