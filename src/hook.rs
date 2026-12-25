//! Cross-platform global keyboard listener:
//! - Windows: `WH_KEYBOARD_LL` low-level hook (`windows-sys`)
//! - macOS: `CGEventTapCreate` listen-only tap (CoreGraphics FFI)
//! - Linux (X11/XWayland): `x11rb` keymap polling (`query_keymap`)
//!
//! Privacy-first: only canonical key IDs, shortcut names, and optional foreground
//! process basenames are emitted. No raw typed text, passwords, or window titles.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use cpui::Waker;

use crate::model::KeyEvent;

pub struct HookHandle {
    pub rx: Receiver<KeyEvent>,
    pub paused: Arc<AtomicBool>,
    pub track_apps: Arc<AtomicBool>,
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

    pub fn set_track_apps(&self, track: bool) {
        self.track_apps.store(track, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn new_dummy(rx: Receiver<KeyEvent>) -> Self {
        Self {
            rx,
            paused: Arc::new(AtomicBool::new(false)),
            track_apps: Arc::new(AtomicBool::new(true)),
            waker: Arc::new(OnceLock::new()),
        }
    }
}

pub fn start_keyboard_hook(initial_track_apps: bool) -> HookHandle {
    let (tx, rx) = mpsc::channel();
    let paused = Arc::new(AtomicBool::new(false));
    let track_apps = Arc::new(AtomicBool::new(initial_track_apps));
    let waker: Arc<OnceLock<Waker>> = Arc::new(OnceLock::new());

    // Periodic heartbeat thread so pending events drain & dirty files flush even while idle.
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
    let hook_track_apps = Arc::clone(&track_apps);
    let hook_waker = Arc::clone(&waker);

    #[cfg(windows)]
    {
        std::thread::Builder::new()
            .name("dazi-kbd-hook".into())
            .spawn(move || {
                win::run_hook_thread(tx, hook_paused, hook_track_apps, hook_waker);
            })
            .expect("failed to spawn Windows keyboard hook thread");
    }

    #[cfg(target_os = "macos")]
    {
        let _ = hook_track_apps;
        std::thread::Builder::new()
            .name("dazi-kbd-hook".into())
            .spawn(move || {
                mac::run_hook_thread(tx, hook_paused, hook_waker);
            })
            .expect("failed to spawn macOS event tap thread");
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = hook_track_apps;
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
        track_apps,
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
        track_apps: Arc<AtomicBool>,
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
        track_apps: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
    ) {
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(HookState {
                tx,
                paused,
                track_apps,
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
        if !state.track_apps.load(Ordering::Relaxed) {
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
    use std::ffi::c_void;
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

    struct TapContext {
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
        last_flags: u64,
        last_wake: Instant,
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

        let keycode = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) } as u16;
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
            // Only count modifier press (rising edge), not release.
            let newly_pressed = (flags & !ctx.last_flags) & (FLAG_SHIFT | FLAG_CTRL | FLAG_ALT | FLAG_CMD);
            if newly_pressed != 0 {
                should_emit = true;
            }
        }
        ctx.last_flags = flags;

        if should_emit {
            let _ = ctx.tx.send(KeyEvent {
                key_id,
                shortcut,
                app_name: None,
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
        waker: Arc<OnceLock<Waker>>,
    ) {
        let mut ctx = Box::new(TapContext {
            tx,
            paused,
            waker,
            last_flags: 0,
            last_wake: Instant::now() - Duration::from_secs(1),
        });

        let mask = (1u64 << K_CG_EVENT_KEY_DOWN) | (1u64 << K_CG_EVENT_FLAGS_CHANGED);
        loop {
            unsafe {
                // kCGHIDEventTap = 0, kCGHeadInsertEventTap = 0, kCGEventTapOptionListenOnly = 1
                let tap = CGEventTapCreate(
                    0,
                    0,
                    1,
                    mask,
                    tap_callback,
                    (&mut *ctx as *mut TapContext) as *mut c_void,
                );
                if tap.is_null() {
                    // Waiting for macOS Input Monitoring / Accessibility permission.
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
    use x11rb::protocol::xproto::ConnectionExt;
    use x11rb::rust_connection::RustConnection;

    use crate::keys::{format_shortcut, x11_keycode_to_key_id};

    fn is_down(keys: &[u8; 32], kc: u8) -> bool {
        let byte = keys[(kc / 8) as usize];
        (byte & (1 << (kc % 8))) != 0
    }

    pub fn run_hook_thread(
        tx: Sender<KeyEvent>,
        paused: Arc<AtomicBool>,
        waker: Arc<OnceLock<Waker>>,
    ) {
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
}
