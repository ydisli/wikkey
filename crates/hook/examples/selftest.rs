//! A live check of the key reader on this machine. It posts presses of F16 to F19 (keys
//! that do nothing in ordinary apps), and watches what comes out the far end of the event
//! stream. It types no text and changes no setting.
//!
//!     cargo run -p wikkey-hook --example selftest

#[cfg(target_os = "macos")]
mod live {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::{Arc, Mutex};
    use wikkey_core::{Key, Profile};
    use wikkey_hook::Hook;

    type Ref = *const c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: extern "C" fn(Ref, u32, Ref, *mut c_void) -> Ref, info: *mut c_void) -> Ref;
        fn CGEventTapEnable(tap: Ref, on: bool);
        fn CGEventGetIntegerValueField(event: Ref, field: u32) -> i64;
        fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
        fn CGEventPost(tap: u32, event: Ref);
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopCommonModes: Ref;
        static kCFRunLoopDefaultMode: Ref;
        fn CFRelease(obj: Ref);
        fn CFRunLoopGetCurrent() -> Ref;
        fn CFRunLoopAddSource(rl: Ref, source: Ref, mode: Ref);
        fn CFRunLoopRunInMode(mode: Ref, seconds: f64, return_after_one: bool) -> i32;
        fn CFMachPortCreateRunLoopSource(alloc: Ref, port: Ref, order: isize) -> Ref;
    }

    static SEEN: Mutex<Vec<(u16, bool)>> = Mutex::new(Vec::new());
    static WAKES: AtomicUsize = AtomicUsize::new(0);

    extern "C" fn observe(_: Ref, kind: u32, event: Ref, _: *mut c_void) -> Ref {
        if kind == 10 || kind == 11 {
            let code = unsafe { CGEventGetIntegerValueField(event, 9) } as u16;
            // While only watching, nothing but the four spare keys is even noted.
            if !SPARE_ONLY.load(SeqCst) || SPARE.contains(&code) {
                SEEN.lock().unwrap().push((code, kind == 10));
            }
        }
        event
    }

    /// F16 to F19: keys no keyboard layout types anything with.
    const SPARE: [u16; 4] = [106, 64, 79, 80];
    static SPARE_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// Says which of F16 to F19 reach apps during the next seconds, and nothing else.
    /// For checking by hand that the on-screen keyboard or a physical key sends something.
    pub fn watch(seconds: f64) -> i32 {
        SPARE_ONLY.store(true, SeqCst);
        unsafe {
            let mask = (1u64 << 10) | (1 << 11);
            let tail = CGEventTapCreate(1, 1, 1, mask, observe, std::ptr::null_mut());
            if tail.is_null() {
                println!("FAIL could not create the observing tap");
                return 1;
            }
            let source = CFMachPortCreateRunLoopSource(std::ptr::null(), tail, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(tail, true);
        }
        println!("watching");
        let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
        while std::time::Instant::now() < end {
            spin(0.2);
            for (code, down) in std::mem::take(&mut *SEEN.lock().unwrap()) {
                let name = ["f16", "f17", "f18", "f19"][SPARE.iter().position(|c| *c == code).unwrap_or(0)];
                println!("{name} {}", if down { "down" } else { "up" });
            }
        }
        0
    }

    fn spin(seconds: f64) {
        unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, seconds, false) };
    }
    fn tap(code: u16) {
        unsafe {
            for down in [true, false] {
                let e = CGEventCreateKeyboardEvent(std::ptr::null(), code, down);
                CGEventPost(1, e);
                CFRelease(e);
                spin(0.03);
            }
        }
    }
    fn take() -> Vec<(u16, bool)> {
        spin(0.15);
        std::mem::take(&mut *SEEN.lock().unwrap())
    }

    pub const PROFILE: &str = r#"{"wikkey":1,"name":"self-test","settings":{"capture_caps_lock":false,"capture_media_keys":false},
                "layers":[{"name":"base","keys":{"f17":"none","f18":"f19","f16":{"macro":["f19","f19"]}}}]}"#;

    /// `own` false checks a running Wikkey that has the self-test profile switched on,
    /// instead of starting a hook in this process.
    pub fn run(own: bool) -> i32 {
        if !own {
            return against_app();
        }
        for (what, ok) in wikkey_hook::probe() {
            println!("{} {what}", if ok { "ok  " } else { "FAIL" });
        }
        if !Hook::permission() {
            println!("skip the live part: this process does not have the Accessibility permission");
            return 2;
        }
        let dir = std::env::temp_dir().join("wikkey-selftest");
        let hook = Hook::new(Arc::new(|| {
            WAKES.fetch_add(1, SeqCst);
        }), &dir);
        let profile = Profile::parse(PROFILE)
        .expect("profile");
        hook.set_profile(profile);
        hook.set_watch(true);
        if let Err(e) = hook.start() {
            println!("FAIL start: {e}");
            return 1;
        }
        unsafe {
            // A listening tap at the tail of the session stream: what apps would receive.
            let mask = (1u64 << 10) | (1 << 11);
            let tail = CGEventTapCreate(1, 1, 1, mask, observe, std::ptr::null_mut());
            if tail.is_null() {
                println!("FAIL could not create the observing tap");
                return 1;
            }
            let source = CFMachPortCreateRunLoopSource(std::ptr::null(), tail, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(tail, true);
        }
        spin(0.1);
        take();
        let (f16, f17, f18, f19) = (106u16, 64u16, 79u16, 80u16);
        let mut failed = 0;
        let mut check = |what: &str, got: Vec<(u16, bool)>, want: Vec<(u16, bool)>| {
            let ok = got == want;
            println!("{} {what}", if ok { "ok  " } else { "FAIL" });
            if !ok {
                println!("     wanted {want:?}, saw {got:?}");
                failed += 1;
            }
        };
        tap(f19);
        check("an unmapped key passes through", take(), vec![(f19, true), (f19, false)]);
        tap(f17);
        check("a disabled key does nothing", take(), vec![]);
        tap(f18);
        check("a remapped key arrives as the other key", take(), vec![(f19, true), (f19, false)]);
        tap(f16);
        check("a macro sends its keys", take(), vec![(f19, true), (f19, false), (f19, true), (f19, false)]);
        hook.set_paused(true);
        tap(f17);
        check("paused: the disabled key works again", take(), vec![(f17, true), (f17, false)]);
        hook.set_paused(false);
        hook.press(Key::from_name("f18").unwrap(), true);
        hook.press(Key::from_name("f18").unwrap(), false);
        check("the on-screen keyboard goes through the same rules", take(), vec![(f19, true), (f19, false)]);
        let snap = hook.snapshot();
        check("nothing is left held", snap.outputs.iter().map(|k| (k.0, true)).collect(), vec![]);
        println!("     {} key events handled, interface woken {} times", snap.handled, WAKES.load(SeqCst));
        hook.stop();
        tap(f17);
        check("stopped: keys are untouched", take(), vec![(f17, true), (f17, false)]);
        let _ = std::fs::remove_dir_all(&dir);
        if failed == 0 {
            0
        } else {
            1
        }
    }

    fn against_app() -> i32 {
        unsafe {
            let mask = (1u64 << 10) | (1 << 11);
            let tail = CGEventTapCreate(1, 1, 1, mask, observe, std::ptr::null_mut());
            if tail.is_null() {
                println!("FAIL could not create the observing tap");
                return 1;
            }
            let source = CFMachPortCreateRunLoopSource(std::ptr::null(), tail, 0);
            CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
            CGEventTapEnable(tail, true);
        }
        spin(0.1);
        take();
        let (f16, f17, f18, f19) = (106u16, 64u16, 79u16, 80u16);
        let mut failed = 0;
        let mut check = |what: &str, got: Vec<(u16, bool)>, want: Vec<(u16, bool)>| {
            let ok = got == want;
            println!("{} {what}", if ok { "ok  " } else { "FAIL" });
            if !ok {
                println!("     wanted {want:?}, saw {got:?}");
                failed += 1;
            }
        };
        tap(f19);
        check("app: an unmapped key passes through", take(), vec![(f19, true), (f19, false)]);
        tap(f17);
        check("app: a disabled key does nothing", take(), vec![]);
        tap(f18);
        check("app: a remapped key arrives as the other key", take(), vec![(f19, true), (f19, false)]);
        tap(f16);
        check("app: a macro sends its keys", take(), vec![(f19, true), (f19, false), (f19, true), (f19, false)]);
        i32::from(failed != 0)
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().any(|a| a == "--print-profile") {
        println!("{}", live::PROFILE);
        return;
    }
    #[cfg(target_os = "macos")]
    if let Some(i) = std::env::args().position(|a| a == "--watch") {
        let seconds = std::env::args().nth(i + 1).and_then(|v| v.parse().ok()).unwrap_or(10.0);
        std::process::exit(live::watch(seconds));
    }
    #[cfg(target_os = "macos")]
    std::process::exit(live::run(!std::env::args().any(|a| a == "--app")));
}
