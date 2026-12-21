//! The Windows shell: windows, menus, the notification-area icon, timers and text, by
//! calling user32, gdi32 and their neighbours directly.
//!
//! Everything here runs on the thread that called `run`. The one exception is `Waker`,
//! which only posts a message to it.

use crate::canvas::{pt, rect, rgb, Color, Mask, Pixmap, Rect};
use crate::legend;
use crate::shell::{App, Host, Menu, MenuItem, Queries, Request, Role, Waker, WindowDesc};
use crate::ui::{EditCommand, KeyPress, TextSystem, Ui, Weight, WindowId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Instant;
use wikkey_core::{Key, Mods};

type Handle = *mut c_void;
type WindowProc = unsafe extern "system" fn(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
type EventProc = unsafe extern "system" fn(hook: Handle, event: u32, hwnd: Handle, object: i32, child: i32, thread: u32, time: u32);

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct WinPoint {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct WinRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct WinSize {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct Msg {
    hwnd: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: WinPoint,
}

/// WNDCLASSEXW.
#[repr(C)]
struct WindowClass {
    size: u32,
    style: u32,
    proc: WindowProc,
    class_extra: i32,
    window_extra: i32,
    instance: Handle,
    icon: Handle,
    cursor: Handle,
    background: Handle,
    menu_name: *const u16,
    class_name: *const u16,
    small_icon: Handle,
}

/// BITMAPINFOHEADER.
#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_per_meter: i32,
    y_per_meter: i32,
    colors_used: u32,
    colors_important: u32,
}

/// BITMAPINFO. A 32-bit picture has no colour table; the room for one is never read.
#[repr(C)]
struct BitmapInfo {
    header: BitmapHeader,
    colors: [u32; 3],
}

impl BitmapInfo {
    /// 32 bits a pixel, top row first.
    fn new(w: i32, h: i32) -> BitmapInfo {
        BitmapInfo {
            header: BitmapHeader {
                size: std::mem::size_of::<BitmapHeader>() as u32,
                width: w,
                height: -h,
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                x_per_meter: 0,
                y_per_meter: 0,
                colors_used: 0,
                colors_important: 0,
            },
            colors: [0; 3],
        }
    }
}

/// PAINTSTRUCT.
#[repr(C)]
struct Paint {
    dc: Handle,
    erase: i32,
    rect: WinRect,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

/// TRACKMOUSEEVENT.
#[repr(C)]
struct TrackMouse {
    size: u32,
    flags: u32,
    hwnd: Handle,
    hover_time: u32,
}

/// MINMAXINFO.
#[repr(C)]
struct MinMax {
    reserved: WinPoint,
    max_size: WinPoint,
    max_position: WinPoint,
    min_track: WinPoint,
    max_track: WinPoint,
}

/// MONITORINFO.
#[repr(C)]
struct MonitorInfo {
    size: u32,
    monitor: WinRect,
    work: WinRect,
    flags: u32,
}

/// WINDOWPLACEMENT.
#[repr(C)]
struct Placement {
    length: u32,
    flags: u32,
    show: u32,
    min_position: WinPoint,
    max_position: WinPoint,
    normal: WinRect,
}

/// TEXTMETRICW.
#[repr(C)]
struct TextMetric {
    height: i32,
    ascent: i32,
    descent: i32,
    internal_leading: i32,
    external_leading: i32,
    average_width: i32,
    max_width: i32,
    weight: i32,
    overhang: i32,
    aspect_x: i32,
    aspect_y: i32,
    first_char: u16,
    last_char: u16,
    default_char: u16,
    break_char: u16,
    italic: u8,
    underlined: u8,
    struck_out: u8,
    pitch_and_family: u8,
    char_set: u8,
}

/// ICONINFO.
#[repr(C)]
struct IconInfo {
    icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    mask: Handle,
    color: Handle,
}

#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

/// NOTIFYICONDATAW, in its full present-day form.
#[repr(C)]
struct NotifyIcon {
    size: u32,
    hwnd: Handle,
    id: u32,
    flags: u32,
    callback_message: u32,
    icon: Handle,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: Guid,
    balloon_icon: Handle,
}

/// OPENFILENAMEW.
#[repr(C)]
struct OpenFileName {
    size: u32,
    owner: Handle,
    instance: Handle,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    default_extension: *const u16,
    custom_data: isize,
    hook: *const c_void,
    template_name: *const u16,
    reserved_pointer: *mut c_void,
    reserved: u32,
    flags_ex: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(class: *const WindowClass) -> u16;
    fn CreateWindowExW(
        ex_style: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: Handle,
        menu: Handle,
        instance: Handle,
        param: *mut c_void,
    ) -> Handle;
    fn DefWindowProcW(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
    fn GetMessageW(msg: *mut Msg, hwnd: Handle, first: u32, last: u32) -> i32;
    fn TranslateMessage(msg: *const Msg) -> i32;
    fn DispatchMessageW(msg: *const Msg) -> isize;
    fn PostMessageW(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn GetMessageTime() -> i32;
    fn SetTimer(hwnd: Handle, id: usize, ms: u32, proc: *const c_void) -> usize;
    fn KillTimer(hwnd: Handle, id: usize) -> i32;
    fn ShowWindow(hwnd: Handle, command: i32) -> i32;
    fn IsWindowVisible(hwnd: Handle) -> i32;
    fn IsIconic(hwnd: Handle) -> i32;
    fn IsZoomed(hwnd: Handle) -> i32;
    fn SetForegroundWindow(hwnd: Handle) -> i32;
    fn GetForegroundWindow() -> Handle;
    fn GetActiveWindow() -> Handle;
    fn GetClientRect(hwnd: Handle, rect: *mut WinRect) -> i32;
    fn GetWindowRect(hwnd: Handle, rect: *mut WinRect) -> i32;
    fn SetWindowPos(hwnd: Handle, after: Handle, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn AdjustWindowRectEx(rect: *mut WinRect, style: u32, menu: i32, ex_style: u32) -> i32;
    fn GetWindowPlacement(hwnd: Handle, placement: *mut Placement) -> i32;
    fn SetWindowPlacement(hwnd: Handle, placement: *const Placement) -> i32;
    fn MonitorFromWindow(hwnd: Handle, flags: u32) -> Handle;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfo) -> i32;
    fn GetDC(hwnd: Handle) -> Handle;
    fn ReleaseDC(hwnd: Handle, dc: Handle) -> i32;
    fn BeginPaint(hwnd: Handle, paint: *mut Paint) -> Handle;
    fn EndPaint(hwnd: Handle, paint: *const Paint) -> i32;
    fn SetCapture(hwnd: Handle) -> Handle;
    fn ReleaseCapture() -> i32;
    fn TrackMouseEvent(track: *mut TrackMouse) -> i32;
    fn GetKeyState(vk: i32) -> i16;
    fn VkKeyScanW(unit: u16) -> i16;
    fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
    fn GetDoubleClickTime() -> u32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn GetCursorPos(point: *mut WinPoint) -> i32;
    fn LoadCursorW(instance: Handle, name: *const u16) -> Handle;
    fn CreateMenu() -> Handle;
    fn CreatePopupMenu() -> Handle;
    fn AppendMenuW(menu: Handle, flags: u32, id: usize, text: *const u16) -> i32;
    fn DestroyMenu(menu: Handle) -> i32;
    fn SetMenu(hwnd: Handle, menu: Handle) -> i32;
    fn GetMenu(hwnd: Handle) -> Handle;
    fn TrackPopupMenu(menu: Handle, flags: u32, x: i32, y: i32, reserved: i32, hwnd: Handle, rect: *const WinRect) -> i32;
    fn OpenClipboard(owner: Handle) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn GetClipboardData(format: u32) -> Handle;
    fn SetClipboardData(format: u32, memory: Handle) -> Handle;
    fn CreateIconIndirect(info: *const IconInfo) -> Handle;
    fn DestroyIcon(icon: Handle) -> i32;
    fn SetWinEventHook(first: u32, last: u32, module: Handle, proc: EventProc, process: u32, thread: u32, flags: u32) -> Handle;
    fn GetWindowThreadProcessId(hwnd: Handle, process: *mut u32) -> u32;
    fn SetProcessDPIAware() -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: Handle) -> Handle;
    fn CreateDIBSection(dc: Handle, info: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: Handle, offset: u32) -> Handle;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bits_per_pixel: u32, bits: *const c_void) -> Handle;
    fn SelectObject(dc: Handle, object: Handle) -> Handle;
    fn DeleteObject(object: Handle) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike_out: u32,
        char_set: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> Handle;
    fn GetTextMetricsW(dc: Handle, metric: *mut TextMetric) -> i32;
    fn GetTextExtentPoint32W(dc: Handle, text: *const u16, len: i32, size: *mut WinSize) -> i32;
    fn TextOutW(dc: Handle, x: i32, y: i32, text: *const u16, len: i32) -> i32;
    fn SetTextColor(dc: Handle, color: u32) -> u32;
    fn SetBkMode(dc: Handle, mode: i32) -> i32;
    fn SetTextAlign(dc: Handle, align: u32) -> u32;
    fn GdiFlush() -> i32;
    fn SetDIBitsToDevice(
        dc: Handle,
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        source_x: i32,
        source_y: i32,
        first_line: u32,
        lines: u32,
        bits: *const c_void,
        info: *const BitmapInfo,
        usage: u32,
    ) -> i32;
    fn GetDeviceCaps(dc: Handle, index: i32) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Handle;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *const c_void;
    fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
    fn GlobalLock(memory: Handle) -> *mut c_void;
    fn GlobalUnlock(memory: Handle) -> i32;
    fn GlobalFree(memory: Handle) -> Handle;
    fn GlobalSize(memory: Handle) -> usize;
    fn OpenProcess(access: u32, inherit: i32, process: u32) -> Handle;
    fn CloseHandle(handle: Handle) -> i32;
    fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, len: *mut u32) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(message: u32, data: *const NotifyIcon) -> i32;
    fn ShellExecuteW(hwnd: Handle, verb: *const u16, file: *const u16, parameters: *const u16, directory: *const u16, show: i32) -> Handle;
}

#[link(name = "comdlg32")]
extern "system" {
    fn GetOpenFileNameW(dialog: *mut OpenFileName) -> i32;
    fn GetSaveFileNameW(dialog: *mut OpenFileName) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(key: Handle, subkey: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: Handle, attribute: u32, value: *const c_void, size: u32) -> i32;
}

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_CAPTION: u32 = 0x00C0_0000;
const WS_SYSMENU: u32 = 0x0008_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const CW_USEDEFAULT: i32 = i32::MIN;

const WM_NULL: u32 = 0x0000;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_ENDSESSION: u32 = 0x0016;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_MOUSEACTIVATE: u32 = 0x0021;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_KEYDOWN: u32 = 0x0100;
const WM_KEYUP: u32 = 0x0101;
const WM_CHAR: u32 = 0x0102;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSKEYUP: u32 = 0x0105;
const WM_COMMAND: u32 = 0x0111;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONDOWN: u32 = 0x0204;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEHWHEEL: u32 = 0x020E;
const WM_ENTERMENULOOP: u32 = 0x0211;
const WM_EXITMENULOOP: u32 = 0x0212;
const WM_SIZING: u32 = 0x0214;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_MOVING: u32 = 0x0216;
const WM_EXITSIZEMOVE: u32 = 0x0232;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
/// Private messages to the hidden window: another thread used the `Waker`, something
/// happened at the notification-area icon, a menu has closed.
const MSG_WAKE: u32 = 0x8000 + 1;
const MSG_TRAY: u32 = 0x8000 + 2;
const MSG_MENUS: u32 = 0x8000 + 3;

const TIMER_TICK: usize = 1;
const TIMER_ANIMATE: usize = 2;

const SW_HIDE: i32 = 0;
const SW_SHOWMAXIMIZED: i32 = 3;
const SW_SHOWNOACTIVATE: i32 = 4;
const SW_SHOW: i32 = 5;
const SW_MINIMIZE: i32 = 6;
const SW_RESTORE: i32 = 9;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;

const MF_GRAYED: u32 = 0x0001;
const MF_CHECKED: u32 = 0x0008;
const MF_POPUP: u32 = 0x0010;
const MF_SEPARATOR: u32 = 0x0800;
/// Command numbers of menu-bar items and of the icon's menu start here.
const BAR_BASE: usize = 0x1000;
const TRAY_BASE: usize = 0x8000;

const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;

const VK_PAUSE: u32 = 0x13;
const VK_NUM_LOCK: u32 = 0x90;
const CF_UNICODETEXT: u32 = 13;
/// HKEY_CURRENT_USER.
const CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn from_wide(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

// ---- text ----------------------------------------------------------------------------------

#[derive(Copy, Clone)]
struct Face {
    font: Handle,
    ascent: i32,
    height: i32,
}

/// A piece of text drawn once: how much of each pixel it covers, and where its left end
/// and its baseline lie in that picture.
struct Run {
    mask: Mask,
    left: i32,
    above: i32,
}

/// The picture GDI draws text into.
#[derive(Copy, Clone)]
struct Board {
    bitmap: Handle,
    bits: *mut u32,
    w: i32,
    h: i32,
}

type RunKey = (String, i32, Weight);

/// Text by GDI: Segoe UI drawn white on black with smooth grey edges, the grey then used
/// as coverage for the colour that was asked for.
struct WinText {
    dc: Handle,
    faces: RefCell<HashMap<(i32, Weight), Face>>,
    widths: RefCell<HashMap<RunKey, i32>>,
    runs: RefCell<HashMap<RunKey, Rc<Run>>>,
    board: Cell<Board>,
    target: Cell<*mut Pixmap>,
    /// Pixels per point of the window being laid out or drawn. Widths are measured in the
    /// pixels they will be drawn in, because GDI fits letters to the pixel grid.
    scale: Cell<f32>,
}

/// Height of the letters in pixels.
fn pixels(size: f32, scale: f32) -> i32 {
    ((size * scale).round() as i32).max(1)
}

impl WinText {
    fn new() -> WinText {
        let dc = unsafe {
            let dc = CreateCompatibleDC(null_mut());
            SetBkMode(dc, 1);
            SetTextColor(dc, 0x00FF_FFFF);
            // 24 = the y given to TextOut is the baseline.
            SetTextAlign(dc, 24);
            dc
        };
        WinText {
            dc,
            faces: RefCell::new(HashMap::new()),
            widths: RefCell::new(HashMap::new()),
            runs: RefCell::new(HashMap::new()),
            board: Cell::new(Board { bitmap: null_mut(), bits: null_mut(), w: 0, h: 0 }),
            target: Cell::new(null_mut()),
            scale: Cell::new(1.0),
        }
    }

    fn set_scale(&self, scale: f32) {
        self.scale.set(if scale > 0.0 { scale } else { 1.0 });
    }

    unsafe fn face(&self, px: i32, weight: Weight) -> Option<Face> {
        let face = *self.faces.borrow_mut().entry((px, weight)).or_insert_with(|| {
            let heavy = if weight == Weight::Medium { 600 } else { 400 };
            // A negative height is the height of the letters, not of the line. 1 = any
            // character set, 4 = smooth edges in grey, not in colours.
            let font = CreateFontW(-px, 0, 0, 0, heavy, 0, 0, 0, 1, 0, 0, 4, 0, wide("Segoe UI").as_ptr());
            let mut metric: TextMetric = std::mem::zeroed();
            if !font.is_null() {
                SelectObject(self.dc, font);
                GetTextMetricsW(self.dc, &mut metric);
            }
            Face { font, ascent: metric.ascent, height: metric.height }
        });
        (!face.font.is_null()).then_some(face)
    }

    /// Width of the text in pixels.
    unsafe fn width(&self, text: &str, px: i32, weight: Weight) -> i32 {
        let key = (text.to_string(), px, weight);
        if let Some(found) = self.widths.borrow().get(&key) {
            return *found;
        }
        let Some(face) = self.face(px, weight) else { return 0 };
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut size = WinSize::default();
        SelectObject(self.dc, face.font);
        GetTextExtentPoint32W(self.dc, units.as_ptr(), units.len() as i32, &mut size);
        let mut widths = self.widths.borrow_mut();
        if widths.len() > 4000 {
            widths.clear();
        }
        widths.insert(key, size.cx);
        size.cx
    }

    /// The picture to draw into, at least this large.
    unsafe fn board(&self, w: i32, h: i32) -> Option<Board> {
        let old = self.board.get();
        if !old.bits.is_null() && old.w >= w && old.h >= h {
            return Some(old);
        }
        let (w, h) = (w.max(old.w).max(256), h.max(old.h).max(64));
        let mut bits: *mut c_void = null_mut();
        let bitmap = CreateDIBSection(self.dc, &BitmapInfo::new(w, h), 0, &mut bits, null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            return None;
        }
        SelectObject(self.dc, bitmap);
        if !old.bitmap.is_null() {
            DeleteObject(old.bitmap);
        }
        let board = Board { bitmap, bits: bits as *mut u32, w, h };
        self.board.set(board);
        Some(board)
    }

    unsafe fn run(&self, text: &str, px: i32, weight: Weight) -> Option<Rc<Run>> {
        let key = (text.to_string(), px, weight);
        if let Some(found) = self.runs.borrow().get(&key) {
            return Some(found.clone());
        }
        let face = self.face(px, weight)?;
        let units: Vec<u16> = text.encode_utf16().collect();
        // Room for strokes that reach past the letter's own box.
        let pad = 2 + px / 6;
        let w = (self.width(text, px, weight) + 2 * pad).min(8192);
        let h = (face.height + 2 * pad).min(8192);
        let board = self.board(w, h)?;
        let row = |y: i32| board.bits.add((y * board.w) as usize);
        // GDI may still be drawing: wait before touching the pixels, and before reading.
        GdiFlush();
        for y in 0..h {
            std::ptr::write_bytes(row(y), 0, w as usize);
        }
        SelectObject(self.dc, face.font);
        TextOutW(self.dc, pad, pad + face.ascent, units.as_ptr(), units.len() as i32);
        GdiFlush();
        let mut data = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            // White on black: any one channel is the coverage.
            data.extend(std::slice::from_raw_parts(row(y), w as usize).iter().map(|p| (p >> 8) as u8));
        }
        let run = Rc::new(Run { mask: Mask { w: w as usize, h: h as usize, data }, left: pad, above: pad + face.ascent });
        let mut runs = self.runs.borrow_mut();
        if runs.len() > 1500 {
            runs.clear();
        }
        runs.insert(key, run.clone());
        Some(run)
    }
}

impl TextSystem for WinText {
    fn measure(&self, text: &str, size: f32, weight: Weight) -> f32 {
        let scale = self.scale.get();
        unsafe { self.width(text, pixels(size, scale), weight) as f32 / scale }
    }
    fn begin(&self, pixmap: &mut Pixmap, scale: f32) {
        self.target.set(pixmap);
        self.set_scale(scale);
    }
    fn draw(&self, text: &str, x: f32, baseline: f32, size: f32, weight: Weight, color: Color, clip: Rect) {
        let target = self.target.get();
        if target.is_null() || text.is_empty() {
            return;
        }
        let scale = self.scale.get();
        unsafe {
            let Some(run) = self.run(text, pixels(size, scale), weight) else { return };
            let left = (x * scale).round() as i32 - run.left;
            let top = (baseline * scale).round() as i32 - run.above;
            (*target).mask(left, top, &run.mask, color, clip.scale(scale));
        }
    }
    fn end(&self) {
        self.target.set(null_mut());
    }
}

/// The system's text, for the headless renderer and the shell.
pub fn text_system() -> Rc<dyn TextSystem> {
    Rc::new(WinText::new())
}

// ---- menus as Windows shows them -----------------------------------------------------------

/// What choosing a menu item does.
#[derive(Copy, Clone, PartialEq, Debug)]
enum Act {
    App(u32),
    Role(Role),
}

/// One line of a menu.
#[derive(PartialEq, Debug)]
enum Line {
    Item { text: String, act: Act, checked: bool, disabled: bool, key: Option<(char, u8)> },
    Separator,
    Submenu { text: String, lines: Vec<Line> },
}

/// A menu item behind a command number, and its shortcut if it has one and is enabled.
struct Entry {
    act: Act,
    key: Option<(char, u8)>,
}

const CTRL: u8 = 1;
const ALT: u8 = 2;
const SHIFT: u8 = 4;

/// Shortcut modifiers for Windows from `Mods` bits. Command is Ctrl here, and so is
/// Control: a shortcut that has both keeps only one Ctrl.
fn shortcut_mods(mods: u16) -> u8 {
    let mut out = 0;
    if mods & (Mods::CMD | Mods::CTRL | 0x99) != 0 {
        out |= CTRL;
    }
    if mods & (Mods::ALT | 0x44) != 0 {
        out |= ALT;
    }
    if mods & (Mods::SHIFT | 0x22) != 0 {
        out |= SHIFT;
    }
    out
}

/// The name of a shortcut's key. Keys without a character use the numbers that macOS
/// menus use for them, so one menu description serves both systems.
fn key_name(c: char) -> String {
    match c {
        '\r' | '\n' => "Enter".into(),
        '\t' => "Tab".into(),
        ' ' => "Space".into(),
        '\u{1b}' => "Esc".into(),
        '\u{8}' => "Backspace".into(),
        '\u{7f}' => "Del".into(),
        '\u{F700}' => "Up".into(),
        '\u{F701}' => "Down".into(),
        '\u{F702}' => "Left".into(),
        '\u{F703}' => "Right".into(),
        '\u{F704}'..='\u{F71B}' => format!("F{}", c as u32 - 0xF703),
        _ => c.to_uppercase().collect(),
    }
}

/// The virtual key of a shortcut's key where no layout is needed to tell.
fn fixed_vk(c: char) -> Option<u32> {
    Some(match c {
        'a'..='z' => c as u32 - 32,
        '0'..='9' => c as u32,
        '\r' | '\n' => 0x0D,
        '\t' => 0x09,
        ' ' => 0x20,
        '\u{1b}' => 0x1B,
        '\u{8}' => 0x08,
        '\u{7f}' => 0x2E,
        '\u{F700}' => 0x26,
        '\u{F701}' => 0x28,
        '\u{F702}' => 0x25,
        '\u{F703}' => 0x27,
        '\u{F704}'..='\u{F71B}' => 0x70 + (c as u32 - 0xF704),
        _ => return None,
    })
}

fn shortcut_text(c: char, mods: u8) -> String {
    let mut s = String::new();
    for (bit, name) in [(CTRL, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+")] {
        if mods & bit != 0 {
            s.push_str(name);
        }
    }
    s + &key_name(c)
}

/// Shortcuts of the standard items when the app gives none.
fn default_key(role: Role) -> (&'static str, u16) {
    match role {
        Role::Quit => ("q", Mods::CMD),
        Role::Close => ("w", Mods::CMD),
        Role::Cut => ("x", Mods::CMD),
        Role::Copy => ("c", Mods::CMD),
        Role::Paste => ("v", Mods::CMD),
        Role::SelectAll => ("a", Mods::CMD),
        _ => ("", 0),
    }
}

/// An ampersand in a menu text would underline the next letter.
fn menu_title(title: &str) -> String {
    title.replace('&', "&&")
}

/// Menu items as lines for Windows: the items that only macOS has are left out, and so
/// are separators that would then stand at an end or beside each other.
fn lines(items: &[MenuItem]) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for item in items {
        match item.role {
            Role::Separator => {
                if !matches!(out.last(), None | Some(Line::Separator)) {
                    out.push(Line::Separator);
                }
                continue;
            }
            Role::About | Role::Hide | Role::HideOthers | Role::ShowAll | Role::Zoom | Role::FullScreen => continue,
            _ => {}
        }
        if !item.submenu.is_empty() {
            let inner = lines(&item.submenu);
            if !inner.is_empty() {
                out.push(Line::Submenu { text: menu_title(&item.title), lines: inner });
            }
            continue;
        }
        let (mut key, mut mods) = (item.key.as_str(), item.mods);
        if key.is_empty() {
            (key, mods) = default_key(item.role);
        }
        // A capital letter means the letter with Shift, as it does in macOS menus.
        let key = key.chars().next().map(|c| {
            let shift = if c.is_uppercase() { SHIFT } else { 0 };
            (c.to_lowercase().next().unwrap_or(c), shortcut_mods(mods) | shift)
        });
        let mut text = menu_title(&item.title);
        if let Some((c, m)) = key {
            text.push('\t');
            text.push_str(&shortcut_text(c, m));
        }
        let act = if item.role == Role::None { Act::App(item.id) } else { Act::Role(item.role) };
        out.push(Line::Item { text, act, checked: item.checked, disabled: item.disabled, key });
    }
    if matches!(out.last(), Some(Line::Separator)) {
        out.pop();
    }
    out
}

/// The menu bar: one submenu for every menu that has something to show.
fn bar_lines(menus: &[Menu]) -> Vec<Line> {
    let shown = menus.iter().map(|m| (m, lines(&m.items))).filter(|(_, inner)| !inner.is_empty());
    shown.map(|(m, inner)| Line::Submenu { text: menu_title(&m.title), lines: inner }).collect()
}

/// Builds the system's menu. Each item gets the command number `base` plus its place in
/// `entries`.
unsafe fn make_menu(lines: &[Line], popup: bool, base: usize, entries: &mut Vec<Entry>) -> Handle {
    let menu = if popup { CreatePopupMenu() } else { CreateMenu() };
    if menu.is_null() {
        return menu;
    }
    for line in lines {
        match line {
            Line::Separator => {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            Line::Submenu { text, lines } => {
                let sub = make_menu(lines, true, base, entries);
                if !sub.is_null() && AppendMenuW(menu, MF_POPUP, sub as usize, wide(text).as_ptr()) == 0 {
                    DestroyMenu(sub);
                }
            }
            Line::Item { text, act, checked, disabled, key } => {
                let flags = if *checked { MF_CHECKED } else { 0 } | if *disabled { MF_GRAYED } else { 0 };
                AppendMenuW(menu, flags, base + entries.len(), wide(text).as_ptr());
                entries.push(Entry { act: *act, key: key.filter(|_| !*disabled) });
            }
        }
    }
    menu
}

// ---- small things without the system -------------------------------------------------------

/// The scan code of a key message in the form the key table uses: 0xE0xx for extended keys.
fn message_scan(vk: u32, scan: u16, extended: bool) -> u16 {
    match (vk, scan, extended) {
        // Pause and Num Lock share scan code 0x45; the virtual key tells them apart.
        (VK_PAUSE, _, _) => 0x45,
        (VK_NUM_LOCK, _, _) => 0xE045,
        // Right Shift is never an extended key, whatever the message says.
        (_, 0x36, _) => 0x36,
        // Pause with Control held arrives as Break, Print Screen with Alt held as SysRq.
        (_, 0x46, true) => 0x45,
        (_, 0x54, _) => 0xE037,
        (_, code, true) => 0xE000 | code,
        (_, code, false) => code,
    }
}

/// The last press of the left button, for counting double and triple clicks.
#[derive(Copy, Clone, Default)]
struct Click {
    time: u32,
    x: i32,
    y: i32,
    count: u8,
}

/// The count of a press: one more than the last if it follows it closely in time and place.
fn click_count(last: Click, time: u32, x: i32, y: i32, within_ms: u32, reach: (i32, i32)) -> u8 {
    let quick = time.wrapping_sub(last.time) <= within_ms;
    let near = (x - last.x).abs() <= reach.0 && (y - last.y).abs() <= reach.1;
    if last.count > 0 && quick && near {
        (last.count + 1).min(3)
    } else {
        1
    }
}

/// The program's file name from its full path, in small letters: "notepad.exe".
fn exe_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase()
}

/// A name a file dialog accepts: one forbidden character and it would not open at all.
fn file_name(name: &str) -> String {
    name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect()
}

/// Text for the clipboard: lines end the Windows way, and a zero ends the text.
fn clipboard_units(text: &str) -> Vec<u16> {
    let mut out = String::with_capacity(text.len() + 8);
    let mut last = ' ';
    for c in text.chars() {
        if c == '\n' && last != '\r' {
            out.push('\r');
        }
        out.push(c);
        last = c;
    }
    wide(&out)
}

/// Where a window's place is kept between runs.
fn placement_path(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    Some(PathBuf::from(base).join("Wikkey").join("windows").join(format!("{safe}.txt")))
}

fn placement_text(normal: WinRect, maximized: bool) -> String {
    format!("{} {} {} {} {}\n", normal.left, normal.top, normal.right, normal.bottom, maximized as i32)
}

fn parse_placement(text: &str) -> Option<(WinRect, bool)> {
    let numbers: Vec<i32> = text.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [left, top, right, bottom, maximized] = numbers[..] else { return None };
    (right - left >= 50 && bottom - top >= 50).then_some((WinRect { left, top, right, bottom }, maximized != 0))
}

/// The notification-area mark: a keycap with a W, drawn with the keycap lettering.
fn tray_pixmap(size: usize, ink: Color) -> Pixmap {
    let unit = size as f32 / 16.0;
    let mut p = Pixmap::new(size, size);
    let all = Rect::EVERYTHING;
    // The outline lies inside its rectangle: on whole pixels it comes out sharp.
    p.stroke_rect(rect(0.0, (2.0 * unit).round(), size as f32, (12.0 * unit).round()), 2.5 * unit, (1.1 * unit).max(1.0), ink, all);
    let letter = 5.5 * unit;
    let w = legend::width("W", letter);
    legend::draw(&mut p, "W", size as f32 / 2.0 - w / 2.0, 11.0 * unit, letter, 0.19, ink, all);
    p
}

// ---- the shell -----------------------------------------------------------------------------

struct Win {
    id: WindowId,
    hwnd: Handle,
    ui: Ui,
    pixmap: Pixmap,
    /// The picture as Windows takes it: one number a pixel, blue lowest.
    frame: Vec<u32>,
    frame_size: (usize, usize),
    scale: f32,
    size: (f32, f32),
    min: (f32, f32),
    panel: bool,
    autosave: String,
    capture: bool,
    dirty: bool,
    /// Windows has been asked to say when the pointer leaves.
    tracking: bool,
    /// The first half of a character that arrives as two messages.
    high: u16,
    click: Click,
    /// The window was maximized when it was last closed.
    maximize: bool,
}

struct Tray {
    icon: Handle,
    menu: Handle,
    entries: Vec<Entry>,
    /// Items the app has set that the menu does not show yet.
    waiting: Option<Vec<MenuItem>>,
    shown: bool,
    open: bool,
    /// The taskbar is light, so the mark is dark.
    light: bool,
}

struct Shell {
    app: Box<dyn App>,
    host: Host,
    wins: Vec<Win>,
    text: Rc<WinText>,
    hidden: Handle,
    instance: Handle,
    start: Instant,
    busy: bool,
    dark: bool,
    animating: bool,
    quitting: bool,
    menus: Vec<Menu>,
    bar: Vec<Entry>,
    /// The windows do not show the app's latest menu bar yet.
    bar_stale: bool,
    /// How many menus are open. Menus are not rebuilt under the person's pointer.
    in_menu: u32,
    tray: Tray,
    taskbar_created: u32,
    dpi_for_window: Option<unsafe extern "system" fn(Handle) -> u32>,
    adjust_for_dpi: Option<unsafe extern "system" fn(*mut WinRect, u32, i32, u32, u32) -> i32>,
}

static mut SHELL: *mut Shell = null_mut();
/// The hidden window that owns timers, the clipboard and the icon, for other threads too.
static HIDDEN: AtomicUsize = AtomicUsize::new(0);

unsafe fn shell() -> Option<&'static mut Shell> {
    let p = SHELL;
    if p.is_null() {
        None
    } else {
        Some(&mut *p)
    }
}

unsafe fn win_index(hwnd: Handle) -> Option<usize> {
    shell()?.wins.iter().position(|w| w.hwnd == hwnd)
}

/// A function that newer systems have in user32 and older ones lack.
unsafe fn user32(name: &CStr) -> *const c_void {
    let module = GetModuleHandleW(wide("user32.dll").as_ptr());
    if module.is_null() {
        null()
    } else {
        GetProcAddress(module, name.as_ptr())
    }
}

/// Has Windows tell this program the true size of every screen, so nothing is drawn small
/// and stretched: per monitor where the system can, for the whole system where it cannot.
unsafe fn set_dpi_awareness() {
    let set = user32(c"SetProcessDpiAwarenessContext");
    if !set.is_null() {
        let set: unsafe extern "system" fn(isize) -> i32 = std::mem::transmute(set);
        // -4 = per monitor, second version; -3 = per monitor.
        if set(-4) != 0 || set(-3) != 0 {
            return;
        }
    }
    SetProcessDPIAware();
}

unsafe fn window_dpi(hwnd: Handle) -> u32 {
    if let Some(dpi) = shell().and_then(|sh| sh.dpi_for_window).map(|f| f(hwnd)).filter(|d| *d != 0) {
        return dpi;
    }
    let dc = GetDC(null_mut());
    if dc.is_null() {
        return 96;
    }
    // 88 = pixels per inch across.
    let dpi = GetDeviceCaps(dc, 88);
    ReleaseDC(null_mut(), dc);
    if dpi > 0 {
        dpi as u32
    } else {
        96
    }
}

fn styles(panel: bool) -> (u32, u32) {
    if panel {
        // A small titled window that floats above other apps and never takes the keyboard.
        (WS_CAPTION | WS_SYSMENU | WS_THICKFRAME, WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE)
    } else {
        (WS_OVERLAPPEDWINDOW, 0)
    }
}

/// The size of the whole window whose inside is `w` by `h` pixels.
unsafe fn outer_size(hwnd: Handle, panel: bool, w: i32, h: i32) -> (i32, i32) {
    let (style, ex_style) = styles(panel);
    let menu = (!GetMenu(hwnd).is_null()) as i32;
    let mut r = WinRect { left: 0, top: 0, right: w, bottom: h };
    match shell().and_then(|sh| sh.adjust_for_dpi) {
        Some(adjust) => adjust(&mut r, style, menu, ex_style, window_dpi(hwnd)),
        None => AdjustWindowRectEx(&mut r, style, menu, ex_style),
    };
    (r.right - r.left, r.bottom - r.top)
}

unsafe fn registry_number(subkey: &str, value: &str) -> Option<u32> {
    let mut data = 0u32;
    let mut size = 4u32;
    // 0x10 = only a 32-bit number is accepted.
    let status = RegGetValueW(CURRENT_USER as Handle, wide(subkey).as_ptr(), wide(value).as_ptr(), 0x10, null_mut(), &mut data as *mut u32 as *mut c_void, &mut size);
    (status == 0).then_some(data)
}

const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";

/// Whether apps are to be dark. Systems without the setting are light.
/// The app has one dark look whatever the system is set to, so its frames are dark too.
unsafe fn is_dark() -> bool {
    true
}

/// Whether the taskbar is light. Systems without the setting have a dark one.
unsafe fn taskbar_is_light() -> bool {
    registry_number(PERSONALIZE, "SystemUsesLightTheme") == Some(1)
}

/// Gives the window a dark title bar or a light one.
unsafe fn set_dark_frame(hwnd: Handle, dark: bool) {
    let on = dark as i32;
    let value = &on as *const i32 as *const c_void;
    // Attribute 20; it had the number 19 before Windows 10 version 2004.
    if DwmSetWindowAttribute(hwnd, 20, value, 4) != 0 {
        DwmSetWindowAttribute(hwnd, 19, value, 4);
    }
}

struct WinQueries;
impl Queries for WinQueries {
    fn window_visible(&self, id: WindowId) -> bool {
        unsafe {
            let Some(sh) = shell() else { return false };
            sh.wins.iter().find(|w| w.id == id).is_some_and(|w| IsWindowVisible(w.hwnd) != 0)
        }
    }
    fn clipboard(&self) -> Option<String> {
        unsafe { read_clipboard() }
    }
}

unsafe fn read_clipboard() -> Option<String> {
    if OpenClipboard(HIDDEN.load(SeqCst) as Handle) == 0 {
        return None;
    }
    let mut text = None;
    let memory = GetClipboardData(CF_UNICODETEXT);
    if !memory.is_null() {
        let units = GlobalLock(memory) as *const u16;
        if !units.is_null() {
            let max = GlobalSize(memory) / 2;
            let mut len = 0;
            while len < max && *units.add(len) != 0 {
                len += 1;
            }
            text = Some(String::from_utf16_lossy(std::slice::from_raw_parts(units, len)));
            GlobalUnlock(memory);
        }
    }
    CloseClipboard();
    text
}

unsafe fn write_clipboard(text: &str) {
    let units = clipboard_units(text);
    if OpenClipboard(HIDDEN.load(SeqCst) as Handle) == 0 {
        return;
    }
    EmptyClipboard();
    // 2 = memory that can be moved, as the clipboard asks.
    let memory = GlobalAlloc(2, units.len() * 2);
    if !memory.is_null() {
        let target = GlobalLock(memory) as *mut u16;
        if target.is_null() {
            GlobalFree(memory);
        } else {
            std::ptr::copy_nonoverlapping(units.as_ptr(), target, units.len());
            GlobalUnlock(memory);
            // The clipboard owns the memory from here on, unless it refuses it.
            if SetClipboardData(CF_UNICODETEXT, memory).is_null() {
                GlobalFree(memory);
            }
        }
    }
    CloseClipboard();
}

/// Modifier keys held as the message being handled was made, as `Mods` key bits.
unsafe fn held_mods() -> u16 {
    const KEYS: [(i32, u16); 8] = [(0xA2, 0x01), (0xA0, 0x02), (0xA4, 0x04), (0x5B, 0x08), (0xA3, 0x10), (0xA1, 0x20), (0xA5, 0x40), (0x5C, 0x80)];
    KEYS.iter().filter(|(vk, _)| GetKeyState(*vk) < 0).fold(0, |mods, (_, bit)| mods | bit)
}

unsafe fn measure(i: usize) {
    let Some(sh) = shell() else { return };
    let w = &mut sh.wins[i];
    let mut client = WinRect::default();
    GetClientRect(w.hwnd, &mut client);
    let scale = window_dpi(w.hwnd) as f32 / 96.0;
    let pw = (client.right - client.left).max(1) as usize;
    let ph = (client.bottom - client.top).max(1) as usize;
    if (pw, ph) != (w.pixmap.w, w.pixmap.h) || scale != w.scale {
        w.scale = scale;
        w.size = (pw as f32 / scale, ph as f32 / scale);
        w.pixmap = Pixmap::new(pw, ph);
    }
}

unsafe fn blit(dc: Handle, w: &Win) {
    let (pw, ph) = w.frame_size;
    if pw == 0 || ph == 0 || w.frame.len() != pw * ph {
        return;
    }
    let info = BitmapInfo::new(pw as i32, ph as i32);
    SetDIBitsToDevice(dc, 0, 0, pw as u32, ph as u32, 0, 0, 0, ph as u32, w.frame.as_ptr() as *const c_void, &info, 0);
}

/// Turns the pixmap into the form Windows takes and puts it on the screen. The copy is
/// kept, for when Windows asks for the window to be painted again.
unsafe fn present(w: &mut Win) {
    w.frame.clear();
    w.frame.extend(w.pixmap.data.chunks_exact(4).map(|p| 0xFF00_0000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32));
    w.frame_size = (w.pixmap.w, w.pixmap.h);
    let dc = GetDC(w.hwnd);
    if !dc.is_null() {
        blit(dc, w);
        ReleaseDC(w.hwnd, dc);
    }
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
    let dark = sh.dark;
    let now = sh.start.elapsed().as_secs_f64();
    {
        let Shell { app, host, wins, text, .. } = sh;
        let w = &mut wins[i];
        w.dirty = false;
        text.set_scale(w.scale);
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
    if on && !sh.animating {
        // Windows' timers tick every 15.6 ms; asking for a little less gets every tick.
        SetTimer(sh.hidden, TIMER_ANIMATE, 15, null());
    } else if !on && sh.animating {
        KillTimer(sh.hidden, TIMER_ANIMATE);
    }
    sh.animating = on;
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
                show_window(i);
            }
        }
        Request::HideWindow(id) => {
            if let Some(i) = find(sh, id) {
                save_placement(i);
                ShowWindow(sh.wins[i].hwnd, SW_HIDE);
            }
        }
        Request::Redraw(id) => {
            if let Some(i) = find(sh, id) {
                if IsWindowVisible(sh.wins[i].hwnd) != 0 {
                    pump(i);
                }
            }
        }
        Request::RedrawAll => {
            for w in sh.wins.iter_mut() {
                if IsWindowVisible(w.hwnd) != 0 {
                    w.dirty = true;
                }
            }
        }
        Request::MenuBar(menus) => {
            sh.menus = menus;
            sh.bar_stale = true;
            apply_menus();
        }
        Request::StatusMenu(items) => {
            sh.tray.waiting = Some(items);
            apply_menus();
        }
        Request::OpenFile { tag, title } => {
            let path = file_dialog(false, &title, "");
            if let Some(sh) = shell() {
                sh.app.file_chosen(tag, path, &mut sh.host);
            }
        }
        Request::SaveFile { tag, title, name } => {
            let path = file_dialog(true, &title, &name);
            if let Some(sh) = shell() {
                sh.app.file_chosen(tag, path, &mut sh.host);
            }
        }
        Request::Copy(text) => write_clipboard(&text),
        Request::OpenUrl(url) => {
            // 1 = show the opened window the usual way.
            ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(&url).as_ptr(), null(), null(), 1);
        }
        Request::Quit => quit(),
    }
}

/// The system's own dialog for choosing a file to open or to save to.
unsafe fn file_dialog(save: bool, title: &str, name: &str) -> Option<PathBuf> {
    let filter: Vec<u16> = "Wikkey profiles (*.json)\0*.json\0All files (*.*)\0*.*\0\0".encode_utf16().collect();
    let title = wide(title);
    let extension = wide("json");
    let mut file = [0u16; 1024];
    for (slot, unit) in file.iter_mut().zip(file_name(name).encode_utf16().take(1000)) {
        *slot = unit;
    }
    let mut dialog: OpenFileName = std::mem::zeroed();
    dialog.size = std::mem::size_of::<OpenFileName>() as u32;
    dialog.owner = GetActiveWindow();
    dialog.filter = filter.as_ptr();
    dialog.filter_index = 1;
    dialog.file = file.as_mut_ptr();
    dialog.max_file = file.len() as u32;
    dialog.title = title.as_ptr();
    dialog.default_extension = extension.as_ptr();
    // Explorer style, no read-only box, the folder must exist, the program's own working
    // folder stays what it is; then: the file must exist, or ask before writing over one.
    dialog.flags = 0x0008_0000 | 0x0004 | 0x0800 | 0x0008 | if save { 0x0002 } else { 0x1000 };
    let chosen = if save { GetSaveFileNameW(&mut dialog) } else { GetOpenFileNameW(&mut dialog) };
    (chosen != 0).then(|| PathBuf::from(from_wide(&file)))
}

// ---- windows -------------------------------------------------------------------------------

unsafe fn open_window(id: WindowId, desc: &WindowDesc) {
    let Some(sh) = shell() else { return };
    let (style, ex_style) = styles(desc.panel);
    let menu = if desc.panel || sh.bar.is_empty() { null_mut() } else { make_menu(&bar_lines(&sh.menus), false, BAR_BASE, &mut Vec::new()) };
    let hwnd = CreateWindowExW(
        ex_style,
        wide(CLASS).as_ptr(),
        wide(&desc.title).as_ptr(),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        null_mut(),
        menu,
        sh.instance,
        null_mut(),
    );
    if hwnd.is_null() {
        if !menu.is_null() {
            DestroyMenu(menu);
        }
        return;
    }
    set_dark_frame(hwnd, sh.dark);

    // The size asked for is the inside, in points. Start in the middle of the screen.
    let scale = window_dpi(hwnd) as f32 / 96.0;
    let (w, h) = outer_size(hwnd, desc.panel, (desc.width * scale).round() as i32, (desc.height * scale).round() as i32);
    let mut monitor: MonitorInfo = std::mem::zeroed();
    monitor.size = std::mem::size_of::<MonitorInfo>() as u32;
    // 2 = the screen nearest to the window.
    if GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut monitor) != 0 {
        let work = monitor.work;
        let x = work.left + ((work.right - work.left - w) / 2).max(0);
        let y = work.top + ((work.bottom - work.top - h) / 2).max(0);
        SetWindowPos(hwnd, null_mut(), x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    let saved = if desc.autosave.is_empty() { None } else { read_placement(&desc.autosave) };
    if let Some((normal, _)) = saved {
        let mut placement: Placement = std::mem::zeroed();
        placement.length = std::mem::size_of::<Placement>() as u32;
        placement.show = SW_HIDE as u32;
        placement.normal = normal;
        SetWindowPlacement(hwnd, &placement);
    }

    let Some(sh) = shell() else { return };
    let text: Rc<dyn TextSystem> = sh.text.clone();
    sh.wins.push(Win {
        id,
        hwnd,
        ui: Ui::new(text),
        pixmap: Pixmap::new(1, 1),
        frame: Vec::new(),
        frame_size: (0, 0),
        scale: 0.0,
        size: (0.0, 0.0),
        min: (desc.min_width, desc.min_height),
        panel: desc.panel,
        autosave: desc.autosave.clone(),
        capture: false,
        dirty: false,
        tracking: false,
        high: 0,
        click: Click::default(),
        maximize: saved.is_some_and(|(_, maximized)| maximized),
    });
    let i = sh.wins.len() - 1;
    measure(i);
    if desc.panel {
        pump(i);
    } else {
        show_window(i);
    }
}

unsafe fn show_window(i: usize) {
    let Some(sh) = shell() else { return };
    let w = &mut sh.wins[i];
    let hwnd = w.hwnd;
    if w.panel {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    } else {
        let command = if std::mem::take(&mut w.maximize) {
            SW_SHOWMAXIMIZED
        } else if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindow(hwnd, command);
        SetForegroundWindow(hwnd);
    }
    measure(i);
    pump(i);
}

unsafe fn read_placement(name: &str) -> Option<(WinRect, bool)> {
    parse_placement(&std::fs::read_to_string(placement_path(name)?).ok()?)
}

/// Writes down where the window is, for the next run.
unsafe fn save_placement(i: usize) {
    let Some(sh) = shell() else { return };
    let w = &sh.wins[i];
    if w.autosave.is_empty() {
        return;
    }
    let mut placement: Placement = std::mem::zeroed();
    placement.length = std::mem::size_of::<Placement>() as u32;
    if GetWindowPlacement(w.hwnd, &mut placement) == 0 {
        return;
    }
    let Some(path) = placement_path(&w.autosave) else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, placement_text(placement.normal, IsZoomed(w.hwnd) != 0));
}

/// Closing a window hides it; the app decides what that means.
unsafe fn close_window(i: usize) {
    let Some(sh) = shell() else { return };
    save_placement(i);
    ShowWindow(sh.wins[i].hwnd, SW_HIDE);
    let id = sh.wins[i].id;
    with_app(|app, host| app.window_closed(id, host));
}

unsafe fn with_app(f: impl FnOnce(&mut dyn App, &mut Host)) {
    let Some(sh) = shell() else { return };
    if sh.busy {
        return;
    }
    f(sh.app.as_mut(), &mut sh.host);
    process_requests();
}

/// Everything that must happen before the program ends, however it ends.
unsafe fn finish() {
    let Some(sh) = shell() else { return };
    if std::mem::replace(&mut sh.quitting, true) {
        return;
    }
    for i in 0..sh.wins.len() {
        save_placement(i);
    }
    sh.app.quitting();
    if sh.tray.shown {
        notify_icon(NIM_DELETE);
    }
}

unsafe fn quit() {
    finish();
    PostQuitMessage(0);
}

// ---- menus and the icon --------------------------------------------------------------------

/// Brings the menu bars and the icon's menu up to date, unless a menu is open: then this
/// is called again when it has closed.
unsafe fn apply_menus() {
    let Some(sh) = shell() else { return };
    if sh.in_menu > 0 || sh.tray.open {
        return;
    }
    if std::mem::take(&mut sh.bar_stale) {
        let top = bar_lines(&sh.menus);
        let mut entries = Vec::new();
        for i in 0..sh.wins.len() {
            let Some(sh) = shell() else { return };
            if sh.wins[i].panel {
                continue;
            }
            let hwnd = sh.wins[i].hwnd;
            entries.clear();
            let menu = if top.is_empty() { null_mut() } else { make_menu(&top, false, BAR_BASE, &mut entries) };
            let old = GetMenu(hwnd);
            let mut before = WinRect::default();
            GetClientRect(hwnd, &mut before);
            SetMenu(hwnd, menu);
            if !old.is_null() {
                DestroyMenu(old);
            }
            // A bar that comes or goes takes its height from the inside: give it back.
            let mut after = WinRect::default();
            GetClientRect(hwnd, &mut after);
            let lost = before.bottom - after.bottom;
            if lost != 0 && IsZoomed(hwnd) == 0 && IsIconic(hwnd) == 0 {
                let mut outer = WinRect::default();
                GetWindowRect(hwnd, &mut outer);
                SetWindowPos(hwnd, null_mut(), outer.left, outer.top, outer.right - outer.left, outer.bottom - outer.top + lost, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        if top.is_empty() {
            entries.clear();
        } else if entries.is_empty() {
            // No window has a bar, but the shortcuts work all the same.
            let scrap = make_menu(&top, false, BAR_BASE, &mut entries);
            if !scrap.is_null() {
                DestroyMenu(scrap);
            }
        }
        if let Some(sh) = shell() {
            sh.bar = entries;
        }
    }
    let Some(sh) = shell() else { return };
    if let Some(items) = sh.tray.waiting.take() {
        if !sh.tray.menu.is_null() {
            DestroyMenu(sh.tray.menu);
        }
        let mut entries = Vec::new();
        sh.tray.menu = make_menu(&lines(&items), true, TRAY_BASE, &mut entries);
        sh.tray.entries = entries;
        if sh.tray.icon.is_null() {
            sh.tray.light = taskbar_is_light();
            sh.tray.icon = tray_icon(sh.tray.light);
        }
        if !sh.tray.shown {
            sh.tray.shown = notify_icon(NIM_ADD);
        }
    }
}

/// Makes the mark into an icon: white for a dark taskbar, dark for a light one.
unsafe fn tray_icon(light_taskbar: bool) -> Handle {
    // 49 = the width of a small icon.
    let size = GetSystemMetrics(49).clamp(16, 64);
    let p = tray_pixmap(size as usize, if light_taskbar { rgb(0x1F1E1C) } else { rgb(0xFFFFFF) });
    let mut bits: *mut c_void = null_mut();
    let color = CreateDIBSection(null_mut(), &BitmapInfo::new(size, size), 0, &mut bits, null_mut(), 0);
    if color.is_null() || bits.is_null() {
        return null_mut();
    }
    let bits = bits as *mut u32;
    for (n, px) in p.data.chunks_exact(4).enumerate() {
        // The pixmap holds colour already multiplied by its alpha; an icon holds it plain.
        let alpha = px[3] as u32;
        let plain = |c: u8| (c as u32 * 255).checked_div(alpha).unwrap_or(0).min(255);
        *bits.add(n) = alpha << 24 | plain(px[0]) << 16 | plain(px[1]) << 8 | plain(px[2]);
    }
    // The picture has its own transparency; the one-bit mask beside it stays empty. Its
    // rows are padded to whole 16-bit words.
    let rows = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
    let mask = CreateBitmap(size, size, 1, 1, rows.as_ptr() as *const c_void);
    let icon = CreateIconIndirect(&IconInfo { icon: 1, x_hotspot: 0, y_hotspot: 0, mask, color });
    DeleteObject(color);
    if !mask.is_null() {
        DeleteObject(mask);
    }
    icon
}

/// Adds, changes or removes the icon in the notification area.
unsafe fn notify_icon(message: u32) -> bool {
    let Some(sh) = shell() else { return false };
    let mut data: NotifyIcon = std::mem::zeroed();
    data.size = std::mem::size_of::<NotifyIcon>() as u32;
    data.hwnd = sh.hidden;
    data.id = 1;
    // A message on clicks, the icon, and the name shown under the pointer.
    data.flags = 0x1 | 0x2 | 0x4;
    data.callback_message = MSG_TRAY;
    data.icon = sh.tray.icon;
    for (slot, unit) in data.tip.iter_mut().zip("Wikkey".encode_utf16()) {
        *slot = unit;
    }
    Shell_NotifyIconW(message, &data) != 0
}

unsafe fn show_tray_menu() {
    let Some(sh) = shell() else { return };
    if sh.tray.menu.is_null() || sh.tray.open || sh.in_menu > 0 {
        return;
    }
    let mut at = WinPoint::default();
    GetCursorPos(&mut at);
    // A menu whose window is not in front does not close when the person clicks elsewhere.
    SetForegroundWindow(sh.hidden);
    sh.tray.open = true;
    // 0x2 = either button chooses; 0x100 = the choice comes back as the result.
    let chosen = TrackPopupMenu(sh.tray.menu, 0x2 | 0x100, at.x, at.y, 0, sh.hidden, null());
    PostMessageW(sh.hidden, WM_NULL, 0, 0);
    let Some(sh) = shell() else { return };
    sh.tray.open = false;
    if chosen > 0 {
        command(chosen as usize);
    }
    PostMessageW(HIDDEN.load(SeqCst) as Handle, MSG_MENUS, 0, 0);
}

/// A menu item was chosen.
unsafe fn command(number: usize) {
    let Some(sh) = shell() else { return };
    let entry = if number >= TRAY_BASE { sh.tray.entries.get(number - TRAY_BASE) } else { number.checked_sub(BAR_BASE).and_then(|n| sh.bar.get(n)) };
    if let Some(act) = entry.map(|e| e.act) {
        run_act(act);
    }
}

unsafe fn run_act(act: Act) {
    let active = win_index(GetActiveWindow());
    match act {
        Act::App(id) => with_app(|app, host| app.menu(id, host)),
        Act::Role(Role::Quit) => quit(),
        Act::Role(Role::Close) => {
            if let Some(i) = active {
                close_window(i);
            }
        }
        Act::Role(Role::Minimize) => {
            if let Some(sh) = shell() {
                if let Some(i) = active {
                    ShowWindow(sh.wins[i].hwnd, SW_MINIMIZE);
                }
            }
        }
        Act::Role(role) => {
            let command = match role {
                Role::Cut => EditCommand::Cut,
                Role::Copy => EditCommand::Copy,
                Role::Paste => EditCommand::Paste(read_clipboard().unwrap_or_default()),
                Role::SelectAll => EditCommand::SelectAll,
                _ => return,
            };
            let Some(sh) = shell() else { return };
            if let Some(i) = active {
                sh.wins[i].ui.input.commands.push(command);
                pump(i);
            }
        }
    }
}

/// The menu item whose shortcut this key is, with the modifiers held now. Windows has no
/// table of shortcuts for menus that change, so the message loop asks here.
unsafe fn shortcut(vk: u32) -> Option<Act> {
    let sh = shell()?;
    // Right Alt is AltGr on many layouts and types characters: never part of a shortcut.
    if GetKeyState(0xA5) < 0 {
        return None;
    }
    let mut held = 0;
    for (key, bit) in [(0x11, CTRL), (0x12, ALT), (0x10, SHIFT)] {
        if GetKeyState(key) < 0 {
            held |= bit;
        }
    }
    for entry in &sh.bar {
        let Some((c, mods)) = entry.key else { continue };
        let found = match fixed_vk(c) {
            Some(fixed) => Some((fixed, 0)),
            // The layout says which key types the character, and whether with Shift.
            None => u16::try_from(c as u32).ok().map(|unit| VkKeyScanW(unit)).filter(|r| *r != -1).map(|r| ((r & 0xFF) as u32, if r & 0x100 != 0 { SHIFT } else { 0 })),
        };
        if found.is_some_and(|(key, shift)| key == vk && held == mods | shift) {
            return Some(entry.act);
        }
    }
    // The editing keys work with or without a menu that lists them.
    let role = match (held, vk) {
        (CTRL, 0x58) => Role::Cut,
        (CTRL, 0x43) => Role::Copy,
        (CTRL, 0x56) => Role::Paste,
        (CTRL, 0x41) => Role::SelectAll,
        _ => return None,
    };
    Some(Act::Role(role))
}

// ---- messages ------------------------------------------------------------------------------

const MOVE: u8 = 0;
const DOWN: u8 = 1;
const UP: u8 = 2;
const RIGHT: u8 = 3;
const EXIT: u8 = 4;

unsafe fn mouse(i: usize, kind: u8, lparam: isize) {
    let Some(sh) = shell() else { return };
    let w = &mut sh.wins[i];
    let hwnd = w.hwnd;
    let (x, y) = ((lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32);
    let input = &mut w.ui.input;
    if kind != EXIT {
        input.mouse = pt(x as f32 / w.scale, y as f32 / w.scale);
    }
    input.mouse_in = kind != EXIT;
    input.mods = held_mods();
    match kind {
        MOVE if !w.tracking => {
            // 2 = say when the pointer leaves the window.
            let mut track = TrackMouse { size: std::mem::size_of::<TrackMouse>() as u32, flags: 2, hwnd, hover_time: 0 };
            w.tracking = TrackMouseEvent(&mut track) != 0;
        }
        DOWN => {
            let time = GetMessageTime() as u32;
            // 36 and 37 = how far apart the two presses of a double click may be.
            let reach = (GetSystemMetrics(36) / 2, GetSystemMetrics(37) / 2);
            let count = click_count(w.click, time, x, y, GetDoubleClickTime(), reach);
            w.click = Click { time, x, y, count };
            input.pressed = true;
            input.down = true;
            input.clicks = count;
            // The window keeps the pointer while the button is down, also outside it.
            SetCapture(hwnd);
        }
        UP => {
            input.released = true;
            input.down = false;
            ReleaseCapture();
        }
        RIGHT => input.right_pressed = true,
        EXIT => w.tracking = false,
        _ => {}
    }
    pump(i);
}

/// A key went down or up. True when the window is recording raw keys.
unsafe fn key(i: usize, down: bool, wparam: usize, lparam: isize) -> bool {
    let Some(sh) = shell() else { return false };
    let w = &mut sh.wins[i];
    let vk = wparam as u32;
    let scan = ((lparam >> 16) & 0xFF) as u16;
    let code = if scan == 0 {
        // Sent by a program without a scan code. 4 = virtual key to scan code, with the
        // mark of an extended key in the high byte.
        MapVirtualKeyW(vk, 4) as u16
    } else {
        message_scan(vk, scan, lparam & (1 << 24) != 0)
    };
    let mods = held_mods();
    w.ui.input.mods = mods;
    w.ui.input.keys.push(KeyPress { key: Key::from_win(code), down, repeat: down && lparam & (1 << 30) != 0, mods });
    let capture = w.capture;
    pump(i);
    capture
}

/// A typed character, as one UTF-16 unit. Characters outside the first plane come in two.
unsafe fn typed(i: usize, unit: u16) {
    let Some(sh) = shell() else { return };
    let w = &mut sh.wins[i];
    if (0xD800..0xDC00).contains(&unit) {
        w.high = unit;
        return;
    }
    let high = std::mem::take(&mut w.high);
    let units = if (0xDC00..0xE000).contains(&unit) { vec![high, unit] } else { vec![unit] };
    let Some(Ok(c)) = char::decode_utf16(units).next() else { return };
    if c.is_control() {
        return;
    }
    w.ui.input.text.push(c);
    pump(i);
}

unsafe extern "system" fn window_proc(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize {
    let Some(sh) = shell() else { return DefWindowProcW(hwnd, message, wparam, lparam) };
    if hwnd == sh.hidden {
        return hidden_proc(hwnd, message, wparam, lparam);
    }
    let Some(i) = win_index(hwnd) else { return DefWindowProcW(hwnd, message, wparam, lparam) };
    let panel = sh.wins[i].panel;
    match message {
        WM_PAINT => {
            let mut paint: Paint = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut paint);
            if !dc.is_null() {
                blit(dc, &sh.wins[i]);
            }
            EndPaint(hwnd, &paint);
        }
        // Every pixel is painted: nothing to erase first.
        WM_ERASEBKGND => return 1,
        // 1 = the window was minimized and has no inside for now.
        WM_SIZE if wparam != 1 => {
            measure(i);
            pump(i);
        }
        WM_DPICHANGED => {
            // The window moved to a screen of another scale; Windows suggests a new frame.
            let r = *(lparam as *const WinRect);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            measure(i);
            pump(i);
        }
        WM_GETMINMAXINFO => {
            let (min, scale) = (sh.wins[i].min, sh.wins[i].scale);
            if scale > 0.0 {
                let (w, h) = outer_size(hwnd, panel, (min.0 * scale).round() as i32, (min.1 * scale).round() as i32);
                (*(lparam as *mut MinMax)).min_track = WinPoint { x: w, y: h };
            }
        }
        // A window that never becomes active is not redrawn while it is dragged unless it
        // is put where the drag has it.
        WM_MOVING | WM_SIZING if panel => {
            let r = *(lparam as *const WinRect);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            return 1;
        }
        WM_EXITSIZEMOVE => save_placement(i),
        WM_CLOSE => close_window(i),
        WM_ACTIVATE => {
            if wparam & 0xFFFF != 0 {
                pump(i);
            }
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        // 3 = take the click without becoming the active window.
        WM_MOUSEACTIVATE if panel => return 3,
        WM_ENTERMENULOOP => {
            sh.in_menu += 1;
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        WM_EXITMENULOOP => {
            sh.in_menu = sh.in_menu.saturating_sub(1);
            // The chosen item's command is already in the queue: rebuild after it.
            PostMessageW(sh.hidden, MSG_MENUS, 0, 0);
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        WM_COMMAND => {
            // The high half is zero when the command comes from a menu.
            if wparam >> 16 == 0 {
                command(wparam & 0xFFFF);
            }
        }
        WM_MOUSEMOVE => mouse(i, MOVE, lparam),
        WM_LBUTTONDOWN => mouse(i, DOWN, lparam),
        WM_LBUTTONUP => mouse(i, UP, lparam),
        WM_RBUTTONDOWN => mouse(i, RIGHT, lparam),
        WM_MOUSELEAVE => mouse(i, EXIT, lparam),
        WM_CAPTURECHANGED => {
            // The pointer was taken away mid-press: the press ends here.
            let input = &mut sh.wins[i].ui.input;
            if input.down {
                input.down = false;
                input.released = true;
                pump(i);
            }
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            // One notch of the wheel is 120 and scrolls 40 points.
            let points = ((wparam >> 16) & 0xFFFF) as i16 as f32 / 120.0 * 40.0;
            let input = &mut sh.wins[i].ui.input;
            if message == WM_MOUSEWHEEL {
                input.scroll.y += points;
            } else {
                // Windows counts a push to the right as positive, the interface as negative.
                input.scroll.x -= points;
            }
            pump(i);
        }
        WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP => {
            let capture = key(i, message == WM_KEYDOWN || message == WM_SYSKEYDOWN, wparam, lparam);
            // Alt and F10 open the menu bar when they reach the system: not while recording.
            if !capture && (message == WM_SYSKEYDOWN || message == WM_SYSKEYUP) {
                return DefWindowProcW(hwnd, message, wparam, lparam);
            }
        }
        WM_CHAR => typed(i, wparam as u16),
        _ => return DefWindowProcW(hwnd, message, wparam, lparam),
    }
    0
}

/// Messages to the window nobody sees: timers, the waker, the icon, the system's settings.
unsafe fn hidden_proc(hwnd: Handle, message: u32, wparam: usize, lparam: isize) -> isize {
    let Some(sh) = shell() else { return DefWindowProcW(hwnd, message, wparam, lparam) };
    match message {
        WM_TIMER if wparam == TIMER_TICK => with_app(|app, host| app.tick(host)),
        WM_TIMER if wparam == TIMER_ANIMATE => {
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
        MSG_WAKE => with_app(|app, host| app.woke(host)),
        MSG_TRAY => {
            // The low half says what happened: a click with either button opens the menu.
            let event = (lparam & 0xFFFF) as u32;
            if event == WM_LBUTTONUP || event == WM_RBUTTONUP {
                show_tray_menu();
            }
        }
        MSG_MENUS => apply_menus(),
        WM_ENTERMENULOOP => sh.in_menu += 1,
        WM_EXITMENULOOP => {
            sh.in_menu = sh.in_menu.saturating_sub(1);
            PostMessageW(hwnd, MSG_MENUS, 0, 0);
        }
        WM_SETTINGCHANGE => settings_changed(),
        // The session is ending (signing out, shutting down) and it is certain.
        WM_ENDSESSION if wparam != 0 => finish(),
        // Explorer started, or started again and has forgotten every icon.
        _ if message == sh.taskbar_created && !sh.tray.menu.is_null() => {
            sh.tray.shown = notify_icon(NIM_ADD);
        }
        _ => return DefWindowProcW(hwnd, message, wparam, lparam),
    }
    0
}

/// The person may have switched between light and dark.
unsafe fn settings_changed() {
    let Some(sh) = shell() else { return };
    let dark = is_dark();
    if dark != sh.dark {
        sh.dark = dark;
        for w in sh.wins.iter_mut() {
            set_dark_frame(w.hwnd, dark);
            w.dirty = IsWindowVisible(w.hwnd) != 0;
        }
    }
    let light = taskbar_is_light();
    if !sh.tray.icon.is_null() && light != sh.tray.light {
        let old = std::mem::replace(&mut sh.tray.icon, tray_icon(light));
        sh.tray.light = light;
        notify_icon(NIM_MODIFY);
        if !old.is_null() {
            DestroyIcon(old);
        }
    }
    process_requests();
}

/// The name of the program a window belongs to.
unsafe fn process_name(hwnd: Handle) -> String {
    let mut id = 0u32;
    if hwnd.is_null() || GetWindowThreadProcessId(hwnd, &mut id) == 0 {
        return String::new();
    }
    // 0x1000 = the right to ask a process a few things about itself, its path among them.
    let process = OpenProcess(0x1000, 0, id);
    if process.is_null() {
        return String::new();
    }
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    let found = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
    CloseHandle(process);
    if found == 0 {
        return String::new();
    }
    exe_name(&String::from_utf16_lossy(&path[..(len as usize).min(path.len())]))
}

unsafe extern "system" fn foreground_changed(_hook: Handle, _event: u32, hwnd: Handle, _object: i32, _child: i32, _thread: u32, _time: u32) {
    let name = process_name(hwnd);
    with_app(|app, host| app.front_app(&name, host));
}

/// The program file name of the app in front, in small letters, such as "notepad.exe".
pub fn front_app() -> String {
    unsafe { process_name(GetForegroundWindow()) }
}

const CLASS: &str = "WikkeyWindow";

/// A key going down, before it becomes characters. True when it has been dealt with.
unsafe fn before_dispatch(msg: &Msg) -> bool {
    if msg.message != WM_KEYDOWN && msg.message != WM_SYSKEYDOWN {
        return false;
    }
    let Some(sh) = shell() else { return false };
    let Some(w) = sh.wins.iter().find(|w| w.hwnd == msg.hwnd) else { return false };
    if w.capture {
        // Recording raw keys: the key is not turned into text, a menu letter or a shortcut.
        DispatchMessageW(msg);
        return true;
    }
    match shortcut(msg.wparam as u32) {
        Some(act) => {
            run_act(act);
            true
        }
        None => false,
    }
}

/// Starts the app and runs until it quits.
pub fn run(app: Box<dyn App>) -> ! {
    unsafe {
        set_dpi_awareness();
        let instance = GetModuleHandleW(null());
        let class_name = wide(CLASS);
        let class = WindowClass {
            size: std::mem::size_of::<WindowClass>() as u32,
            style: 0,
            proc: window_proc,
            class_extra: 0,
            window_extra: 0,
            instance,
            icon: null_mut(),
            // 32512 = the arrow.
            cursor: LoadCursorW(null_mut(), 32512 as *const u16),
            background: null_mut(),
            menu_name: null(),
            class_name: class_name.as_ptr(),
            small_icon: null_mut(),
        };
        RegisterClassExW(&class);
        // Never shown. It is an ordinary window and not a message-only one because only
        // ordinary windows are told when settings change or the taskbar starts again.
        let hidden = CreateWindowExW(WS_EX_TOOLWINDOW, class_name.as_ptr(), wide("Wikkey").as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), instance, null_mut());
        HIDDEN.store(hidden as usize, SeqCst);
        let waker = Waker(Arc::new(|| {
            PostMessageW(HIDDEN.load(SeqCst) as Handle, MSG_WAKE, 0, 0);
        }));
        let dpi_for_window = user32(c"GetDpiForWindow");
        let adjust_for_dpi = user32(c"AdjustWindowRectExForDpi");
        let shell_box = Box::new(Shell {
            app,
            host: Host { requests: Vec::new(), waker, queries: Box::new(WinQueries) },
            wins: Vec::new(),
            text: Rc::new(WinText::new()),
            hidden,
            instance,
            start: Instant::now(),
            busy: false,
            dark: is_dark(),
            animating: false,
            quitting: false,
            menus: Vec::new(),
            bar: Vec::new(),
            bar_stale: false,
            in_menu: 0,
            tray: Tray { icon: null_mut(), menu: null_mut(), entries: Vec::new(), waiting: None, shown: false, open: false, light: false },
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            dpi_for_window: (!dpi_for_window.is_null()).then(|| std::mem::transmute(dpi_for_window)),
            adjust_for_dpi: (!adjust_for_dpi.is_null()).then(|| std::mem::transmute(adjust_for_dpi)),
        });
        SHELL = Box::into_raw(shell_box);

        // 3 = the window in front changed. Told on this thread, between messages.
        SetWinEventHook(3, 3, null_mut(), foreground_changed, 0, 0, 0);
        SetTimer(hidden, TIMER_TICK, 250, null());

        with_app(|app, host| app.start(host));

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !before_dispatch(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // A quit that did not come through `Request::Quit` still gets its goodbye.
        finish();
    }
    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_are_spelled_the_windows_way() {
        assert_eq!(shortcut_text('s', shortcut_mods(Mods::CMD)), "Ctrl+S");
        assert_eq!(shortcut_text('s', shortcut_mods(Mods::CMD | Mods::SHIFT)), "Ctrl+Shift+S");
        assert_eq!(shortcut_text('0', shortcut_mods(Mods::CMD | Mods::ALT)), "Ctrl+Alt+0");
        assert_eq!(shortcut_text(',', shortcut_mods(Mods::CMD)), "Ctrl+,");
        assert_eq!(shortcut_text('\u{F704}', 0), "F1");
        assert_eq!(shortcut_text('\u{7f}', 0), "Del");
        // Control and Command are the same key on Windows.
        assert_eq!(shortcut_mods(Mods::CMD | Mods::CTRL), CTRL);
        assert_eq!(fixed_vk('s'), Some(0x53));
        assert_eq!(fixed_vk('\u{F70F}'), Some(0x7B));
        assert_eq!(fixed_vk(','), None);
    }

    #[test]
    fn menus_lose_what_only_macos_has() {
        let items = vec![
            MenuItem::role("About Wikkey", Role::About),
            MenuItem::separator(),
            MenuItem::role("Hide Wikkey", Role::Hide),
            MenuItem::separator(),
            MenuItem::new("Save & Close", 7).key("S", Mods::CMD),
            MenuItem::new("Paused", 8).checked(true).disabled(true),
            MenuItem::separator(),
            MenuItem::role("Quit Wikkey", Role::Quit),
            MenuItem::separator(),
            MenuItem::role("Zoom", Role::Zoom),
        ];
        let expected = vec![
            Line::Item { text: "Save && Close\tCtrl+Shift+S".into(), act: Act::App(7), checked: false, disabled: false, key: Some(('s', CTRL | SHIFT)) },
            Line::Item { text: "Paused".into(), act: Act::App(8), checked: true, disabled: true, key: None },
            Line::Separator,
            Line::Item { text: "Quit Wikkey\tCtrl+Q".into(), act: Act::Role(Role::Quit), checked: false, disabled: false, key: Some(('q', CTRL)) },
        ];
        assert_eq!(lines(&items), expected);
        let only_mac = Menu { title: "Window".into(), items: vec![MenuItem::role("Zoom", Role::Zoom)] };
        let file = Menu { title: "File".into(), items: vec![MenuItem::submenu("More", vec![MenuItem::new("One", 1)])] };
        let bar = bar_lines(&[only_mac, file]);
        assert_eq!(bar.len(), 1);
        assert!(matches!(&bar[0], Line::Submenu { text, lines } if text == "File" && lines.len() == 1));
    }

    #[test]
    fn key_messages_name_their_key() {
        assert_eq!(Key::from_win(message_scan(0x41, 0x1E, false)), Some(Key::A));
        assert_eq!(Key::from_win(message_scan(0x25, 0x4B, true)), Key::from_name("left"));
        assert_eq!(Key::from_win(message_scan(0x64, 0x4B, false)), Key::from_name("kp_4"));
        assert_eq!(Key::from_win(message_scan(0x13, 0x45, false)), Key::from_name("pause"));
        assert_eq!(Key::from_win(message_scan(0x90, 0x45, true)), Key::from_name("num_lock"));
        assert_eq!(Key::from_win(message_scan(0x10, 0x36, true)), Some(Key::RIGHT_SHIFT));
        assert_eq!(Key::from_win(message_scan(0x2C, 0x54, false)), Key::from_name("print_screen"));
        assert_eq!(Key::from_win(message_scan(0x03, 0x46, true)), Key::from_name("pause"));
        assert_eq!(Key::from_win(message_scan(0x12, 0x38, true)), Some(Key::RIGHT_ALT));
    }

    #[test]
    fn clicks_count_up_to_three() {
        let first = Click { time: 1000, x: 10, y: 10, count: 1 };
        assert_eq!(click_count(Click::default(), 1000, 10, 10, 500, (2, 2)), 1);
        assert_eq!(click_count(first, 1300, 11, 9, 500, (2, 2)), 2);
        assert_eq!(click_count(first, 1600, 10, 10, 500, (2, 2)), 1);
        assert_eq!(click_count(first, 1300, 20, 10, 500, (2, 2)), 1);
        assert_eq!(click_count(Click { count: 3, ..first }, 1200, 10, 10, 500, (2, 2)), 3);
    }

    #[test]
    fn names_and_places() {
        assert_eq!(exe_name("C:\\Windows\\System32\\Notepad.EXE"), "notepad.exe");
        assert_eq!(exe_name("plain.exe"), "plain.exe");
        assert_eq!(file_name("My: profile?.json"), "My_ profile_.json");
        assert_eq!(clipboard_units("a\nb\r\nc"), wide("a\r\nb\r\nc"));
        let r = WinRect { left: -8, top: 20, right: 900, bottom: 700 };
        let (back, maximized) = parse_placement(&placement_text(r, true)).expect("placement");
        assert_eq!((back.left, back.top, back.right, back.bottom, maximized), (-8, 20, 900, 700, true));
        assert!(parse_placement("1 2 3").is_none());
        assert!(parse_placement("0 0 10 10 0").is_none());
        assert!(parse_placement("a b c d e").is_none());
    }

    #[test]
    fn the_mark_is_drawn_and_layouts_are_as_windows_has_them() {
        let p = tray_pixmap(16, rgb(0xFFFFFF));
        assert!(p.data.chunks_exact(4).any(|px| px[3] > 200));
        assert_eq!(p.data[3], 0);
        assert_eq!(std::mem::size_of::<BitmapHeader>(), 40);
        assert_eq!(std::mem::size_of::<Placement>(), 44);
        assert_eq!(std::mem::size_of::<TextMetric>(), 60);
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::size_of::<Msg>(), 48);
            assert_eq!(std::mem::size_of::<WindowClass>(), 80);
            assert_eq!(std::mem::size_of::<NotifyIcon>(), 976);
            assert_eq!(std::mem::size_of::<OpenFileName>(), 152);
            assert_eq!(std::mem::size_of::<Paint>(), 72);
        }
    }
}
