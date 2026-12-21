//! Windows: low-level keyboard and mouse hooks on their own thread.
//!
//! Windows calls the keyboard hook for every key event before any app sees it. An event
//! whose key does not change is let through as it is. Windows cannot change an event in
//! place, so anything else drops the event and sends new ones with `SendInput`, marked so
//! the hook lets them pass.
//!
//! No permission is needed. Two limits come with the system: the hook does not see keys on
//! the secure desktop (the lock screen, Ctrl+Alt+Del, a User Account Control prompt), and
//! it neither sees nor can send keys in the windows of programs run as administrator unless
//! Wikkey itself runs as administrator. A key released there is noticed late; see
//! `Shared::lost_modifiers` and `STALE_MS`.

use crate::{Core, Emit, Snapshot, Verdict};
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wikkey_core::{Command, Key, KeyEvent, Profile};

type Handle = *mut c_void;
type HookProc = unsafe extern "system" fn(code: i32, wparam: usize, lparam: isize) -> isize;

#[repr(C)]
#[derive(Copy, Clone)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
}

/// KBDLLHOOKSTRUCT: what the keyboard hook is told about an event.
#[repr(C)]
struct KeyInfo {
    vk: u32,
    scan: u32,
    flags: u32,
    time: u32,
    extra: usize,
}

/// MSLLHOOKSTRUCT: what the mouse hook is told about an event.
#[repr(C)]
struct MouseInfo {
    pt: Point,
    data: u32,
    flags: u32,
    time: u32,
    extra: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct MouseInput {
    dx: i32,
    dy: i32,
    data: u32,
    flags: u32,
    time: u32,
    extra: usize,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct KeyInput {
    vk: u16,
    scan: u16,
    flags: u32,
    time: u32,
    extra: usize,
}

/// The mouse member is the largest of the three in INPUT's union and gives it its size.
#[repr(C)]
#[derive(Copy, Clone)]
union InputData {
    mouse: MouseInput,
    key: KeyInput,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct Input {
    kind: u32,
    data: InputData,
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(kind: i32, proc: HookProc, module: Handle, thread: u32) -> Handle;
    fn UnhookWindowsHookEx(hook: Handle) -> i32;
    fn CallNextHookEx(hook: Handle, code: i32, wparam: usize, lparam: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: Handle, first: u32, last: u32) -> i32;
    fn PeekMessageW(msg: *mut Msg, hwnd: Handle, first: u32, last: u32, remove: u32) -> i32;
    fn PostThreadMessageW(thread: u32, message: u32, wparam: usize, lparam: isize) -> i32;
    fn SetTimer(hwnd: Handle, id: usize, ms: u32, proc: *const c_void) -> usize;
    fn KillTimer(hwnd: Handle, id: usize) -> i32;
    fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetForegroundWindow() -> Handle;
    fn GetWindowThreadProcessId(hwnd: Handle, process: *mut u32) -> u32;
    fn GetKeyboardLayout(thread: u32) -> Handle;
    fn GetKeyboardLayoutList(count: i32, list: *mut Handle) -> i32;
    fn GetKeyboardType(kind: i32) -> i32;
    fn MapVirtualKeyExW(code: u32, kind: u32, layout: Handle) -> u32;
    fn ToUnicodeEx(vk: u32, scan: u32, state: *const u8, out: *mut u16, len: i32, flags: u32, layout: Handle) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetCurrentThreadId() -> u32;
    fn GetLocaleInfoW(locale: u32, kind: u32, out: *mut u16, len: i32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: Handle, subkey: *const u16, options: u32, access: u32, out: *mut Handle) -> i32;
    fn RegEnumKeyExW(
        key: Handle,
        index: u32,
        name: *mut u16,
        name_len: *mut u32,
        reserved: *mut u32,
        class: *mut u16,
        class_len: *mut u32,
        written: *mut c_void,
    ) -> i32;
    fn RegGetValueW(key: Handle, subkey: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    fn RegCloseKey(key: Handle) -> i32;
}

/// Marks the events this process sends, so the hooks let them through untouched.
const MARK: usize = 0x574B_4B59;

const WH_KEYBOARD_LL: i32 = 13;
const WH_MOUSE_LL: i32 = 14;
const WM_QUIT: u32 = 0x0012;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_TIMER: u32 = 0x0113;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_MBUTTONUP: u32 = 0x0208;
const WM_XBUTTONDOWN: u32 = 0x020B;
const WM_XBUTTONUP: u32 = 0x020C;
/// Asks the hook thread to set its timers and its mouse hook to match the shared state.
const MSG_ARRANGE: u32 = 0x8000 + 1;

const LLKHF_EXTENDED: u32 = 0x01;
const LLKHF_INJECTED: u32 = 0x10;

const INPUT_MOUSE: u32 = 0;
const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_EXTENDEDKEY: u32 = 0x1;
const KEYEVENTF_KEYUP: u32 = 0x2;
const KEYEVENTF_UNICODE: u32 = 0x4;
const KEYEVENTF_SCANCODE: u32 = 0x8;
const MOUSEEVENTF_MOVE: u32 = 0x0001;
const MOUSEEVENTF_WHEEL: u32 = 0x0800;
const MOUSEEVENTF_HWHEEL: u32 = 0x1000;

const VK_PAUSE: u32 = 0x13;
const VK_NUM_LOCK: u32 = 0x90;
/// A virtual key no keyboard has and no program acts on.
const VK_MASK: u16 = 0xE8;
/// Virtual keys of the eight modifier keys, in the order of their `Mods` key bits.
const MODIFIER_VKS: [i32; 8] = [0xA2, 0xA0, 0xA4, 0x5B, 0xA3, 0xA1, 0xA5, 0x5C];

/// A key held this long without a repeat from the keyboard was let go where the hook could
/// not see it. The slowest keyboard setting repeats after one second.
const STALE_MS: u64 = 2000;

// ---- translating events --------------------------------------------------------------------

/// What a hook event is, once the oddities of scan codes are sorted out.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Seen {
    Key(Key),
    /// The left Control that Windows makes up in front of AltGr (scan code 0x21D).
    AltGrControl,
    /// Not a physical key: nothing for the engine to hear about.
    Nothing,
}

fn translate(vk: u32, scan: u32, extended: bool) -> Seen {
    if scan == 0x21D {
        return Seen::AltGrControl;
    }
    // No scan code: another program sent a virtual key or text. Bit 0x200: made up by
    // Windows itself, such as the Shift releases around the number pad's arrow keys.
    if scan == 0 || scan & 0x200 != 0 {
        return Seen::Nothing;
    }
    let code = match (vk, (scan & 0xFF) as u16, extended) {
        // Pause and Num Lock share scan code 0x45; the virtual key tells them apart.
        (VK_PAUSE, _, _) => 0x45,
        (VK_NUM_LOCK, _, _) => 0xE045,
        // Older keyboards wrap Print Screen and the arrow keys in a Shift that is no key.
        (_, 0x2A, true) => return Seen::Nothing,
        // Right Shift is reported as an extended key, which it is not.
        (_, 0x36, _) => 0x36,
        // Pause with Control held arrives as Break, Print Screen with Alt held as SysRq.
        (_, 0x46, true) => 0x45,
        (_, 0x54, _) => 0xE037,
        (_, low, true) => 0xE000 | low,
        (_, low, false) => low,
    };
    Key::from_win(code).map_or(Seen::Nothing, Seen::Key)
}

/// How a key is sent to the system.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Route {
    /// By scan code, like the keyboard itself: the key's place, whatever the layout.
    Scan { code: u16, extended: bool },
    /// By virtual key, for the two keys whose scan code alone names the wrong key.
    Virtual { vk: u16, scan: u16, extended: bool },
    /// A mouse button: the flags for down and up, and the extra-button number.
    Button { down: u32, up: u32, data: u32 },
}

fn route(key: Key) -> Option<Route> {
    Some(match key.0 {
        0x120 => Route::Button { down: 0x0002, up: 0x0004, data: 0 },
        0x121 => Route::Button { down: 0x0008, up: 0x0010, data: 0 },
        0x122 => Route::Button { down: 0x0020, up: 0x0040, data: 0 },
        0x123 => Route::Button { down: 0x0080, up: 0x0100, data: 1 },
        0x124 => Route::Button { down: 0x0080, up: 0x0100, data: 2 },
        0x48 => Route::Virtual { vk: VK_PAUSE as u16, scan: 0x45, extended: false },
        0x53 => Route::Virtual { vk: VK_NUM_LOCK as u16, scan: 0x45, extended: true },
        // The key beside Enter on ISO keyboards has the scan code of the backslash key.
        0x32 => Route::Scan { code: 0x2B, extended: false },
        _ => {
            let code = key.info()?.win;
            if code == 0 {
                return None;
            }
            Route::Scan { code: code & 0xFF, extended: code & 0xFF00 == 0xE000 }
        }
    })
}

fn key_input(vk: u16, scan: u16, flags: u32) -> Input {
    Input { kind: INPUT_KEYBOARD, data: InputData { key: KeyInput { vk, scan, flags, time: 0, extra: MARK } } }
}

fn mouse_input(flags: u32, dx: i32, dy: i32, data: u32) -> Input {
    Input { kind: INPUT_MOUSE, data: InputData { mouse: MouseInput { dx, dy, data, flags, time: 0, extra: MARK } } }
}

fn route_input(route: Route, down: bool) -> Input {
    let up = if down { 0 } else { KEYEVENTF_KEYUP };
    match route {
        Route::Scan { code, extended } => key_input(0, code, KEYEVENTF_SCANCODE | up | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 }),
        Route::Virtual { vk, scan, extended } => key_input(vk, scan, up | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 }),
        Route::Button { down: press, up: release, data } => mouse_input(if down { press } else { release }, 0, 0, data),
    }
}

/// Text as key events that carry characters instead of keys. A line break is sent as the
/// Enter key, which is what programs expect.
fn text_inputs(text: &str) -> Vec<Input> {
    let mut inputs = Vec::new();
    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => {
                inputs.push(route_input(Route::Scan { code: 0x1C, extended: false }, true));
                inputs.push(route_input(Route::Scan { code: 0x1C, extended: false }, false));
            }
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    inputs.push(key_input(0, *unit, KEYEVENTF_UNICODE));
                    inputs.push(key_input(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
        }
    }
    inputs
}

unsafe fn send(inputs: &[Input]) {
    if !inputs.is_empty() {
        SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<Input>() as i32);
    }
}

// ---- Alt and Win ---------------------------------------------------------------------------

/// What made the engine send something.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum Cause {
    /// A key going down, on the keyboard or the on-screen keyboard.
    Down,
    /// A key coming up.
    Up,
    /// A timer, a change of app or profile, pausing, stopping.
    Other,
}

/// What the system has seen of Alt and Win, the keys whose lone tap opens a menu.
///
/// Windows opens the menu bar or the Start menu when one of them goes down and up with no
/// other key between. That is wanted when a person taps the key, and unwanted when the
/// engine lets go of it on its own, or after the person pressed something with it that the
/// engine kept to itself. In those cases a key that does nothing is sent first.
#[derive(Default, Debug)]
struct MenuKeys {
    /// The system believes the key is held. Bits: left Alt 1, right Alt 2, left Win 4,
    /// right Win 8.
    down: u8,
    /// No other key has reached the system since it went down.
    lone: u8,
    /// The person pressed something else meanwhile that the engine kept from the system.
    used: u8,
    /// The engine let go of the key on its own. If it presses it again, that is the same
    /// press going on, not a new one.
    resume: u8,
}

fn menu_bit(key: Key) -> u8 {
    match key {
        Key::LEFT_ALT => 1,
        Key::RIGHT_ALT => 2,
        Key::LEFT_COMMAND => 4,
        Key::RIGHT_COMMAND => 8,
        _ => 0,
    }
}

impl MenuKeys {
    /// A key went down on the keyboard and the engine kept it from the system.
    fn kept(&mut self) {
        self.used |= self.down;
    }

    /// No key is held on the keyboard any more.
    fn idle(&mut self) {
        self.resume = 0;
    }

    /// The person pressed this key anew and the press goes through as it is.
    fn fresh(&mut self, key: Key) {
        self.resume &= !menu_bit(key);
    }

    /// A key event is about to reach the system. True when the mask key has to go first.
    fn sent(&mut self, key: Key, down: bool, cause: Cause) -> bool {
        let bit = menu_bit(key);
        if down {
            // Any other key going down ends the lone state of those held.
            self.lone &= bit;
            if bit != 0 && self.down & bit == 0 {
                self.down |= bit;
                self.lone |= bit;
                if self.resume & bit != 0 {
                    self.used |= bit;
                } else {
                    self.used &= !bit;
                }
                self.resume &= !bit;
            }
            return false;
        }
        if self.down & bit == 0 {
            self.resume &= !bit;
            return false;
        }
        // Direct: the release answers a key coming up, as a tap does.
        let direct = cause == Cause::Up;
        let mask = self.lone & bit != 0 && (self.used & bit != 0 || !direct);
        if direct {
            self.resume &= !bit;
        } else {
            self.resume |= bit;
        }
        self.down &= !bit;
        self.used &= !bit;
        if mask {
            // The mask key is a key like any other for the ones still held.
            self.lone = 0;
        }
        self.lone &= !bit;
        mask
    }
}

/// What the hook knows beside the engine.
#[derive(Default)]
struct Track {
    /// Keys held on the keyboard, and when each last went down or repeated.
    held: HashMap<Key, u64>,
    menu: MenuKeys,
    /// The Control that Windows made up for AltGr is being kept from the system.
    altgr_kept: bool,
    /// Right Alt went down by being sent again, so that Windows makes up a new Control.
    altgr_resent: bool,
}

// ---- shared state --------------------------------------------------------------------------

struct Batch {
    emits: Vec<Emit>,
    cause: Cause,
}

struct Shared {
    core: Mutex<Core>,
    waker: Arc<dyn Fn() + Send + Sync>,
    start: Instant,
    watch: AtomicBool,
    running: AtomicBool,
    /// Emits handed to the injector thread and not yet sent.
    pending: AtomicUsize,
    injector: Mutex<Option<Sender<Batch>>>,
    track: Mutex<Track>,
    mouse_inputs: AtomicBool,
    /// When the engine next needs a tick, in milliseconds since `start`; `u64::MAX` is never.
    deadline: AtomicU64,
    pointer_active: AtomicBool,
    last_pointer: AtomicU64,
    /// The hook thread, and the things only it may touch.
    thread: AtomicU32,
    timer: AtomicUsize,
    pointer_timer: AtomicUsize,
    mouse_hook: AtomicUsize,
    error: Mutex<String>,
}

thread_local! {
    /// The state the hook procedures work on. Set on the hook thread only.
    static CURRENT: Cell<*const Shared> = const { Cell::new(null()) };
}

impl Shared {
    fn core(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn track(&self) -> MutexGuard<'_, Track> {
        self.track.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// After anything that touched the core: timers and the interface.
    fn after(&self, core: &mut Core) {
        self.deadline.store(core.deadline().unwrap_or(u64::MAX), SeqCst);
        self.pointer_active.store(core.pointer_active(), SeqCst);
        self.arrange_soon();
        let has_commands = core.has_commands();
        if has_commands || (core.changed && self.watch.load(SeqCst)) {
            core.changed = false;
            (self.waker)();
        }
    }

    /// Timers and hooks belong to the hook thread: do it there, now or by a message.
    fn arrange_soon(&self) {
        let thread = self.thread.load(SeqCst);
        if thread == 0 {
            return;
        }
        unsafe {
            if GetCurrentThreadId() == thread {
                self.arrange();
            } else {
                PostThreadMessageW(thread, MSG_ARRANGE, 0, 0);
            }
        }
    }

    /// Sets the engine timer, the pointer timer and the mouse hook to match the shared
    /// state. Hook thread only.
    unsafe fn arrange(&self) {
        let timer = self.timer.swap(0, SeqCst);
        if timer != 0 {
            KillTimer(null_mut(), timer);
        }
        let deadline = self.deadline.load(SeqCst);
        if deadline != u64::MAX {
            let wait = deadline.saturating_sub(self.now()).clamp(1, 0x7FFF_FFFF) as u32;
            self.timer.store(SetTimer(null_mut(), 0, wait, null()), SeqCst);
        }
        if self.pointer_active.load(SeqCst) && self.pointer_timer.load(SeqCst) == 0 {
            self.last_pointer.store(self.now(), SeqCst);
            self.pointer_timer.store(SetTimer(null_mut(), 0, 16, null()), SeqCst);
        }
        // The mouse hook costs a little on every movement: only while a profile needs it.
        let wanted = self.mouse_inputs.load(SeqCst);
        let hook = self.mouse_hook.load(SeqCst) as Handle;
        if wanted && hook.is_null() {
            let hook = SetWindowsHookExW(WH_MOUSE_LL, mouse_proc, GetModuleHandleW(null()), 0);
            self.mouse_hook.store(hook as usize, SeqCst);
        } else if !wanted && !hook.is_null() {
            UnhookWindowsHookEx(hook);
            self.mouse_hook.store(0, SeqCst);
        }
    }

    /// Sends emits to the system, in order. Anything with a pause in it, or arriving while
    /// earlier emits still wait, goes through the injector thread: a hook that answers
    /// late is switched off by Windows.
    fn post(&self, emits: Vec<Emit>, cause: Cause) {
        if emits.is_empty() {
            return;
        }
        let slow = emits.iter().any(|e| matches!(e, Emit::Wait(_)));
        if slow || self.pending.load(SeqCst) > 0 {
            let guard = self.injector.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(tx) = guard.as_ref() {
                let count = emits.len();
                self.pending.fetch_add(count, SeqCst);
                if tx.send(Batch { emits, cause }).is_err() {
                    self.pending.fetch_sub(count, SeqCst);
                }
            }
            return;
        }
        for e in &emits {
            unsafe { self.post_one(e, cause) };
        }
    }

    /// Sends one emit. No lock is held while `SendInput` runs: it calls the hooks again.
    unsafe fn post_one(&self, emit: &Emit, cause: Cause) {
        match emit {
            Emit::Wait(ms) => std::thread::sleep(Duration::from_millis(*ms as u64)),
            Emit::Text(text) => send(&text_inputs(text)),
            // Windows keeps the modifier state itself, so the `mods` of the emit are not
            // needed. Caps Lock is a key like any other here.
            Emit::Key { key, down, .. } => {
                let Some(route) = route(*key) else { return };
                if !matches!(route, Route::Button { .. }) {
                    let mask = self.track().menu.sent(*key, *down, cause);
                    if mask {
                        send_mask();
                    }
                }
                send(&[route_input(route, *down)]);
            }
        }
    }

    /// Modifier keys the engine believes are held although the system says they are up:
    /// they were let go on the secure desktop or in an administrator's window. Only
    /// meaningful while the system should see the very modifiers that are held.
    unsafe fn lost_modifiers(&self, core: &Core, except: Key) -> Vec<Key> {
        let mut lost = Vec::new();
        if core.mods_differ() || self.pending.load(SeqCst) > 0 {
            return lost;
        }
        let held = core.phys_mods();
        for (i, vk) in MODIFIER_VKS.iter().enumerate() {
            let key = Key(0xE0 + i as u16);
            if held & (1 << i) != 0 && key != except && GetAsyncKeyState(*vk) >= 0 {
                lost.push(key);
            }
        }
        lost
    }

    /// A key or button event from the keyboard or mouse. True when it is to be dropped.
    unsafe fn physical(&self, key: Key, down: bool) -> bool {
        let now = self.now();
        // A repeat is a down for a key that is already down. One that comes long after the
        // last is a new press whose release was never seen.
        let (repeat, stale) = {
            let mut track = self.track();
            if down {
                match track.held.insert(key, now) {
                    Some(since) if now.saturating_sub(since) < STALE_MS => (true, false),
                    Some(_) => (false, true),
                    None => (false, false),
                }
            } else {
                track.held.remove(&key);
                if track.held.is_empty() {
                    track.menu.idle();
                }
                (false, false)
            }
        };
        let cause = if down { Cause::Down } else { Cause::Up };
        let never = |_: Key, _: Key| false;
        let mut gone = Vec::new();
        let mut healing = Vec::new();
        let mut emits = Vec::new();
        let verdict = {
            let mut core = self.core();
            if down && !repeat {
                // Tell the engine about releases that happened out of sight.
                gone = self.lost_modifiers(&core, key);
                if stale {
                    gone.push(key);
                }
                for k in &gone {
                    core.event(KeyEvent::up(*k), now, &never, &mut healing);
                }
            }
            let verdict = core.event(KeyEvent { key, down, repeat }, now, &never, &mut emits);
            self.after(&mut core);
            verdict
        };
        if !gone.is_empty() {
            let mut track = self.track();
            for k in gone.iter().filter(|k| **k != key) {
                track.held.remove(k);
            }
        }
        self.post(healing, Cause::Other);

        if verdict != Verdict::Pass {
            let mut track = self.track();
            if down && !repeat {
                track.menu.kept();
            }
            if down && key == Key::RIGHT_ALT {
                track.altgr_resent = false;
            }
            drop(track);
            self.post(emits, cause);
            return true;
        }
        if key.is_mouse() {
            return false;
        }
        // Passing right Alt on while its made-up Control was kept back would leave AltGr
        // without its Control: send right Alt anew and Windows makes up another.
        let resend = key == Key::RIGHT_ALT && {
            let mut track = self.track();
            if down {
                track.altgr_resent = track.altgr_kept;
                track.altgr_resent
            } else {
                std::mem::take(&mut track.altgr_resent)
            }
        };
        // Earlier output still on its way: keep the order.
        if resend || self.pending.load(SeqCst) > 0 {
            self.post(vec![Emit::Key { key, down, mods: 0 }], cause);
            return true;
        }
        let mask = {
            let mut track = self.track();
            if down && !repeat {
                track.menu.fresh(key);
            }
            track.menu.sent(key, down, cause)
        };
        if mask {
            send_mask();
        }
        false
    }

    /// The left Control that Windows makes up in front of AltGr is no key and is never
    /// told to the engine. It is let through unless the profile gives right Alt another
    /// meaning: then it is kept back together with it. One that comes from a right Alt
    /// sent by a program (this one included) always passes. True when it is to be dropped.
    fn altgr_control(&self, down: bool, injected: bool) -> bool {
        if injected {
            return false;
        }
        if !down {
            return std::mem::take(&mut self.track().altgr_kept);
        }
        let keep = {
            let core = self.core();
            !core.paused() && core.profile().uses_key(Key::RIGHT_ALT)
        };
        self.track().altgr_kept = keep;
        keep
    }

    unsafe fn engine_timer(&self) {
        let mut emits = Vec::new();
        {
            let mut core = self.core();
            let now = self.now();
            core.tick(now, &mut emits);
            self.after(&mut core);
        }
        self.post(emits, Cause::Other);
    }

    unsafe fn pointer_timer(&self, id: usize) {
        let now = self.now();
        let last = self.last_pointer.swap(now, SeqCst);
        let dt = now.saturating_sub(last).clamp(1, 50) as u32;
        let (motion, active) = {
            let mut core = self.core();
            (core.pointer_step(now, dt), core.pointer_active())
        };
        if !active {
            KillTimer(null_mut(), id);
            self.pointer_timer.store(0, SeqCst);
        }
        if motion.dx != 0 || motion.dy != 0 {
            send(&[mouse_input(MOUSEEVENTF_MOVE, motion.dx, motion.dy, 0)]);
        }
        // The engine's wheel units are the system's own: 120 to a line.
        if motion.wheel_y != 0 {
            send(&[mouse_input(MOUSEEVENTF_WHEEL, 0, 0, motion.wheel_y as u32)]);
        }
        if motion.wheel_x != 0 {
            send(&[mouse_input(MOUSEEVENTF_HWHEEL, 0, 0, motion.wheel_x as u32)]);
        }
    }
}

/// A press of the key that does nothing, so a release of Alt or Win is not a lone tap.
unsafe fn send_mask() {
    send(&[key_input(VK_MASK, 0, 0), key_input(VK_MASK, 0, KEYEVENTF_KEYUP)]);
}

// ---- the hooks -----------------------------------------------------------------------------

unsafe extern "system" fn keyboard_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    let shared = CURRENT.with(|c| c.get());
    if code == 0 && !shared.is_null() && lparam != 0 {
        let sh = &*shared;
        let info = &*(lparam as *const KeyInfo);
        if info.extra != MARK {
            let down = matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let swallow = match translate(info.vk, info.scan, info.flags & LLKHF_EXTENDED != 0) {
                Seen::Key(key) => sh.physical(key, down),
                Seen::AltGrControl => sh.altgr_control(down, info.flags & LLKHF_INJECTED != 0),
                Seen::Nothing => false,
            };
            if swallow {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// Only the middle and the two extra buttons are read, and only when the profile uses them.
unsafe extern "system" fn mouse_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    let shared = CURRENT.with(|c| c.get());
    let message = wparam as u32;
    let button = matches!(message, WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP);
    if code == 0 && button && !shared.is_null() && lparam != 0 {
        let sh = &*shared;
        let info = &*(lparam as *const MouseInfo);
        let key = match (message, info.data >> 16) {
            (WM_MBUTTONDOWN | WM_MBUTTONUP, _) => Some(Key(0x122)),
            (_, 1) => Some(Key(0x123)),
            (_, 2) => Some(Key(0x124)),
            _ => None,
        };
        if let Some(key) = key.filter(|_| info.extra != MARK) {
            let used = sh.core().profile().uses_key(key);
            if used && sh.physical(key, matches!(message, WM_MBUTTONDOWN | WM_XBUTTONDOWN)) {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// The hook procedures run on the thread that installed them, whenever it reads its
/// messages: this thread does nothing else.
fn hook_thread(sh: Arc<Shared>, ready: Sender<Result<(), String>>) {
    unsafe {
        let mut msg: Msg = std::mem::zeroed();
        // The first look makes the thread's message queue, so nothing posted to it is lost.
        PeekMessageW(&mut msg, null_mut(), 0, 0, 0);
        CURRENT.with(|c| c.set(Arc::as_ptr(&sh)));
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, keyboard_proc, GetModuleHandleW(null()), 0);
        if hook.is_null() {
            CURRENT.with(|c| c.set(null()));
            let _ = ready.send(Err("Windows did not let Wikkey read the keyboard.".to_string()));
            return;
        }
        sh.thread.store(GetCurrentThreadId(), SeqCst);
        sh.running.store(true, SeqCst);
        sh.arrange();
        let _ = ready.send(Ok(()));

        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                WM_TIMER if msg.wparam != 0 && msg.wparam == sh.timer.load(SeqCst) => {
                    // One shot: `after` sets it again when the engine wants another tick.
                    KillTimer(null_mut(), msg.wparam);
                    sh.timer.store(0, SeqCst);
                    sh.engine_timer();
                }
                WM_TIMER if msg.wparam != 0 && msg.wparam == sh.pointer_timer.load(SeqCst) => sh.pointer_timer(msg.wparam),
                MSG_ARRANGE => sh.arrange(),
                _ => {}
            }
        }

        sh.running.store(false, SeqCst);
        sh.thread.store(0, SeqCst);
        for timer in [sh.timer.swap(0, SeqCst), sh.pointer_timer.swap(0, SeqCst)] {
            if timer != 0 {
                KillTimer(null_mut(), timer);
            }
        }
        let mouse = sh.mouse_hook.swap(0, SeqCst) as Handle;
        if !mouse.is_null() {
            UnhookWindowsHookEx(mouse);
        }
        UnhookWindowsHookEx(hook);
        CURRENT.with(|c| c.set(null()));
    }
}

// ---- the public face -----------------------------------------------------------------------

pub struct Hook {
    shared: Arc<Shared>,
}

impl Hook {
    /// `waker` is called from other threads when the interface should look at the hook
    /// again. Windows needs no notes on disk, so the state directory is not used.
    pub fn new(waker: Arc<dyn Fn() + Send + Sync>, _state_dir: &std::path::Path) -> Hook {
        let shared = Arc::new(Shared {
            core: Mutex::new(Core::new(Profile::new("Empty"))),
            waker,
            start: Instant::now(),
            watch: AtomicBool::new(false),
            running: AtomicBool::new(false),
            pending: AtomicUsize::new(0),
            injector: Mutex::new(None),
            track: Mutex::new(Track::default()),
            mouse_inputs: AtomicBool::new(false),
            deadline: AtomicU64::new(u64::MAX),
            pointer_active: AtomicBool::new(false),
            last_pointer: AtomicU64::new(0),
            thread: AtomicU32::new(0),
            timer: AtomicUsize::new(0),
            pointer_timer: AtomicUsize::new(0),
            mouse_hook: AtomicUsize::new(0),
            error: Mutex::new(String::new()),
        });
        Hook { shared }
    }

    /// Windows lets any program read and send key events.
    pub fn permission() -> bool {
        true
    }

    /// There is nothing to ask for on Windows.
    pub fn ask_permission() {}

    pub fn start(&self) -> Result<(), String> {
        if self.running() {
            return Ok(());
        }
        let (tx, rx) = channel::<Batch>();
        *self.shared.injector.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        let sh = self.shared.clone();
        std::thread::Builder::new()
            .name("wikkey-inject".into())
            .spawn(move || {
                while let Ok(batch) = rx.recv() {
                    for e in &batch.emits {
                        unsafe { sh.post_one(e, batch.cause) };
                        sh.pending.fetch_sub(1, SeqCst);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let (ready_tx, ready_rx) = channel();
        let sh = self.shared.clone();
        std::thread::Builder::new().name("wikkey-hook".into()).spawn(move || hook_thread(sh, ready_tx)).map_err(|e| e.to_string())?;
        let result = ready_rx.recv_timeout(Duration::from_secs(3)).unwrap_or_else(|_| Err("The key reader did not start.".to_string()));
        *self.shared.error.lock().unwrap_or_else(|e| e.into_inner()) = result.clone().err().unwrap_or_default();
        if result.is_err() {
            *self.shared.injector.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        result
    }

    pub fn stop(&self) {
        let mut emits = Vec::new();
        self.shared.core().release(&mut emits);
        for e in &emits {
            unsafe { self.shared.post_one(e, Cause::Other) };
        }
        let thread = self.shared.thread.load(SeqCst);
        if thread != 0 {
            unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
        }
        *self.shared.injector.lock().unwrap_or_else(|e| e.into_inner()) = None;
        for _ in 0..100 {
            if !self.running() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        *self.shared.track() = Track::default();
    }

    pub fn running(&self) -> bool {
        self.shared.running.load(SeqCst)
    }

    pub fn set_profile(&self, profile: Profile) {
        self.shared.mouse_inputs.store((0x122..=0x124).any(|k| profile.uses_key(Key(k))), SeqCst);
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_profile(profile, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits, Cause::Other);
    }

    /// Keeps the things outside the engine in step with its state: call after `woke` and
    /// on every tick. On Windows that is the hook thread's timers and its mouse hook.
    pub fn service(&self) {
        self.shared.arrange_soon();
    }

    pub fn set_paused(&self, on: bool) {
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_paused(on, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits, Cause::Other);
    }

    pub fn set_locked(&self, on: bool) {
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_locked(on, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits, Cause::Other);
    }

    /// Which app is in front (the name of its program file, such as "notepad.exe").
    pub fn set_app(&self, id: &str) {
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_app(id, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits, Cause::Other);
    }

    /// Wake the interface on every key event, for a live picture of the keyboard.
    pub fn set_watch(&self, on: bool) {
        self.shared.watch.store(on, SeqCst);
    }

    /// Caps Lock needs no route of its own on Windows and nothing like secure input can be
    /// read, so those two stay false.
    pub fn snapshot(&self) -> Snapshot {
        let mut s = self.shared.core().snapshot();
        s.running = self.running();
        s.error = self.shared.error.lock().unwrap_or_else(|e| e.into_inner()).clone();
        s
    }

    /// Things the profile asked the app to do (switch profile, show the on-screen keyboard).
    pub fn take_commands(&self) -> Vec<Command> {
        self.shared.core().take_commands()
    }

    /// A key pressed on the on-screen keyboard.
    pub fn press(&self, key: Key, down: bool) {
        if !self.running() {
            return;
        }
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            let now = self.shared.now();
            core.press(KeyEvent { key, down, repeat: false }, now, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits, if down { Cause::Down } else { Cause::Up });
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---- what the system's layout prints on a key ----------------------------------------------

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn from_wide(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// The layout of the window being typed into, which is the one that counts.
unsafe fn front_layout() -> Handle {
    GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), null_mut()))
}

/// The character the current system layout types for a key. `alt` is AltGr.
pub fn legend(key: Key, shift: bool, alt: bool) -> Option<String> {
    unsafe { legend_in(front_layout(), key, shift, alt) }
}

unsafe fn legend_in(layout: Handle, key: Key, shift: bool, alt: bool) -> Option<String> {
    let scan = key.info()?.win;
    if scan == 0 {
        return None;
    }
    {
        // 3 = scan code to virtual key, telling left keys from right ones.
        let vk = MapVirtualKeyExW(scan as u32, 3, layout);
        if vk == 0 {
            return None;
        }
        let mut state = [0u8; 256];
        if shift {
            state[0x10] = 0x80;
        }
        if alt {
            // AltGr is Control and Alt together.
            state[0x11] = 0x80;
            state[0x12] = 0x80;
        }
        let mut out = [0u16; 8];
        // Flag 4: leave the keyboard state alone (Windows 10 1607 and later), so a dead
        // key asked about here does not land on the next key typed.
        let count = ToUnicodeEx(vk, (scan & 0xFF) as u32, state.as_ptr(), out.as_mut_ptr(), out.len() as i32, 4, layout);
        let text = if count < 0 {
            // A dead key: its accent is in the buffer. Older systems remember it in spite
            // of the flag, so ask for a space, which uses it up.
            let accent = String::from_utf16_lossy(&out[..1]);
            let mut scrap = [0u16; 8];
            ToUnicodeEx(0x20, 0x39, [0u8; 256].as_ptr(), scrap.as_mut_ptr(), scrap.len() as i32, 4, layout);
            accent
        } else {
            String::from_utf16_lossy(&out[..(count as usize).min(out.len())])
        };
        (!text.trim().is_empty() && !text.chars().any(|c| c.is_control())).then_some(text)
    }
}

/// Where the registry keeps a layout's name.
#[derive(PartialEq, Eq, Debug)]
enum LayoutKey {
    /// Under the key of this name.
    Named(String),
    /// Under whichever key has this "Layout Id".
    Variant(String),
}

/// A layout handle holds the language in its low half and the layout in its high half: a
/// language number for the standard layout of a language, 0xFnnn for a variant.
fn layout_key(layout: usize) -> LayoutKey {
    let device = (layout >> 16) & 0xFFFF;
    match device & 0xF000 {
        0xF000 => LayoutKey::Variant(format!("{:04X}", device & 0x0FFF)),
        0xE000 => LayoutKey::Named(format!("{:08X}", layout & 0xFFFF_FFFF)),
        _ => LayoutKey::Named(format!("{device:08X}")),
    }
}

const LAYOUTS: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts";
/// HKEY_LOCAL_MACHINE.
const LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
/// RRF_RT_REG_SZ: only text is accepted.
const ONLY_TEXT: u32 = 0x2;
const KEY_READ: u32 = 0x0002_0019;

unsafe fn registry_text(key: Handle, subkey: &str, value: &str) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let status = RegGetValueW(key, wide(subkey).as_ptr(), wide(value).as_ptr(), ONLY_TEXT, null_mut(), buffer.as_mut_ptr() as *mut c_void, &mut size);
    (status == 0).then(|| from_wide(&buffer)).filter(|s| !s.is_empty())
}

unsafe fn variant_text(id: &str) -> Option<String> {
    let mut key: Handle = null_mut();
    if RegOpenKeyExW(LOCAL_MACHINE as Handle, wide(LAYOUTS).as_ptr(), 0, KEY_READ, &mut key) != 0 {
        return None;
    }
    let mut found = None;
    for index in 0..2000 {
        let mut name = [0u16; 64];
        let mut len = name.len() as u32;
        if RegEnumKeyExW(key, index, name.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
            break;
        }
        let name = from_wide(&name);
        if registry_text(key, &name, "Layout Id").is_some_and(|v| v.eq_ignore_ascii_case(id)) {
            found = registry_text(key, &name, "Layout Text");
            break;
        }
    }
    RegCloseKey(key);
    found
}

/// The name of the system's current keyboard layout, such as "Turkish Q": the layout's
/// name from the registry, or else the name of its language.
pub fn layout_name() -> String {
    unsafe { name_of(front_layout() as usize) }
}

/// The keyboard layouts the person has added to Windows, as (id, name). Windows lists
/// only those; loading others would add them to the person's list, which Wikkey does not do.
pub fn layouts() -> Vec<(String, String)> {
    unsafe {
        let n = GetKeyboardLayoutList(0, null_mut());
        if n <= 0 {
            return Vec::new();
        }
        let mut list: Vec<Handle> = vec![null_mut(); n as usize];
        let got = GetKeyboardLayoutList(n, list.as_mut_ptr());
        let mut found: Vec<(String, String)> = list.iter().take(got.max(0) as usize).map(|h| (format!("{:x}", *h as usize), name_of(*h as usize))).filter(|(_, name)| !name.is_empty()).collect();
        found.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        found
    }
}

/// What each of `keys` types in the layout with this id (a layout handle in hex): as it is
/// and with Shift, or with AltGr held (and Shift) when `option` is set. Dead keys come back
/// as accents, each with what every key types after it, Space included.
pub fn layout_fill(id: &str, keys: &[Key], option: bool) -> crate::LayoutFill {
    use crate::{Accent, LayoutFill, Typed};
    let mut out = LayoutFill::default();
    let Ok(raw) = usize::from_str_radix(id, 16) else { return out };
    let layout = raw as Handle;
    // Windows keeps a dead key in the keyboard state of this thread; it is used up by the
    // key after it, and a space clears what is left. Flag 0 lets the state change here.
    unsafe fn press(layout: Handle, key: Key, shift: bool, alt: bool) -> (i32, String) {
        let Some(scan) = key.info().map(|i| i.win).filter(|s| *s != 0) else { return (0, String::new()) };
        // 3 = scan code to virtual key, telling left keys from right ones.
        let vk = MapVirtualKeyExW(scan as u32, 3, layout);
        if vk == 0 {
            return (0, String::new());
        }
        let mut state = [0u8; 256];
        if shift {
            state[0x10] = 0x80;
        }
        if alt {
            // AltGr is Control and Alt together.
            state[0x11] = 0x80;
            state[0x12] = 0x80;
        }
        let mut buf = [0u16; 8];
        let count = ToUnicodeEx(vk, (scan & 0xFF) as u32, state.as_ptr(), buf.as_mut_ptr(), buf.len() as i32, 0, layout);
        let text = if count < 0 { String::from_utf16_lossy(&buf[..1]) } else { String::from_utf16_lossy(&buf[..(count as usize).min(buf.len())]) };
        (count, text)
    }
    unsafe fn clear(layout: Handle) {
        for _ in 0..2 {
            let mut scrap = [0u16; 8];
            ToUnicodeEx(0x20, 0x39, [0u8; 256].as_ptr(), scrap.as_mut_ptr(), scrap.len() as i32, 0, layout);
        }
    }
    let usable = |t: &str| !t.trim().is_empty() && !t.chars().any(|c| c.is_control());
    let mut states: Vec<u32> = Vec::new();
    // Dead keys are told apart by the accent they show; the number stands in for macOS's state.
    let mut marks: Vec<String> = Vec::new();
    unsafe {
        clear(layout);
        for key in keys {
            let mut level = |shift: bool| -> Option<Typed> {
                let (count, text) = press(layout, *key, shift, option);
                if count < 0 {
                    clear(layout);
                    let n = marks.iter().position(|m| *m == text).unwrap_or_else(|| {
                        marks.push(text.clone());
                        marks.len() - 1
                    }) as u32;
                    let read = || {
                        let mut after = Vec::new();
                        for next in keys.iter().copied().chain(std::iter::once(Key::SPACE)) {
                            let typed_after = |s: bool| {
                                press(layout, *key, shift, option);
                                let (count, text) = press(layout, next, s, false);
                                clear(layout);
                                (count > 0 && usable(&text)).then_some(text)
                            };
                            let Some(plain) = typed_after(false) else { continue };
                            let shifted = typed_after(true).filter(|t| *t != plain);
                            after.push((next, plain, shifted));
                        }
                        Accent { mark: text.clone(), keys: after }
                    };
                    Some(Typed::Accent(out.accent(&mut states, n + 1, read)))
                } else {
                    (count > 0 && usable(&text)).then(|| Typed::Text(text))
                }
            };
            let plain = level(false);
            let shifted = level(true);
            match (plain, shifted) {
                (Some(p), s) => {
                    let s = s.filter(|s| *s != p);
                    out.keys.push((*key, p, s));
                }
                (None, Some(s)) => out.keys.push((*key, s, None)),
                (None, None) => {}
            }
        }
    }
    out
}

unsafe fn name_of(layout: usize) -> String {
    {
        let named = match layout_key(layout) {
            LayoutKey::Named(name) => registry_text(LOCAL_MACHINE as Handle, &format!("{LAYOUTS}\\{name}"), "Layout Text"),
            LayoutKey::Variant(id) => variant_text(&id),
        };
        named.unwrap_or_else(|| {
            let mut buffer = [0u16; 128];
            // 0x1001 = the English name of the language.
            let count = GetLocaleInfoW((layout & 0xFFFF) as u32, 0x1001, buffer.as_mut_ptr(), buffer.len() as i32);
            if count > 0 {
                from_wide(&buffer)
            } else {
                String::new()
            }
        })
    }
}

/// The shape of the keyboard in use. Windows knows a Japanese keyboard (type 7) and
/// cannot tell ANSI from ISO.
pub fn hardware_form() -> Option<&'static str> {
    (unsafe { GetKeyboardType(0) } == 7).then_some("jis")
}

/// Read-only checks of the system calls this module relies on, for the self-test.
#[doc(hidden)]
pub fn probe() -> Vec<(&'static str, bool)> {
    vec![
        ("reads the layout name", !layout_name().is_empty()),
        ("reads a legend from the layout", legend(Key::A, false, false).is_some()),
        ("reads the keyboard type", unsafe { GetKeyboardType(0) } != 0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> Key {
        Key::from_name(name).expect("key")
    }

    #[test]
    fn scan_codes_become_keys() {
        assert_eq!(translate(0x41, 0x1E, false), Seen::Key(Key::A));
        assert_eq!(translate(0x25, 0x4B, true), Seen::Key(key("left")));
        assert_eq!(translate(0x64, 0x4B, false), Seen::Key(key("kp_4")));
        assert_eq!(translate(0xAF, 0x30, true), Seen::Key(key("volume_up")));
        assert_eq!(translate(0xA5, 0x38, true), Seen::Key(Key::RIGHT_ALT));
        assert_eq!(translate(0xA1, 0x36, true), Seen::Key(Key::RIGHT_SHIFT));
        assert_eq!(translate(0xA1, 0x36, false), Seen::Key(Key::RIGHT_SHIFT));
    }

    #[test]
    fn odd_scan_codes_are_sorted_out() {
        assert_eq!(translate(0x13, 0x45, false), Seen::Key(key("pause")));
        assert_eq!(translate(0x90, 0x45, true), Seen::Key(key("num_lock")));
        assert_eq!(translate(0x03, 0x46, true), Seen::Key(key("pause")));
        assert_eq!(translate(0x91, 0x46, false), Seen::Key(key("scroll_lock")));
        assert_eq!(translate(0x2C, 0x37, true), Seen::Key(key("print_screen")));
        assert_eq!(translate(0x2C, 0x54, false), Seen::Key(key("print_screen")));
        assert_eq!(translate(0xA2, 0x21D, false), Seen::AltGrControl);
        assert_eq!(translate(0xA0, 0x22A, false), Seen::Nothing);
        assert_eq!(translate(0xFF, 0x2A, true), Seen::Nothing);
        assert_eq!(translate(0xE7, 0, false), Seen::Nothing);
        assert_eq!(translate(0xFF, 0x7F, false), Seen::Nothing);
    }

    #[test]
    fn keys_are_sent_by_place() {
        assert_eq!(route(Key::A), Some(Route::Scan { code: 0x1E, extended: false }));
        assert_eq!(route(key("right")), Some(Route::Scan { code: 0x4D, extended: true }));
        assert_eq!(route(Key::CAPS_LOCK), Some(Route::Scan { code: 0x3A, extended: false }));
        assert_eq!(route(key("non_us_hash")), Some(Route::Scan { code: 0x2B, extended: false }));
        assert_eq!(route(key("pause")), Some(Route::Virtual { vk: 0x13, scan: 0x45, extended: false }));
        assert_eq!(route(key("num_lock")), Some(Route::Virtual { vk: 0x90, scan: 0x45, extended: true }));
        assert_eq!(route(key("mouse_back")), Some(Route::Button { down: 0x80, up: 0x100, data: 1 }));
        assert_eq!(route(Key::FN), None);
        assert_eq!(route(Key::POINTER_UP), None);
    }

    #[test]
    fn a_tap_of_win_is_left_alone() {
        let mut m = MenuKeys::default();
        assert!(!m.sent(Key::LEFT_COMMAND, true, Cause::Down));
        assert!(!m.sent(Key::LEFT_COMMAND, false, Cause::Up));
        // A tap sent whole when another key comes up (tap-and-hold) is a tap too.
        assert!(!m.sent(Key::LEFT_ALT, true, Cause::Up));
        assert!(!m.sent(Key::LEFT_ALT, false, Cause::Up));
    }

    #[test]
    fn a_key_sent_with_it_needs_no_mask() {
        let mut m = MenuKeys::default();
        m.sent(Key::LEFT_ALT, true, Cause::Down);
        m.sent(Key::A, true, Cause::Down);
        m.sent(Key::A, false, Cause::Up);
        assert!(!m.sent(Key::LEFT_ALT, false, Cause::Up));
    }

    #[test]
    fn a_remapped_shortcut_is_masked_both_times() {
        // Win+H gives Left: the engine lets go of Win, sends Left, and presses Win again.
        let mut m = MenuKeys::default();
        m.fresh(Key::LEFT_COMMAND);
        m.sent(Key::LEFT_COMMAND, true, Cause::Down);
        m.kept();
        assert!(m.sent(Key::LEFT_COMMAND, false, Cause::Down));
        m.sent(key("left"), true, Cause::Down);
        m.sent(key("left"), false, Cause::Up);
        m.sent(Key::LEFT_COMMAND, true, Cause::Up);
        // The person lets go of Win: for the system it went down and up alone.
        assert!(m.sent(Key::LEFT_COMMAND, false, Cause::Up));
        // The next tap of Win is a tap again.
        m.idle();
        m.fresh(Key::LEFT_COMMAND);
        m.sent(Key::LEFT_COMMAND, true, Cause::Down);
        assert!(!m.sent(Key::LEFT_COMMAND, false, Cause::Up));
    }

    #[test]
    fn a_swallowed_key_or_a_timer_masks_the_release() {
        let mut m = MenuKeys::default();
        m.sent(Key::LEFT_ALT, true, Cause::Down);
        m.kept();
        assert!(m.sent(Key::LEFT_ALT, false, Cause::Up));
        m.idle();
        m.sent(Key::RIGHT_COMMAND, true, Cause::Down);
        assert!(m.sent(Key::RIGHT_COMMAND, false, Cause::Other));
        // A release the system never saw the press of needs nothing.
        assert!(!m.sent(Key::LEFT_ALT, false, Cause::Other));
    }

    #[test]
    fn layout_handles_name_their_registry_key() {
        assert_eq!(layout_key(0x041F_041F), LayoutKey::Named("0000041F".into()));
        assert_eq!(layout_key(0x0409_041F), LayoutKey::Named("00000409".into()));
        assert_eq!(layout_key(0xF014_041F), LayoutKey::Variant("0014".into()));
        assert_eq!(layout_key(0xE001_0404), LayoutKey::Named("E0010404".into()));
    }

    #[test]
    fn text_is_sent_as_characters_and_enter() {
        assert_eq!(text_inputs("a").len(), 2);
        assert_eq!(text_inputs("a\r\nb").len(), 6);
        // One character outside the first plane is two units, each down and up.
        assert_eq!(text_inputs("\u{1F600}").len(), 4);
        assert_eq!(std::mem::size_of::<Input>(), if cfg!(target_pointer_width = "64") { 40 } else { 28 });
    }
}
