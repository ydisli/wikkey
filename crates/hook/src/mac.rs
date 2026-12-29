//! macOS: a session event tap on its own thread.
//!
//! Key events are read at the head of the session's event stream. An event whose key does
//! not change is let through as it is; a one-for-one remap rewrites the event in place;
//! anything else drops the event and posts new ones, marked so the tap lets them pass.
//!
//! The tap needs the Accessibility permission. Without it nothing here runs.

use crate::{Core, Emit, Snapshot, Verdict};
use std::ffi::{c_char, c_void, CStr};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wikkey_core::{Command, Key, KeyEvent, Mods, Profile};

type Ref = *const c_void;

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
struct TimerContext {
    version: isize,
    info: *mut c_void,
    retain: Ref,
    release: Ref,
    describe: Ref,
}

type TapCallback = extern "C" fn(proxy: Ref, kind: u32, event: Ref, info: *mut c_void) -> Ref;
type TimerCallback = extern "C" fn(timer: Ref, info: *mut c_void);

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: Ref;
    static kCFBooleanTrue: Ref;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
    fn CFRelease(obj: Ref);
    fn CFRunLoopGetCurrent() -> Ref;
    fn CFRunLoopRun();
    fn CFRunLoopStop(rl: Ref);
    fn CFRunLoopAddSource(rl: Ref, source: Ref, mode: Ref);
    fn CFRunLoopAddTimer(rl: Ref, timer: Ref, mode: Ref);
    fn CFRunLoopTimerCreate(alloc: Ref, fire: f64, interval: f64, flags: u64, order: isize, callout: TimerCallback, context: *mut TimerContext) -> Ref;
    fn CFRunLoopTimerSetNextFireDate(timer: Ref, fire: f64);
    fn CFAbsoluteTimeGetCurrent() -> f64;
    fn CFMachPortCreateRunLoopSource(alloc: Ref, port: Ref, order: isize) -> Ref;
    fn CFMachPortInvalidate(port: Ref);
    fn CFDataGetBytePtr(data: Ref) -> *const u8;
    fn CFDictionaryCreate(alloc: Ref, keys: *const Ref, values: *const Ref, count: isize, key_callbacks: *const c_void, value_callbacks: *const c_void) -> Ref;
    fn CFStringGetCString(string: Ref, buffer: *mut c_char, size: isize, encoding: u32) -> bool;
    fn CFStringCreateWithBytes(alloc: Ref, bytes: *const u8, len: isize, encoding: u32, external: bool) -> Ref;
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: TapCallback, info: *mut c_void) -> Ref;
    fn CGEventTapEnable(tap: Ref, on: bool);
    fn CGEventTapIsEnabled(tap: Ref) -> bool;
    fn CGEventGetIntegerValueField(event: Ref, field: u32) -> i64;
    fn CGEventSetIntegerValueField(event: Ref, field: u32, value: i64);
    fn CGEventGetFlags(event: Ref) -> u64;
    fn CGEventSetFlags(event: Ref, flags: u64);
    fn CGEventSetType(event: Ref, kind: u32);
    fn CGEventCreate(source: Ref) -> Ref;
    fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
    fn CGEventCreateMouseEvent(source: Ref, kind: u32, position: CGPoint, button: u32) -> Ref;
    fn CGEventCreateScrollWheelEvent2(source: Ref, units: u32, wheels: u32, wheel1: i32, wheel2: i32, wheel3: i32) -> Ref;
    fn CGEventGetLocation(event: Ref) -> CGPoint;
    fn CGEventKeyboardSetUnicodeString(event: Ref, length: usize, text: *const u16);
    fn CGEventPost(tap: u32, event: Ref);
    fn CGEventSourceCreate(state: i32) -> Ref;
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    static kAXTrustedCheckOptionPrompt: Ref;
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
}

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: Ref;
    static kTISPropertyLocalizedName: Ref;
    static kTISPropertyInputSourceID: Ref;
    static kTISPropertyInputSourceType: Ref;
    static kTISTypeKeyboardLayout: Ref;
    fn TISCreateInputSourceList(properties: Ref, include_all_installed: bool) -> Ref;
    fn IsSecureEventInputEnabled() -> bool;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Ref;
    fn TISGetInputSourceProperty(source: Ref, key: Ref) -> Ref;
    fn LMGetKbdType() -> u8;
    fn KBGetLayoutType(kind: i16) -> u32;
    fn UCKeyTranslate(
        layout: *const u8,
        key: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        max: usize,
        length: *mut usize,
        out: *mut u16,
    ) -> i32;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    static mach_task_self_: u32;
    fn IOServiceMatching(name: *const c_char) -> Ref;
    fn IOServiceGetMatchingService(port: u32, matching: Ref) -> u32;
    fn IOServiceOpen(service: u32, task: u32, kind: u32, connect: *mut u32) -> i32;
    fn IOServiceClose(connect: u32) -> i32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IOHIDGetModifierLockState(connect: u32, selector: i32, state: *mut bool) -> i32;
    fn IOHIDSetModifierLockState(connect: u32, selector: i32, state: bool) -> i32;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> Ref;
    fn objc_msgSend();
    fn objc_autoreleasePoolPush() -> *mut c_void;
    fn objc_autoreleasePoolPop(pool: *mut c_void);
}

/// Marks the events this process posts, so the tap lets them through untouched.
const MARK: i64 = 0x57_494B_4B45;
const FIELD_AUTOREPEAT: u32 = 8;
const FIELD_KEYCODE: u32 = 9;
const FIELD_USER_DATA: u32 = 42;
/// The subtype and first data word of a "system defined" event, as `NSEvent` names them.
const FIELD_SYSTEM_SUBTYPE: u32 = 99;
const FIELD_SYSTEM_DATA1: u32 = 149;
const FIELD_BUTTON: u32 = 3;
const FIELD_CLICKS: u32 = 1;
const FIELD_DELTA_X: u32 = 4;
const FIELD_DELTA_Y: u32 = 5;

const KEY_DOWN: u32 = 10;
const KEY_UP: u32 = 11;
const FLAGS_CHANGED: u32 = 12;
const SYSTEM_DEFINED: u32 = 14;
const OTHER_DOWN: u32 = 25;
const OTHER_UP: u32 = 26;
const SESSION: u32 = 1;

const F_CAPS: u64 = 1 << 16;
const F_SHIFT: u64 = 1 << 17;
const F_CONTROL: u64 = 1 << 18;
const F_ALT: u64 = 1 << 19;
const F_COMMAND: u64 = 1 << 20;
const F_NUMPAD: u64 = 1 << 21;
const F_FN: u64 = 1 << 23;

/// The key Caps Lock is turned into below the event system while it is captured. No Apple
/// keyboard has an F20, and the engine sees it as Caps Lock again.
const CAPS_STAND_IN: Key = Key::F20;
const HID_CAPS: u64 = 0x7_0000_0039;
const HID_STAND_IN: u64 = 0x7_0000_006F;

/// (key bit in `Mods`, general flag, device flag)
const MOD_FLAGS: [(u16, u64, u64); 8] = [
    (0x01, F_CONTROL, 0x0001),
    (0x02, F_SHIFT, 0x0002),
    (0x04, F_ALT, 0x0020),
    (0x08, F_COMMAND, 0x0008),
    (0x10, F_CONTROL, 0x2000),
    (0x20, F_SHIFT, 0x0004),
    (0x40, F_ALT, 0x0040),
    (0x80, F_COMMAND, 0x0010),
];

fn mac_code(key: Key) -> Option<u16> {
    let code = key.info()?.mac;
    (0..1000).contains(&code).then_some(code as u16)
}

/// Flags an event for `key` carries when `mods` are held. `base` supplies everything that
/// is not a modifier (the Caps Lock state among them).
fn flags_for(mods: u16, key: Option<Key>, base: u64) -> u64 {
    let mut f = base & !(F_SHIFT | F_CONTROL | F_ALT | F_COMMAND | F_NUMPAD | F_FN | 0xFFFF);
    f |= 0x100;
    for (bit, general, device) in MOD_FLAGS {
        if mods & bit != 0 {
            f |= general | device;
        }
    }
    if mods & Mods::FN != 0 {
        f |= F_FN;
    }
    if let Some(k) = key {
        match k.0 {
            0x4F..=0x52 => f |= F_FN | F_NUMPAD,
            0x3A..=0x45 | 0x68..=0x73 | 0x49..=0x4E => f |= F_FN,
            0x53..=0x63 | 0x67 => f |= F_NUMPAD,
            _ => {}
        }
    }
    f
}

struct Shared {
    core: Mutex<Core>,
    waker: Arc<dyn Fn() + Send + Sync>,
    start: Instant,
    watch: AtomicBool,
    running: AtomicBool,
    /// Emits handed to the injector thread and not yet posted.
    pending: AtomicUsize,
    injector: Mutex<Option<Sender<Vec<Emit>>>>,
    /// Modifiers held for the system differ from those physically held: fix mouse events too.
    fix_flags: AtomicBool,
    out_mods: AtomicU32,
    caps_routed: AtomicBool,
    caps_tap_only: AtomicBool,
    media: AtomicBool,
    mouse_inputs: AtomicBool,
    buttons: AtomicU32,
    wheel_carry: [AtomicI32; 2],
    last_pointer: AtomicU32,
    run_loop: AtomicUsize,
    tap: AtomicUsize,
    timer: AtomicUsize,
    pointer_timer: AtomicUsize,
    error: Mutex<String>,
}

impl Shared {
    fn core(&self) -> MutexGuard<'_, Core> {
        self.core.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// After anything that touched the core: timers, flags for mouse events, the interface.
    fn after(&self, core: &mut Core) {
        self.fix_flags.store(core.mods_differ(), SeqCst);
        self.out_mods.store(core.out_mods() as u32, SeqCst);
        let now = self.now();
        unsafe {
            let timer = self.timer.load(SeqCst) as Ref;
            if !timer.is_null() {
                let fire = match core.deadline() {
                    Some(t) => CFAbsoluteTimeGetCurrent() + (t.saturating_sub(now) as f64) / 1000.0,
                    None => CFAbsoluteTimeGetCurrent() + 1.0e9,
                };
                CFRunLoopTimerSetNextFireDate(timer, fire);
            }
            let pointer = self.pointer_timer.load(SeqCst) as Ref;
            if !pointer.is_null() && core.pointer_active() && self.last_pointer.load(SeqCst) == 0 {
                self.last_pointer.store(now.max(1) as u32, SeqCst);
                CFRunLoopTimerSetNextFireDate(pointer, CFAbsoluteTimeGetCurrent());
            }
        }
        let has_commands = core.has_commands();
        if has_commands || (core.changed && self.watch.load(SeqCst)) {
            core.changed = false;
            (self.waker)();
        }
    }

    /// Sends emits to the system, in order. Anything with a pause in it, or arriving while
    /// earlier emits still wait, goes through the injector thread.
    fn post(&self, emits: Vec<Emit>) {
        if emits.is_empty() {
            return;
        }
        let slow = emits.iter().any(|e| matches!(e, Emit::Wait(_)));
        if slow || self.pending.load(SeqCst) > 0 {
            let guard = self.injector.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(tx) = guard.as_ref() {
                self.pending.fetch_add(emits.len(), SeqCst);
                if tx.send(emits).is_ok() {
                    return;
                }
            }
            return;
        }
        for e in &emits {
            unsafe { self.post_one(e) };
        }
    }

    unsafe fn post_one(&self, emit: &Emit) {
        match emit {
            Emit::Wait(ms) => std::thread::sleep(Duration::from_millis(*ms as u64)),
            Emit::Text(text) => {
                let units: Vec<u16> = text.encode_utf16().collect();
                let mut i = 0;
                while i < units.len() {
                    let mut end = (i + 18).min(units.len());
                    // Never cut between the two halves of one character.
                    if end < units.len() && (0xD800..0xDC00).contains(&units[end - 1]) {
                        end -= 1;
                    }
                    for down in [true, false] {
                        let e = CGEventCreateKeyboardEvent(source(), 0, down);
                        CGEventKeyboardSetUnicodeString(e, end - i, units[i..].as_ptr());
                        CGEventSetFlags(e, 0x100);
                        send(e);
                    }
                    i = end;
                }
            }
            Emit::Key { key, down, mods } => {
                let (key, down, mods) = (*key, *down, *mods);
                let caps = CGEventSourceFlagsState(0) & F_CAPS;
                if key == Key::CAPS_LOCK {
                    if down {
                        toggle_caps_lock();
                    }
                } else if (0x120..=0x124).contains(&key.0) {
                    let button = (key.0 - 0x120) as u32;
                    let kind = match (button, down) {
                        (0, true) => 1,
                        (0, false) => 2,
                        (1, true) => 3,
                        (1, false) => 4,
                        (_, true) => OTHER_DOWN,
                        (_, false) => OTHER_UP,
                    };
                    if down {
                        self.buttons.fetch_or(1 << button, SeqCst);
                    } else {
                        self.buttons.fetch_and(!(1 << button), SeqCst);
                    }
                    let e = CGEventCreateMouseEvent(source(), kind, pointer_position(), button);
                    CGEventSetIntegerValueField(e, FIELD_CLICKS, 1);
                    CGEventSetFlags(e, flags_for(mods, None, caps));
                    send(e);
                } else if let Some(info) = key.info().filter(|i| i.mac >= 1000) {
                    post_media((info.mac - 1000) as i64, down);
                } else if let Some(code) = mac_code(key) {
                    let e = CGEventCreateKeyboardEvent(source(), code, down);
                    if key.is_modifier() {
                        CGEventSetType(e, FLAGS_CHANGED);
                    }
                    CGEventSetFlags(e, flags_for(mods, Some(key), caps));
                    send(e);
                }
            }
        }
    }
}

thread_local! {
    static SOURCE: Ref = unsafe { CGEventSourceCreate(1) };
}
fn source() -> Ref {
    SOURCE.with(|s| *s)
}

unsafe fn send(event: Ref) {
    if event.is_null() {
        return;
    }
    CGEventSetIntegerValueField(event, FIELD_USER_DATA, MARK);
    CGEventPost(SESSION, event);
    CFRelease(event);
}

unsafe fn pointer_position() -> CGPoint {
    let e = CGEventCreate(null());
    if e.is_null() {
        return CGPoint::default();
    }
    let p = CGEventGetLocation(e);
    CFRelease(e);
    p
}

type Imp = unsafe extern "C" fn();
unsafe fn sel(name: &CStr) -> Ref {
    sel_registerName(name.as_ptr())
}

/// A media key (volume, brightness, play) is a "system defined" event with the key and its
/// state packed into one number.
unsafe fn post_media(code: i64, down: bool) {
    let pool = objc_autoreleasePoolPush();
    let state: i64 = if down { 0x0A } else { 0x0B };
    let data1: isize = ((code << 16) | (state << 8)) as isize;
    let make: unsafe extern "C" fn(*mut c_void, Ref, usize, CGPoint, usize, f64, isize, *mut c_void, i16, isize, isize) -> *mut c_void =
        std::mem::transmute(objc_msgSend as Imp);
    let event = make(
        objc_getClass(c"NSEvent".as_ptr()),
        sel(c"otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:"),
        14,
        CGPoint::default(),
        (state << 8) as usize,
        0.0,
        0,
        null_mut(),
        8,
        data1,
        -1,
    );
    if !event.is_null() {
        let get: unsafe extern "C" fn(*mut c_void, Ref) -> Ref = std::mem::transmute(objc_msgSend as Imp);
        let cg = get(event, sel(c"CGEvent"));
        if !cg.is_null() {
            CGEventSetIntegerValueField(cg, FIELD_USER_DATA, MARK);
            CGEventPost(SESSION, cg);
        }
    }
    objc_autoreleasePoolPop(pool);
}

/// Reads a media key out of a "system defined" event: (key code, down, repeat).
///
/// Reads the event's own fields. Going through `NSEvent` would hand the event to the text
/// input system, which stops the program when Caps Lock comes by (it sends one of these
/// too, as key 4) with a Wikkey window in front: that is allowed on the main thread only,
/// and the event tap has a thread of its own.
unsafe fn read_media(event: Ref) -> Option<(u16, bool, bool)> {
    if CGEventGetIntegerValueField(event, FIELD_SYSTEM_SUBTYPE) != 8 {
        return None;
    }
    let d = CGEventGetIntegerValueField(event, FIELD_SYSTEM_DATA1);
    let state = (d >> 8) & 0xFF;
    (state == 0x0A || state == 0x0B).then_some((((d >> 16) & 0xFFFF) as u16, state == 0x0A, d & 1 != 0))
}

unsafe fn with_hid_system<R>(f: impl FnOnce(u32) -> R) -> Option<R> {
    let service = IOServiceGetMatchingService(0, IOServiceMatching(c"IOHIDSystem".as_ptr()));
    if service == 0 {
        return None;
    }
    let mut connect = 0u32;
    let opened = IOServiceOpen(service, mach_task_self_, 1, &mut connect);
    IOObjectRelease(service);
    if opened != 0 {
        return None;
    }
    let result = f(connect);
    IOServiceClose(connect);
    Some(result)
}

/// Whether the Caps Lock light is on.
pub(crate) fn caps_lock_state() -> Option<bool> {
    unsafe {
        with_hid_system(|c| {
            let mut on = false;
            (IOHIDGetModifierLockState(c, 1, &mut on) == 0).then_some(on)
        })
        .flatten()
    }
}
pub(crate) fn set_caps_lock(on: bool) -> bool {
    unsafe { with_hid_system(|c| IOHIDSetModifierLockState(c, 1, on) == 0).unwrap_or(false) }
}
fn toggle_caps_lock() {
    if let Some(on) = caps_lock_state() {
        set_caps_lock(!on);
    }
}

// ---- the tap -------------------------------------------------------------------------------

#[derive(Copy, Clone, PartialEq)]
enum Kind {
    Key,
    Flags,
    Media,
    Mouse,
}

fn can_rewrite(kind: Kind, to: Key) -> bool {
    match kind {
        Kind::Key => !to.is_modifier() && to != Key::CAPS_LOCK && mac_code(to).is_some(),
        Kind::Flags => to.is_modifier() && mac_code(to).is_some(),
        Kind::Media | Kind::Mouse => false,
    }
}

unsafe fn handle(sh: &Shared, event: Ref, ev: KeyEvent, kind: Kind) -> Ref {
    let mut emits = Vec::new();
    let (verdict, mods, differ, paused) = {
        let mut core = sh.core();
        let now = sh.now();
        let verdict = core.event(ev, now, &|_, to| can_rewrite(kind, to), &mut emits);
        let state = (verdict, core.out_mods(), core.mods_differ(), core.paused());
        sh.after(&mut core);
        state
    };
    let in_place = matches!(kind, Kind::Key | Kind::Flags);
    match verdict {
        Verdict::Pass if paused || !in_place => event,
        Verdict::Pass | Verdict::Rewrite(_) => {
            let key = if let Verdict::Rewrite(k) = verdict { k } else { ev.key };
            if sh.pending.load(SeqCst) > 0 {
                // Earlier output is still on its way: keep the order.
                sh.post(vec![Emit::Key { key, down: ev.down, mods }]);
                return null();
            }
            if let Verdict::Rewrite(k) = verdict {
                if let Some(code) = mac_code(k) {
                    CGEventSetIntegerValueField(event, FIELD_KEYCODE, code as i64);
                }
                CGEventSetFlags(event, flags_for(mods, Some(k), CGEventGetFlags(event)));
            } else if differ || ev.key.is_modifier() && mods != 0 {
                let stand_in = sh.caps_routed.load(SeqCst) && ev.key == Key::CAPS_LOCK;
                if !stand_in {
                    CGEventSetFlags(event, flags_for(mods, Some(key), CGEventGetFlags(event)));
                }
            }
            event
        }
        Verdict::Swallow => {
            sh.post(emits);
            null()
        }
    }
}

extern "C" fn tap_callback(_proxy: Ref, kind: u32, event: Ref, info: *mut c_void) -> Ref {
    unsafe {
        let sh = &*(info as *const Shared);
        if kind == 0xFFFF_FFFE || kind == 0xFFFF_FFFF {
            // The system switched the tap off (it was slow, or the user typed in a secure
            // field). Switch it back on.
            let tap = sh.tap.load(SeqCst) as Ref;
            if !tap.is_null() {
                CGEventTapEnable(tap, true);
            }
            return event;
        }
        if CGEventGetIntegerValueField(event, FIELD_USER_DATA) == MARK {
            return event;
        }
        match kind {
            KEY_DOWN | KEY_UP => {
                let code = CGEventGetIntegerValueField(event, FIELD_KEYCODE) as u16;
                let Some(mut key) = Key::from_mac(code) else { return event };
                let down = kind == KEY_DOWN;
                let repeat = down && CGEventGetIntegerValueField(event, FIELD_AUTOREPEAT) != 0;
                if key == CAPS_STAND_IN && sh.caps_routed.load(SeqCst) {
                    if repeat {
                        // Caps Lock never repeats; the engine does its own repeating.
                        return null();
                    }
                    key = Key::CAPS_LOCK;
                }
                handle(sh, event, KeyEvent { key, down, repeat }, Kind::Key)
            }
            FLAGS_CHANGED => {
                let code = CGEventGetIntegerValueField(event, FIELD_KEYCODE) as u16;
                let Some(key) = Key::from_mac(code) else { return event };
                let flags = CGEventGetFlags(event);
                if key == Key::CAPS_LOCK {
                    if !sh.caps_tap_only.load(SeqCst) || sh.core().paused() {
                        return event;
                    }
                    // Not captured below the event system: every press arrives as one event
                    // and has already switched the light. Undo that and treat it as a tap.
                    set_caps_lock(false);
                    let mut emits = Vec::new();
                    {
                        let mut core = sh.core();
                        let now = sh.now();
                        core.press(KeyEvent::down(key), now, &mut emits);
                        core.press(KeyEvent::up(key), now, &mut emits);
                        sh.after(&mut core);
                    }
                    sh.post(emits);
                    return null();
                }
                let down = if key == Key::FN {
                    flags & F_FN != 0
                } else {
                    match MOD_FLAGS.iter().find(|m| m.0 == key.mod_bit()) {
                        Some(m) if flags & 0xFFFF & !0x100 != 0 || flags & m.1 == 0 => flags & m.2 != 0,
                        // No device flags on this event: go by what is held.
                        _ => !sh.core().snapshot().physical.contains(&key),
                    }
                };
                handle(sh, event, KeyEvent { key, down, repeat: false }, Kind::Flags)
            }
            SYSTEM_DEFINED => {
                if !sh.media.load(SeqCst) {
                    return event;
                }
                let Some((code, down, repeat)) = read_media(event) else { return event };
                let Some(key) = Key::from_mac_media(code) else { return event };
                handle(sh, event, KeyEvent { key, down, repeat }, Kind::Media)
            }
            _ => {
                if (kind == OTHER_DOWN || kind == OTHER_UP) && sh.mouse_inputs.load(SeqCst) {
                    let button = CGEventGetIntegerValueField(event, FIELD_BUTTON);
                    let key = match button {
                        2 => Some(Key(0x122)),
                        3 => Some(Key(0x123)),
                        4 => Some(Key(0x124)),
                        _ => None,
                    };
                    if let Some(key) = key {
                        let used = sh.core().profile().uses_key(key);
                        if used {
                            return handle(sh, event, KeyEvent { key, down: kind == OTHER_DOWN, repeat: false }, Kind::Mouse);
                        }
                    }
                }
                if sh.fix_flags.load(SeqCst) {
                    let mods = sh.out_mods.load(SeqCst) as u16;
                    CGEventSetFlags(event, flags_for(mods, None, CGEventGetFlags(event)));
                }
                event
            }
        }
    }
}

extern "C" fn engine_timer(_timer: Ref, info: *mut c_void) {
    unsafe {
        let sh = &*(info as *const Shared);
        let mut emits = Vec::new();
        {
            let mut core = sh.core();
            let now = sh.now();
            core.tick(now, &mut emits);
            sh.after(&mut core);
        }
        sh.post(emits);
    }
}

extern "C" fn pointer_timer(timer: Ref, info: *mut c_void) {
    unsafe {
        let sh = &*(info as *const Shared);
        let now = sh.now();
        let last = sh.last_pointer.swap(now.max(1) as u32, SeqCst) as u64;
        let dt = now.saturating_sub(last).clamp(1, 50) as u32;
        let (motion, active, mods) = {
            let mut core = sh.core();
            (core.pointer_step(now, dt), core.pointer_active(), core.out_mods())
        };
        if !active {
            sh.last_pointer.store(0, SeqCst);
            CFRunLoopTimerSetNextFireDate(timer, CFAbsoluteTimeGetCurrent() + 1.0e9);
        }
        let caps = CGEventSourceFlagsState(0) & F_CAPS;
        if motion.dx != 0 || motion.dy != 0 {
            let mut p = pointer_position();
            p.x = (p.x + motion.dx as f64).max(0.0);
            p.y = (p.y + motion.dy as f64).max(0.0);
            let buttons = sh.buttons.load(SeqCst);
            let (kind, button) = if buttons & 1 != 0 {
                (6, 0)
            } else if buttons & 2 != 0 {
                (7, 1)
            } else if buttons != 0 {
                (27, 2)
            } else {
                (5, 0)
            };
            let e = CGEventCreateMouseEvent(source(), kind, p, button);
            CGEventSetIntegerValueField(e, FIELD_DELTA_X, motion.dx as i64);
            CGEventSetIntegerValueField(e, FIELD_DELTA_Y, motion.dy as i64);
            CGEventSetFlags(e, flags_for(mods, None, caps));
            send(e);
        }
        if motion.wheel_x != 0 || motion.wheel_y != 0 {
            // 120 units are one line; a line is ten points of scrolling.
            let mut px = [0i32; 2];
            for (i, v) in [motion.wheel_y, -motion.wheel_x].into_iter().enumerate() {
                let total = sh.wheel_carry[i].load(SeqCst) + v;
                px[i] = total / 12;
                sh.wheel_carry[i].store(total - px[i] * 12, SeqCst);
            }
            if px != [0, 0] {
                let e = CGEventCreateScrollWheelEvent2(source(), 0, 2, px[0], px[1], 0);
                CGEventSetFlags(e, flags_for(mods, None, caps));
                send(e);
            }
        }
    }
}

fn tap_thread(sh: Arc<Shared>, ready: Sender<Result<(), String>>) {
    unsafe {
        let info = Arc::as_ptr(&sh) as *mut c_void;
        let kinds = [KEY_DOWN, KEY_UP, FLAGS_CHANGED, SYSTEM_DEFINED, 1, 2, 3, 4, 6, 7, 22, OTHER_DOWN, OTHER_UP, 27];
        let mask = kinds.iter().fold(0u64, |m, k| m | (1 << k));
        let tap = CGEventTapCreate(SESSION, 0, 0, mask, tap_callback, info);
        if tap.is_null() {
            let _ = ready.send(Err("macOS did not allow Wikkey to read the keyboard.".to_string()));
            return;
        }
        let run_loop = CFRunLoopGetCurrent();
        let source = CFMachPortCreateRunLoopSource(null(), tap, 0);
        CFRunLoopAddSource(run_loop, source, kCFRunLoopCommonModes);
        let mut context = TimerContext { version: 0, info, retain: null(), release: null(), describe: null() };
        let far = CFAbsoluteTimeGetCurrent() + 1.0e9;
        let timer = CFRunLoopTimerCreate(null(), far, 1.0e9, 0, 0, engine_timer, &mut context);
        CFRunLoopAddTimer(run_loop, timer, kCFRunLoopCommonModes);
        let pointer = CFRunLoopTimerCreate(null(), far, 1.0 / 60.0, 0, 0, pointer_timer, &mut context);
        CFRunLoopAddTimer(run_loop, pointer, kCFRunLoopCommonModes);
        sh.tap.store(tap as usize, SeqCst);
        sh.timer.store(timer as usize, SeqCst);
        sh.pointer_timer.store(pointer as usize, SeqCst);
        sh.run_loop.store(run_loop as usize, SeqCst);
        CGEventTapEnable(tap, true);
        sh.running.store(true, SeqCst);
        let _ = ready.send(Ok(()));

        CFRunLoopRun();

        sh.running.store(false, SeqCst);
        sh.tap.store(0, SeqCst);
        sh.timer.store(0, SeqCst);
        sh.pointer_timer.store(0, SeqCst);
        sh.run_loop.store(0, SeqCst);
        CGEventTapEnable(tap, false);
        CFMachPortInvalidate(tap);
        CFRelease(source);
        CFRelease(timer);
        CFRelease(pointer);
        CFRelease(tap);
    }
}

// ---- Caps Lock below the event system -------------------------------------------------------

const HIDUTIL: &str = "/usr/bin/hidutil";

/// The key mappings set below the event system, as (source, destination) pairs.
fn read_user_mapping() -> Option<Vec<(u64, u64)>> {
    let out = std::process::Command::new(HIDUTIL).args(["property", "--get", "UserKeyMapping"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(parse_user_mapping(&String::from_utf8_lossy(&out.stdout)))
}

fn parse_user_mapping(text: &str) -> Vec<(u64, u64)> {
    let mut pairs = Vec::new();
    let (mut src, mut dst) = (None, None);
    for line in text.lines() {
        let line = line.trim().trim_end_matches(';');
        if line.starts_with('}') {
            if let (Some(s), Some(d)) = (src, dst) {
                pairs.push((s, d));
            }
            (src, dst) = (None, None);
        } else if let Some((name, value)) = line.split_once('=') {
            let value = value.trim().parse::<u64>().ok();
            if name.contains("MappingSrc") {
                src = value;
            } else if name.contains("MappingDst") {
                dst = value;
            }
        }
    }
    pairs
}

fn user_mapping_json(pairs: &[(u64, u64)]) -> String {
    let items: Vec<String> = pairs
        .iter()
        .map(|(s, d)| format!("{{\"HIDKeyboardModifierMappingSrc\":{s},\"HIDKeyboardModifierMappingDst\":{d}}}"))
        .collect();
    format!("{{\"UserKeyMapping\":[{}]}}", items.join(","))
}

fn write_user_mapping(pairs: &[(u64, u64)]) -> bool {
    std::process::Command::new(HIDUTIL)
        .args(["property", "--set", &user_mapping_json(pairs)])
        .stdout(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Remembers what the mapping was before Wikkey added to it, also across a crash.
struct CapsRoute {
    note: PathBuf,
    before: Option<Vec<(u64, u64)>>,
}

impl CapsRoute {
    fn new(dir: &std::path::Path) -> CapsRoute {
        let route = CapsRoute { note: dir.join("caps-lock-before.txt"), before: None };
        // A note left behind means the last run ended without putting things back.
        if let Ok(text) = std::fs::read_to_string(&route.note) {
            let pairs: Vec<(u64, u64)> = text
                .lines()
                .filter_map(|l| l.split_once(' '))
                .filter_map(|(s, d)| Some((s.parse().ok()?, d.parse().ok()?)))
                .collect();
            if write_user_mapping(&pairs) {
                let _ = std::fs::remove_file(&route.note);
            }
        }
        route
    }

    fn on(&mut self) -> bool {
        if self.before.is_some() {
            return true;
        }
        let Some(before) = read_user_mapping() else { return false };
        let mut pairs: Vec<(u64, u64)> = before.iter().copied().filter(|p| p.0 != HID_CAPS).collect();
        pairs.push((HID_CAPS, HID_STAND_IN));
        let note: String = before.iter().map(|(s, d)| format!("{s} {d}\n")).collect();
        if let Some(dir) = self.note.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::write(&self.note, note).is_err() {
            return false;
        }
        if !write_user_mapping(&pairs) {
            let _ = std::fs::remove_file(&self.note);
            return false;
        }
        // The light would stay on with no key left to switch it off.
        if caps_lock_state() == Some(true) {
            set_caps_lock(false);
        }
        self.before = Some(before);
        true
    }

    fn off(&mut self) {
        if let Some(before) = self.before.take() {
            if write_user_mapping(&before) {
                let _ = std::fs::remove_file(&self.note);
            } else {
                self.before = Some(before);
            }
        }
    }
}

// ---- the public face -----------------------------------------------------------------------

pub struct Hook {
    shared: Arc<Shared>,
    caps: Mutex<CapsRoute>,
}

impl Hook {
    /// `waker` is called from other threads when the interface should look at the hook
    /// again. `state_dir` is where a note is kept while Caps Lock is captured.
    pub fn new(waker: Arc<dyn Fn() + Send + Sync>, state_dir: &std::path::Path) -> Hook {
        let shared = Arc::new(Shared {
            core: Mutex::new(Core::new(Profile::new("Empty"))),
            waker,
            start: Instant::now(),
            watch: AtomicBool::new(false),
            running: AtomicBool::new(false),
            pending: AtomicUsize::new(0),
            injector: Mutex::new(None),
            fix_flags: AtomicBool::new(false),
            out_mods: AtomicU32::new(0),
            caps_routed: AtomicBool::new(false),
            caps_tap_only: AtomicBool::new(false),
            media: AtomicBool::new(false),
            mouse_inputs: AtomicBool::new(false),
            buttons: AtomicU32::new(0),
            wheel_carry: [AtomicI32::new(0), AtomicI32::new(0)],
            last_pointer: AtomicU32::new(0),
            run_loop: AtomicUsize::new(0),
            tap: AtomicUsize::new(0),
            timer: AtomicUsize::new(0),
            pointer_timer: AtomicUsize::new(0),
            error: Mutex::new(String::new()),
        });
        Hook { shared, caps: Mutex::new(CapsRoute::new(state_dir)) }
    }

    /// Whether macOS lets this app read and send key events (Accessibility).
    pub fn permission() -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    /// Has macOS show its own request for the permission. The person answers it.
    pub fn ask_permission() {
        unsafe {
            let keys = [kAXTrustedCheckOptionPrompt];
            let values = [kCFBooleanTrue];
            let options = CFDictionaryCreate(
                null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &kCFTypeDictionaryKeyCallBacks as *const c_void,
                &kCFTypeDictionaryValueCallBacks as *const c_void,
            );
            AXIsProcessTrustedWithOptions(options);
            CFRelease(options);
        }
    }

    pub fn start(&self) -> Result<(), String> {
        if self.running() {
            return Ok(());
        }
        if !Hook::permission() {
            return Err("Wikkey needs the Accessibility permission to read the keyboard.".to_string());
        }
        let (tx, rx) = channel::<Vec<Emit>>();
        *self.shared.injector.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        let sh = self.shared.clone();
        std::thread::Builder::new()
            .name("wikkey-inject".into())
            .spawn(move || {
                while let Ok(emits) = rx.recv() {
                    for e in &emits {
                        unsafe { sh.post_one(e) };
                        sh.pending.fetch_sub(1, SeqCst);
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let (ready_tx, ready_rx) = channel();
        let sh = self.shared.clone();
        std::thread::Builder::new().name("wikkey-tap".into()).spawn(move || tap_thread(sh, ready_tx)).map_err(|e| e.to_string())?;
        let result = ready_rx.recv_timeout(Duration::from_secs(3)).unwrap_or_else(|_| Err("The key reader did not start.".to_string()));
        *self.shared.error.lock().unwrap_or_else(|e| e.into_inner()) = result.clone().err().unwrap_or_default();
        if result.is_ok() {
            self.service();
        }
        result
    }

    pub fn stop(&self) {
        let mut emits = Vec::new();
        self.shared.core().release(&mut emits);
        for e in &emits {
            unsafe { self.shared.post_one(e) };
        }
        let rl = self.shared.run_loop.load(SeqCst) as Ref;
        if !rl.is_null() {
            unsafe { CFRunLoopStop(rl) };
        }
        *self.shared.injector.lock().unwrap_or_else(|e| e.into_inner()) = None;
        for _ in 0..100 {
            if !self.running() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.route_caps(false);
    }

    pub fn running(&self) -> bool {
        self.shared.running.load(SeqCst)
    }

    pub fn set_profile(&self, profile: Profile) {
        let s = &profile.settings;
        self.shared.media.store(s.capture_media_keys, SeqCst);
        self.shared.mouse_inputs.store((0x122..=0x124).any(|k| profile.uses_key(Key(k))), SeqCst);
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_profile(profile, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits);
        self.service();
    }

    /// Keeps the things outside the tap in step with its state: call after `woke` and on
    /// every tick.
    pub fn service(&self) {
        let (wants_caps, capture, paused) = {
            let core = self.shared.core();
            let p = core.profile();
            (p.uses_key(Key::CAPS_LOCK), p.settings.capture_caps_lock, core.paused())
        };
        let active = self.running() && !paused;
        self.route_caps(active && wants_caps && capture);
        let routed = self.shared.caps_routed.load(SeqCst);
        self.shared.caps_tap_only.store(active && wants_caps && !routed, SeqCst);
        let tap = self.shared.tap.load(SeqCst) as Ref;
        if !tap.is_null() {
            unsafe {
                if !CGEventTapIsEnabled(tap) {
                    CGEventTapEnable(tap, true);
                }
            }
        }
    }

    fn route_caps(&self, on: bool) {
        let mut caps = self.caps.lock().unwrap_or_else(|e| e.into_inner());
        if on {
            let ok = caps.on();
            self.shared.caps_routed.store(ok, SeqCst);
        } else {
            self.shared.caps_routed.store(false, SeqCst);
            caps.off();
        }
    }

    pub fn set_paused(&self, on: bool) {
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_paused(on, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits);
        self.service();
    }

    pub fn set_locked(&self, on: bool) {
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_locked(on, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits);
    }

    /// Which app is in front (its bundle identifier).
    pub fn set_app(&self, id: &str) {
        let mut emits = Vec::new();
        {
            let mut core = self.shared.core();
            core.set_app(id, &mut emits);
            self.shared.after(&mut core);
        }
        self.shared.post(emits);
    }

    /// Wake the interface on every key event, for a live picture of the keyboard.
    pub fn set_watch(&self, on: bool) {
        self.shared.watch.store(on, SeqCst);
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut s = self.shared.core().snapshot();
        s.running = self.running();
        s.secure_input = unsafe { IsSecureEventInputEnabled() };
        s.caps_routed = self.shared.caps_routed.load(SeqCst);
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
        self.shared.post(emits);
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---- what the system's layout prints on a key ----------------------------------------------

/// The system aborts a program that asks about input sources from two threads at once.
/// The app only asks on the main thread; this keeps everything else (tests, tools) in line.
static INPUT_SOURCES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The character the current system layout types for a key. In an app with windows, main
/// thread only.
pub fn legend(key: Key, shift: bool, alt: bool) -> Option<String> {
    let code = mac_code(key)?;
    let _one_at_a_time = INPUT_SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return None;
        }
        let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
        let mut result = None;
        if !data.is_null() {
            let layout = CFDataGetBytePtr(data);
            let mut dead = 0u32;
            let mut length = 0usize;
            let mut out = [0u16; 8];
            let modifiers = if shift { 2 } else { 0 } | if alt { 8 } else { 0 };
            // Action 3 is "display", option 1 is "no dead keys": a dead key shows its accent.
            let status = UCKeyTranslate(layout, code, 3, modifiers, LMGetKbdType() as u32, 1, &mut dead, out.len(), &mut length, out.as_mut_ptr());
            if status == 0 && length > 0 {
                let text = String::from_utf16_lossy(&out[..length.min(out.len())]);
                if !text.chars().any(|c| c.is_control()) && !text.trim().is_empty() {
                    result = Some(text);
                }
            }
        }
        CFRelease(source);
        result
    }
}

/// The name of the system's current keyboard layout, such as "Turkish Q". In an app with
/// windows, main thread only.
pub fn layout_name() -> String {
    let _one_at_a_time = INPUT_SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let source = TISCopyCurrentKeyboardLayoutInputSource();
        if source.is_null() {
            return String::new();
        }
        let name = TISGetInputSourceProperty(source, kTISPropertyLocalizedName);
        let mut buffer = [0 as c_char; 256];
        let mut text = String::new();
        if !name.is_null() && CFStringGetCString(name, buffer.as_mut_ptr(), buffer.len() as isize, 0x0800_0100) {
            text = CStr::from_ptr(buffer.as_ptr()).to_string_lossy().into_owned();
        }
        CFRelease(source);
        text
    }
}

unsafe fn cf_text(string: Ref) -> String {
    let mut buffer = [0 as c_char; 512];
    if !string.is_null() && CFStringGetCString(string, buffer.as_mut_ptr(), buffer.len() as isize, 0x0800_0100) {
        CStr::from_ptr(buffer.as_ptr()).to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

/// The keyboard layouts installed with macOS, whether switched on or not, as (id, name),
/// sorted by name.
pub fn layouts() -> Vec<(String, String)> {
    let _one_at_a_time = INPUT_SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    let mut found = Vec::new();
    unsafe {
        let keys = [kTISPropertyInputSourceType];
        let values = [kTISTypeKeyboardLayout];
        let filter = CFDictionaryCreate(null(), keys.as_ptr(), values.as_ptr(), 1, &kCFTypeDictionaryKeyCallBacks as *const c_void, &kCFTypeDictionaryValueCallBacks as *const c_void);
        let list = TISCreateInputSourceList(filter, true);
        CFRelease(filter);
        if list.is_null() {
            return found;
        }
        for i in 0..CFArrayGetCount(list) {
            let source = CFArrayGetValueAtIndex(list, i);
            let id = cf_text(TISGetInputSourceProperty(source, kTISPropertyInputSourceID));
            let name = cf_text(TISGetInputSourceProperty(source, kTISPropertyLocalizedName));
            if !id.is_empty() && !name.is_empty() && !TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData).is_null() {
                found.push((id, name));
            }
        }
        CFRelease(list);
    }
    found.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    found.dedup_by(|a, b| a.1 == b.1);
    found
}

/// What each of `keys` types in the layout with this id: as it is and with Shift, or with
/// Option held (and Shift) when `option` is set. Dead keys come back as accents, each with
/// what every key types after it, Space included.
pub fn layout_fill(id: &str, keys: &[Key], option: bool) -> crate::LayoutFill {
    use crate::{Accent, LayoutFill, Typed};
    let _one_at_a_time = INPUT_SOURCES.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = LayoutFill::default();
    unsafe {
        let wanted = CFStringCreateWithBytes(null(), id.as_ptr(), id.len() as isize, 0x0800_0100, false);
        if wanted.is_null() {
            return out;
        }
        let keys_ = [kTISPropertyInputSourceID];
        let values = [wanted];
        let filter = CFDictionaryCreate(null(), keys_.as_ptr(), values.as_ptr(), 1, &kCFTypeDictionaryKeyCallBacks as *const c_void, &kCFTypeDictionaryValueCallBacks as *const c_void);
        let list = TISCreateInputSourceList(filter, true);
        CFRelease(filter);
        CFRelease(wanted);
        if list.is_null() {
            return out;
        }
        if CFArrayGetCount(list) > 0 {
            let data = TISGetInputSourceProperty(CFArrayGetValueAtIndex(list, 0), kTISPropertyUnicodeKeyLayoutData);
            if !data.is_null() {
                let layout = CFDataGetBytePtr(data);
                // A key pressed in dead key state `state`: what it types, and the state after.
                let typed = |code: u16, modifiers: u32, state: u32| -> (Option<String>, u32) {
                    let mut dead = state;
                    let mut length = 0usize;
                    let mut buf = [0u16; 8];
                    // Action 0 is "key down"; option 0 lets dead keys work.
                    let status = UCKeyTranslate(layout, code, 0, modifiers, LMGetKbdType() as u32, 0, &mut dead, buf.len(), &mut length, buf.as_mut_ptr());
                    let text = String::from_utf16_lossy(&buf[..length.min(buf.len())]);
                    let ok = status == 0 && length > 0 && !text.chars().any(|c| c.is_control()) && !text.trim().is_empty();
                    (ok.then_some(text), if status == 0 { dead } else { 0 })
                };
                let space = mac_code(Key::SPACE).unwrap_or(49);
                let read_accent = |state: u32| -> Accent {
                    let mark = typed(space, 0, state).0.unwrap_or_default();
                    let mut after = Vec::new();
                    for key in keys.iter().copied().chain(std::iter::once(Key::SPACE)) {
                        let Some(code) = mac_code(key) else { continue };
                        // The key after an accent is typed without Option.
                        // Text out means the accent is used up (the state may keep flags of its own).
                        let Some(plain) = typed(code, 0, state).0 else { continue };
                        let shifted = typed(code, 2, state).0.filter(|s| *s != plain);
                        after.push((key, plain, shifted));
                    }
                    Accent { mark, keys: after }
                };
                let mut states = Vec::new();
                for key in keys {
                    let Some(code) = mac_code(*key) else { continue };
                    // Modifier bits for UCKeyTranslate: 2 is Shift, 8 is Option.
                    let base = if option { 8 } else { 0 };
                    let mut level = |modifiers: u32| -> Option<Typed> {
                        match typed(code, modifiers, 0) {
                            (Some(text), _) => Some(Typed::Text(text)),
                            (None, state) if state != 0 => Some(Typed::Accent(out.accent(&mut states, state, || read_accent(state)))),
                            _ => None,
                        }
                    };
                    let plain = level(base);
                    let shifted = level(base | 2);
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
        }
        CFRelease(list);
    }
    out
}

/// The shape of the keyboard in use: "ansi", "iso" or "jis".
pub fn hardware_form() -> Option<&'static str> {
    let kind = unsafe { KBGetLayoutType(LMGetKbdType() as i16) };
    match &kind.to_be_bytes() {
        b"ANSI" => Some("ansi"),
        b"ISO " => Some("iso"),
        b"JIS " => Some("jis"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_installed_layout_can_be_read() {
        let all = layouts();
        assert!(all.len() > 20, "macOS ships many layouts, found {}", all.len());
        let greek = all.iter().find(|(id, _)| id == "com.apple.keylayout.Greek").expect("the Greek layout is installed with macOS");
        let text = |t: &str| crate::Typed::Text(t.to_string());
        let greek = layout_fill(&greek.0, &[Key::A, Key::from_name("1").unwrap()], false);
        let a = greek.keys.iter().find(|l| l.0 == Key::A).expect("Greek has a letter on A");
        assert_eq!((&a.1, &a.2), (&text("\u{3B1}"), &Some(text("\u{391}"))));
        // The Option level of the US layout: å and Å on A; Option-E is the acute accent.
        let e = Key::from_name("e").unwrap();
        let us = layout_fill("com.apple.keylayout.US", &[Key::A, e], true);
        let a = us.keys.iter().find(|l| l.0 == Key::A).unwrap();
        assert_eq!((&a.1, &a.2), (&text("\u{E5}"), &Some(text("\u{C5}"))));
        let on_e = us.keys.iter().find(|l| l.0 == e).unwrap();
        let crate::Typed::Accent(i) = on_e.1 else { panic!("Option-E is a dead key: {:?}", on_e.1) };
        let acute = &us.accents[i];
        assert_eq!(acute.mark, "\u{B4}");
        let after_e = acute.keys.iter().find(|l| l.0 == e).unwrap();
        assert_eq!((after_e.1.as_str(), after_e.2.as_deref()), ("\u{E9}", Some("\u{C9}")));
        // French: the key right of P is a dead circumflex, with Shift a dead diaeresis.
        let bracket = Key::from_name("left_bracket").unwrap();
        let french = layout_fill("com.apple.keylayout.French", &[bracket, e], false);
        let key = french.keys.iter().find(|l| l.0 == bracket).unwrap();
        let (crate::Typed::Accent(c), Some(crate::Typed::Accent(d))) = (&key.1, &key.2) else { panic!("{key:?}") };
        let typed_after = |i: usize| french.accents[i].keys.iter().find(|l| l.0 == e).map(|l| l.1.clone());
        assert_eq!((typed_after(*c).as_deref(), typed_after(*d).as_deref()), (Some("\u{EA}"), Some("\u{EB}")));
    }

    /// A "system defined" event as the system sends for media keys and for Caps Lock.
    unsafe fn system_event(subtype: i16, data1: isize) -> Ref {
        let make: unsafe extern "C" fn(*mut c_void, Ref, usize, CGPoint, usize, f64, isize, *mut c_void, i16, isize, isize) -> *mut c_void =
            std::mem::transmute(objc_msgSend as Imp);
        let get: unsafe extern "C" fn(*mut c_void, Ref) -> Ref = std::mem::transmute(objc_msgSend as Imp);
        let event = make(
            objc_getClass(c"NSEvent".as_ptr()),
            sel(c"otherEventWithType:location:modifierFlags:timestamp:windowNumber:context:subtype:data1:data2:"),
            14, CGPoint::default(), 0, 0.0, 0, null_mut(), subtype, data1, -1,
        );
        get(event, sel(c"CGEvent"))
    }

    #[test]
    fn media_keys_are_read_from_the_event_itself() {
        unsafe {
            let pool = objc_autoreleasePoolPush();
            assert_eq!(read_media(system_event(8, 0x0A00)), Some((0, true, false)));
            assert_eq!(read_media(system_event(8, (7 << 16) | 0x0A01)), Some((7, true, true)));
            assert_eq!(read_media(system_event(8, (16 << 16) | 0x0B00)), Some((16, false, false)));
            assert_eq!(read_media(system_event(7, 0x0A00)), None);
            // Caps Lock sends one of these as well. It is no media key and is let through.
            assert_eq!(read_media(system_event(8, 0x4_0A00)), Some((4, true, false)));
            assert_eq!(Key::from_mac_media(4), None);
            objc_autoreleasePoolPop(pool);
        }
    }

    #[test]
    fn user_mapping_text_round_trips() {
        let text = "(\n        {\n        HIDKeyboardModifierMappingDst = 30064771113;\n        HIDKeyboardModifierMappingSrc = 30064771129;\n    },\n        {\n        HIDKeyboardModifierMappingDst = 30064771300;\n        HIDKeyboardModifierMappingSrc = 30064771302;\n    }\n)\n";
        let pairs = parse_user_mapping(text);
        assert_eq!(pairs, vec![(30064771129, 30064771113), (30064771302, 30064771300)]);
        assert_eq!(parse_user_mapping("(null)\n"), vec![]);
        assert_eq!(
            user_mapping_json(&pairs[..1]),
            "{\"UserKeyMapping\":[{\"HIDKeyboardModifierMappingSrc\":30064771129,\"HIDKeyboardModifierMappingDst\":30064771113}]}"
        );
        assert_eq!(user_mapping_json(&[]), "{\"UserKeyMapping\":[]}");
    }

    #[test]
    fn flags_follow_the_held_modifiers() {
        let f = flags_for(0x08, Some(Key::A), F_CONTROL | 0x1 | F_CAPS);
        assert_eq!(f, F_COMMAND | 0x8 | F_CAPS | 0x100);
        let arrows = flags_for(0, Some(Key(0x50)), 0);
        assert_eq!(arrows, F_FN | F_NUMPAD | 0x100);
        assert_eq!(flags_for(Mods::FN | 0x20, None, 0), F_FN | F_SHIFT | 0x4 | 0x100);
    }
}

/// Read-only checks of the system calls this module relies on, for the self-test.
#[doc(hidden)]
pub fn probe() -> Vec<(&'static str, bool)> {
    vec![
        ("reads the Caps Lock state", caps_lock_state().is_some()),
        ("reads the key mappings below the event system", read_user_mapping().is_some()),
        ("reads the layout name", !layout_name().is_empty()),
        ("reads a legend from the layout", legend(Key::A, false, false).is_some()),
        ("knows the keyboard's shape", hardware_form().is_some()),
    ]
}
