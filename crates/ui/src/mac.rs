//! The macOS shell: windows, menus, the menu-bar item, timers and text, by calling AppKit,
//! Core Graphics and Core Text directly through the Objective-C runtime.
//!
//! Everything here runs on the main thread. The one exception is `Waker`, which only posts
//! a message to it.

#![allow(clippy::missing_safety_doc)]

use crate::canvas::{pt, rect, rgb, Color, Pixmap, Rect};
use crate::legend;
use crate::shell::{App, Host, Menu, MenuItem, Queries, Request, Role, Waker, WindowDesc};
use crate::ui::{EditCommand, KeyPress, TextSystem, Theme, Ui, Weight, WindowId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use wikkey_core::{Key, Mods};

pub type Id = *mut c_void;
pub type Sel = *const c_void;
pub const NIL: Id = null_mut();

#[repr(C)]
#[derive(Copy, Clone, Default, Debug)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}
#[repr(C)]
#[derive(Copy, Clone, Default, Debug)]
pub struct CGSize {
    pub w: f64,
    pub h: f64,
}
#[repr(C)]
#[derive(Copy, Clone, Default, Debug)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

fn cgrect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect { origin: CGPoint { x, y }, size: CGSize { w, h } }
}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_allocateClassPair(superclass: Id, name: *const c_char, extra: usize) -> Id;
    fn objc_registerClassPair(cls: Id);
    fn class_addMethod(cls: Id, sel: Sel, imp: *const c_void, types: *const c_char) -> bool;
    fn objc_msgSend();
    fn objc_msgSendSuper();
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
    pub fn objc_autoreleasePoolPush() -> *mut c_void;
    pub fn objc_autoreleasePoolPop(pool: *mut c_void);
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}
#[link(name = "Foundation", kind = "framework")]
extern "C" {
    static NSRunLoopCommonModes: Id;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(obj: *const c_void);
    fn CFDataCreate(alloc: *const c_void, bytes: *const u8, len: isize) -> *const c_void;
    fn CFStringCreateWithBytes(alloc: *const c_void, bytes: *const u8, len: isize, encoding: u32, external: bool) -> *const c_void;
    fn CFAttributedStringCreate(alloc: *const c_void, string: *const c_void, attributes: *const c_void) -> *const c_void;
    fn CFDictionaryCreate(
        alloc: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *const c_void;
    fn CGColorSpaceRelease(space: *const c_void);
    fn CGBitmapContextCreate(data: *mut u8, w: usize, h: usize, bits: usize, stride: usize, space: *const c_void, info: u32) -> *mut c_void;
    fn CGContextRelease(ctx: *mut c_void);
    fn CGContextSaveGState(ctx: *mut c_void);
    fn CGContextRestoreGState(ctx: *mut c_void);
    fn CGContextScaleCTM(ctx: *mut c_void, sx: f64, sy: f64);
    fn CGContextClipToRect(ctx: *mut c_void, r: CGRect);
    fn CGContextSetRGBFillColor(ctx: *mut c_void, r: f64, g: f64, b: f64, a: f64);
    fn CGContextSetTextPosition(ctx: *mut c_void, x: f64, y: f64);
    fn CGContextSetShouldSmoothFonts(ctx: *mut c_void, on: bool);
    fn CGDataProviderCreateWithCFData(data: *const c_void) -> *const c_void;
    fn CGDataProviderRelease(provider: *const c_void);
    fn CGImageCreate(
        w: usize,
        h: usize,
        bits_per_component: usize,
        bits_per_pixel: usize,
        stride: usize,
        space: *const c_void,
        info: u32,
        provider: *const c_void,
        decode: *const f64,
        interpolate: bool,
        intent: i32,
    ) -> *const c_void;
    fn CGImageRelease(image: *const c_void);
    static kCGColorSpaceSRGB: *const c_void;
}
#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTLineCreateWithAttributedString(string: *const c_void) -> *const c_void;
    fn CTLineDraw(line: *const c_void, ctx: *mut c_void);
    fn CTLineGetTypographicBounds(line: *const c_void, ascent: *mut f64, descent: *mut f64, leading: *mut f64) -> f64;
    static kCTFontAttributeName: *const c_void;
    static kCTForegroundColorFromContextAttributeName: *const c_void;
}

pub unsafe fn sel(name: &str) -> Sel {
    let c = CString::new(name).expect("selector");
    sel_registerName(c.as_ptr())
}
pub unsafe fn class(name: &str) -> Id {
    let c = CString::new(name).expect("class name");
    objc_getClass(c.as_ptr())
}

type Imp = unsafe extern "C" fn();

pub unsafe fn msg0<R>(o: Id, s: &str) -> R {
    let f: unsafe extern "C" fn(Id, Sel) -> R = std::mem::transmute(objc_msgSend as Imp);
    f(o, sel(s))
}
pub unsafe fn msg1<A, R>(o: Id, s: &str, a: A) -> R {
    let f: unsafe extern "C" fn(Id, Sel, A) -> R = std::mem::transmute(objc_msgSend as Imp);
    f(o, sel(s), a)
}
pub unsafe fn msg2<A, B, R>(o: Id, s: &str, a: A, b: B) -> R {
    let f: unsafe extern "C" fn(Id, Sel, A, B) -> R = std::mem::transmute(objc_msgSend as Imp);
    f(o, sel(s), a, b)
}
pub unsafe fn msg3<A, B, C, R>(o: Id, s: &str, a: A, b: B, c: C) -> R {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C) -> R = std::mem::transmute(objc_msgSend as Imp);
    f(o, sel(s), a, b, c)
}
pub unsafe fn msg4<A, B, C, D, R>(o: Id, s: &str, a: A, b: B, c: C, d: D) -> R {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C, D) -> R = std::mem::transmute(objc_msgSend as Imp);
    f(o, sel(s), a, b, c, d)
}
pub unsafe fn msg5<A, B, C, D, E, R>(o: Id, s: &str, a: A, b: B, c: C, d: D, e: E) -> R {
    let f: unsafe extern "C" fn(Id, Sel, A, B, C, D, E) -> R = std::mem::transmute(objc_msgSend as Imp);
    f(o, sel(s), a, b, c, d, e)
}
/// A message that returns a rectangle: on Intel this goes through a different entry point.
unsafe fn msg0_rect(o: Id, s: &str) -> CGRect {
    #[cfg(target_arch = "x86_64")]
    {
        let mut out = CGRect::default();
        let f: unsafe extern "C" fn(*mut CGRect, Id, Sel) = std::mem::transmute(objc_msgSend_stret as Imp);
        f(&mut out, o, sel(s));
        out
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        msg0(o, s)
    }
}

#[repr(C)]
struct Super {
    receiver: Id,
    class: Id,
}

pub unsafe fn nsstr(s: &str) -> Id {
    let obj: Id = msg0(class("NSString"), "alloc");
    let obj: Id = msg3(obj, "initWithBytes:length:encoding:", s.as_ptr(), s.len(), 4usize);
    msg0(obj, "autorelease")
}
pub unsafe fn rust_str(ns: Id) -> String {
    if ns.is_null() {
        return String::new();
    }
    let p: *const c_char = msg0(ns, "UTF8String");
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

// ---- text ----------------------------------------------------------------------------------

struct MacText {
    fonts: RefCell<HashMap<(u32, Weight), Id>>,
    lines: RefCell<HashMap<(String, u32, Weight), (*const c_void, f32)>>,
    ctx: Cell<*mut c_void>,
    height: Cell<f32>,
}

impl MacText {
    fn new() -> MacText {
        MacText { fonts: RefCell::new(HashMap::new()), lines: RefCell::new(HashMap::new()), ctx: Cell::new(null_mut()), height: Cell::new(0.0) }
    }

    unsafe fn font(&self, size: f32, weight: Weight) -> Id {
        let key = ((size * 8.0) as u32, weight);
        *self.fonts.borrow_mut().entry(key).or_insert_with(|| {
            let w: f64 = if weight == Weight::Medium { 0.23 } else { 0.0 };
            let font: Id = msg2(class("NSFont"), "systemFontOfSize:weight:", size as f64, w);
            msg0(font, "retain")
        })
    }

    unsafe fn line(&self, text: &str, size: f32, weight: Weight) -> (*const c_void, f32) {
        let key = (text.to_string(), (size * 8.0) as u32, weight);
        if let Some(found) = self.lines.borrow().get(&key) {
            return *found;
        }
        let font = self.font(size, weight);
        let string = CFStringCreateWithBytes(std::ptr::null(), text.as_ptr(), text.len() as isize, 0x0800_0100, false);
        if string.is_null() {
            return (std::ptr::null(), 0.0);
        }
        let keys = [kCTFontAttributeName, kCTForegroundColorFromContextAttributeName];
        let values = [font as *const c_void, kCFBooleanTrue];
        let attrs = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            2,
            &kCFTypeDictionaryKeyCallBacks as *const c_void,
            &kCFTypeDictionaryValueCallBacks as *const c_void,
        );
        let attributed = CFAttributedStringCreate(std::ptr::null(), string, attrs);
        let line = CTLineCreateWithAttributedString(attributed);
        CFRelease(attributed);
        CFRelease(attrs);
        CFRelease(string);
        let width = CTLineGetTypographicBounds(line, null_mut(), null_mut(), null_mut()) as f32;
        let mut lines = self.lines.borrow_mut();
        if lines.len() > 3000 {
            for (_, (l, _)) in lines.drain() {
                CFRelease(l);
            }
        }
        lines.insert(key, (line, width));
        (line, width)
    }
}

impl TextSystem for MacText {
    fn measure(&self, text: &str, size: f32, weight: Weight) -> f32 {
        unsafe { self.line(text, size, weight).1 }
    }
    fn begin(&self, pixmap: &mut Pixmap, scale: f32) {
        unsafe {
            let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            // 1 = premultiplied alpha last: the pixmap's own layout, so text is drawn in place.
            let ctx = CGBitmapContextCreate(pixmap.data.as_mut_ptr(), pixmap.w, pixmap.h, 8, pixmap.w * 4, space, 1);
            CGColorSpaceRelease(space);
            if !ctx.is_null() {
                CGContextScaleCTM(ctx, scale as f64, scale as f64);
                CGContextSetShouldSmoothFonts(ctx, false);
            }
            self.ctx.set(ctx);
            self.height.set(pixmap.h as f32 / scale);
        }
    }
    fn draw(&self, text: &str, x: f32, baseline: f32, size: f32, weight: Weight, color: Color, clip: Rect) {
        let ctx = self.ctx.get();
        if ctx.is_null() {
            return;
        }
        unsafe {
            let (line, _) = self.line(text, size, weight);
            if line.is_null() {
                return;
            }
            let h = self.height.get();
            CGContextSaveGState(ctx);
            CGContextClipToRect(ctx, cgrect(clip.x as f64, (h - clip.bottom()) as f64, clip.w as f64, clip.h as f64));
            CGContextSetRGBFillColor(ctx, color.r as f64 / 255.0, color.g as f64 / 255.0, color.b as f64 / 255.0, color.a as f64 / 255.0);
            CGContextSetTextPosition(ctx, x as f64, (h - baseline) as f64);
            CTLineDraw(line, ctx);
            CGContextRestoreGState(ctx);
        }
    }
    fn end(&self) {
        unsafe {
            let ctx = self.ctx.replace(null_mut());
            if !ctx.is_null() {
                CGContextRelease(ctx);
            }
        }
    }
}

/// The system's text, for the headless renderer and the shell.
pub fn text_system() -> Rc<dyn TextSystem> {
    Rc::new(MacText::new())
}

// ---- the shell -----------------------------------------------------------------------------

struct Win {
    id: WindowId,
    window: Id,
    view: Id,
    ui: Ui,
    pixmap: Pixmap,
    scale: f32,
    size: (f32, f32),
    panel: bool,
    capture: bool,
    dirty: bool,
    dark: bool,
}

struct Shell {
    app: Box<dyn App>,
    host: Host,
    wins: Vec<Win>,
    delegate: Id,
    text: Rc<dyn TextSystem>,
    anim_timer: Id,
    status_item: Id,
    start: Instant,
    busy: bool,
}

static mut SHELL: *mut Shell = null_mut();

unsafe fn shell() -> Option<&'static mut Shell> {
    let p = SHELL;
    if p.is_null() {
        None
    } else {
        Some(&mut *p)
    }
}

unsafe fn nsapp() -> Id {
    msg0(class("NSApplication"), "sharedApplication")
}

unsafe fn is_dark() -> bool {
    let appearance: Id = msg0(nsapp(), "effectiveAppearance");
    if appearance.is_null() {
        return false;
    }
    rust_str(msg0(appearance, "name")).contains("Dark")
}

unsafe fn nscolor(c: Color) -> Id {
    msg4(class("NSColor"), "colorWithSRGBRed:green:blue:alpha:", c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0, 1.0f64)
}

struct MacQueries;
impl Queries for MacQueries {
    fn window_visible(&self, id: WindowId) -> bool {
        unsafe {
            let Some(sh) = shell() else { return false };
            sh.wins.iter().find(|w| w.id == id).is_some_and(|w| msg0::<bool>(w.window, "isVisible"))
        }
    }
    fn clipboard(&self) -> Option<String> {
        unsafe { read_clipboard() }
    }
}

unsafe fn read_clipboard() -> Option<String> {
    let board: Id = msg0(class("NSPasteboard"), "generalPasteboard");
    let s: Id = msg1(board, "stringForType:", nsstr("public.utf8-plain-text"));
    if s.is_null() {
        None
    } else {
        Some(rust_str(s))
    }
}

unsafe fn write_clipboard(text: &str) {
    let board: Id = msg0(class("NSPasteboard"), "generalPasteboard");
    let _: isize = msg0(board, "clearContents");
    let _: bool = msg2(board, "setString:forType:", nsstr(text), nsstr("public.utf8-plain-text"));
}

/// Modifier flags of an event as `Mods` key bits.
fn mods_from_flags(flags: usize) -> u16 {
    let mut m = 0u16;
    let device = [(0x1, 0x01), (0x2, 0x02), (0x4, 0x20), (0x8, 0x08), (0x10, 0x80), (0x20, 0x04), (0x40, 0x40), (0x2000, 0x10)];
    for (bit, out) in device {
        if flags & bit != 0 {
            m |= out;
        }
    }
    // Events made by software may carry only the general flags.
    for (general, left, either) in [(1 << 18, 0x01, 0x11), (1 << 17, 0x02, 0x22), (1 << 19, 0x04, 0x44), (1 << 20, 0x08, 0x88)] {
        if flags & general != 0 && m & either == 0 {
            m |= left;
        }
    }
    if flags & (1 << 23) != 0 {
        m |= Mods::FN;
    }
    m
}

unsafe fn win_index(view: Id) -> Option<usize> {
    shell()?.wins.iter().position(|w| w.view == view)
}

unsafe fn measure_view(i: usize) {
    let Some(sh) = shell() else { return };
    let w = &mut sh.wins[i];
    let bounds = msg0_rect(w.view, "bounds");
    let window: Id = msg0(w.view, "window");
    let scale: f64 = if window.is_null() { 2.0 } else { msg0(window, "backingScaleFactor") };
    let size = (bounds.size.w as f32, bounds.size.h as f32);
    let scale = scale as f32;
    if size != w.size || scale != w.scale || w.pixmap.w == 0 {
        w.size = size;
        w.scale = scale;
        let pw = ((size.0 * scale).ceil() as usize).max(1);
        let ph = ((size.1 * scale).ceil() as usize).max(1);
        w.pixmap = Pixmap::new(pw, ph);
    }
}

unsafe fn present(w: &mut Win) {
    let p = &w.pixmap;
    let data = CFDataCreate(std::ptr::null(), p.data.as_ptr(), p.data.len() as isize);
    let provider = CGDataProviderCreateWithCFData(data);
    let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    // 5 = no alpha, skip the last byte: the window is opaque.
    let image = CGImageCreate(p.w, p.h, 8, 32, p.w * 4, space, 5, provider, std::ptr::null(), false, 0);
    let layer: Id = msg0(w.view, "layer");
    if !layer.is_null() && !image.is_null() {
        let tx = class("CATransaction");
        let _: () = msg0(tx, "begin");
        let _: () = msg1(tx, "setDisableActions:", true);
        let _: () = msg1(layer, "setContentsScale:", w.scale as f64);
        let _: () = msg1(layer, "setContents:", image as Id);
        let _: () = msg0(tx, "commit");
    }
    CGImageRelease(image);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    CFRelease(data);
}

/// Runs the app's frame for one window until it settles, draws it and shows it.
unsafe fn pump(i: usize) {
    let Some(sh) = shell() else { return };
    if i >= sh.wins.len() {
        return;
    }
    if sh.busy {
        sh.wins[i].dirty = true;
        return;
    }
    sh.busy = true;
    let dark = is_dark();
    let now = sh.start.elapsed().as_secs_f64();
    {
        let Shell { app, host, wins, .. } = sh;
        let w = &mut wins[i];
        w.dirty = false;
        for _ in 0..4 {
            w.ui.begin_frame(w.size.0, w.size.1, w.scale, dark, now);
            app.frame(w.id, &mut w.ui, host);
            let again = w.ui.end_frame();
            w.ui.input.settle();
            if !again {
                break;
            }
        }
        w.capture = w.ui.capture_keys;
        if let Some(text) = w.ui.clipboard_out.take() {
            write_clipboard(&text);
        }
        if dark != w.dark {
            w.dark = dark;
            let _: () = msg1(w.window, "setBackgroundColor:", nscolor(Theme::dark().window));
        }
        w.pixmap.clear(w.ui.theme.window);
        w.ui.render(&mut w.pixmap);
        present(w);
    }
    sh.busy = false;
    let animating = sh.wins.iter().any(|w| w.ui.wants_animation());
    set_animation(animating);
    process_requests();
}

unsafe fn set_animation(on: bool) {
    let Some(sh) = shell() else { return };
    if on && sh.anim_timer.is_null() {
        let timer: Id = msg5(class("NSTimer"), "timerWithTimeInterval:target:selector:userInfo:repeats:", 1.0f64 / 60.0, sh.delegate, sel("animate:"), NIL, true);
        let run_loop: Id = msg0(class("NSRunLoop"), "currentRunLoop");
        let _: () = msg2(run_loop, "addTimer:forMode:", timer, NSRunLoopCommonModes);
        sh.anim_timer = msg0(timer, "retain");
    } else if !on && !sh.anim_timer.is_null() {
        let _: () = msg0(sh.anim_timer, "invalidate");
        let _: () = msg0(sh.anim_timer, "release");
        sh.anim_timer = NIL;
    }
}

unsafe fn process_requests() {
    loop {
        let Some(sh) = shell() else { return };
        if sh.busy || sh.host.requests.is_empty() {
            break;
        }
        let request = sh.host.requests.remove(0);
        perform(request);
    }
    let Some(sh) = shell() else { return };
    if !sh.busy {
        if let Some(i) = sh.wins.iter().position(|w| w.dirty) {
            pump(i);
        }
    }
}

unsafe fn perform(request: Request) {
    let Some(sh) = shell() else { return };
    let find = |sh: &Shell, id: WindowId| sh.wins.iter().position(|w| w.id == id);
    match request {
        Request::OpenWindow(id, desc) => {
            if find(sh, id).is_none() {
                open_window(id, &desc);
            }
        }
        Request::ShowWindow(id) => {
            if let Some(i) = find(sh, id) {
                let w = &sh.wins[i];
                if w.panel {
                    let _: () = msg0(w.window, "orderFrontRegardless");
                } else {
                    let _: () = msg1(nsapp(), "activateIgnoringOtherApps:", true);
                    let _: () = msg1(w.window, "makeKeyAndOrderFront:", NIL);
                }
                measure_view(i);
                pump(i);
            }
        }
        Request::HideWindow(id) => {
            if let Some(i) = find(sh, id) {
                let _: () = msg1(sh.wins[i].window, "orderOut:", NIL);
            }
        }
        Request::Redraw(id) => {
            if let Some(i) = find(sh, id) {
                if msg0::<bool>(sh.wins[i].window, "isVisible") {
                    pump(i);
                }
            }
        }
        Request::RedrawAll => {
            for i in 0..sh.wins.len() {
                if msg0::<bool>(sh.wins[i].window, "isVisible") {
                    shell().expect("shell").wins[i].dirty = true;
                }
            }
        }
        Request::MenuBar(menus) => set_menu_bar(&menus),
        Request::StatusMenu(items) => set_status_menu(&items),
        Request::OpenFile { tag, title } => {
            let panel: Id = msg0(class("NSOpenPanel"), "openPanel");
            let _: () = msg1(panel, "setCanChooseFiles:", true);
            let _: () = msg1(panel, "setCanChooseDirectories:", false);
            let _: () = msg1(panel, "setAllowsMultipleSelection:", false);
            let _: () = msg1(panel, "setMessage:", nsstr(&title));
            let path = run_panel(panel);
            if let Some(sh) = shell() {
                sh.app.file_chosen(tag, path, &mut sh.host);
            }
        }
        Request::SaveFile { tag, title, name } => {
            let panel: Id = msg0(class("NSSavePanel"), "savePanel");
            let _: () = msg1(panel, "setMessage:", nsstr(&title));
            let _: () = msg1(panel, "setNameFieldStringValue:", nsstr(&name));
            let path = run_panel(panel);
            if let Some(sh) = shell() {
                sh.app.file_chosen(tag, path, &mut sh.host);
            }
        }
        Request::Copy(text) => write_clipboard(&text),
        Request::OpenUrl(url) => {
            let u: Id = msg1(class("NSURL"), "URLWithString:", nsstr(&url));
            if !u.is_null() {
                let ws: Id = msg0(class("NSWorkspace"), "sharedWorkspace");
                let _: bool = msg1(ws, "openURL:", u);
            }
        }
        Request::Quit => {
            let _: () = msg1(nsapp(), "terminate:", NIL);
        }
    }
}

unsafe fn run_panel(panel: Id) -> Option<PathBuf> {
    let result: isize = msg0(panel, "runModal");
    if result != 1 {
        return None;
    }
    let url: Id = msg0(panel, "URL");
    if url.is_null() {
        return None;
    }
    Some(PathBuf::from(rust_str(msg0(url, "path"))))
}

unsafe fn open_window(id: WindowId, desc: &WindowDesc) {
    let Some(sh) = shell() else { return };
    let frame = cgrect(0.0, 0.0, desc.width as f64, desc.height as f64);
    // titled 1, closable 2, miniaturizable 4, resizable 8; utility 16, non-activating 128.
    let (class_name, style): (&str, usize) = if desc.panel { ("NSPanel", 1 | 2 | 8 | 16 | 128) } else { ("NSWindow", 1 | 2 | 4 | 8) };
    let window: Id = msg0(class(class_name), "alloc");
    let window: Id = msg4(window, "initWithContentRect:styleMask:backing:defer:", frame, style, 2usize, false);
    let _: () = msg1(window, "setReleasedWhenClosed:", false);
    let _: () = msg1(window, "setTitle:", nsstr(&desc.title));
    let _: () = msg1(window, "setContentMinSize:", CGSize { w: desc.min_width as f64, h: desc.min_height as f64 });
    let dark = is_dark();
    let _: () = msg1(window, "setBackgroundColor:", nscolor(Theme::dark().window));
    if desc.panel {
        let _: () = msg1(window, "setFloatingPanel:", true);
        let _: () = msg1(window, "setBecomesKeyOnlyIfNeeded:", true);
        let _: () = msg1(window, "setHidesOnDeactivate:", false);
        // Join every Space and sit beside full-screen apps.
        let _: () = msg1(window, "setCollectionBehavior:", (1usize << 0) | (1usize << 8));
    } else {
        let _: () = msg1(window, "setTitlebarAppearsTransparent:", true);
    }
    let view: Id = msg0(class("WikkeyView"), "alloc");
    let view: Id = msg1(view, "initWithFrame:", frame);
    let _: () = msg1(view, "setWantsLayer:", true);
    // 0 = never: the layer's contents are set by `present`, not by AppKit's drawing cycle.
    let _: () = msg1(view, "setLayerContentsRedrawPolicy:", 0isize);
    let area: Id = msg0(class("NSTrackingArea"), "alloc");
    // entered-and-exited 1, mouse-moved 2, active-always 0x80, in-visible-rect 0x200.
    let area: Id = msg4(area, "initWithRect:options:owner:userInfo:", frame, 0x283usize, view, NIL);
    let _: () = msg1(view, "addTrackingArea:", area);
    let _: () = msg1(window, "setContentView:", view);
    let _: () = msg1(window, "setDelegate:", sh.delegate);
    let _: () = msg0(window, "center");
    if !desc.autosave.is_empty() {
        let _: bool = msg1(window, "setFrameAutosaveName:", nsstr(&desc.autosave));
    }
    let _: bool = msg1(window, "makeFirstResponder:", view);
    sh.wins.push(Win {
        id,
        window,
        view,
        ui: Ui::new(sh.text.clone()),
        pixmap: Pixmap::new(1, 1),
        scale: 0.0,
        size: (0.0, 0.0),
        panel: desc.panel,
        capture: false,
        dirty: false,
        dark,
    });
    let i = sh.wins.len() - 1;
    if !desc.panel {
        let _: () = msg1(window, "makeKeyAndOrderFront:", NIL);
    }
    measure_view(i);
    pump(i);
}

fn default_key(role: Role) -> (&'static str, u16) {
    match role {
        Role::Quit => ("q", Mods::CMD),
        Role::Hide => ("h", Mods::CMD),
        Role::HideOthers => ("h", Mods::CMD | Mods::ALT),
        Role::Minimize => ("m", Mods::CMD),
        Role::Close => ("w", Mods::CMD),
        Role::FullScreen => ("f", Mods::CMD | Mods::CTRL),
        Role::Cut => ("x", Mods::CMD),
        Role::Copy => ("c", Mods::CMD),
        Role::Paste => ("v", Mods::CMD),
        Role::SelectAll => ("a", Mods::CMD),
        _ => ("", 0),
    }
}

unsafe fn build_menu(title: &str, items: &[MenuItem]) -> Id {
    let Some(sh) = shell() else { return NIL };
    let menu: Id = msg0(class("NSMenu"), "alloc");
    let menu: Id = msg1(menu, "initWithTitle:", nsstr(title));
    let _: () = msg1(menu, "setAutoenablesItems:", false);
    for it in items {
        if it.role == Role::Separator {
            let sep: Id = msg0(class("NSMenuItem"), "separatorItem");
            let _: () = msg1(menu, "addItem:", sep);
            continue;
        }
        let (action, target): (&str, Id) = match it.role {
            Role::About => ("orderFrontStandardAboutPanel:", nsapp()),
            Role::Hide => ("hide:", nsapp()),
            Role::HideOthers => ("hideOtherApplications:", nsapp()),
            Role::ShowAll => ("unhideAllApplications:", nsapp()),
            Role::Quit => ("terminate:", nsapp()),
            Role::Minimize => ("performMiniaturize:", NIL),
            Role::Zoom => ("performZoom:", NIL),
            Role::Close => ("performClose:", NIL),
            Role::FullScreen => ("toggleFullScreen:", NIL),
            Role::Cut | Role::Copy | Role::Paste | Role::SelectAll => ("editAction:", sh.delegate),
            Role::None | Role::Separator => ("menuAction:", sh.delegate),
        };
        let (mut key, mut mods) = (it.key.as_str(), it.mods);
        if key.is_empty() {
            (key, mods) = default_key(it.role);
        }
        let item: Id = msg0(class("NSMenuItem"), "alloc");
        let item: Id = msg3(item, "initWithTitle:action:keyEquivalent:", nsstr(&it.title), sel(action), nsstr(key));
        let mut mask = 0usize;
        for (bit, flag) in [(Mods::CTRL, 1usize << 18), (Mods::SHIFT, 1 << 17), (Mods::ALT, 1 << 19), (Mods::CMD, 1 << 20)] {
            if mods & bit != 0 {
                mask |= flag;
            }
        }
        let _: () = msg1(item, "setKeyEquivalentModifierMask:", mask);
        let tag = match it.role {
            Role::Cut => 1,
            Role::Copy => 2,
            Role::Paste => 3,
            Role::SelectAll => 4,
            _ => it.id as isize,
        };
        let _: () = msg1(item, "setTag:", tag);
        let _: () = msg1(item, "setTarget:", target);
        let _: () = msg1(item, "setState:", if it.checked { 1isize } else { 0 });
        let _: () = msg1(item, "setEnabled:", !it.disabled);
        if !it.submenu.is_empty() {
            let sub = build_menu(&it.title, &it.submenu);
            let _: () = msg1(item, "setSubmenu:", sub);
            let _: () = msg0(sub, "release");
        }
        let _: () = msg1(menu, "addItem:", item);
        let _: () = msg0(item, "release");
    }
    menu
}

unsafe fn set_menu_bar(menus: &[Menu]) {
    let bar: Id = msg0(class("NSMenu"), "alloc");
    let bar: Id = msg1(bar, "initWithTitle:", nsstr("Main"));
    for m in menus {
        let item: Id = msg0(class("NSMenuItem"), "alloc");
        let item: Id = msg3(item, "initWithTitle:action:keyEquivalent:", nsstr(&m.title), std::ptr::null::<c_void>(), nsstr(""));
        let sub = build_menu(&m.title, &m.items);
        let _: () = msg1(item, "setSubmenu:", sub);
        if m.title == "Window" {
            let _: () = msg1(nsapp(), "setWindowsMenu:", sub);
        }
        let _: () = msg0(sub, "release");
        let _: () = msg1(bar, "addItem:", item);
        let _: () = msg0(item, "release");
    }
    let _: () = msg1(nsapp(), "setMainMenu:", bar);
    let _: () = msg0(bar, "release");
}

/// The menu-bar mark: a keycap with a W, drawn with the keycap lettering.
unsafe fn status_image() -> Id {
    let scale = 2.0f32;
    let mut p = Pixmap::new(44, 36);
    let ink = rgb(0x000000);
    let all = Rect::EVERYTHING;
    p.stroke_rect(rect(3.0, 5.0, 38.0, 27.0), 7.0, 2.6, ink, all);
    let w = legend::width("W", 13.0);
    legend::draw(&mut p, "W", 22.0 - w / 2.0, 25.5, 13.0, 0.19, ink, all);
    let data = CFDataCreate(std::ptr::null(), p.data.as_ptr(), p.data.len() as isize);
    let provider = CGDataProviderCreateWithCFData(data);
    let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    let image = CGImageCreate(p.w, p.h, 8, 32, p.w * 4, space, 1, provider, std::ptr::null(), false, 0);
    let ns: Id = msg0(class("NSImage"), "alloc");
    let ns: Id = msg2(ns, "initWithCGImage:size:", image as Id, CGSize { w: (p.w as f32 / scale) as f64, h: (p.h as f32 / scale) as f64 });
    let _: () = msg1(ns, "setTemplate:", true);
    CGImageRelease(image);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    CFRelease(data);
    ns
}

unsafe fn set_status_menu(items: &[MenuItem]) {
    let Some(sh) = shell() else { return };
    if sh.status_item.is_null() {
        let bar: Id = msg0(class("NSStatusBar"), "systemStatusBar");
        let item: Id = msg1(bar, "statusItemWithLength:", -1.0f64);
        sh.status_item = msg0(item, "retain");
        let button: Id = msg0(item, "button");
        let image = status_image();
        let _: () = msg1(button, "setImage:", image);
        let _: () = msg0(image, "release");
        let _: () = msg1(button, "setToolTip:", nsstr("Wikkey"));
    }
    let menu = build_menu("Wikkey", items);
    let _: () = msg1(sh.status_item, "setMenu:", menu);
    let _: () = msg0(menu, "release");
}

// ---- callbacks from AppKit -----------------------------------------------------------------

extern "C" fn yes(_: Id, _: Sel) -> bool {
    true
}
extern "C" fn yes1(_: Id, _: Sel, _: Id) -> bool {
    true
}
extern "C" fn no1(_: Id, _: Sel, _: Id) -> bool {
    false
}
extern "C" fn nothing1(_: Id, _: Sel, _: Sel) {}

const DOWN: u8 = 0;
const UP: u8 = 1;
const MOVE: u8 = 2;
const RIGHT: u8 = 3;
const EXIT: u8 = 4;

unsafe fn mouse(view: Id, event: Id, kind: u8) {
    let Some(i) = win_index(view) else { return };
    let p: CGPoint = msg0(event, "locationInWindow");
    let p: CGPoint = msg2(view, "convertPoint:fromView:", p, NIL);
    let clicks: isize = if kind == DOWN { msg0(event, "clickCount") } else { 0 };
    let flags: usize = msg0(event, "modifierFlags");
    let Some(sh) = shell() else { return };
    if std::env::var_os("WIKKEY_TRACE").is_some() {
        eprintln!("mouse kind {kind} at {:.0},{:.0} busy {}", p.x, p.y, sh.busy);
    }
    let input = &mut sh.wins[i].ui.input;
    input.mouse = pt(p.x as f32, p.y as f32);
    input.mouse_in = kind != EXIT;
    input.mods = mods_from_flags(flags);
    match kind {
        DOWN => {
            input.pressed = true;
            input.down = true;
            input.clicks = clicks.clamp(1, 3) as u8;
        }
        UP => {
            input.released = true;
            input.down = false;
        }
        RIGHT => input.right_pressed = true,
        _ => {}
    }
    pump(i);
}

extern "C" fn mouse_down(this: Id, _: Sel, e: Id) {
    unsafe { mouse(this, e, DOWN) }
}
extern "C" fn mouse_up(this: Id, _: Sel, e: Id) {
    unsafe { mouse(this, e, UP) }
}
extern "C" fn mouse_moved(this: Id, _: Sel, e: Id) {
    unsafe { mouse(this, e, MOVE) }
}
extern "C" fn right_mouse_down(this: Id, _: Sel, e: Id) {
    unsafe { mouse(this, e, RIGHT) }
}
extern "C" fn mouse_exited(this: Id, _: Sel, e: Id) {
    unsafe { mouse(this, e, EXIT) }
}

extern "C" fn scroll_wheel(this: Id, _: Sel, e: Id) {
    unsafe {
        let Some(i) = win_index(this) else { return };
        let mut dx: f64 = msg0(e, "scrollingDeltaX");
        let mut dy: f64 = msg0(e, "scrollingDeltaY");
        if !msg0::<bool>(e, "hasPreciseScrollingDeltas") {
            dx *= 12.0;
            dy *= 12.0;
        }
        let Some(sh) = shell() else { return };
        let input = &mut sh.wins[i].ui.input;
        input.scroll.x += dx as f32;
        input.scroll.y += dy as f32;
        pump(i);
    }
}

unsafe fn key_event(view: Id, event: Id, down: bool) -> bool {
    let Some(i) = win_index(view) else { return false };
    let code: u16 = msg0(event, "keyCode");
    let flags: usize = msg0(event, "modifierFlags");
    let repeat: bool = if down { msg0(event, "isARepeat") } else { false };
    let Some(sh) = shell() else { return false };
    let w = &mut sh.wins[i];
    let mods = mods_from_flags(flags);
    w.ui.input.mods = mods;
    w.ui.input.keys.push(KeyPress { key: Key::from_mac(code), down, repeat, mods });
    let capture = w.capture;
    if down && !capture {
        let events: Id = msg1(class("NSArray"), "arrayWithObject:", event);
        let _: () = msg1(view, "interpretKeyEvents:", events);
    }
    pump(i);
    capture
}

extern "C" fn key_down(this: Id, _: Sel, e: Id) {
    unsafe {
        key_event(this, e, true);
    }
}
extern "C" fn key_up(this: Id, _: Sel, e: Id) {
    unsafe {
        key_event(this, e, false);
    }
}
extern "C" fn perform_key_equivalent(this: Id, _: Sel, e: Id) -> bool {
    unsafe {
        // While the app records raw keys, shortcuts such as Command-Q are keys like any other.
        let Some(i) = win_index(this) else { return false };
        let Some(sh) = shell() else { return false };
        if !sh.wins[i].capture {
            return false;
        }
        let kind: usize = msg0(e, "type");
        if kind == 10 {
            key_event(this, e, true);
            return true;
        }
        false
    }
}
extern "C" fn flags_changed(this: Id, _: Sel, e: Id) {
    unsafe {
        let Some(i) = win_index(this) else { return };
        let code: u16 = msg0(e, "keyCode");
        let flags: usize = msg0(e, "modifierFlags");
        let Some(key) = Key::from_mac(code) else { return };
        let mods = mods_from_flags(flags);
        let down = if key == Key::CAPS_LOCK { flags & (1 << 16) != 0 } else { mods & key.mod_bit() != 0 };
        let Some(sh) = shell() else { return };
        let input = &mut sh.wins[i].ui.input;
        input.mods = mods;
        input.keys.push(KeyPress { key: Some(key), down, repeat: false, mods });
        pump(i);
    }
}
extern "C" fn insert_text(this: Id, _: Sel, text: Id) {
    unsafe {
        let Some(i) = win_index(this) else { return };
        let is_attributed: bool = msg1(text, "isKindOfClass:", class("NSAttributedString"));
        let s = if is_attributed { rust_str(msg0(text, "string")) } else { rust_str(text) };
        if let Some(sh) = shell() {
            sh.wins[i].ui.input.text.push_str(&s);
        }
    }
}
extern "C" fn set_frame_size(this: Id, cmd: Sel, size: CGSize) {
    unsafe {
        let sup = Super { receiver: this, class: class("NSView") };
        let f: unsafe extern "C" fn(*const Super, Sel, CGSize) = std::mem::transmute(objc_msgSendSuper as Imp);
        f(&sup, cmd, size);
        if let Some(i) = win_index(this) {
            measure_view(i);
            pump(i);
        }
    }
}
extern "C" fn backing_changed(this: Id, _: Sel) {
    unsafe {
        if let Some(i) = win_index(this) {
            measure_view(i);
            pump(i);
        }
    }
}

unsafe fn with_app(f: impl FnOnce(&mut dyn App, &mut Host)) {
    let Some(sh) = shell() else { return };
    if sh.busy {
        return;
    }
    f(sh.app.as_mut(), &mut sh.host);
    process_requests();
}

extern "C" fn menu_action(_: Id, _: Sel, sender: Id) {
    unsafe {
        let tag: isize = msg0(sender, "tag");
        with_app(|app, host| app.menu(tag as u32, host));
    }
}
extern "C" fn edit_action(_: Id, _: Sel, sender: Id) {
    unsafe {
        let tag: isize = msg0(sender, "tag");
        let command = match tag {
            1 => EditCommand::Cut,
            2 => EditCommand::Copy,
            3 => EditCommand::Paste(read_clipboard().unwrap_or_default()),
            _ => EditCommand::SelectAll,
        };
        let Some(sh) = shell() else { return };
        let key: Id = msg0(nsapp(), "keyWindow");
        if let Some(i) = sh.wins.iter().position(|w| w.window == key) {
            sh.wins[i].ui.input.commands.push(command);
            pump(i);
        }
    }
}
extern "C" fn animate(_: Id, _: Sel, _: Id) {
    unsafe {
        let Some(sh) = shell() else { return };
        let mut any = false;
        for i in 0..sh.wins.len() {
            if shell().is_some_and(|s| s.wins[i].ui.wants_animation()) {
                any = true;
                pump(i);
            }
        }
        if !any {
            set_animation(false);
        }
    }
}
/// Set by SIGTERM, SIGINT and SIGHUP so that the app quits the ordinary way, which
/// gives it the chance to put the keyboard back as it was.
static ASKED_TO_QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn on_signal(_: i32) {
    ASKED_TO_QUIT.store(true, std::sync::atomic::Ordering::SeqCst);
}

unsafe fn watch_signals() {
    extern "C" {
        fn signal(signum: i32, handler: extern "C" fn(i32)) -> usize;
    }
    for signum in [1, 2, 15] {
        signal(signum, on_signal);
    }
}

extern "C" fn tick(_: Id, _: Sel, _: Id) {
    unsafe {
        if ASKED_TO_QUIT.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let _: () = msg1(nsapp(), "terminate:", NIL);
            return;
        }
        with_app(|app, host| app.tick(host))
    }
}
extern "C" fn wake(_: Id, _: Sel, _: Id) {
    unsafe { with_app(|app, host| app.woke(host)) }
}
extern "C" fn app_activated(_: Id, _: Sel, note: Id) {
    unsafe {
        let info: Id = msg0(note, "userInfo");
        let running: Id = msg1(info, "objectForKey:", nsstr("NSWorkspaceApplicationKey"));
        let bundle = rust_str(msg0(running, "bundleIdentifier"));
        with_app(|app, host| app.front_app(&bundle, host));
    }
}
extern "C" fn window_should_close(_: Id, _: Sel, window: Id) -> bool {
    unsafe {
        let _: () = msg1(window, "orderOut:", NIL);
        if let Some(sh) = shell() {
            if let Some(id) = sh.wins.iter().find(|w| w.window == window).map(|w| w.id) {
                with_app(|app, host| app.window_closed(id, host));
            }
        }
        false
    }
}
extern "C" fn window_became_key(_: Id, _: Sel, note: Id) {
    unsafe {
        let window: Id = msg0(note, "object");
        let Some(sh) = shell() else { return };
        if let Some(i) = sh.wins.iter().position(|w| w.window == window) {
            pump(i);
        }
    }
}
extern "C" fn reopen(_: Id, _: Sel, _: Id, _visible: bool) -> bool {
    unsafe {
        let Some(sh) = shell() else { return true };
        if let Some(w) = sh.wins.iter().find(|w| !w.panel) {
            let _: () = msg1(w.window, "makeKeyAndOrderFront:", NIL);
        }
        true
    }
}
extern "C" fn will_terminate(_: Id, _: Sel, _: Id) {
    unsafe {
        if let Some(sh) = shell() {
            sh.app.quitting();
        }
    }
}

unsafe fn add(cls: Id, name: &str, imp: *const c_void, types: &CStr) {
    let ok = class_addMethod(cls, sel(name), imp, types.as_ptr());
    debug_assert!(ok, "could not add {name}");
}

unsafe fn make_classes() {
    let view = objc_allocateClassPair(class("NSView"), c"WikkeyView".as_ptr(), 0);
    add(view, "isFlipped", yes as *const c_void, c"c@:");
    add(view, "acceptsFirstResponder", yes as *const c_void, c"c@:");
    add(view, "acceptsFirstMouse:", yes1 as *const c_void, c"c@:@");
    add(view, "mouseDown:", mouse_down as *const c_void, c"v@:@");
    add(view, "mouseUp:", mouse_up as *const c_void, c"v@:@");
    add(view, "mouseMoved:", mouse_moved as *const c_void, c"v@:@");
    add(view, "mouseDragged:", mouse_moved as *const c_void, c"v@:@");
    add(view, "mouseExited:", mouse_exited as *const c_void, c"v@:@");
    add(view, "rightMouseDown:", right_mouse_down as *const c_void, c"v@:@");
    add(view, "scrollWheel:", scroll_wheel as *const c_void, c"v@:@");
    add(view, "keyDown:", key_down as *const c_void, c"v@:@");
    add(view, "keyUp:", key_up as *const c_void, c"v@:@");
    add(view, "flagsChanged:", flags_changed as *const c_void, c"v@:@");
    add(view, "performKeyEquivalent:", perform_key_equivalent as *const c_void, c"c@:@");
    add(view, "insertText:", insert_text as *const c_void, c"v@:@");
    add(view, "doCommandBySelector:", nothing1 as *const c_void, c"v@::");
    add(view, "setFrameSize:", set_frame_size as *const c_void, c"v@:{CGSize=dd}");
    add(view, "viewDidChangeBackingProperties", backing_changed as *const c_void, c"v@:");
    add(view, "viewDidChangeEffectiveAppearance", backing_changed as *const c_void, c"v@:");
    objc_registerClassPair(view);

    let delegate = objc_allocateClassPair(class("NSObject"), c"WikkeyDelegate".as_ptr(), 0);
    add(delegate, "menuAction:", menu_action as *const c_void, c"v@:@");
    add(delegate, "editAction:", edit_action as *const c_void, c"v@:@");
    add(delegate, "animate:", animate as *const c_void, c"v@:@");
    add(delegate, "tick:", tick as *const c_void, c"v@:@");
    add(delegate, "wake:", wake as *const c_void, c"v@:@");
    add(delegate, "appActivated:", app_activated as *const c_void, c"v@:@");
    add(delegate, "windowShouldClose:", window_should_close as *const c_void, c"c@:@");
    add(delegate, "windowDidBecomeKey:", window_became_key as *const c_void, c"v@:@");
    add(delegate, "applicationShouldHandleReopen:hasVisibleWindows:", reopen as *const c_void, c"c@:@c");
    add(delegate, "applicationWillTerminate:", will_terminate as *const c_void, c"v@:@");
    add(delegate, "applicationShouldTerminateAfterLastWindowClosed:", no1 as *const c_void, c"c@:@");
    add(delegate, "validateMenuItem:", yes1 as *const c_void, c"c@:@");
    objc_registerClassPair(delegate);
}

struct SendPtr(usize);
unsafe impl Send for SendPtr {}
unsafe impl Sync for SendPtr {}

/// The bundle identifier of the app in front.
pub fn front_app() -> String {
    unsafe {
        let ws: Id = msg0(class("NSWorkspace"), "sharedWorkspace");
        let app: Id = msg0(ws, "frontmostApplication");
        if app.is_null() {
            String::new()
        } else {
            rust_str(msg0(app, "bundleIdentifier"))
        }
    }
}

/// Starts the app and runs until it quits.
pub fn run(app: Box<dyn App>) -> ! {
    unsafe {
        let pool = objc_autoreleasePoolPush();
        let ns = nsapp();
        let _: bool = msg1(ns, "setActivationPolicy:", 0isize);
        // One dark look whatever the system is set to: menus, panels and dialogs follow it.
        let dark: Id = msg1(class("NSAppearance"), "appearanceNamed:", nsstr("NSAppearanceNameDarkAqua"));
        let _: () = msg1(ns, "setAppearance:", dark);
        make_classes();
        let delegate: Id = msg0(class("WikkeyDelegate"), "alloc");
        let delegate: Id = msg0(delegate, "init");
        let target = SendPtr(delegate as usize);
        let waker = Waker(Arc::new(move || {
            let pool = objc_autoreleasePoolPush();
            let _: () = msg3(target.0 as Id, "performSelectorOnMainThread:withObject:waitUntilDone:", sel("wake:"), NIL, false);
            objc_autoreleasePoolPop(pool);
        }));
        let shell_box = Box::new(Shell {
            app,
            host: Host { requests: Vec::new(), waker, queries: Box::new(MacQueries) },
            wins: Vec::new(),
            delegate,
            text: text_system(),
            anim_timer: NIL,
            status_item: NIL,
            start: Instant::now(),
            busy: false,
        });
        SHELL = Box::into_raw(shell_box);
        let _: () = msg1(ns, "setDelegate:", delegate);

        let ws: Id = msg0(class("NSWorkspace"), "sharedWorkspace");
        let center: Id = msg0(ws, "notificationCenter");
        let _: () = msg4(center, "addObserver:selector:name:object:", delegate, sel("appActivated:"), nsstr("NSWorkspaceDidActivateApplicationNotification"), NIL);

        watch_signals();
        let timer: Id = msg5(class("NSTimer"), "timerWithTimeInterval:target:selector:userInfo:repeats:", 0.25f64, delegate, sel("tick:"), NIL, true);
        let run_loop: Id = msg0(class("NSRunLoop"), "currentRunLoop");
        let _: () = msg2(run_loop, "addTimer:forMode:", timer, NSRunLoopCommonModes);

        with_app(|app, host| app.start(host));
        let _: () = msg1(ns, "activateIgnoringOtherApps:", true);
        objc_autoreleasePoolPop(pool);
        let _: () = msg0(ns, "run");
    }
    std::process::exit(0)
}
