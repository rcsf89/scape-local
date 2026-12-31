//! Native Win32 UI. Normal navigation, previews, automatic selection, the tray,
//! global shortcuts and the offline smoke path never call the live transport.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    app::{AppState, AppearancePrefs, AppearanceTheme, Profile, UiLanguage, LiveCommand, LiveOutcome},
    appearance,
    eq::{self,EqBand, EqFilter, EqPreset},
    localization::{endonym, error as loc_error, fmt as loc_fmt, notice as loc_notice, tr,
        community_eq_label,eq_preset_label,local_profile_label,rgb_theme_label,appearance_theme_label,appearance_theme_heading},
    platform::{self, AppMatchDebounce, BatteryAlertState, BatterySample, HotkeyRegistration},
    rgb::{Effect, FractalTheme, Rgb},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{Arc,atomic::{AtomicBool,AtomicU32,Ordering},mpsc},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::{
            DRAWITEMSTRUCT, Dialogs::*, ODS_DISABLED, ODS_FOCUS, ODS_GRAYED, ODS_SELECTED,
            ODT_BUTTON, ODT_STATIC, SetWindowTheme,
        },
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
            SetProcessDpiAwarenessContext,
        },
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
            Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
const ACTION: u32 = WM_APP + 10;
const LAYOUT: u32 = WM_APP + 11;
const TICK: u32 = WM_APP + 12;
const TRAY: u32 = WM_APP + 13;
// Win32 STATIC SS_OWNERDRAW (SDK value 13); native static role/name remains
// available to accessibility, without adding a separate window class.
const BRAND_STATIC_STYLE:u32=13;
const LIVE_CONNECT:i32=830;
const LIVE_REFRESH:i32=831;
const LIVE_RGB:i32=832;
const LIVE_EQ:i32=833;
const LIVE_SIDETONE:i32=834;
const LIVE_ENC:i32=835;
const LIVE_CANCEL:i32=836;
const LIVE_RGB_SAVE:i32=837;
const LIVE_EQ_SELECT:i32=838;
const LIVE_EQ_SAVE:i32=839;
const LIVE_EQ_STATUS:i32=840;
const LIVE_EQ_INSPECT:i32=841;
const EQ_COMMUNITY_COMBO:i32=354;
const PAGES: [&str; 6] = [
    "Visão geral",
    "Iluminação",
    "Equalizador",
    "Microfone",
    "Perfis",
    "Automatismos",
];
const EFFECTS: [&str; 6] = [
    "Transição de cores",
    "Luz fixa",
    "Respiração",
    "Onda",
    "Gradiente bicolor",
    "Lava Lamp",
];
const FILTERS: [&str; 3] = ["Pico", "Prateleira de graves", "Prateleira de agudos"];
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
// Do not force a native HWND to repaint its unchanged caption during staging.
// In particular, keep the visible navigation/header intact until the swap.
unsafe fn window_text(h: HWND) -> String {
    let size = GetWindowTextLengthW(h).clamp(0, 200000) as usize;
    let mut v = vec![0u16; size + 1];
    let n = GetWindowTextW(h, v.as_mut_ptr(), v.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&v[..n])
}
unsafe fn set_text_if_changed(h: HWND, text: &str) {
    if !h.is_null() && window_text(h) != text {
        SetWindowTextW(h, w(text).as_ptr());
    }
}
fn yn(x: Option<bool>) -> &'static str {
    match x {
        Some(true) => "Sim",
        Some(false) => "Não",
        None => "Desconhecido",
    }
}
#[derive(Clone, Default)]
struct Scene {
    leds: Option<[Rgb; 12]>,
    curve: Vec<f32>,
    dashboard: Option<(Profile, appearance::DashboardSummary)>,
}
#[derive(Clone, Copy, Default)]
struct ShellGeometry {
    header: RECT,
    nav: RECT,
    body: RECT,
    sidebar: bool,
    page: usize,
}
struct Brushes {
    palette: appearance::Palette,
    panel: HBRUSH,
    background: HBRUSH,
    sidebar: HBRUSH,
    field: HBRUSH,
}
impl Brushes {
    fn new(theme: AppearanceTheme, hc: bool) -> Self {
        let p = appearance::effective_palette(theme, hc);
        unsafe {
            Self {
                panel: CreateSolidBrush(p.panel),
                background: CreateSolidBrush(p.background),
                sidebar: CreateSolidBrush(p.sidebar),
                field: CreateSolidBrush(if hc {
                    GetSysColor(COLOR_WINDOW)
                } else {
                    p.button
                }),
                palette: p,
            }
        }
    }
    fn brush(&self, which: usize) -> HBRUSH {
        let b = match which {
            1 => self.background,
            2 => self.sidebar,
            3 => self.field,
            _ => self.panel,
        };
        if b.is_null() {
            unsafe { GetSysColorBrush(COLOR_WINDOW) }
        } else {
            b
        }
    }
}
impl Drop for Brushes {
    fn drop(&mut self) {
        unsafe {
            for b in [self.panel, self.background, self.sidebar, self.field] {
                if !b.is_null() {
                    DeleteObject(b);
                }
            }
        }
    }
}
struct PaintState {
    theme: AppearanceTheme,
    language: UiLanguage,
    brushes: Brushes,
    high_contrast: bool,
    system_reduced: bool,
    animations: bool,
    seconds: f64,
    geometry: ShellGeometry,
    hover: i32,
    hover_amount: f32,
    // Theme motion state (A capsule / B spotlight / C comet, apply morph,
    // favourite pop). All of it is inert under reduced motion/high contrast.
    nav_from: usize,
    nav_start: Option<Instant>,
    apply_start: Option<Instant>,
    pop_start: Option<Instant>,
    cursor: Option<(i32, i32)>,
    shell_motion_available: bool,
}
impl PaintState {
    fn new(app: &AppState, smoke: bool) -> Self {
        let prefs = app.appearance();
        let (hc, reduced) = if smoke {
            (false, false)
        } else {
            system_visual_preferences()
        };
        Self {
            theme: prefs.theme,
            language: prefs.language,
            brushes: Brushes::new(prefs.theme, hc),
            high_contrast: hc,
            system_reduced: reduced,
            animations: prefs.animations,
            seconds: 0.,
            geometry: ShellGeometry::default(),
            hover: 0,
            hover_amount: 0.,
            nav_from: 0,
            nav_start: None,
            apply_start: None,
            pop_start: None,
            cursor: None,
            shell_motion_available: true,
        }
    }
    fn reduced(&self) -> bool {
        !self.animations || self.system_reduced || self.high_contrast
    }
    /// Seconds since `start`, or None when settled/reduced. Durations follow
    /// the UI Motion patterns: 250–450 ms interactions, ~1 s confirmation.
    fn anim_elapsed(&self, start: Option<Instant>, duration: f64) -> Option<f64> {
        if self.reduced() {
            return None;
        }
        let t = start?.elapsed().as_secs_f64();
        (t < duration).then_some(t)
    }
}

#[derive(Default)]
struct ShellMotionRepaint {
    root_regions: [Option<RECT>; 3],
    nav_from: Option<usize>,
    nav_to: Option<usize>,
    apply: bool,
}

fn point_in_rect((x, y): (i32, i32), r: RECT) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn clip_motion_rect(r: RECT, client: RECT) -> Option<RECT> {
    let clipped = rect(
        r.left.max(client.left), r.top.max(client.top),
        r.right.min(client.right), r.bottom.min(client.bottom),
    );
    (clipped.left < clipped.right && clipped.top < clipped.bottom).then_some(clipped)
}

fn spotlight_rect((x, y): (i32, i32), client: RECT) -> Option<RECT> {
    // Largest existing spotlight ellipse: 60 + 3*45, plus pen margin.
    const RADIUS: i32 = 197;
    clip_motion_rect(rect(
        x.saturating_sub(RADIUS), y.saturating_sub(RADIUS),
        x.saturating_add(RADIUS + 1), y.saturating_add(RADIUS + 1),
    ), client)
}

/// Keep one final invalidation on the first tick at/after expiry, so the
/// last painted decoration cannot remain visible indefinitely.
fn animation_tick(slot: &mut Option<Instant>, now: Instant, seconds: f64, enabled: bool) -> bool {
    let Some(start) = *slot else { return false };
    if !enabled || now.saturating_duration_since(start).as_secs_f64() >= seconds {
        *slot = None;
    }
    true
}

impl PaintState {
    fn plan_shell_motion(&mut self, now: Instant, cursor: Option<(i32, i32)>, client: RECT) -> ShellMotionRepaint {
        let enabled = !self.reduced();
        let wanted = cursor.filter(|p| enabled && self.shell_motion_available
            && self.theme == AppearanceTheme::AuroraGlass && point_in_rect(*p, client));
        let old = self.cursor;
        self.cursor = wanted;
        let mut plan = ShellMotionRepaint::default();
        if old != wanted {
            plan.root_regions[0] = old.and_then(|p| spotlight_rect(p, client));
            plan.root_regions[1] = wanted.and_then(|p| spotlight_rect(p, client));
        }
        if animation_tick(&mut self.nav_start, now, 0.35, enabled) {
            plan.nav_from = Some(self.nav_from);
            plan.nav_to = Some(self.geometry.page);
        }
        plan.apply = animation_tick(&mut self.apply_start, now, 1.1, enabled);
        if animation_tick(&mut self.pop_start, now, 0.4, enabled && self.shell_motion_available)
            && self.shell_motion_available {
            let x = self.geometry.body.right.saturating_sub(42);
            let y = self.geometry.body.top.saturating_add(30);
            plan.root_regions[2] = clip_motion_rect(rect(
                x.saturating_sub(35), y.saturating_sub(35),
                x.saturating_add(36), y.saturating_add(36),
            ), client);
        }
        plan
    }
}

/// The lamp describes the last explicit observation, never continuous radio
/// monitoring. A read older than 30s is no longer a confirmed connection.
const CONNECTION_LAMP_MAX_AGE_SECONDS:u64=appearance::DASHBOARD_STATUS_FRESH_SECONDS;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum ConnectionLamp{Simulation,Unknown,Checking,Confirmed,Stale}
/// Selection and modification are distinct physical actions; a local slot
/// index never implies the headset's selected slot. Unknown state fails closed.
fn live_eq_actions(slot:u8,connected:bool,active:Option<u8>,busy:bool)->(bool,bool){
    if busy||!connected||!matches!(slot,2|3)||!active.is_some_and(|s|(1..=3).contains(&s)){return (false,false)}
    if active==Some(slot){(false,true)}else{(true,false)}
}
fn connection_lamp(candidate:bool,busy:bool,open:bool,connected:Option<bool>,age:Option<u64>)->ConnectionLamp{
    if !candidate{return ConnectionLamp::Simulation}
    if busy{return ConnectionLamp::Checking}
    if !open||connected!=Some(true){return ConnectionLamp::Unknown}
    if age.is_some_and(|n|n<=CONNECTION_LAMP_MAX_AGE_SECONDS){ConnectionLamp::Confirmed}
    else{ConnectionLamp::Stale}
}
thread_local! {
    static CONNECTION_PAINT:Cell<ConnectionLamp>=const{Cell::new(ConnectionLamp::Simulation)};
    static SCENE:RefCell<Scene>=RefCell::new(Scene::default());
    // Scoped to the synchronous page commit. This is a generated preview,
    // never a capture of the desktop or of another window.
    static PREPARED_PREVIEW:RefCell<Option<PreparedPreview>>=const{RefCell::new(None)};
    static SWATCHES:RefCell<Vec<Rgb>>=const{RefCell::new(Vec::new())};
    static STYLE:RefCell<Option<PaintState>>=const{RefCell::new(None)};
    static SILENCE: Cell<u32> = const { Cell::new(0) };
}
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
struct CommandSilence;
impl CommandSilence {
    fn enter() -> Self {
        SILENCE.with(|n| n.set(n.get() + 1));
        Self
    }
}
impl Drop for CommandSilence {
    fn drop(&mut self) {
        SILENCE.with(|n| n.set(n.get() - 1));
    }
}
#[derive(Default)]
struct SmokeFixtures {
    answers: VecDeque<bool>,
    files: VecDeque<Option<PathBuf>>,
    colors: VecDeque<Option<Rgb>>,
    hotkey: bool,
    tray_recovery: Option<bool>,
}
fn battery_pair(low: u8, critical: u8) -> Result<(BatteryAlertState, BatteryAlertState), String> {
    Ok((
        BatteryAlertState::new(low, 5u8.min(100u8.saturating_sub(low)))?,
        BatteryAlertState::new(critical, 5u8.min(100u8.saturating_sub(critical)))?,
    ))
}
fn system_visual_preferences() -> (bool, bool) {
    unsafe {
        let mut hc = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let got = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&mut hc as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0;
        let mut animations: i32 = 0;
        let motion_ok = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animations as *mut i32).cast(),
            0,
        ) != 0;
        (
            got && hc.dwFlags & HCF_HIGHCONTRASTON != 0,
            !motion_ok || animations == 0,
        )
    }
}
fn blend(a: u32, b: u32, amount: f32) -> u32 {
    let k = amount.clamp(0., 1.);
    let f = |shift: u32| {
        let a = ((a >> shift) & 255) as f32;
        let b = ((b >> shift) & 255) as f32;
        ((a + (b - a) * k).round() as u32) << shift
    };
    f(0) | f(8) | f(16)
}
fn contrast_text(bg: u32) -> u32 {
    let f = |shift: u32| {
        let c = ((bg >> shift) & 255) as f64 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = 0.2126 * f(0) + 0.7152 * f(8) + 0.0722 * f(16);
    if (lum + 0.05) / 0.05 >= 1.05 / (lum + 0.05) {
        0
    } else {
        0x00ffffff
    }
}
unsafe fn round_fill(dc: HDC, r: RECT, color: u32, border: u32, radius: i32) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let b = CreateSolidBrush(color);
    let p = CreatePen(PS_SOLID, 1, border);
    if b.is_null() || p.is_null() {
        if !b.is_null() {
            DeleteObject(b);
        }
        if !p.is_null() {
            DeleteObject(p);
        }
        return;
    }
    let oldb = SelectObject(dc, b);
    let oldp = SelectObject(dc, p);
    RoundRect(
        dc,
        r.left,
        r.top,
        r.right,
        r.bottom,
        radius.max(1),
        radius.max(1),
    );
    SelectObject(dc, oldp);
    SelectObject(dc, oldb);
    DeleteObject(p);
    DeleteObject(b);
}
unsafe fn ui_text(dc: HDC, text: &str, mut r: RECT, color: u32, flags: u32) {
    let text = w(text);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    DrawTextW(dc, text.as_ptr(), (text.len() - 1) as i32, &mut r, flags);
}

/// A dirty-client-region back buffer. GDI resources are owned only for this
/// paint; the original bitmap is restored before deleting our allocation.
struct ShellBackBuffer {
    dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
}
impl ShellBackBuffer {
    unsafe fn new(target: HDC, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || width > 8192 || height > 8192
            || i64::from(width) * i64::from(height) > 16_000_000 {
            return None;
        }
        let dc = CreateCompatibleDC(target);
        if dc.is_null() { return None }
        let bitmap = CreateCompatibleBitmap(target, width, height);
        if bitmap.is_null() { DeleteDC(dc); return None }
        let original = SelectObject(dc, bitmap);
        if original.is_null() || original as isize == -1 {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
        }
        Some(Self { dc, bitmap, original })
    }
}
impl ShellBackBuffer {
    /// Build a colour frame before exposing a hidden preview HWND. No screen
    /// DC is acquired: the bitmap is a private 32-bit top-down DIB.
    unsafe fn new_dib(width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 || width > 8192 || height > 8192
            || i64::from(width) * i64::from(height) > 16_000_000 {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() { return None }
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        };
        let mut pixels: *mut core::ffi::c_void = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        if bitmap.is_null() || pixels.is_null() {
            if !bitmap.is_null() { DeleteObject(bitmap); }
            DeleteDC(dc);
            return None;
        }
        let original = SelectObject(dc, bitmap);
        if original.is_null() || original as isize == -1 {
            DeleteObject(bitmap);
            DeleteDC(dc);
            return None;
        }
        Some(Self { dc, bitmap, original })
    }
}
impl Drop for ShellBackBuffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Render complete shell composition off-screen, but allocate only the dirty
/// bounding rectangle. The target BeginPaint DC retains the actual update
/// region and WS_CLIPCHILDREN exclusions; the single blit respects both.
unsafe fn paint_shell_buffered(h: HWND, target: HDC, dirty: RECT) -> bool {
    let width = dirty.right.saturating_sub(dirty.left);
    let height = dirty.bottom.saturating_sub(dirty.top);
    if width <= 0 || height <= 0 { return true }
    let Some(buffer) = ShellBackBuffer::new(target, width, height) else { return false };
    if SetViewportOrgEx(buffer.dc, -dirty.left, -dirty.top, null_mut()) == 0 { return false }
    fill_shell(h, buffer.dc);
    BitBlt(target, dirty.left, dirty.top, width, height,
           buffer.dc, dirty.left, dirty.top, SRCCOPY) != 0
}

/// A failed allocation/blit may fall back to one static paint. Suspend only
/// root decoration for this view until layout retries; do not change prefs or
/// stop the separately buffered local RGB/EQ previews.
fn suspend_shell_motion() -> bool {
    STYLE.with(|style| {
        let mut style = style.borrow_mut();
        let Some(s) = style.as_mut() else { return false };
        let was_available = s.shell_motion_available;
        s.shell_motion_available = false;
        s.cursor = None;
        s.pop_start = None;
        was_available
    })
}

unsafe fn fill_shell(h: HWND, dc: HDC) {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    STYLE.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            let p = &s.brushes.palette;
            let g = s.geometry;
            FillRect(dc, &r, s.brushes.brush(1));
            FillRect(dc, &g.header, s.brushes.brush(0));
            FillRect(dc, &g.nav, s.brushes.brush(2));
            if g.sidebar {
                let top = (g.nav.bottom - 116).max(g.nav.top + 300);
                let card = rect(
                    8,
                    top.min(g.nav.bottom - 54),
                    g.nav.right - 8,
                    g.nav.bottom - 12,
                );
                round_fill(dc, card, p.panel, p.stroke, p.radius);
            }
            if g.page != 0 {
                round_fill(dc, g.body, p.panel, p.stroke, p.radius);
            } else if !g.sidebar {
                round_fill(dc, g.body, p.background, p.stroke, p.radius);
            }
            if !s.high_contrast {
                match s.theme {
                    // B · Aurora Viva: soft spotlight following the cursor
                    // (concentric blended ellipses; no real blur in GDI).
                    AppearanceTheme::AuroraGlass => {
                        if let Some((cx, cy)) = s.cursor.filter(|_| !s.reduced() && s.shell_motion_available) {
                            for i in (0..4).rev() {
                                let rad = 60 + i * 45;
                                let g2 = blend(p.background, p.secondary, 0.10 - 0.02 * i as f32);
                                let b = CreateSolidBrush(g2);
                                if !b.is_null() {
                                    let old = SelectObject(dc, b);
                                    let pen = CreatePen(PS_SOLID, 1, g2);
                                    let oldp = SelectObject(dc, pen);
                                    Ellipse(dc, cx - rad, cy - rad, cx + rad, cy + rad);
                                    SelectObject(dc, oldp);
                                    SelectObject(dc, old);
                                    DeleteObject(pen);
                                    DeleteObject(b);
                                }
                            }
                        }
                    }
                    // C · Órbita: orbit line through the satellite nav.
                    AppearanceTheme::SpectrumStudio if g.sidebar => {
                        let x = 26;
                        let pen = CreatePen(PS_SOLID, 1, blend(p.sidebar, p.accent, 0.45));
                        if !pen.is_null() {
                            let oldp = SelectObject(dc, pen);
                            MoveToEx(dc, x, g.nav.top + 40, null_mut());
                            LineTo(dc, x, (g.nav.bottom - 130).max(g.nav.top + 41));
                            SelectObject(dc, oldp);
                            DeleteObject(pen);
                        }
                    }
                    // A · Noir: hairline under the capsule nav bar.
                    AppearanceTheme::PulseControl => {
                        let b = CreateSolidBrush(p.secondary);
                        if !b.is_null() {
                            FillRect(
                                dc,
                                &rect(g.nav.left, g.nav.bottom - 2, g.nav.right, g.nav.bottom - 1),
                                b,
                            );
                            DeleteObject(b);
                        }
                    }
                    _ => {}
                }
                // Favourite pop: radial particles for ~400 ms after pinning.
                if let Some(t) = s.anim_elapsed(s.pop_start, 0.4).filter(|_| s.shell_motion_available) {
                    let e = appearance::ease_out_back(t / 0.4).clamp(0.0, 1.1) as f32;
                    let cx = g.body.right - 42;
                    let cy = g.body.top + 30;
                    for i in 0..8 {
                        let a = std::f32::consts::TAU * i as f32 / 8.0;
                        let d = 26.0 * e;
                        let x = cx + (d * a.cos()) as i32;
                        let y = cy + (d * a.sin()) as i32;
                        let c = blend(p.panel, p.secondary, 1.0 - (t / 0.4) as f32);
                        let b = CreateSolidBrush(c);
                        if !b.is_null() {
                            let old = SelectObject(dc, b);
                            Ellipse(dc, x - 3, y - 3, x + 3, y + 3);
                            SelectObject(dc, old);
                            DeleteObject(b);
                        }
                    }
                }
            }
            let mut line = g.header;
            line.top = line.bottom - 1;
            FillRect(dc, &line, s.brushes.brush(3));
        } else {
            FillRect(dc, &r, GetSysColorBrush(COLOR_WINDOW));
        }
    })
}
unsafe fn color_control(msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let dc = wp as HDC;
    let h = lp as HWND;
    if dc.is_null() || h.is_null() {
        return None;
    }
    STYLE.with(|s| {
        let s = s.borrow();
        let s = s.as_ref()?;
        let p = &s.brushes.palette;
        let id = GetDlgCtrlID(h);
        let mut cls = [0u16; 16];
        let n = GetClassNameW(h, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
        let is_edit = String::from_utf16_lossy(&cls[..n]).eq_ignore_ascii_case("Edit");
        let which = if msg == WM_CTLCOLOREDIT || msg == WM_CTLCOLORLISTBOX || is_edit {
            3
        } else if id == 4 || (id == 3 && s.geometry.sidebar) {
            2
        } else if matches!(id, 1 | 2 | 690 | 691 | 692 | 693 | 694 | 702) {
            0
        } else if s.geometry.page == 0 {
            1
        } else {
            0
        };
        let bg = match which {
            1 => p.background,
            2 => p.sidebar,
            3 => {
                if s.high_contrast {
                    GetSysColor(COLOR_WINDOW)
                } else {
                    p.button
                }
            }
            _ => p.panel,
        };
        SetTextColor(
            dc,
            if s.high_contrast && which == 3 {
                GetSysColor(COLOR_WINDOWTEXT)
            } else {
                p.text
            },
        );
        SetBkColor(dc, bg);
        SetBkMode(
            dc,
            if is_edit || msg == WM_CTLCOLOREDIT || msg == WM_CTLCOLORLISTBOX {
                OPAQUE as i32
            } else {
                TRANSPARENT as i32
            },
        );
        Some(s.brushes.brush(which) as LRESULT)
    })
}
fn colorref(rgb: Rgb) -> u32 {
    u32::from(rgb.r) | (u32::from(rgb.g) << 8) | (u32::from(rgb.b) << 16)
}
fn rgb_from_colorref(c: u32) -> Rgb {
    Rgb::new(
        (c & 255) as u8,
        ((c >> 8) & 255) as u8,
        ((c >> 16) & 255) as u8,
    )
}
const SWATCH_START: i32 = 210;
const MAX_SWATCHES: usize = 6;
const RGB_TAB_FRACTAL:i32=220;
const RGB_TAB_CUSTOM:i32=221;
const RGB_OFF:i32=222;
const FRACTAL_CARD_START:i32=230;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum LightingTab { #[default] Fractal, Custom }
#[derive(Clone, Copy)]
struct LightingPaint {
    tab:LightingTab,
    selected:Option<FractalTheme>,
    off:bool,
}
thread_local! {
    static LIGHTING_PAINT:Cell<LightingPaint>=const{Cell::new(LightingPaint{tab:LightingTab::Fractal,selected:None,off:false})};
}

/// A static, native card gradient derived from the exact published palette.
/// It is not a device frame or a claim that the hardware renderer was tested.
unsafe fn theme_gradient(hdc:HDC,r:RECT,colors:&[Rgb]){
    if r.right<=r.left||r.bottom<=r.top||colors.is_empty(){return}
    let mut vertices=Vec::with_capacity(colors.len()*2);
    let mut mesh=Vec::with_capacity(colors.len().saturating_sub(1));
    let vertex=|x:i32,y:i32,c:Rgb| TRIVERTEX{
        x,y,Red:u16::from(c.r)<<8,Green:u16::from(c.g)<<8,Blue:u16::from(c.b)<<8,Alpha:0,
    };
    let n=colors.len().saturating_sub(1) as i32;
    if n>0{
        for (i,pair) in colors.windows(2).enumerate(){
            let i=i as i32;
            let left=r.left+(r.right-r.left)*i/n;
            let right=r.left+(r.right-r.left)*(i+1)/n;
            let first=vertices.len() as u32;
            vertices.push(vertex(left,r.top,pair[0]));
            vertices.push(vertex(right,r.bottom,pair[1]));
            mesh.push(GRADIENT_RECT{UpperLeft:first,LowerRight:first+1});
        }
        if GradientFill(hdc,vertices.as_ptr(),vertices.len() as u32,mesh.as_ptr().cast(),mesh.len() as u32,GRADIENT_FILL_RECT_H)!=0{return}
    }
    let b=CreateSolidBrush(colorref(colors[0]));
    if !b.is_null(){FillRect(hdc,&r,b);DeleteObject(b);}
}
unsafe fn paint_fractal_theme(d:&DRAWITEMSTRUCT,s:&PaintState,theme:FractalTheme,selected:bool){
    let p=&s.brushes.palette;
    let r=rect(d.rcItem.left+1,d.rcItem.top+1,d.rcItem.right-1,d.rcItem.bottom-1);
    FillRect(d.hDC,&d.rcItem,s.brushes.brush(0));
    let hovered=s.hover==d.CtlID as i32;
    let pressed=d.itemState&ODS_SELECTED!=0;
    let bg=if s.high_contrast{GetSysColor(COLOR_BTNFACE)}else{p.button};
    let border=if s.high_contrast{GetSysColor(if selected{COLOR_HIGHLIGHT}else{COLOR_BTNTEXT})}
        else if selected||hovered||pressed{p.accent}else{p.stroke};
    round_fill(d.hDC,r,bg,border,p.radius.min(12));
    let inset=if selected{4}else{5};
    let sample=rect(r.left+inset,r.top+inset,r.right-inset,r.bottom-inset);
    theme_gradient(d.hDC,sample,theme.colors());
    // Keep the entire name readable over very light and dark colors.
    let caption_h=((r.bottom-r.top)/3).clamp(17,26);
    let caption=rect(sample.left,sample.bottom-caption_h,sample.right,sample.bottom);
    let caption_bg=if s.high_contrast{GetSysColor(if selected{COLOR_HIGHLIGHT}else{COLOR_BTNFACE})}
        else{blend(p.panel,colorref(theme.colors()[theme.colors().len()/2]),0.16)};
    let ink=if s.high_contrast{GetSysColor(if selected{COLOR_HIGHLIGHTTEXT}else{COLOR_BTNTEXT})}else{contrast_text(caption_bg)};
    let b=CreateSolidBrush(caption_bg);
    if !b.is_null(){FillRect(d.hDC,&caption,b);DeleteObject(b);}
    let font=SendMessageW(d.hwndItem,WM_GETFONT,0,0) as HFONT;
    let old=if font.is_null(){null_mut()}else{SelectObject(d.hDC,font)};
    ui_text(d.hDC,rgb_theme_label(s.language,theme),caption,ink,DT_CENTER|DT_SINGLELINE|DT_VCENTER|DT_NOPREFIX|DT_END_ELLIPSIS);
    if !old.is_null(){SelectObject(d.hDC,old);}
    // The persistent selected ring is independent of hover/focus/press and
    // remains legible over the sample color and in high-contrast mode.
    let diameter=((r.bottom-r.top)/4).clamp(12,21);
    let ring=rect(sample.right-diameter-4,sample.top+4,sample.right-4,sample.top+4+diameter);
    let ring_bg=if s.high_contrast{GetSysColor(COLOR_WINDOW)}else{p.panel};
    let ring_ink=if s.high_contrast{GetSysColor(COLOR_WINDOWTEXT)}else{contrast_text(ring_bg)};
    round_fill(d.hDC,ring,ring_bg,ring_ink,diameter);
    if selected{
        let dot=rect(ring.left+3,ring.top+3,ring.right-3,ring.bottom-3);
        round_fill(d.hDC,dot,ring_ink,ring_ink,diameter-6);
    }
    if d.itemState&ODS_FOCUS!=0{
        DrawFocusRect(d.hDC,&rect(r.left+2,r.top+2,r.right-2,r.bottom-2));
    }
}

unsafe fn paint_swatch(d: &DRAWITEMSTRUCT, s: &PaintState, rgb: Rgb) {
    let p = &s.brushes.palette;
    let mut r = d.rcItem;
    r.left += 1;
    r.top += 1;
    r.right -= 1;
    r.bottom -= 1;
    FillRect(
        d.hDC,
        &d.rcItem,
        s.brushes.brush(if s.geometry.page == 0 { 1 } else { 0 }),
    );
    let focus = d.itemState & ODS_FOCUS != 0;
    let pressed = d.itemState & ODS_SELECTED != 0;
    let border = if s.high_contrast {
        GetSysColor(COLOR_BTNTEXT)
    } else if focus || pressed || s.hover == d.CtlID as i32 {
        p.accent
    } else {
        p.stroke
    };
    round_fill(d.hDC, r, p.button, border, p.radius.min(14));
    let height = r.bottom - r.top;
    let label_h = (height / 3).clamp(16, 25);
    let sample = rect(r.left + 5, r.top + 5, r.right - 5, r.bottom - label_h - 3);
    let actual = colorref(rgb);
    // Keep the visible sample exactly the user's color; hover, theme and
    // high-contrast may affect the surrounding frame, not the sample.
    round_fill(
        d.hDC,
        sample,
        actual,
        contrast_text(actual),
        p.radius.min(12),
    );
    let len = GetWindowTextLengthW(d.hwndItem).max(0).min(256);
    let mut words = vec![0u16; len as usize + 1];
    let n = GetWindowTextW(d.hwndItem, words.as_mut_ptr(), words.len() as i32).max(0) as usize;
    let caption = String::from_utf16_lossy(&words[..n]);
    let font = SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as HFONT;
    let prior = if font.is_null() {
        null_mut()
    } else {
        SelectObject(d.hDC, font)
    };
    let ink = if s.high_contrast {
        GetSysColor(COLOR_BTNTEXT)
    } else {
        p.text
    };
    ui_text(
        d.hDC,
        &caption,
        rect(r.left + 4, r.bottom - label_h, r.right - 4, r.bottom - 2),
        ink,
        DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    if !prior.is_null() {
        SelectObject(d.hDC, prior);
    }
    if focus {
        DrawFocusRect(
            d.hDC,
            &rect(r.left + 3, r.top + 3, r.right - 3, r.bottom - 3),
        );
    }
}

unsafe fn paint_button(lp: LPARAM) -> bool {
    if lp == 0 {
        return false;
    }
    let d = &*(lp as *const DRAWITEMSTRUCT);
    if d.CtlType != ODT_BUTTON {
        return false;
    }
    let r = d.rcItem;
    let width = r.right.saturating_sub(r.left);
    let height = r.bottom.saturating_sub(r.top);
    // The animation's background, plate, text and focus mark are composed
    // together, rather than exposed as successive child-paint operations.
    if let Some(buffer) = ShellBackBuffer::new(d.hDC, width, height) {
        if SetViewportOrgEx(buffer.dc, -r.left, -r.top, null_mut()) != 0 {
            let mut frame = *d;
            frame.hDC = buffer.dc;
            if paint_button_frame(&frame)
                && BitBlt(d.hDC, r.left, r.top, width, height,
                          buffer.dc, r.left, r.top, SRCCOPY) != 0 {
                return true;
            }
        }
    }
    paint_button_frame(d)
}
unsafe fn paint_button_frame(d: &DRAWITEMSTRUCT) -> bool {
    STYLE.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return false };
        let p = &s.brushes.palette;
        let id = d.CtlID as i32;
        if (SWATCH_START..SWATCH_START + MAX_SWATCHES as i32).contains(&id) {
            if let Some(rgb) =
                SWATCHES.with(|v| v.borrow().get((id - SWATCH_START) as usize).copied())
            {
                paint_swatch(d, s, rgb);
                return true;
            }
        }
        let lighting=LIGHTING_PAINT.with(|v|v.get());
        if (FRACTAL_CARD_START..FRACTAL_CARD_START+FractalTheme::ALL.len() as i32).contains(&id){
            let theme=FractalTheme::ALL[(id-FRACTAL_CARD_START) as usize];
            paint_fractal_theme(d,s,theme,lighting.selected==Some(theme));
            return true;
        }
        let nav = (10..16).contains(&id);
        let nav_active=nav&&id-10==s.geometry.page as i32;
        let lighting_active=match id{
            RGB_TAB_FRACTAL=>lighting.tab==LightingTab::Fractal,
            RGB_TAB_CUSTOM=>lighting.tab==LightingTab::Custom,
            RGB_OFF=>lighting.off,
            _=>false,
        };
        let active=nav_active||lighting_active;
        let primary = matches!(id,81|LIVE_RGB_SAVE|LIVE_EQ|LIVE_SIDETONE);
        // A · Noir capsule: while the indicator travels, the destination
        // stretches and the origin shrinks (squash-and-stretch, ~350 ms).
        let nav_t = s.anim_elapsed(s.nav_start, 0.35);
        let nav_e = nav_t.map(|t| appearance::spring_progress(t, 380.0, 30.0));
        let leaving = nav && id - 10 == s.nav_from as i32 && !nav_active;
        // Apply morph: confirmation state held ~1.1 s, then reverts.
        let apply_t = if id == 81 {
            s.anim_elapsed(s.apply_start, 1.1)
        } else {
            None
        };
        let pressed = d.itemState & ODS_SELECTED != 0;
        let disabled = d.itemState & (ODS_DISABLED | ODS_GRAYED) != 0;
        let mut bg = if primary {
            p.accent
        } else if active {
            blend(p.sidebar, p.accent, 0.24)
        } else {
            p.button
        };
        if let Some(t) = apply_t {
            let k = if t < 0.3 {
                (t / 0.3) as f32
            } else if t > 0.8 {
                ((1.1 - t) / 0.3) as f32
            } else {
                1.0
            };
            bg = blend(bg, appearance::colour(0x1E9E5A), k.clamp(0.0, 1.0));
        }
        if leaving {
            if let Some(e) = nav_e {
                bg = blend(blend(p.sidebar, p.accent, 0.24), p.button, e.clamp(0.0, 1.0) as f32);
            }
        }
        if id == s.hover && s.hover_amount > 0. {
            bg = blend(bg, p.hover, s.hover_amount);
        }
        if pressed {
            bg = blend(bg, p.accent, 0.42);
        }
        if disabled {
            bg = blend(bg, p.panel, 0.5);
        }
        if s.high_contrast {
            bg = GetSysColor(if active || pressed {
                COLOR_HIGHLIGHT
            } else {
                COLOR_BTNFACE
            });
        }
        let border = if s.high_contrast {
            GetSysColor(COLOR_BTNTEXT)
        } else if active || primary {
            p.accent
        } else {
            p.stroke
        };
        let mut r = d.rcItem;
        r.left += 1;
        r.top += 1;
        r.right -= 1;
        r.bottom -= 1;
        let host = if nav {
            2
        } else if s.geometry.page == 0 {
            1
        } else {
            0
        };
        FillRect(d.hDC, &d.rcItem, s.brushes.brush(host));
        // Only the plate moves inside the fixed rcItem. The old expansion
        // escaped rcItem and changed the text/focus geometry mid-animation.
        let plate = animated_button_plate(r, nav, primary, if nav_active { nav_e } else { None }, apply_t);
        let radius = if nav && s.theme == AppearanceTheme::SpectrumStudio {
            (r.bottom - r.top) / 2 // C · Órbita satellite pills
        } else {
            p.radius.min(14)
        };
        round_fill(d.hDC, plate, bg, border, radius);
        if nav && s.theme == AppearanceTheme::SpectrumStudio && !s.high_contrast {
            // Satellite dot; coral on the active orbit stop.
            let c = if active { p.secondary } else { p.accent };
            let b = CreateSolidBrush(c);
            if !b.is_null() {
                let old = SelectObject(d.hDC, b);
                let cy = (r.top + r.bottom) / 2;
                Ellipse(d.hDC, r.left + 7, cy - 4, r.left + 15, cy + 4);
                SelectObject(d.hDC, old);
                DeleteObject(b);
            }
        }
        if active {
            let marker = if nav&&s.geometry.sidebar {
                RECT {
                    left: r.left + 3,
                    top: r.top + 5,
                    right: r.left + 7,
                    bottom: r.bottom - 5,
                }
            } else {
                RECT {
                    left: r.left + 8,
                    top: r.bottom - 5,
                    right: r.right - 8,
                    bottom: r.bottom - 2,
                }
            };
            let b = CreateSolidBrush(p.accent);
            if !b.is_null() {
                FillRect(d.hDC, &marker, b);
                DeleteObject(b);
            }
        }
        let len = GetWindowTextLengthW(d.hwndItem).max(0).min(1024);
        let mut words = vec![0u16; len as usize + 1];
        let got =
            GetWindowTextW(d.hwndItem, words.as_mut_ptr(), words.len() as i32).max(0) as usize;
        let txt = match id{
            RGB_TAB_FRACTAL=>tr(s.language,"Temas Fractal").to_owned(),
            RGB_TAB_CUSTOM=>tr(s.language,"Iluminação personalizada").to_owned(),
            RGB_OFF=>tr(s.language,"RGB desligado").to_owned(),
            _=>String::from_utf16_lossy(&words[..got]),
        };
        let txt = if apply_t.is_some() {
            format!("\u{2713} {txt}")
        } else {
            txt
        };
        let mut trr = r;
        trr.left += if nav && s.geometry.sidebar { 14 } else { 5 };
        trr.right -= 5;
        let flags = DT_SINGLELINE
            | DT_VCENTER
            | DT_END_ELLIPSIS
            | DT_NOPREFIX
            | if nav && s.geometry.sidebar {
                DT_LEFT
            } else {
                DT_CENTER
            };
        let textcol = if s.high_contrast {
            GetSysColor(if disabled {
                COLOR_GRAYTEXT
            } else if active || pressed {
                COLOR_HIGHLIGHTTEXT
            } else {
                COLOR_BTNTEXT
            })
        } else if disabled {
            p.muted
        } else if primary || pressed {
            contrast_text(bg)
        } else {
            p.text
        };
        let font = SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as HFONT;
        let old = if !font.is_null() {
            SelectObject(d.hDC, font)
        } else {
            null_mut()
        };
        // Native accessible name stays complete; long localized actions wrap.
        let mut measured = trr;
        let words = w(&txt);
        let align = if nav && s.geometry.sidebar {
            DT_LEFT
        } else {
            DT_CENTER
        };
        DrawTextW(
            d.hDC,
            words.as_ptr(),
            (words.len() - 1) as i32,
            &mut measured,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | align,
        );
        let mh = measured.bottom - measured.top;
        if mh > 0 && mh <= trr.bottom - trr.top - 2 {
            trr.top += (trr.bottom - trr.top - mh) / 2;
            ui_text(
                d.hDC,
                &txt,
                trr,
                textcol,
                DT_WORDBREAK | DT_NOPREFIX | align,
            );
        } else {
            ui_text(d.hDC, &txt, trr, textcol, flags);
        }
        if !font.is_null() && !old.is_null() {
            SelectObject(d.hDC, old);
        }
        if d.itemState & ODS_FOCUS != 0 {
            let focus = RECT {
                left: r.left + 4,
                top: r.top + 3,
                right: r.right - 4,
                bottom: r.bottom - 3,
            };
            DrawFocusRect(d.hDC, &focus);
        }
        true
    })
}
unsafe fn paint_combo(lp: LPARAM) -> bool {
    if lp == 0 {
        return false;
    }
    let d = &*(lp as *const DRAWITEMSTRUCT);
    if d.CtlType != windows_sys::Win32::UI::Controls::ODT_COMBOBOX {
        return false;
    }
    STYLE.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return false };
        let p = &s.brushes.palette;
        let closed = d.itemState & windows_sys::Win32::UI::Controls::ODS_COMBOBOXEDIT != 0;
        let selected = !closed && d.itemState & ODS_SELECTED != 0;
        let disabled = d.itemState & (ODS_DISABLED | ODS_GRAYED) != 0;
        let bg = if s.high_contrast {
            GetSysColor(if selected {
                COLOR_HIGHLIGHT
            } else {
                COLOR_WINDOW
            })
        } else if selected {
            blend(p.button, p.accent, 0.30)
        } else {
            p.button
        };
        let ink = if s.high_contrast {
            GetSysColor(if disabled {
                COLOR_GRAYTEXT
            } else if selected {
                COLOR_HIGHLIGHTTEXT
            } else {
                COLOR_WINDOWTEXT
            })
        } else if disabled {
            p.muted
        } else {
            p.text
        };
        let brush = CreateSolidBrush(bg);
        if !brush.is_null() {
            FillRect(d.hDC, &d.rcItem, brush);
            DeleteObject(brush);
        }
        let index = if d.itemID == u32::MAX {
            SendMessageW(d.hwndItem, CB_GETCURSEL, 0, 0)
        } else {
            d.itemID as isize
        };
        if index >= 0 {
            let len = SendMessageW(d.hwndItem, CB_GETLBTEXTLEN, index as usize, 0);
            if (0..=10000).contains(&len) {
                let mut words = vec![0u16; len as usize + 1];
                let n = SendMessageW(
                    d.hwndItem,
                    CB_GETLBTEXT,
                    index as usize,
                    words.as_mut_ptr() as isize,
                );
                if n >= 0 {
                    let t = String::from_utf16_lossy(&words[..n as usize]);
                    let mut r = d.rcItem;
                    r.left += 7;
                    r.right -= 4;
                    let font = SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as HFONT;
                    let old = if font.is_null() {
                        null_mut()
                    } else {
                        SelectObject(d.hDC, font)
                    };
                    ui_text(
                        d.hDC,
                        &t,
                        r,
                        ink,
                        DT_SINGLELINE | DT_VCENTER | DT_LEFT | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    if !old.is_null() {
                        SelectObject(d.hDC, old);
                    }
                }
            }
        }
        if d.itemState & ODS_FOCUS != 0 && !closed {
            DrawFocusRect(d.hDC, &d.rcItem);
        }
        true
    })
}

unsafe fn render_brand(dc:HDC,r:RECT){
    STYLE.with(|s|{
        let s=s.borrow();
        if let Some(s)=s.as_ref(){appearance::paint_logo(dc,r,s.theme,s.high_contrast);}
    });
}
unsafe fn paint_brand_static(lp:LPARAM)->bool{
    if lp==0{return false}
    let d=&*(lp as *const DRAWITEMSTRUCT);
    if d.CtlType!=ODT_STATIC||d.CtlID!=1{return false}
    render_brand(d.hDC,d.rcItem);
    true
}

unsafe fn render_connection_lamp(d:&DRAWITEMSTRUCT,dc:HDC)->bool{
    STYLE.with(|s|{
        let s=s.borrow();
        let Some(s)=s.as_ref()else{return false};
        let r=d.rcItem;
        if r.right<=r.left||r.bottom<=r.top{return true}
        FillRect(dc,&r,s.brushes.brush(0));
        let state=CONNECTION_PAINT.with(Cell::get);
        let lamp_color=appearance::colour(match state{
            ConnectionLamp::Confirmed=>0x35D399,
            ConnectionLamp::Checking=>0xF5BD45,
            _=>0xF87171,
        });
        let ink=if s.high_contrast{GetSysColor(COLOR_WINDOWTEXT)}else{s.brushes.palette.text};
        let size=((r.bottom-r.top)-4).clamp(7,15).min((r.right-r.left).max(1));
        let top=r.top+(r.bottom-r.top-size)/2;
        let dot=rect(r.left+1,top,r.left+1+size,top+size);
        round_fill(dc,dot,lamp_color,if s.high_contrast{ink}else{lamp_color},size);
        let font=SendMessageW(d.hwndItem,WM_GETFONT,0,0) as HFONT;
        let old=if font.is_null(){null_mut()}else{SelectObject(dc,font)};
        let caption=window_text(d.hwndItem);
        ui_text(dc,&caption,rect(r.left+size+7,r.top,r.right,r.bottom),ink,
            DT_SINGLELINE|DT_LEFT|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
        if !old.is_null(){SelectObject(dc,old);}
        true
    })
}
unsafe fn paint_connection_static(lp:LPARAM)->bool{
    if lp==0{return false}
    let d=&*(lp as *const DRAWITEMSTRUCT);
    if d.CtlType!=ODT_STATIC||d.CtlID!=2{return false}
    let r=d.rcItem;
    let width=r.right.saturating_sub(r.left);let height=r.bottom.saturating_sub(r.top);
    if let Some(buffer)=ShellBackBuffer::new(d.hDC,width,height){
        if SetViewportOrgEx(buffer.dc,-r.left,-r.top,null_mut())!=0
            && render_connection_lamp(d,buffer.dc)
            && BitBlt(d.hDC,r.left,r.top,width,height,buffer.dc,r.left,r.top,SRCCOPY)!=0{return true}
    }
    render_connection_lamp(d,d.hDC)
}

unsafe fn render_preview(h: HWND, dc: HDC) {
    let mut r = RECT::default();
    GetClientRect(h, &mut r);
    STYLE.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return };
        SCENE.with(|v| {
            let v = v.borrow();
            if let Some((p, summary)) = v.dashboard.as_ref() {
                appearance::paint_dashboard(
                    dc,
                    r,
                    s.theme,
                    s.language,
                    p,
                    summary,
                    s.seconds,
                    s.reduced(),
                    s.high_contrast,
                );
            } else {
                appearance::paint_preview(
                    dc,
                    r,
                    s.theme,
                    s.language,
                    v.leds,
                    &v.curve,
                    s.seconds,
                    s.reduced(),
                    s.high_contrast,
                );
            }
        });
    })
}
struct PreparedPreview {
    hwnd: HWND,
    width: i32,
    height: i32,
    buffer: ShellBackBuffer,
}
impl PreparedPreview {
    unsafe fn render(hwnd: HWND) -> Option<Self> {
        if hwnd.is_null() { return None }
        let mut r = RECT::default();
        if GetClientRect(hwnd, &mut r) == 0 { return None }
        let width = r.right.saturating_sub(r.left);
        let height = r.bottom.saturating_sub(r.top);
        let buffer = ShellBackBuffer::new_dib(width, height)?;
        // Leave a theme-coloured base even if a later decorative GDI
        // allocation fails, rather than exposing an uninitialized bitmap.
        let filled = STYLE.with(|style| {
            style.borrow().as_ref().is_some_and(|s| FillRect(buffer.dc, &r, s.brushes.brush(1)) != 0)
        });
        if !filled { return None }
        // The dashboard is the largest child. Compute its complete first
        // frame while the previous page still has its visible HWNDs.
        render_preview(hwnd, buffer.dc);
        GdiFlush();
        Some(Self { hwnd, width, height, buffer })
    }
}
struct PreparedPreviewGuard;
impl PreparedPreviewGuard {
    unsafe fn enter(hwnd: HWND, visible_commit: bool) -> Self {
        let frame = if visible_commit { PreparedPreview::render(hwnd) } else { None };
        PREPARED_PREVIEW.with(|slot| *slot.borrow_mut() = frame);
        Self
    }
}
impl Drop for PreparedPreviewGuard {
    fn drop(&mut self) {
        PREPARED_PREVIEW.with(|slot| *slot.borrow_mut() = None);
    }
}
unsafe fn paint_preview_frame(h: HWND, dc: HDC) {
    let mut r = RECT::default();
    let prepared = GetClientRect(h, &mut r) != 0 && PREPARED_PREVIEW.with(|slot| {
        let slot = slot.borrow();
        slot.as_ref().is_some_and(|frame| frame.hwnd == h
            && frame.width == r.right - r.left && frame.height == r.bottom - r.top
            && BitBlt(dc, 0, 0, frame.width, frame.height,
                      frame.buffer.dc, 0, 0, SRCCOPY) != 0)
    });
    if !prepared {
        render_preview(h, dc);
    }
}
unsafe extern "system" fn preview_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            if !dc.is_null() {
                paint_preview_frame(h, dc);
                EndPaint(h, &p);
            }
            0
        }
        WM_PRINTCLIENT => {
            if wp != 0 {
                paint_preview_frame(h, wp as HDC);
            }
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let taskbar = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar != 0 && m == taskbar {
        PostMessageW(h, ACTION, 982, 0);
        return 0;
    }
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            if !dc.is_null() {
                let refresh_static = if !paint_shell_buffered(h, dc, p.rcPaint) {
                    let refresh = suspend_shell_motion();
                    fill_shell(h, dc);
                    refresh
                } else {
                    false
                };
                EndPaint(h, &p);
                if refresh_static {
                    // Clear any spotlight pixels outside the failed dirty
                    // rectangle once. Subsequent ticks stay static.
                    InvalidateRect(h, null(), 0);
                }
            }
            0
        }
        WM_PRINTCLIENT => {
            if wp != 0 {
                fill_shell(h, wp as HDC);
            }
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            color_control(m, wp, lp).unwrap_or_else(|| DefWindowProcW(h, m, wp, lp))
        }
        WM_MEASUREITEM => {
            if lp != 0 {
                let m = &mut *(lp as *mut windows_sys::Win32::UI::Controls::MEASUREITEMSTRUCT);
                if m.CtlType == windows_sys::Win32::UI::Controls::ODT_COMBOBOX {
                    m.itemHeight = (21 * GetDpiForWindow(h).max(96) / 96).clamp(18, 44);
                    return 1;
                }
            }
            DefWindowProcW(h, m, wp, lp)
        }
        WM_DRAWITEM => {
            if paint_brand_static(lp) || paint_connection_static(lp) || paint_button(lp) || paint_combo(lp) {
                1
            } else {
                DefWindowProcW(h, m, wp, lp)
            }
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            PostMessageW(h, ACTION, 984, 0);
            0
        }
        WM_COMMAND => {
            if SILENCE.with(|n| n.get() == 0) {
                PostMessageW(h, ACTION, wp, lp);
            }
            0
        }
        WM_SIZE => {
            if wp != SIZE_MINIMIZED as usize {
                PostMessageW(h, LAYOUT, 0, 0);
            }
            0
        }
        WM_GETMINMAXINFO => {
            if lp != 0 {
                let info = &mut *(lp as *mut MINMAXINFO);
                info.ptMinTrackSize.x = 960;
                info.ptMinTrackSize.y = 640;
            }
            0
        }
        WM_DPICHANGED => {
            if lp != 0 {
                let r = &*(lp as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            PostMessageW(h, LAYOUT, 0, 0);
            0
        }
        WM_TIMER => {
            PostMessageW(h, TICK, 0, 0);
            0
        }
        WM_HOTKEY => {
            PostMessageW(h, ACTION, if wp == 8301 { 981 } else { 980 }, 0);
            0
        }
        TRAY => {
            if lp as u32 == WM_LBUTTONUP {
                PostMessageW(h, ACTION, 980, 0);
            } else if lp as u32 == WM_RBUTTONUP {
                PostMessageW(h, ACTION, 983, 0);
            }
            0
        }
        WM_CLOSE => {
            PostMessageW(h, ACTION, 989, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}
#[derive(Clone)]
struct Item {
    id: i32,
    h: HWND,
    x: i32,
    y: i32,
    w: i32,
    ht: i32,
    caption: Option<String>,
    choices: Option<Vec<String>>,
    is_button: bool,
    is_combo: bool,
}
struct OwnedFont {
    handle: HFONT,
    owned: bool,
}
impl OwnedFont {
    fn new(height: i32, weight: i32) -> Self {
        let face = w("Segoe UI");
        let h = unsafe {
            CreateFontW(
                -height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                DEFAULT_PITCH as u32,
                face.as_ptr(),
            )
        };
        if h.is_null() {
            Self {
                handle: unsafe { GetStockObject(DEFAULT_GUI_FONT) as HFONT },
                owned: false,
            }
        } else {
            Self {
                handle: h,
                owned: true,
            }
        }
    }
}
impl Drop for OwnedFont {
    fn drop(&mut self) {
        if self.owned && !self.handle.is_null() {
            unsafe {
                DeleteObject(self.handle);
            }
        }
    }
}
struct Fonts {
    normal: OwnedFont,
    bold: OwnedFont,
    title: OwnedFont,
    small: OwnedFont,
    px: i32,
}
impl Fonts {
    fn new(px: i32) -> Self {
        Self {
            normal: OwnedFont::new(px, FW_NORMAL as i32),
            bold: OwnedFont::new(px, FW_SEMIBOLD as i32),
            title: OwnedFont::new((px as f32 * 1.35).round() as i32, FW_SEMIBOLD as i32),
            small: OwnedFont::new((px - 2).max(10), FW_NORMAL as i32),
            px,
        }
    }
}
fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}
// The navigation chrome has stable HWNDs across page transitions; only
// the page content and footer are replaced. This also preserves keyboard
// focus on navigation and the language/theme selectors.
const PERSISTENT_SHELL_IDS: [i32; 15] = [1, 2, 3, 4, 690, 691, 700, 701, 702, 10, 11, 12, 13, 14, 15];
fn persistent_shell_id(id: i32) -> bool {
    PERSISTENT_SHELL_IDS.contains(&id)
}
fn staged_item_visible(id: i32, swatch_count: usize) -> bool {
    !(SWATCH_START..SWATCH_START + MAX_SWATCHES as i32).contains(&id)
        || ((id - SWATCH_START) as usize) < swatch_count
}

/// A stable control rectangle; only its decorative plate expands/contracts
/// within this rectangle. Text, focus, hit target and HWND never move.
fn animated_button_plate(base: RECT, nav: bool, primary: bool, nav_progress: Option<f64>, apply_t: Option<f64>) -> RECT {
    let margin = if nav || primary { 4 } else { 0 };
    let nav_wave = nav_progress.map_or(0.0, |e| (e.clamp(0.0, 1.0) * std::f64::consts::PI).sin());
    let apply_wave = apply_t.map_or(0.0, |t| ((t / 0.3).clamp(0.0, 1.0) * std::f64::consts::PI).sin());
    let max_inset = (base.right.saturating_sub(base.left).saturating_sub(2) / 4).max(0);
    let inset = ((f64::from(margin) * (1.0 - nav_wave.max(apply_wave))).round() as i32).clamp(0, max_inset);
    rect(base.left + inset, base.top, base.right - inset, base.bottom)
}

fn scale_for(w: i32, h: i32, dpi: u32) -> f32 {
    (dpi.max(96) as f32 / 96.)
        .min(w.max(1) as f32 / 1060.)
        .min(h.max(1) as f32 / 680.)
        .clamp(0.78, 2.2)
}
fn geometry(w: i32, h: i32, theme: AppearanceTheme, dpi: u32, page: usize) -> ShellGeometry {
    let s = scale_for(w, h, dpi);
    let hd = ((73. * s) as i32).clamp(53, (h / 4).max(53));
    let sidebar = theme != AppearanceTheme::PulseControl;
    let side = if sidebar {
        ((if theme == AppearanceTheme::AuroraGlass {
            205.
        } else {
            182.
        }) * s) as i32
    } else {
        0
    };
    let side = side.clamp(0, (w / 3).max(0));
    let navh = if sidebar {
        0
    } else {
        ((51. * s) as i32).max(39)
    };
    ShellGeometry {
        header: rect(0, 0, w, hd),
        nav: if sidebar {
            rect(0, hd, side, h)
        } else {
            rect(0, hd, w, hd + navh)
        },
        body: rect(
            side + 10,
            hd + navh + 9,
            (w - 10).max(side + 11),
            (h - 9).max(hd + navh + 10),
        ),
        sidebar,
        page,
    }
}
fn item_rect(c: &Item, g: ShellGeometry, w: i32, h: i32, dpi: u32) -> RECT {
    let s = scale_for(w, h, dpi);
    if (10..16).contains(&c.id) {
        let n = c.id - 10;
        if g.sidebar {
            let top = g.nav.top + ((39. * s) as i32);
            let row = ((50. * s) as i32).max(32);
            let x = (12. * s) as i32;
            return rect(x, top + n * row, g.nav.right - x, top + n * row + row - 7);
        }
        let start = (73. * s) as i32;
        let avail = (w - start - 10).max(6);
        let ww = avail / 6;
        return rect(
            start + n * ww,
            g.nav.top + 5,
            start + (n + 1) * ww - 5,
            g.nav.bottom - 5,
        );
    }
    let brand = ((w as f32 * 0.23) as i32).clamp(135, 300);
    let controls = (w - brand - 12).max(210);
    let theme_width = (controls * 36 / 100).max(70);
    let language_width = (controls * 38 / 100).max(70);
    let x1 = brand;
    let x2 = x1 + theme_width;
    let x3 = x2 + language_width;
    let y1 = (7. * s) as i32;
    let y2 = (28. * s) as i32;
    let header = g.header.bottom;
    match c.id {
        1 => return rect(12, y1, brand - 5, (31. * s) as i32),
        2 => return rect(13, (34. * s) as i32, brand - 4, header - 4),
        690 => return rect(x1, y1, x1 + theme_width - 12, y2),
        691 => return rect(x2, y1, x2 + language_width - 12, y2),
        700 => {
            return rect(
                x1,
                y2,
                x1 + theme_width - 12,
                y2 + ((210. * s) as i32).max(100),
            );
        }
        701 => {
            return rect(
                x2,
                y2,
                x2 + language_width - 12,
                y2 + ((220. * s) as i32).max(100),
            );
        }
        702 => return rect(x3, y2, w - 9, header - 4),
        4 => {
            return if g.sidebar {
                rect(
                    12,
                    g.nav.top + 8,
                    g.nav.right - 10,
                    g.nav.top + (31. * s) as i32,
                )
            } else {
                rect(9, g.nav.top + 7, (67. * s) as i32, g.nav.bottom - 4)
            };
        }
        3 => {
            if g.sidebar {
                let target = (h - 108).max(g.nav.top + (346. * s) as i32);
                return rect(
                    12,
                    target.min(h - 48),
                    g.nav.right - 10,
                    (target + 65).min(h - 12),
                );
            }
            return rect(
                g.body.left + (g.body.right - g.body.left) * 56 / 100,
                g.body.top + 4,
                g.body.right - 9,
                g.body.top + 34,
            );
        }
        _ => {}
    }
    let sx = (g.body.right - g.body.left) as f32 / 860.;
    let sy = (g.body.bottom - g.body.top) as f32 / 490.;
    let x = g.body.left + (c.x as f32 * sx) as i32;
    let y = g.body.top + ((c.y - 80) as f32 * sy) as i32;
    let ww = if c.id == 5 && !g.sidebar {
        c.w.min(380)
    } else {
        c.w
    };
    let rw = ((ww as f32 * sx) as i32).max(1);
    let rh = ((c.ht as f32 * sy) as i32).max(1);
    rect(x, y, x + rw, y + rh)
}

#[derive(Clone, Copy)]
enum ProfileReport {
    Draft,
    Comparison(usize, usize),
    History,
}
struct PendingLive{
    receiver:mpsc::Receiver<LiveOutcome>,
    cancel:Arc<AtomicBool>,
    persistent_rgb:bool,
    persistent_eq:bool,
    eq_related:bool,
    eq_inspection:bool,
}
/// A translated preset name is presentation, not a renaming command.
/// Keep the original stored name when the field still contains the label
/// we supplied; anything explicitly typed by the user stays literal.
#[derive(Clone,Debug)]
struct DisplayedEqName{slot:usize,canonical:String,shown:String}
impl DisplayedEqName{
    fn new(lang:UiLanguage,slot:usize,preset:&EqPreset)->Self{
        Self{slot,canonical:preset.name.clone(),shown:eq_preset_label(lang,preset).to_owned()}
    }
    fn matches(&self,slot:usize,preset:&EqPreset,text:&str)->bool{
        self.slot==slot&&self.canonical==preset.name&&self.shown==text
    }
    fn canonical_input(&self,slot:usize,preset:&EqPreset,text:&str)->String{
        if self.slot==slot&&self.canonical==preset.name&&self.shown==text.trim(){
            self.canonical.clone()
        }else{text.trim().to_owned()}
    }
}
fn combo_label<'a>(lang:UiLanguage,id:i32,index:usize,canonical:&'a str)->&'a str{
    if id==700{
        AppearanceTheme::ALL.get(index).map(|&theme|appearance_theme_label(lang,theme)).unwrap_or(canonical)
    }else if id==EQ_COMMUNITY_COMBO&&index>0{
        community_eq_label(lang,index-1).unwrap_or(canonical)
    }else{tr(lang,canonical)}
}
struct View {
    root: HWND,
    items: Vec<Item>,
    fonts: Option<Fonts>,
    // During a page transaction old visible controls keep their font alive
    // until the replacement tree is fully laid out and atomically revealed.
    staged_old_fonts: Option<Fonts>,
    building_page: bool,
    page: usize,
    eqslot: usize,
    eq_name_display:RefCell<Option<DisplayedEqName>>,
    a: AppState,
    notice: String,
    devices: String,
    profile_report: ProfileReport,
    lighting_palette: Vec<Rgb>,
    lighting_tab:LightingTab,
    custom_colors: [u32; 16],
    start: Instant,
    timer_count: u32,
    debounce: AppMatchDebounce,
    keys: Vec<HotkeyRegistration>,
    tray: bool,
    hidden_to_tray: bool,
    smoke: bool,
    fixture: SmokeFixtures,
    battery_low: BatteryAlertState,
    battery_critical: BatteryAlertState,
    pending_live:Option<PendingLive>,
    dirty: bool,
}
impl View {
    fn lang(&self) -> UiLanguage {
        self.a.language()
    }
    fn h(&self, id: i32) -> HWND {
        self.items
            .iter()
            .find(|c| c.id == id)
            .map_or(null_mut(), |c| c.h)
    }
    fn t(&self, id: i32) -> String {
        unsafe { window_text(self.h(id)) }
    }
    fn set(&self, id: i32, s: &str) {
        let _quiet = CommandSilence::enter();
        unsafe { set_text_if_changed(self.h(id), s); }
    }
    fn idx(&self, id: i32) -> Result<usize, String> {
        let x = unsafe { SendMessageW(self.h(id), CB_GETCURSEL, 0, 0) };
        if x < 0 {
            Err("Seleciona um item da lista.".into())
        } else {
            Ok(x as usize)
        }
    }
    fn checked(&self, id: i32) -> bool {
        unsafe { SendMessageW(self.h(id), BM_GETCHECK, 0, 0) == 1 }
    }
    fn add(
        &mut self,
        cls: &str,
        txt: &str,
        id: i32,
        x: i32,
        y: i32,
        ww: i32,
        ht: i32,
        styles: u32,
    ) -> HWND {
        let caption = if matches!(cls, "STATIC" | "BUTTON") {
            Some(txt.to_owned())
        } else {
            None
        };
        let shown = caption.as_deref().map_or(txt, |c| tr(self.lang(), c));
        unsafe {
            let h = CreateWindowExW(
                if cls == "EDIT" { WS_EX_CLIENTEDGE } else { 0 },
                w(cls).as_ptr(),
                w(shown).as_ptr(),
                WS_CHILD | styles | if self.building_page { 0 } else { WS_VISIBLE },
                x,
                y,
                ww,
                ht,
                self.root,
                id as usize as _,
                GetModuleHandleW(null()),
                null(),
            );
            if !h.is_null() {
                if matches!(cls, "EDIT" | "COMBOBOX")
                    || (cls == "BUTTON" && styles & BS_TYPEMASK as u32 == BS_AUTOCHECKBOX as u32)
                {
                    let empty = [0u16];
                    let _ = SetWindowTheme(h, empty.as_ptr(), empty.as_ptr());
                }
                SendMessageW(h, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize,
                    (!self.building_page) as isize);
                self.items.push(Item {
                    id,
                    h,
                    x,
                    y,
                    w: ww,
                    ht,
                    caption,
                    choices: None,
                    is_button: cls == "BUTTON"
                        && styles & BS_TYPEMASK as u32 == BS_OWNERDRAW as u32,
                    is_combo: cls == "COMBOBOX",
                });
            }
            h
        }
    }

    fn label(&mut self, s: &str, x: i32, y: i32, ww: i32, ht: i32) {
        self.add("STATIC", s, 0, x, y, ww, ht, 0);
    }
    fn btn(&mut self, id: i32, s: &str, x: i32, y: i32, ww: i32) {
        self.add(
            "BUTTON",
            s,
            id,
            x,
            y,
            ww,
            30,
            WS_TABSTOP | BS_OWNERDRAW as u32,
        );
    }
    fn edit(&mut self, id: i32, s: &str, x: i32, y: i32, ww: i32) {
        self.add(
            "EDIT",
            s,
            id,
            x,
            y,
            ww,
            25,
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
        );
    }
    fn memo(&mut self, id: i32, s: &str, x: i32, y: i32, ww: i32, ht: i32) {
        self.add(
            "EDIT",
            s,
            id,
            x,
            y,
            ww,
            ht,
            WS_TABSTOP | WS_VSCROLL | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32,
        );
    }
    fn cb(&mut self, id: i32, s: &str, b: bool, x: i32, y: i32, ww: i32) {
        let h = self.add(
            "BUTTON",
            s,
            id,
            x,
            y,
            ww,
            24,
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        );
        unsafe {
            SendMessageW(h, BM_SETCHECK, b as usize, 0);
        }
    }
    fn combo<S: AsRef<str>>(
        &mut self,
        id: i32,
        opts: &[S],
        selected: usize,
        x: i32,
        y: i32,
        ww: i32,
    ) {
        let h = self.add(
            "COMBOBOX",
            "",
            id,
            x,
            y,
            ww,
            230,
            WS_TABSTOP
                | CBS_DROPDOWNLIST as u32
                | CBS_OWNERDRAWFIXED as u32
                | CBS_HASSTRINGS as u32
                | WS_VSCROLL,
        );
        let localized = matches!(id, 202 | 300 | 311 | 317 | 323 | 329 | 335 | EQ_COMMUNITY_COMBO | 700)
            || (id == 606 && self.a.rules.is_empty());
        let language = self.lang();
        if localized {
            if let Some(c) = self.items.last_mut() {
                c.choices = Some(opts.iter().map(|x| x.as_ref().to_owned()).collect());
            }
        }
        unsafe {
            for (i,s) in opts.iter().enumerate() {
                let s = s.as_ref();
                let t = if localized { combo_label(language,id,i,s) } else { s };
                SendMessageW(h, CB_ADDSTRING, 0, w(t).as_ptr() as isize);
            }
            SendMessageW(h, CB_SETCURSEL, selected, 0);
        }
    }
    fn sync_style(&self) {
        let p = self.a.appearance();
        STYLE.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(s) = s.as_mut() {
                if s.theme != p.theme {
                    s.brushes = Brushes::new(p.theme, s.high_contrast);
                    s.cursor = None;
                    s.shell_motion_available = true;
                }
                s.theme = p.theme;
                s.language = p.language;
                s.animations = p.animations;
                if s.reduced() {
                    s.seconds = 0.;
                    s.cursor = None;
                    s.nav_start = None;
                    s.apply_start = None;
                    s.pop_start = None;
                }
            } else {
                *s = Some(PaintState::new(&self.a, self.smoke));
            }
        });
    }
    fn set_accessibility(&mut self, hc: bool, reduced: bool) {
        STYLE.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                if s.high_contrast != hc {
                    s.brushes = Brushes::new(s.theme, hc);
                }
                s.high_contrast = hc;
                s.system_reduced = reduced;
                if s.reduced() {
                    s.seconds = 0.;
                    s.hover_amount = 0.;
                    s.cursor = None;
                    s.nav_start = None;
                    s.apply_start = None;
                    s.pop_start = None;
                }
            }
        });
        self.preview();
        self.repaint_all();
    }
    fn repaint_all(&self) {
        unsafe {
            // Queue one whole-tree invalidation. The root's composited
            // extended style buffers native child erases/frames as well as
            // our owner-drawn surfaces; animation ticks remain localized.
            self.redraw_tree(false);
        }
    }
    unsafe fn redraw_tree(&self, immediate: bool) {
        // RDW_NOERASE is deliberately absent: newly revealed standard edit,
        // static and combo controls must paint their native backgrounds,
        // including their non-client edges after hidden SWP_NOREDRAW layout.
        let flags = RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_ERASE | RDW_FRAME
            | if immediate { RDW_UPDATENOW } else { 0 };
        if RedrawWindow(self.root, null(), null_mut(), flags) == 0 {
            // Keep normal queued paint as a fallback; never hide the root or
            // lock the desktop, even if an immediate redraw cannot be made.
            InvalidateRect(self.root, null(), 1);
            for c in &self.items {
                if GetWindowLongPtrW(c.h, GWL_STYLE) & WS_VISIBLE as isize != 0 {
                    InvalidateRect(c.h, null(), 1);
                }
            }
        }
    }
    fn layout(&mut self) {
        unsafe {
            let mut b = RECT::default();
            GetClientRect(self.root, &mut b);
            if b.right < 10 || b.bottom < 10 {
                return;
            }
            let dpi = GetDpiForWindow(self.root).max(96);
            let g = geometry(b.right, b.bottom, self.a.appearance().theme, dpi, self.page);
            STYLE.with(|s| {
                if let Some(s) = s.borrow_mut().as_mut() {
                    s.geometry = g;
                    s.shell_motion_available = true;
                }
            });
            let px = (15. * scale_for(b.right, b.bottom, dpi)).round() as i32;
            let update = self.fonts.as_ref().map_or(true, |f| f.px != px);
            let new = if update { Some(Fonts::new(px)) } else { None };
            let fonts = new.as_ref().or(self.fonts.as_ref()).unwrap();
            let _quiet = CommandSilence::enter();
            let mut placements = Vec::with_capacity(self.items.len());
            for c in &self.items {
                let r = item_rect(c, g, b.right, b.bottom, dpi);
                let font = if c.id == 1 || c.id == 5 || c.id == 0 && c.y == 82 {
                    fonts.title.handle
                } else if c.is_button || c.id == 2 {
                    fonts.bold.handle
                } else if matches!(c.id, 3 | 4 | 690 | 691) || (c.id == 0 && c.w < 200) {
                    fonts.small.handle
                } else {
                    fonts.normal.handle
                };
                if SendMessageW(c.h, WM_GETFONT, 0, 0) != font as isize {
                    SendMessageW(c.h, WM_SETFONT, font as usize, 0);
                }
                if c.is_combo {
                    let height = (fonts.px + 9) as isize;
                    for index in [usize::MAX, 0] {
                        if SendMessageW(c.h, CB_GETITEMHEIGHT, index, 0) != height {
                            SendMessageW(c.h, CB_SETITEMHEIGHT, index, height);
                        }
                    }
                }
                placements.push((c.h, r));
            }
            // All controls get their final geometry in a single batch; the
            // fallback still suppresses individual redraws during placement.
            let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW;
            let mut batch = BeginDeferWindowPos(placements.len() as i32);
            for (h, r) in &placements {
                if batch.is_null() { break }
                batch = DeferWindowPos(batch, *h, null_mut(), r.left, r.top,
                    (r.right - r.left).max(1), (r.bottom - r.top).max(1), flags);
            }
            if batch.is_null() || EndDeferWindowPos(batch) == 0 {
                for (h, r) in placements {
                    SetWindowPos(h, null_mut(), r.left, r.top,
                        (r.right - r.left).max(1), (r.bottom - r.top).max(1), flags);
                }
            }
            if let Some(new) = new {
                let old = self.fonts.replace(new);
                if self.building_page { self.staged_old_fonts = old; }
            }
        }
        if !self.building_page {
            self.repaint_all();
        }
    }
    fn note(&mut self, s: impl Into<String>) {
        let source = s.into();
        self.notice = loc_notice(self.lang(), &source);
        self.set(90, &self.notice);
    }
    fn note_localized(&mut self, s: String) {
        self.notice = s;
        self.set(90, &self.notice);
    }
    fn report_error(&mut self, e: &str) {
        let e = loc_error(self.lang(), e);
        self.note_localized(loc_fmt(self.lang(), "Não concluído: {0}", &[&e]));
    }
    fn ask(&mut self, s: &str) -> bool {
        if self.smoke {
            return self.fixture.answers.pop_front().unwrap_or(false);
        }
        unsafe {
            MessageBoxW(
                self.root,
                w(tr(self.lang(), s)).as_ptr(),
                w(tr(self.lang(), "Scape Local • Confirmação")).as_ptr(),
                MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
            ) == IDYES
        }
    }
    fn telemetry(&self) -> String {
        let lang = self.lang();
        let st = &self.a.status;
        let batt = st
            .battery_percent
            .map_or(tr(lang, "Desconhecida").into(), |x| format!("{x}%"));
        let mut text=loc_fmt(
            lang,
            "Bateria: {0}     Carregamento: {1}     Ligação sem fios: {2}\r\nMicrofone silenciado: {3}     Haste de microfone: {4}\r\nSem telemetria não é possível distinguir repouso, base de carregamento, Bluetooth ou desligado.",
            &[
                &batt,
                tr(lang, yn(st.charging)),
                tr(lang, yn(st.wireless_connected)),
                tr(lang, yn(st.muted)),
                tr(lang, yn(st.boom_connected)),
            ],
        );
        if self.a.hardware_candidate(){
            let status=if self.a.hardware_busy(){tr(lang,"Operação real em curso.").to_owned()}
                else if let Some(age)=self.a.last_status_age_seconds(){
                    loc_fmt(lang,"Última leitura há {0} s; não há consulta automática.",&[&age.to_string()])
                }else{tr(lang,"Sessão real desligada; estado desconhecido.").to_owned()};
            let eq=st.active_eq_slot.map_or(tr(lang,"Desconhecido").to_owned(),|v|v.to_string());
            let volume=st.sidetone_percent.map_or(tr(lang,"Desconhecido").to_owned(),|v|format!("{v}%"));
            let observed=loc_fmt(lang,"Auscultadores ligados (lido): {0}\r\nEQ ativo: {1}  RGB selecionado: {2}\r\nRetorno ligado: {3}  Nível de retorno: {4}  ENC: {5}",
                &[tr(lang,yn(st.connected)),&eq,tr(lang,yn(st.lights_enabled)),tr(lang,yn(st.sidetone_enabled)),&volume,tr(lang,yn(st.noise_cancellation))]);
            text=format!("{status}\r\n{observed}\r\n{text}");
        }
        text
    }
    fn device_text(&self) -> String {
        self.devices
            .lines()
            .map(|line| tr(self.lang(), line))
            .collect::<Vec<_>>()
            .join("\r\n")
    }
    fn heading(&self) -> &'static str {
        if self.page != 0 {
            return tr(self.lang(),PAGES[self.page]);
        }
        appearance_theme_heading(self.lang(),self.a.appearance().theme)
    }
    fn profile_labels(&self)->Vec<String>{
        self.a.profiles.iter().map(|p|local_profile_label(self.lang(),p).to_owned()).collect()
    }
    fn rule_labels(&self)->Vec<String>{
        self.a.rules.iter().map(|r|format!("{}  →  {}",r.executable,
            local_profile_label(self.lang(),&self.a.profiles[r.profile_index]))).collect()
    }
    /// Re-label by index without emptying the native dropdown. Insert a new
    /// label before removing its predecessor, so a failed insert cannot
    /// discard an existing item. Preserve selection by index, and recover a
    /// missing selection from the local model instead of showing a blank list.
    fn replace_combo_labels(&self,id:i32,labels:&[String]){
        let h=self.h(id);if h.is_null(){return}
        let _quiet=CommandSilence::enter();
        unsafe{
            let old_count=SendMessageW(h,CB_GETCOUNT,0,0);
            if old_count<0{return}
            let selected=SendMessageW(h,CB_GETCURSEL,0,0);
            let mut count=old_count as usize;
            let mut complete=true;
            for (i,label) in labels.iter().enumerate(){
                if i<count{
                    let len=SendMessageW(h,CB_GETLBTEXTLEN,i,0);
                    let same=if (0..=10_000).contains(&len){
                        let mut buf=vec![0u16;len as usize+1];
                        let copied=SendMessageW(h,CB_GETLBTEXT,i,buf.as_mut_ptr() as isize);
                        copied>=0&&(copied as usize)<buf.len()&&String::from_utf16_lossy(&buf[..copied as usize])==*label
                    }else{false};
                    if same{continue}
                    let inserted=SendMessageW(h,CB_INSERTSTRING,i,w(label).as_ptr() as isize);
                    if inserted!=i as isize{
                        if inserted>=0{SendMessageW(h,CB_DELETESTRING,inserted as usize,0);}
                        complete=false;break
                    }
                    if SendMessageW(h,CB_DELETESTRING,i+1,0)<0{
                        // Roll back the insertion; leave the old entry in place.
                        SendMessageW(h,CB_DELETESTRING,i,0);
                        complete=false;break
                    }
                }else{
                    let inserted=SendMessageW(h,CB_ADDSTRING,0,w(label).as_ptr() as isize);
                    if inserted!=i as isize{
                        if inserted>=0{SendMessageW(h,CB_DELETESTRING,inserted as usize,0);}
                        complete=false;break
                    }
                    count+=1;
                }
            }
            // Only reconcile surplus entries after all desired insertions.
            // A mere language change has the same number of model entries.
            if complete{
                while count>labels.len(){
                    if SendMessageW(h,CB_DELETESTRING,count-1,0)<0{break}
                    count-=1;
                }
            }
            let actual=SendMessageW(h,CB_GETCOUNT,0,0);
            if actual>0{
                let n=actual as usize;
                let fallback=match id{
                    501|604=>self.a.selected_index.min(n-1),
                    508=>(self.a.selected_index+1)%n,
                    300=>self.eqslot.min(n-1),
                    700=>AppearanceTheme::ALL.iter().position(|t|*t==self.a.appearance().theme).unwrap_or(0).min(n-1),
                    _=>0,
                };
                let target=if selected>=0&&(selected as usize)<n{selected as usize}else{fallback};
                if SendMessageW(h,CB_GETCURSEL,0,0)!=target as isize{
                    SendMessageW(h,CB_SETCURSEL,target,0);
                }
            }
        }
    }
    fn refresh_local_profile_labels(&self){
        match self.page{
            4=>{
                let names=self.profile_labels();
                self.replace_combo_labels(501,&names);self.replace_combo_labels(508,&names);
            }
            5=>{
                self.replace_combo_labels(604,&self.profile_labels());
                let mut rules=self.rule_labels();
                if rules.is_empty(){rules.push(tr(self.lang(),"Sem regras").to_owned());}
                self.replace_combo_labels(606,&rules);
            }
            _=>{}
        }
    }
    /// Re-localize the EQ name only if it is still our displayed label;
    /// never discard or translate an unfinished user edit.
    fn refresh_eq_name_language(&self){
        if self.page!=2||self.h(303).is_null(){return}
        let text=self.t(303);
        let preset=&self.a.draft.eq_presets[self.eqslot];
        let unchanged=self.eq_name_display.borrow().as_ref().is_some_and(|s|s.matches(self.eqslot,preset,&text));
        if unchanged{self.reset_eq_name_display();}
    }
    fn reset_eq_name_display(&self){
        if self.page!=2||self.h(303).is_null(){return}
        let shown=DisplayedEqName::new(self.lang(),self.eqslot,&self.a.draft.eq_presets[self.eqslot]);
        self.set(303,&shown.shown);
        *self.eq_name_display.borrow_mut()=Some(shown);
    }
    fn profile_text(&self) -> String {
        loc_fmt(
            self.lang(),
            if self.a.storage_recovery_notice().is_some() {
                "Perfil local: {0} • Sessão sem gravação"
            } else {
                "Perfil local: {0}"
            },
            &[local_profile_label(self.lang(),&self.a.draft)],
        )
    }
    fn relabel(&self) {
        let lang = self.lang();
        let _quiet = CommandSilence::enter();
        unsafe {
            for item in &self.items {
                if let Some(c) = item.caption.as_deref() {
                    // Both dynamic labels are set once below; don't briefly
                    // replace the visible profile name with its generic label.
                    if !matches!(item.id, 3 | 5) && !(item.id==2&&self.a.hardware_candidate())
                        && !(FRACTAL_CARD_START..FRACTAL_CARD_START+FractalTheme::ALL.len() as i32).contains(&item.id) {
                        set_text_if_changed(item.h, tr(lang, c));
                    }
                }
                if let Some(opts) = &item.choices {
                    let labels:Vec<String>=opts.iter().enumerate().map(|(i,o)|combo_label(lang,item.id,i,o).to_owned()).collect();
                    self.replace_combo_labels(item.id,&labels);
                }
            }
            set_text_if_changed(self.root,tr(lang,if self.a.hardware_candidate(){"Scape Local • Candidato hardware não validado"}else{"Scape Local • Configuração dos auscultadores"}));
            let p = self.a.appearance();
            SendMessageW(
                self.h(700),
                CB_SETCURSEL,
                AppearanceTheme::ALL
                    .iter()
                    .position(|x| *x == p.theme)
                    .unwrap_or(0),
                0,
            );
            SendMessageW(
                self.h(701),
                CB_SETCURSEL,
                UiLanguage::ALL
                    .iter()
                    .position(|x| *x == p.language)
                    .unwrap_or(0),
                0,
            );
            SendMessageW(self.h(702), BM_SETCHECK, p.animations as usize, 0);
        }
        self.refresh_swatches();
        self.refresh_fractal_selection();
        self.refresh_local_profile_labels();
        self.refresh_eq_name_language();
        self.refresh_live_controls();
        self.set(3, &self.profile_text());
        self.set(5, self.heading());
        if self.page == 0 {
            self.set(101, &self.device_text());
            self.set(102, &self.telemetry());
        }
        if self.page == 4 {
            let report = match self.profile_report {
                ProfileReport::Draft => self.a.compare(),
                ProfileReport::History => self.a.history_summary(),
                ProfileReport::Comparison(a, b) => self
                    .a
                    .compare_profiles(a, b)
                    .unwrap_or_else(|e| loc_error(lang, &e)),
            };
            self.set(511, &report.replace('\n', "\r\n"));
        }
        if self.page == 2 {
            self.set(
                302,
                tr(
                    lang,
                    if self.a.hardware_candidate(){
                        if self.a.draft.active_eq_slot as usize==self.eqslot+1{"Ativo local"}else{"Ativar local"}
                    }else if self.a.draft.active_eq_slot as usize == self.eqslot + 1 {
                        "EQ ativo"
                    } else {
                        "Tornar ativo"
                    },
                ),
            );
        }
    }
    fn switch_appearance(&mut self, p: AppearancePrefs, message: &str) -> Result<(), String> {
        self.a.set_appearance(p);
        self.sync_style();
        self.start = Instant::now();
        self.relabel();
        self.layout();
        self.preview();
        if self.tray && !self.smoke {
            update_tray_tip(self.root);
        }
        // Keep the draft and history untouched. The appearance-only persistence
        // method cannot save an unfinished edit or publish an audio setting.
        if !self.smoke {
            if let Err(e) = self.a.persist_appearance() {
                let e = loc_error(self.lang(), &e);
                self.note_localized(loc_fmt(
                    self.lang(),
                    "A aparência mudou apenas nesta sessão. {0}",
                    &[&e],
                ));
                return Ok(());
            }
        }
        self.note(message);
        Ok(())
    }
    fn preview(&self) {
        let seconds = STYLE.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(s) = s.as_mut() {
                s.seconds = if s.reduced() {
                    0.
                } else {
                    self.start.elapsed().as_secs_f64()
                };
                s.seconds
            } else {
                0.
            }
        });
        let scene = match self.page {
            0 => Scene {
                dashboard: Some((
                    self.a.draft.clone(),
                    appearance::DashboardSummary {
                        profiles: self.a.profiles.iter().map(|p| p.name.clone()).collect(),
                        display_profiles:self.profile_labels(),
                        selected_index: self.a.selected_index,
                        rules_count: self.a.rules.len(),
                        pinned: self.a.manual_override(),
                        telemetry: self.dashboard_telemetry(),
                    },
                )),
                ..Scene::default()
            },
            1 => Scene {
                leds: self
                    .preview_lighting()
                    .and_then(|l| l.preview(seconds as f32).ok()),
                ..Scene::default()
            },
            2 => {
                let p = &self.a.draft.eq_presets[self.eqslot];
                Scene {
                    curve: (0..160)
                        .map(|i| {
                            p.response_db(20. * 1000f32.powf(i as f32 / 159.))
                                .unwrap_or(0.)
                        })
                        .collect(),
                    ..Scene::default()
                }
            }
            _ => Scene::default(),
        };
        SCENE.with(|v| *v.borrow_mut() = scene);
        let h = self.h(95);
        if !h.is_null() {
            unsafe {
                InvalidateRect(h, null(), 0);
            }
        }
    }

    fn dashboard_telemetry(&self)->appearance::DashboardTelemetry{
        appearance::DashboardTelemetry::from_live_read(
            self.a.is_live(),self.a.hardware_busy(),&self.a.status,self.a.last_status_age_seconds())
    }
    /// Only the already-observed telemetry is copied to the dashboard. No
    /// device query belongs in a paint callback or timer. Refresh even under
    /// reduced motion; invalidate only the local card scene when changed.
    fn refresh_dashboard_telemetry(&self){
        if self.page!=0{return}
        let observed=self.dashboard_telemetry();
        let changed=SCENE.with(|scene|{
            let mut scene=scene.borrow_mut();
            if let Some((_,summary))=scene.dashboard.as_mut(){
                if summary.telemetry!=observed{
                    summary.telemetry=observed;return true
                }
            }
            false
        });
        if changed{let h=self.h(95);if !h.is_null(){unsafe{InvalidateRect(h,null(),0);}}}
    }

    fn commit_page_swap(&mut self, retired: Vec<Item>, staged_from: usize) {
        // New HWNDs already have their final rectangles. Reveal present ones
        // first, then retire the previous page in the same deferred batch.
        // Hidden swatch slots were never shown and need no visibility change.
        let mut visibility: Vec<(HWND, bool)> = self.items[staged_from..].iter()
            .filter(|c| staged_item_visible(c.id, self.lighting_palette.len()))
            .map(|c| (c.h, true)).collect();
        visibility.extend(retired.iter().map(|c| (c.h, false)));
        self.building_page = false;
        unsafe {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, IsWindowEnabled, SetFocus};
            let visible_commit = !self.smoke && IsWindowVisible(self.root) != 0 && IsIconic(self.root) == 0;
            let focus_id = if visible_commit && GetActiveWindow() == self.root {
                let focus = GetFocus();
                retired.iter().find(|c| c.h == focus && c.id > 0).map(|c| c.id)
            } else { None };
            // Prime the large destination preview before changing visibility.
            // If allocation fails the normal buffered WM_PAINT remains valid.
            let _prepared = PreparedPreviewGuard::enter(self.h(95), visible_commit);
            // SWP_NOREDRAW is correct for *hidden layout*, not for revealing
            // a new HWND: it can leave an unpainted/clipped child region in
            // the compositor. Allow Win32 to invalidate the reveal/hide.
            let base = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            if !visibility.is_empty() {
                let mut batch = BeginDeferWindowPos(visibility.len() as i32);
                for (h, visible) in &visibility {
                    if batch.is_null() { break }
                    let flags = base | if *visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
                    batch = DeferWindowPos(batch, *h, null_mut(), 0, 0, 0, 0, flags);
                }
                if batch.is_null() || EndDeferWindowPos(batch) == 0 {
                    // Even in the fallback order, don't hide the previous
                    // page before the destination controls are revealed.
                    for (h, visible) in visibility {
                        let flags = base | if visible { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW };
                        if SetWindowPos(h, null_mut(), 0, 0, 0, 0, flags) == 0 {
                            ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
                        }
                    }
                }
            }
            if let Some(id) = focus_id {
                let mut h = self.h(id);
                if h.is_null() || IsWindowVisible(h) == 0 || IsWindowEnabled(h) == 0 {
                    h = self.h(10 + self.page as i32);
                }
                if !h.is_null() && IsWindowVisible(h) != 0 && IsWindowEnabled(h) != 0 {
                    SetFocus(h);
                }
            }
            // The composited root paints the whole new tree, including
            // native child backgrounds and borders, before presenting it.
            // Never destroy the retired HWNDs or their fonts before that pass.
            self.redraw_tree(visible_commit);
            for c in retired { DestroyWindow(c.h); }
            self.staged_old_fonts = None;
        }
    }

    fn draw(&mut self) {
        self.sync_style();
        self.update_lighting_paint();
        self.profile_report = ProfileReport::Draft;
        let _quiet = CommandSilence::enter();
        let keep_shell = PERSISTENT_SHELL_IDS.iter().all(|id| !self.h(*id).is_null());
        let mut retired = Vec::new();
        for c in std::mem::take(&mut self.items) {
            if keep_shell && persistent_shell_id(c.id) {
                self.items.push(c);
            } else {
                retired.push(c);
            }
        }
        let staged_from = self.items.len();
        self.building_page = true;
        if !keep_shell {
        // Keep id1 and its native accessible name stable across page swaps.
        self.add("STATIC", "Scape Local", 1, 0, 0, 100, 24, BRAND_STATIC_STYLE);
        self.add("STATIC",if self.a.hardware_candidate(){"REAL • desligado"}else{"SIMULAÇÃO OFFLINE"},2,0,0,100,24,BRAND_STATIC_STYLE);
        self.add("STATIC", "Perfil local", 3, 0, 0, 100, 24, 0);
        self.add("STATIC", "Explorar", 4, 0, 0, 100, 24, 0);
        self.add("STATIC", "Tema", 690, 0, 0, 100, 24, 0);
        self.add("STATIC", "Idioma", 691, 0, 0, 100, 24, 0);
        let prefs = self.a.appearance();
        let themes = AppearanceTheme::ALL.map(|theme| theme.label());
        let languages = UiLanguage::ALL.map(endonym);
        self.combo(
            700,
            &themes,
            AppearanceTheme::ALL
                .iter()
                .position(|x| *x == prefs.theme)
                .unwrap_or(0),
            0,
            0,
            100,
        );
        self.combo(
            701,
            &languages,
            UiLanguage::ALL
                .iter()
                .position(|x| *x == prefs.language)
                .unwrap_or(0),
            0,
            0,
            100,
        );
        self.cb(702, "Animações", prefs.animations, 0, 0, 80);
        for (i, p) in PAGES.iter().enumerate() {
            self.btn(10 + i as i32, p, 12 + i as i32 * 139, 38, 133);
        }
        }
        self.add("STATIC", self.heading(), 5, 16, 82, 824, 28, 0);
        let p = self.a.draft.clone();
        match self.page {
            0 => {
                if self.a.hardware_candidate(){
                    self.add("ScapeLocalPreview","",95,16,112,824,243,0);
                    self.btn(100,"Ver dispositivos no Windows",16,360,226);
                    self.btn(103,"Ver diagnóstico local",252,360,194);
                    self.btn(104,"Recolher na área de notificação",456,360,260);
                    self.memo(101,&self.device_text(),16,395,396,89);
                    self.memo(102,&self.telemetry(),424,395,416,89);
                }else{
                    self.add("ScapeLocalPreview", "", 95, 16, 112, 824, 300, 0);
                    self.btn(100, "Ver dispositivos no Windows", 16, 414, 226);
                    self.btn(103, "Ver diagnóstico local", 252, 414, 194);
                    self.btn(104, "Recolher na área de notificação", 456, 414, 260);
                    self.memo(101, &self.device_text(), 16, 447, 396, 37);
                    self.memo(102, &self.telemetry(), 424, 447, 416, 37);
                }
            }

            1 => {
                self.btn(RGB_TAB_FRACTAL,"Temas Fractal",16,112,190);
                self.btn(RGB_TAB_CUSTOM,"Iluminação personalizada",214,112,245);
                match self.lighting_tab{
                    LightingTab::Fractal=>self.fractal_lighting_page(),
                    LightingTab::Custom=>self.custom_lighting_page(&p.lighting),
                }
            }
            2 => {
                if self.a.hardware_candidate(){
                    self.label("Posição local",16,115,105,20);
                    self.combo(300,&["EQ 1 (fábrica)","EQ 2","EQ 3"],self.eqslot,128,111,135);
                }else{
                    self.label("Posição no perfil local", 16, 115, 157, 20);
                    self.combo(300, &["EQ 1", "EQ 2", "EQ 3"], self.eqslot, 175, 111, 85);
                }
                self.btn(301, "Abrir posição", 269, 109, 120);
                self.btn(
                    302,
                    if self.a.hardware_candidate(){
                        if p.active_eq_slot as usize==self.eqslot+1{"Ativo local"}else{"Ativar local"}
                    }else if p.active_eq_slot as usize == self.eqslot + 1 {
                        "EQ ativo"
                    } else {
                        "Tornar ativo"
                    },
                    402,
                    109,
                    100,
                );
                self.label("Nome", 510, 115, 54, 20);
                let presentation=DisplayedEqName::new(self.lang(),self.eqslot,&p.eq_presets[self.eqslot]);
                self.edit(303,&presentation.shown,572,110,265);
                *self.eq_name_display.borrow_mut()=Some(presentation);
                for (s, x, ww) in [
                    ("Usar", 16, 55),
                    ("Filtro", 86, 188),
                    ("Frequência (Hz)", 290, 130),
                    ("Ganho (dB)", 440, 130),
                    ("Q", 585, 75),
                ] {
                    self.label(s, x, 151, ww, 18)
                }
                for j in 0..5 {
                    let b = p.eq_presets[self.eqslot].bands.get(j);
                    let y = 175 + j as i32 * 35;
                    let n = 310 + j as i32 * 6;
                    self.cb(n, &format!("{}", j + 1), b.is_some(), 16, y, 58);
                    self.combo(
                        n + 1,
                        &FILTERS,
                        b.map(|b| b.filter.protocol_id() as usize).unwrap_or(0),
                        85,
                        y,
                        188,
                    );
                    self.edit(
                        n + 2,
                        &b.map(|x| x.freq_hz)
                            .unwrap_or([80, 250, 1000, 4000, 10000][j])
                            .to_string(),
                        290,
                        y,
                        116,
                    );
                    self.edit(
                        n + 3,
                        &b.map(|x| x.gain_db).unwrap_or(0.).to_string(),
                        440,
                        y,
                        110,
                    );
                    self.edit(n + 4, &b.map(|x| x.q).unwrap_or(1.).to_string(), 585, y, 75);
                }
                let choices:Vec<&str>=std::iter::once("Predefinições EQ 2/3")
                    .chain(eq::COMMUNITY_EQ_NAMES.iter().copied()).collect();
                self.combo(EQ_COMMUNITY_COMBO,&choices,0,675,145,165);
                unsafe{
                    let h=self.h(EQ_COMMUNITY_COMBO);
                    // The closed field fits the existing right-hand column;
                    // a wider native drop-list preserves long preset names.
                    let dpi=GetDpiForWindow(self.root).max(96);
                    SendMessageW(h,CB_SETDROPPEDWIDTH,(330*dpi/96) as usize,0);
                }
                self.refresh_community_control();
                self.btn(350, "Atualizar curva", 675, 173, 165);
                if self.a.hardware_candidate(){
                    self.btn(LIVE_EQ_SELECT,"Selecionar EQ real",675,207,165);
                    self.btn(LIVE_EQ_INSPECT,"Ler EQ físico",675,241,165);
                    // Native accessible text; the current local editor and
                    // last physical observation are not the same thing.
                    self.add("STATIC","",LIVE_EQ_STATUS,675,275,165,65,0);
                }
                self.add("ScapeLocalPreview", "", 95, 16, 343, 824, 96, 0);
                self.edit(351, "", 16, 443, 485);
                self.btn(352, "Importar código EQ", 510, 440, 158);
                self.btn(353, "Gerar código EQ", 678, 440, 162);
            }
            3 => {
                self.cb(
                    401,
                    "Ouvir a minha voz nos auscultadores (retorno)",
                    p.mic.sidetone_enabled,
                    16,
                    132,
                    700,
                );
                self.label("Nível de retorno (0 a 100%)", 16, 180, 228, 22);
                self.edit(402, &p.mic.sidetone_percent.to_string(), 260, 175, 85);
                self.cb(
                    403,
                    "Cancelamento de ruído do microfone",
                    p.mic.noise_cancellation,
                    16,
                    228,
                    630,
                );
                self.btn(404, "Guardar no rascunho", 16, 284, 213);
                self.label("O volume de entrada pertence ao Windows. Esta aplicação não grava nem reproduz som e não altera as definições globais de áudio.",16,348,795,54);
            }
            4 => self.profiles_page(),
            5 => self.rules_page(),
            _ => {}
        }
        if self.a.hardware_candidate(){
            self.live_footer();
        }else{
            self.btn(80, "Desfazer", 16, 489, 116);
            self.btn(81, "Aplicar (simular)", 145, 489, 163);
            self.btn(82, "Guardar perfil local", 322, 489, 185);
        }
        self.memo(90, &self.notice.clone(), 16, 528, 826, 38);
        self.relabel();
        self.layout();
        self.preview();
        self.commit_page_swap(retired, staged_from);
        if self.tray && !self.smoke {
            update_tray_tip(self.root);
        }
        self.dirty = false;
    }

    fn live_footer(&mut self){
        // Keep local storage distinct from device mutations. The prominent
        // action on a hardware domain is never a simulation. The local
        // simulation of the complete draft remains available in Overview,
        // Profiles and Rules, and the simulator retains its original footer.
        self.btn(80,"Desfazer",16,489,82);
        self.btn(82,"Guardar perfil local",104,489,164);
        match self.page{
            1=>{
                self.btn(LIVE_RGB_SAVE,"Guardar iluminação nos auscultadores",274,489,265);
                self.btn(LIVE_RGB,"Ligar/desligar RGB",545,489,126);
            }
            2=>{
                self.btn(LIVE_EQ,"Prévia EQ real",274,489,185);
                self.btn(LIVE_EQ_SAVE,"Guardar EQ (persistente)",465,489,206);
            }
            3=>{
                self.btn(LIVE_SIDETONE,"Ajustar retorno real",274,489,185);
                self.btn(LIVE_ENC,"Aplicar ENC real",465,489,206);
            }
            _=>{
                self.btn(81,"Simular rascunho (local)",274,489,265);
                self.btn(LIVE_REFRESH,"Ler estado",545,489,126);
            }
        }
        self.btn(LIVE_CONNECT,"Ligar real",677,489,103);
        self.btn(LIVE_CANCEL,"Parar",786,489,54);
    }
    fn refresh_connection_indicator(&self){
        let candidate=self.a.hardware_candidate();
        let open=self.a.is_live();
        let age=self.a.last_status_age_seconds();
        let state=connection_lamp(candidate,self.a.hardware_busy(),open,self.a.status.connected,age);
        let lang=self.lang();
        let caption=match state{
            ConnectionLamp::Simulation=>tr(lang,"SIMULAÇÃO OFFLINE").to_owned(),
            ConnectionLamp::Checking=>tr(lang,"REAL • em curso").to_owned(),
            ConnectionLamp::Confirmed=>{
                let age=age.unwrap_or(0).to_string();
                if let Some(percent)=self.a.status.battery_percent.filter(|n|*n<=100){
                    loc_fmt(lang,"Ligado · bateria {0}% ({1}s)",&[&percent.to_string(),&age])
                }else{loc_fmt(lang,"Ligado (lido há {0}s)",&[&age])}
            }
            ConnectionLamp::Stale=>if let Some(age)=age{loc_fmt(lang,"Leitura antiga ({0}s)",&[&age.to_string()])}
                else{tr(lang,"REAL • por confirmar").to_owned()},
            ConnectionLamp::Unknown=>tr(lang,if self.a.hardware_poisoned(){"REAL • reiniciar"}else if open{"REAL • por confirmar"}else{"REAL • desligado"}).to_owned(),
        };
        let changed=CONNECTION_PAINT.with(|lamp|lamp.replace(state)!=state);
        self.set(2,&caption);
        if changed{let h=self.h(2);if !h.is_null(){unsafe{InvalidateRect(h,null(),0);}}}
    }
    fn refresh_community_control(&self){
        if self.page!=2{return}
        let h=self.h(EQ_COMMUNITY_COMBO);
        if !h.is_null(){
            unsafe{windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(
                h,(matches!(self.eqslot,1|2)&&!self.a.hardware_busy()) as i32);}
        }
    }
    fn refresh_eq_status(&self){
        if self.page!=2||!self.a.hardware_candidate(){return}
        let connected=self.a.is_live()&&self.a.status.connected==Some(true);
        let active=if connected{self.a.status.active_eq_slot}else{None};
        let slot=self.eqslot as u8+1;
        let bands=(0..5).filter(|j|self.checked(310+j*6)).count();
        let physical=active.map_or_else(||tr(self.lang(),"Desconhecido").to_owned(),|v|v.to_string());
        let hint=if slot==1{"EQ 1 Balanced: só leitura real."}
            else if active.is_none(){"Lê primeiro o estado real."}
            else if active!=Some(slot){"Seleciona primeiro o EQ real."}
            else{"Ganho 0 dB = sem efeito."};
        self.set(LIVE_EQ_STATUS,&loc_fmt(self.lang(),"EQ físico (lido): {0}\r\nBandas Usar: {1}/5\r\n{2}",
            &[&physical,&bands.to_string(),tr(self.lang(),hint)]));
        self.set(LIVE_EQ_SELECT,tr(self.lang(),if slot!=1&&active==Some(slot){"Selecionado real"}else{"Selecionar EQ real"}));
    }
    fn refresh_live_controls(&self){
        self.refresh_connection_indicator();
        self.refresh_dashboard_telemetry();
        self.refresh_community_control();
        if !self.a.hardware_candidate(){return}
        self.refresh_eq_status();
        let busy=self.a.hardware_busy();
        let open=self.a.is_live();
        let poisoned=self.a.hardware_poisoned();
        let confirmed_headset=open&&!poisoned&&self.a.status.connected==Some(true);
        let cancellable=self.pending_live.as_ref().is_some_and(|p|!p.cancel.load(Ordering::Acquire));
        let h=self.h(LIVE_CONNECT);
        if !h.is_null(){
            self.set(LIVE_CONNECT,tr(self.lang(),if poisoned{"Reinicia a app"}else if open{"Desligar real"}else{"Ligar real"}));
        }
        let (select_eq,edit_eq)=live_eq_actions(self.eqslot as u8+1,confirmed_headset,self.a.status.active_eq_slot,busy);
        unsafe{
            for id in LIVE_CONNECT..=LIVE_EQ_INSPECT {
                if id==LIVE_EQ_STATUS{continue}
                let h=self.h(id);if h.is_null(){continue}
                let enabled=match id{
                    LIVE_CONNECT=>!busy&&!poisoned,
                    LIVE_REFRESH=>!busy&&open&&!poisoned,
                    LIVE_EQ_INSPECT=>!busy&&confirmed_headset,
                    LIVE_CANCEL=>busy&&cancellable,
                    LIVE_EQ_SELECT=>select_eq,
                    LIVE_EQ|LIVE_EQ_SAVE=>edit_eq,
                    _=>!busy&&confirmed_headset,
                };
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h,enabled as i32);
            }
        }
    }
    fn launch_real_job(&mut self,command:LiveCommand,prompt:&str)->Result<(),String>{
        if self.smoke||!self.a.hardware_candidate(){return Err("Comunicação real não autorizada nesta sessão.".into())}
        if self.pending_live.is_some(){return Err("Aguarda ou cancela a operação real em curso.".into())}
        if !self.ask(prompt){
            self.note("Operação real cancelada antes de comunicar.");
            return Ok(())
        }
        let persistent_rgb=matches!(&command,LiveCommand::RgbSave(_));
        let persistent_eq=matches!(&command,LiveCommand::EqSave{..});
        let eq_inspection=matches!(&command,LiveCommand::EqInspect{..});
        let eq_related=matches!(&command,LiveCommand::EqSelect{..}|LiveCommand::EqTemporary{..}|LiveCommand::EqSave{..}|LiveCommand::EqInspect{..});
        let job=self.a.start_live_job(command,true)?;
        let cancel=job.cancellation_token();
        let (sender,receiver)=mpsc::channel();
        if std::thread::Builder::new().name("scape-live-operation".into()).spawn(move||{
            let _=sender.send(job.execute());
        }).is_err(){
            self.a.abandon_live_job();
            self.refresh_live_controls();
            if self.page==0{self.set(102,&self.telemetry());}
            return Err("Não foi possível iniciar a operação real.".into())
        }
        self.pending_live=Some(PendingLive{receiver,cancel,persistent_rgb,persistent_eq,eq_related,eq_inspection});
        self.reset_auto_tracking();
        self.refresh_live_controls();
        if self.page==0{self.set(102,&self.telemetry());}
        self.note("Operação real em curso. Usa Parar para cancelar.");
        Ok(())
    }
    fn cancel_real_job(&mut self){
        if let Some(p)=self.pending_live.as_ref(){
            p.cancel.store(true,Ordering::Release);
            self.refresh_live_controls();
            self.note("Cancelamento pedido; aguarda o encerramento da sessão real.");
        }
    }
    fn poll_real_job(&mut self){
        let Some(p)=self.pending_live.as_ref()else{return};
        let result=match p.receiver.try_recv(){
            Ok(outcome)=>Some(Ok(outcome)),
            Err(mpsc::TryRecvError::Disconnected)=>Some(Err(())),
            Err(mpsc::TryRecvError::Empty)=>None,
        };
        let Some(result)=result else{return};
        let cancelled=p.cancel.load(Ordering::Acquire);
        let persistent_rgb=p.persistent_rgb;
        let persistent_eq=p.persistent_eq;
        let eq_related=p.eq_related;
        let eq_inspection=p.eq_inspection;
        self.pending_live.take();
        let mut worker_failure=false;
        let result=match result{
            Ok(outcome)=>{
                let receipt=self.a.finish_live_job(outcome);
                worker_failure=receipt.is_err();
                if cancelled{
                    // Retain a worker failure even if cancellation arrived
                    // before the UI received it; do not overwrite its cause.
                    self.a.abandon_live_job();
                    if receipt.is_ok(){Err("Operação real cancelada; resultado por verificar.".into())}else{receipt}
                }else{receipt}
            }
            Err(())=>{self.a.abandon_live_job();Err("A operação real terminou sem resultado verificável.".into())}
        };
        self.refresh_live_controls();
        self.reset_auto_tracking();
        if self.page==0{self.set(102,&self.telemetry());}
        match result{
            Ok(msg)=>{
                let mut receipt=loc_notice(self.lang(),&msg);
                // Only a freshly completed explicit read can trigger a real
                // battery notice. Never reuse stale telemetry in the timer.
                let sample=self.a.status.battery_percent.map_or(BatterySample::Unknown,BatterySample::Verified);
                if let Some(alert)=self.battery_alert(sample){receipt.push_str("\r\n");receipt.push_str(&alert);}
                self.note_localized(receipt);
                if persistent_rgb||persistent_eq||eq_inspection{
                    let title=tr(self.lang(),if persistent_eq||eq_inspection{"Resultado do EQ real"}else{"Resultado da iluminação real"});
                    unsafe{MessageBoxW(self.root,w(&self.notice).as_ptr(),w(title).as_ptr(),MB_OK|MB_ICONINFORMATION);}
                }
            }
            Err(e)=>{
                if let Some(reason)=e.strip_prefix("Sessão real encerrada; nenhuma alteração será repetida automaticamente. "){
                    let localized=loc_error(self.lang(),reason);
                    if reason.starts_with("Erro Windows "){
                        // This was an exclusive-open failure, before a physical
                        // write. Lead with the exact code, including in the memo.
                        self.note_localized(localized);
                    }else{
                        self.note_localized(loc_fmt(self.lang(),"Sessão real encerrada; nenhuma alteração será repetida automaticamente. {0}",&[&localized]));
                    }
                }else{self.report_error(&e);}
                // The footer is short and later local actions may change it.
                // Keep the first cause in AppState diagnostics and make every
                // EQ operation failure legible before the user restarts.
                if eq_related||persistent_rgb||persistent_eq||e.contains("Erro Windows ")||self.a.hardware_poisoned(){
                    let mut detail=self.notice.clone();
                    if worker_failure{
                        if let Some(record)=self.a.latest_live_failure_text(){
                            detail=record;
                        }
                    }
                    if self.a.hardware_poisoned(){
                        detail.push_str("\r\n\r\n");
                        detail.push_str(tr(self.lang(),"Sessão real bloqueada. Reinicia a aplicação e lê o estado; não repitas a alteração."));
                        if let Some(first)=self.a.first_live_failure_text(){
                            if !detail.contains(&first){
                                detail.push_str("\r\n\r\n");
                                detail.push_str(tr(self.lang(),"Primeira falha desta sessão:"));
                                detail.push_str("\r\n");detail.push_str(&first);
                            }
                        }
                    }
                    unsafe{MessageBoxW(self.root,w(&detail).as_ptr(),w(tr(self.lang(),"Resultado da operação real")).as_ptr(),MB_OK|MB_ICONWARNING);}
                }
            }
        }
    }
    fn act_real(&mut self,id:i32)->Result<(),String>{
        if self.smoke||!self.a.hardware_candidate()||self.h(id).is_null(){return Err("Comunicação real não autorizada nesta sessão.".into())}
        if id==LIVE_CANCEL{self.cancel_real_job();return Ok(())}
        if self.pending_live.is_some(){return Err("Aguarda ou cancela a operação real em curso.".into())}
        match id{
            LIVE_CONNECT=>{
                if self.a.is_live(){
                    self.a.disconnect_live();
                    self.refresh_live_controls();
                    if self.page==0{self.set(102,&self.telemetry());}
                    self.note("Sessão real desligada. As alterações confirmadas não são revertidas automaticamente.");
                }else{
                    self.launch_real_job(LiveCommand::Connect,"Abrir uma ligação exclusiva ao Scape e consultar o estado? Nenhuma definição será alterada.")?;
                }
            }
            LIVE_REFRESH=>self.launch_real_job(LiveCommand::Refresh,"Consultar agora o estado real do Scape?")?,
            LIVE_RGB_SAVE if self.page==1=>{
                self.capture()?;
                let desired=self.a.draft.lighting.clone();
                if !desired.enabled{return Err("Para desligar o RGB, usa o controlo Ligar/desligar RGB; não é necessário substituir o efeito guardado.".into())}
                if !desired.effect.can_save(){return Err("Efeito RGB não suportado para gravação.".into())}
                desired.validate()?;
                let name=FractalTheme::matching(&desired).map(|t|rgb_theme_label(self.lang(),t)).unwrap_or(tr(self.lang(),"Iluminação personalizada"));
                let prompt=if desired.effect==Effect::LavaLamp{
                    loc_fmt(self.lang(),"Guardar «{0}» (Lava Lamp) nos auscultadores? Esta ação substitui de forma persistente o efeito RGB do slot 1 e seleciona-o. A sequência aleatória é reproduzível; a emissão física ainda não foi validada. Não existe cópia integral do efeito anterior. Será verificado o cabeçalho. Não desligues o equipamento durante a gravação.",&[name])
                }else{
                    loc_fmt(self.lang(),"Guardar «{0}» nos auscultadores? Esta ação substitui de forma persistente o efeito RGB do slot 1 e seleciona-o. Não existe cópia integral do efeito anterior. Será verificado o cabeçalho, não a emissão de luz. Não desligues o equipamento durante a gravação.",&[name])
                };
                self.launch_real_job(LiveCommand::RgbSave(desired),&prompt)?;
            }
            LIVE_RGB if self.page==1=>{
                self.capture()?;
                let enabled=self.a.draft.lighting.enabled;
                let state=tr(self.lang(),if enabled{"ligado"}else{"desligado"});
                let prompt=loc_fmt(self.lang(),"Selecionar RGB {0} no efeito já armazenado? Não serão enviados o tema, as cores ou o brilho locais.",&[state]);
                self.launch_real_job(LiveCommand::RgbEnabled(enabled),&prompt)?;
            }
            LIVE_EQ_INSPECT if self.page==2=>{
                // Snapshot the last validated local draft. Do not capture
                // pending form fields, load a device preset, select a slot
                // or persist anything as part of this read-only action.
                let draft_slot=self.eqslot as u8+1;
                let preset=self.a.draft.eq_presets[self.eqslot].clone();
                self.launch_real_job(LiveCommand::EqInspect{draft_slot,preset},
                    "Ler o EQ físico ativo e comparar com o rascunho local validado? Não serão alteradas definições nem campos pendentes.")?;
            }
            LIVE_EQ_SELECT if self.page==2=>{
                let slot=self.eqslot as u8+1;
                if !matches!(slot,2|3){return Err("EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.".into())}
                let (allowed,_)=live_eq_actions(slot,self.a.is_live()&&self.a.status.connected==Some(true),self.a.status.active_eq_slot,self.a.hardware_busy());
                if !allowed{return Err("Lê primeiro o estado real; abre EQ 2 ou 3 no editor e seleciona-o se ainda não estiver ativo.".into())}
                let prompt=loc_fmt(self.lang(),"Baixa primeiro o volume manualmente. Selecionar a posição EQ {0} nos auscultadores? Não serão alterados parâmetros nem coeficientes.",&[&slot.to_string()]);
                self.launch_real_job(LiveCommand::EqSelect{slot},&prompt)?;
            }
            LIVE_EQ|LIVE_EQ_SAVE if self.page==2=>{
                let slot=self.eqslot as u8+1;
                if !matches!(slot,2|3){return Err("EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.".into())}
                let (_,allowed)=live_eq_actions(slot,self.a.is_live()&&self.a.status.connected==Some(true),self.a.status.active_eq_slot,self.a.hardware_busy());
                if !allowed{return Err("Só é permitida a posição EQ já ativa e confirmada no equipamento.".into())}
                self.capture()?;
                let preset=self.a.draft.eq_presets[self.eqslot].clone();
                let bands=preset.bands.len().to_string();
                let slot_text=slot.to_string();
                if id==LIVE_EQ_SAVE{
                    let prompt=loc_fmt(self.lang(),"Baixa primeiro o volume manualmente. Guardar EQ {0} ({1} bandas) de forma persistente nos auscultadores? Substitui apenas esta posição física já ativa; não existe cópia integral do EQ anterior. Zero bandas significa EQ plano. Não são alteradas as outras posições.",&[&slot_text,&bands]);
                    self.launch_real_job(LiveCommand::EqSave{slot,preset},&prompt)?;
                }else{
                    let prompt=loc_fmt(self.lang(),"Baixa primeiro o volume manualmente. Enviar prévia EQ modo 1 com {1} bandas apenas para a posição física já ativa {0}? Zero bandas significa EQ plano. Não será feita gravação permanente; confirma o som nos auscultadores.",&[&slot_text,&bands]);
                    self.launch_real_job(LiveCommand::EqTemporary{slot,preset},&prompt)?;
                }
            }
            LIVE_SIDETONE if self.page==3=>{
                self.capture()?;
                let mic=&self.a.draft.mic;
                let command=LiveCommand::SidetoneStep{enabled:mic.sidetone_enabled,percent:mic.sidetone_percent};
                self.launch_real_job(command,"Executar um único passo do retorno de voz real? Confirma primeiro o volume confortável; não haverá repetição automática.")?;
            }
            LIVE_ENC if self.page==3=>{
                self.capture()?;
                let enabled=self.a.draft.mic.noise_cancellation;
                self.launch_real_job(LiveCommand::NoiseCancellation(enabled),"Alterar apenas o cancelamento de ruído real do microfone para o valor do rascunho?")?;
            }
            _=>return Err("Comando real fora da página correspondente.".into()),
        }
        Ok(())
    }

    fn lighting_paint(&self)->LightingPaint{
        LightingPaint{tab:self.lighting_tab,selected:FractalTheme::matching(&self.a.draft.lighting),off:!self.a.draft.lighting.enabled}
    }
    fn update_lighting_paint(&self){
        LIGHTING_PAINT.with(|v|v.set(self.lighting_paint()));
    }
    fn refresh_fractal_selection(&self){
        let state=self.lighting_paint();
        LIGHTING_PAINT.with(|v|v.set(state));
        if self.page!=1{return}
        let set_caption=|id:i32,name:&str,selected:bool|{
            let h=self.h(id);if h.is_null(){return}
            let title=if selected{loc_fmt(self.lang(),"{0} (selecionado)",&[name])}else{name.to_owned()};
            if self.t(id)!=title{self.set(id,&title);}
            unsafe{InvalidateRect(h,null(),0);}
        };
        set_caption(RGB_TAB_FRACTAL,tr(self.lang(),"Temas Fractal"),self.lighting_tab==LightingTab::Fractal);
        set_caption(RGB_TAB_CUSTOM,tr(self.lang(),"Iluminação personalizada"),self.lighting_tab==LightingTab::Custom);
        if self.lighting_tab!=LightingTab::Fractal{return}
        set_caption(RGB_OFF,tr(self.lang(),"RGB desligado"),state.off);
        for (i,theme) in FractalTheme::ALL.into_iter().enumerate(){
            set_caption(FRACTAL_CARD_START+i as i32,rgb_theme_label(self.lang(),theme),state.selected==Some(theme));
        }
    }
    fn fractal_lighting_page(&mut self){
        self.label("Padrão de iluminação",16,153,410,24);
        self.btn(RGB_OFF,"RGB desligado",644,147,196);
        for (i,theme) in FractalTheme::ALL.into_iter().enumerate(){
            let x=16+(i as i32%5)*165;
            let y=182+(i as i32/5)*76;
            self.add("BUTTON",theme.name(),FRACTAL_CARD_START+i as i32,x,y,157,69,
                WS_TABSTOP|BS_OWNERDRAW as u32);
        }
        self.label(if self.a.hardware_candidate(){"Pré-visualização local. Guarda nos auscultadores para enviar; Lava usa uma sequência reproduzível."}else{"12 LEDs • pré-visualização local; Lava usa uma sequência reproduzível."},16,333,812,22);
        self.add("ScapeLocalPreview","",95,16,358,824,109,0);
    }
    fn custom_lighting_page(&mut self,l:&crate::rgb::LightingSettings){
        self.cb(201,"Luzes ligadas",l.enabled,16,153,145);
        self.combo(202,&EFFECTS,Effect::ALL.iter().position(|v|*v==l.effect).unwrap_or(0),172,153,242);
        self.label("Brilho (%)",442,156,78,23);
        self.edit(203,&l.brightness.to_string(),523,151,56);
        self.label("Velocidade (%)",600,156,120,22);
        self.edit(204,&l.speed.to_string(),734,151,70);
        self.lighting_palette=l.colors.clone();
        self.label("Cores do efeito • seleciona uma cor para a alterar.",16,189,804,20);
        for i in 0..MAX_SWATCHES{
            self.add("BUTTON","",SWATCH_START+i as i32,16+i as i32*137,212,128,45,
                WS_TABSTOP|BS_OWNERDRAW as u32);
        }
        self.label("Onda: subida / topo / descida (0–25), frequência (0–100)",16,262,810,20);
        self.edit(206,&format!("{} {} {} {}",l.wave.up,l.wave.top,l.wave.down,l.wave.frequency),16,286,340);
        self.btn(207,"Atualizar pré-visualização",466,284,238);
        self.label(if self.a.hardware_candidate(){"Pré-visualização local. Guarda nos auscultadores para enviar; Lava usa uma sequência reproduzível."}else{"12 LEDs • pré-visualização local; Lava usa uma sequência reproduzível."},16,318,812,22);
        self.add("ScapeLocalPreview","",95,16,342,824,125,0);
    }
    fn switch_lighting_tab(&mut self,tab:LightingTab)->Result<(),String>{
        if self.lighting_tab==tab{return Ok(())}
        // As with page navigation, preserve valid pending custom edits and
        // refuse to discard an invalid field when changing sub-tab.
        if self.lighting_tab==LightingTab::Custom&&self.dirty{self.capture()?;}
        self.lighting_tab=tab;
        self.draw();
        Ok(())
    }
    fn choose_fractal_theme(&mut self,theme:FractalTheme)->Result<(),String>{
        let mut next=self.a.draft.clone();
        next.lighting=theme.settings();
        self.a.replace_draft(next)?;
        self.reset_auto_tracking();
        self.start=Instant::now();
        self.refresh_fractal_selection();
        self.preview();
        let key=if theme.settings().effect==Effect::LavaLamp{
            if self.a.hardware_candidate(){"Tema {0}: sequência Lava reproduzível. Usa Guardar iluminação nos auscultadores para a enviar."}
            else{"Tema {0}: sequência Lava reproduzível. Nenhum comando foi enviado."}
        }else if self.a.hardware_candidate(){"Tema {0} selecionado localmente. Usa Guardar iluminação nos auscultadores para o enviar."}
        else{"Tema {0} selecionado no rascunho local; nenhum comando foi enviado."};
        self.note_localized(loc_fmt(self.lang(),key,&[rgb_theme_label(self.lang(),theme)]));
        Ok(())
    }
    fn choose_rgb_off(&mut self)->Result<(),String>{
        let mut next=self.a.draft.clone();
        // RGB Off is the catalog's separate selection. Keep the prior
        // effect/palette so custom re-enable or Undo can restore it exactly.
        next.lighting.enabled=false;
        self.a.replace_draft(next)?;
        self.reset_auto_tracking();
        self.refresh_fractal_selection();
        self.preview();
        self.note(if self.a.hardware_candidate(){"RGB desligado no rascunho local. Usa Ligar/desligar RGB para desligar o efeito real."}else{"RGB desligado no rascunho local; nenhum comando foi enviado."});
        Ok(())
    }

    fn profiles_page(&mut self) {
        let names=self.profile_labels();
        let cur = self.a.selected_index;
        self.label(
            "Biblioteca no computador • não é uma cópia dos três slots físicos.",
            16,
            117,
            820,
            20,
        );
        self.combo(501, &names, cur, 16, 146, 250);
        self.btn(502, "Carregar no rascunho", 278, 143, 190);
        self.edit(503, &self.a.draft.name.clone(), 478, 146, 210);
        self.btn(504, "Guardar como", 700, 143, 140);
        self.btn(505, "Renomear", 16, 183, 120);
        self.btn(506, "Eliminar", 145, 183, 112);
        self.btn(507, "Repor rascunho", 269, 183, 172);
        self.combo(
            508,
            &names,
            if names.len() > 1 {
                (cur + 1) % names.len()
            } else {
                cur
            },
            16,
            235,
            250,
        );
        self.btn(509, "Comparar os dois perfis", 278, 232, 224);
        self.btn(510, "Ver histórico", 520, 232, 157);
        self.memo(511, &self.a.compare(), 16, 275, 824, 94);
        self.btn(512, "Importar perfil JSON", 16, 387, 193);
        self.btn(513, "Exportar rascunho", 218, 387, 188);
        self.btn(514, "Cópia da biblioteca", 418, 387, 207);
        self.btn(515, "Restaurar biblioteca", 636, 387, 204);
        self.label("Importar cria um rascunho. Guardar grava na biblioteca local. As cópias não leem nem guardam o estado do equipamento.",16,433,815,43);
    }
    fn rules_page(&mut self) {
        let names=self.profile_labels();
        self.cb(
            601,
            "Selecionar perfil local consoante a aplicação em primeiro plano",
            self.a.auto_profiles,
            16,
            114,
            790,
        );
        self.cb(
            602,
            "Fixar o perfil atual (ignorar mudanças de aplicação)",
            self.a.manual_override(),
            16,
            146,
            790,
        );
        self.label("Nome exato do executável (.exe)", 16, 191, 255, 21);
        self.label("Perfil", 295, 191, 215, 21);
        self.edit(603, "", 16, 218, 250);
        self.combo(604, &names, self.a.selected_index, 294, 218, 237);
        self.btn(605, "Adicionar ou atualizar regra", 548, 213, 286);
        let mut rules=self.rule_labels();
        if rules.is_empty() {
            rules.push("Sem regras".into());
        }
        self.combo(606, &rules, 0, 16, 265, 515);
        self.btn(607, "Remover regra", 548, 260, 185);
        self.cb(
            608,
            "Atalho global Ctrl+Alt+L para mostrar ou ocultar esta janela",
            !self.keys.is_empty() || (self.smoke && self.fixture.hotkey),
            16,
            316,
            814,
        );
        self.label("Bateria fraca (%)", 16, 362, 145, 22);
        self.edit(609, &self.a.low_battery_threshold.to_string(), 167, 359, 65);
        self.label("Bateria crítica (%)", 264, 362, 146, 22);
        self.edit(
            610,
            &self.a.critical_battery_threshold.to_string(),
            424,
            359,
            65,
        );
        self.btn(611, "Guardar preferências", 552, 355, 216);
        self.btn(612, "Testar avisos localmente", 552, 390, 240);
        self.label("O atalho é opcional e exclusivo desta sessão. Avisos reais exigem bateria verificada. O teste de avisos é sintético e não altera o estado do equipamento.",16,435,815,42);
    }
    fn refresh_swatches(&self) {
        if self.page != 1 || self.lighting_tab!=LightingTab::Custom {
            return;
        }
        SWATCHES.with(|v| *v.borrow_mut() = self.lighting_palette.clone());
        let _quiet = CommandSilence::enter();
        for i in 0..MAX_SWATCHES {
            let id = SWATCH_START + i as i32;
            let h = self.h(id);
            if h.is_null() {
                continue;
            }
            let present = i < self.lighting_palette.len();
            unsafe {
                windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow(h, present as i32);
                if present {
                    let caption = loc_fmt(self.lang(), "Cor {0}", &[&(i + 1).to_string()]);
                    SetWindowTextW(h, w(&caption).as_ptr());
                    if !self.building_page {
                        ShowWindow(h, SW_SHOWNA);
                        InvalidateRect(h, null(), 0);
                    }
                } else if !self.building_page {
                    ShowWindow(h, SW_HIDE);
                }
            }
        }
    }
    fn pick_color(&mut self, initial: Rgb) -> Result<Option<Rgb>, String> {
        if self.smoke {
            return Ok(self.fixture.colors.pop_front().flatten());
        }
        // Native visual picker: initialized from the actual current slot.
        // Keep custom swatches session-local and commit them only on OK.
        let mut custom = self.custom_colors;
        let mut cc = CHOOSECOLORW::default();
        cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = self.root;
        cc.rgbResult = colorref(initial);
        cc.lpCustColors = custom.as_mut_ptr();
        cc.Flags = CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR;
        let accepted = unsafe { ChooseColorW(&mut cc) };
        if accepted != 0 {
            self.custom_colors = custom;
            Ok(Some(rgb_from_colorref(cc.rgbResult)))
        } else {
            let code = unsafe { CommDlgExtendedError() };
            if code == 0 {
                Ok(None)
            } else {
                Err("Não foi possível abrir o seletor de cor.".into())
            }
        }
    }
    fn select_swatch(&mut self, index: usize) -> Result<(), String> {
        let current = *self
            .lighting_palette
            .get(index)
            .ok_or("Posição de cor inválida.")?;
        if let Some(chosen) = self.pick_color(current)? {
            if chosen != current {
                // Staged visual edit only. Apply/Save/preview confirmation can
                // capture it into the local draft through the existing history.
                self.lighting_palette[index] = chosen;
                self.dirty = true;
                self.refresh_swatches();
                self.preview();
                self.note("Cor atualizada na pré-visualização local.");
            } else {
                self.note("A cor permanece igual.");
            }
        } else {
            self.note("Seleção de cor cancelada. Nenhuma alteração.");
        }
        Ok(())
    }
    fn wave_from_fields(&self) -> Result<crate::rgb::WaveSettings, String> {
        let wave = self
            .t(206)
            .split_whitespace()
            .map(str::parse::<u8>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "Usa quatro números para a onda.")?;
        if wave.len() != 4 {
            return Err("Indica quatro valores para a onda.".into());
        }
        Ok(crate::rgb::WaveSettings {
            up: wave[0],
            top: wave[1],
            down: wave[2],
            frequency: wave[3],
        })
    }
    fn lighting_from_controls(&self) -> Result<crate::rgb::LightingSettings, String> {
        let mut l = self.a.draft.lighting.clone();
        let effect = *Effect::ALL.get(self.idx(202)?).ok_or("Efeito inválido.")?;
        l.set_effect(effect);
        l.enabled = self.checked(201);
        l.brightness = self
            .t(203)
            .trim()
            .parse()
            .map_err(|_| "Brilho inválido (0-100).")?;
        l.speed = self
            .t(204)
            .trim()
            .parse()
            .map_err(|_| "Velocidade inválida (0-100).")?;
        l.colors = self.lighting_palette.clone();
        l.wave = self.wave_from_fields()?;
        l.validate()?;
        Ok(l)
    }
    fn preview_lighting(&self) -> Option<crate::rgb::LightingSettings> {
        if self.lighting_tab==LightingTab::Fractal{
            let l=self.a.draft.lighting.clone();l.validate().ok()?;return Some(l)
        }
        if let Ok(valid) = self.lighting_from_controls() {
            return Some(valid);
        }
        // A partly entered number must never mutate the draft or erase an
        // accepted swatch. Retain the last accepted non-color values for the
        // local preview while the raw fields await validation.
        let mut l = self.a.draft.lighting.clone();
        let effect = *Effect::ALL.get(self.idx(202).ok()?)?;
        if self.lighting_palette.len() != effect.color_count() {
            return None;
        }
        l.set_effect(effect);
        l.enabled = self.checked(201);
        l.colors = self.lighting_palette.clone();
        if let Ok(n) = self.t(203).trim().parse::<u8>() {
            if n <= 100 {
                l.brightness = n;
            }
        }
        if let Ok(n) = self.t(204).trim().parse::<u8>() {
            if n <= 100 {
                l.speed = n;
            }
        }
        if let Ok(wave) = self.wave_from_fields() {
            let mut candidate = l.clone();
            candidate.wave = wave;
            if candidate.validate().is_ok() {
                l = candidate;
            }
        }
        l.validate().ok()?;
        Some(l)
    }

    fn capture(&mut self) -> Result<(), String> {
        let mut p = self.a.draft.clone();
        match self.page {
            1 => {
                if self.lighting_tab==LightingTab::Custom{p.lighting=self.lighting_from_controls()?;}
                // Fractal cards already stage an exact local draft; no absent
                // custom form is read or synthesized by Apply/Save.
            }
            2 => {
                let mut b = vec![];
                for j in 0..5 {
                    let n = 310 + j * 6;
                    if !self.checked(n) {
                        continue;
                    }
                    b.push(EqBand {
                        filter: EqFilter::from_protocol_id(self.idx(n + 1)? as u8)?,
                        freq_hz: self
                            .t(n + 2)
                            .trim()
                            .parse()
                            .map_err(|_| "Frequência inválida.")?,
                        gain_db: self
                            .t(n + 3)
                            .trim()
                            .replace(',', ".")
                            .parse()
                            .map_err(|_| "Ganho inválido.")?,
                        q: self
                            .t(n + 4)
                            .trim()
                            .replace(',', ".")
                            .parse()
                            .map_err(|_| "Q inválido.")?,
                    });
                }
                let typed=self.t(303);
                let name=self.eq_name_display.borrow().as_ref().map_or_else(
                    ||typed.trim().to_owned(),
                    |presentation|presentation.canonical_input(self.eqslot,&p.eq_presets[self.eqslot],&typed));
                p.eq_presets[self.eqslot] = EqPreset {name,bands:b};
            }
            3 => {
                p.mic.sidetone_enabled = self.checked(401);
                p.mic.sidetone_percent = self
                    .t(402)
                    .trim()
                    .parse()
                    .map_err(|_| "Nível de retorno inválido.")?;
                p.mic.noise_cancellation = self.checked(403);
            }
            _ => return Ok(()),
        }
        self.a.replace_draft(p)?;
        self.dirty = false;
        if self.page==2{self.reset_eq_name_display();}
        self.preview();
        Ok(())
    }
    fn local_save(&self) -> Result<(), String> {
        if self.smoke {
            Ok(())
        } else {
            self.a
                .persist()
                .map_err(|e| format!("A alteração está apenas em memória; não foi gravada. {e}"))
        }
    }
    fn save_named(&mut self, name: &str) -> Result<bool, String> {
        let overwrites = self
            .a
            .profile_index_by_name(name)
            .is_some_and(|i| i != self.a.selected_index);
        if overwrites
            && !self.ask("Já existe outro perfil com esse nome. Substituir esse perfil guardado?")
        {
            self.note("Cancelado. O perfil guardado não foi substituído.");
            return Ok(false);
        }
        if overwrites {
            self.a.save_profile_with_overwrite(name, true)?
        } else {
            self.a.save_profile(name)?
        }
        self.reset_auto_tracking();
        self.draw();
        self.local_save()?;
        Ok(true)
    }
    fn reset_auto_tracking(&mut self) {
        self.debounce = AppMatchDebounce::default();
        // Empty names cannot be stored as rules. Reset local deduplication
        // without ever selecting a profile or treating a focus as authorization.
        let _ = self.a.observe_foreground("");
    }
    fn select_local_ui(&mut self, index: usize) -> Result<(), String> {
        if self.dirty && self.page < 4 {
            self.capture()?;
        } else if self.dirty
            && !self.ask("Existem campos por guardar. Mudar de perfil local mesmo assim?")
        {
            self.note("Cancelado. Os campos ainda estão disponíveis.");
            return Ok(());
        }
        self.a.select_profile(index)?;
        self.reset_auto_tracking();
        self.eqslot = (self.a.draft.active_eq_slot as usize) - 1;
        self.draw();
        self.local_save()?;
        self.note("Perfil local selecionado; escolha guardada. Nenhum comando foi enviado.");
        Ok(())
    }
    fn battery_alert(&mut self, sample: BatterySample) -> Option<String> {
        let low = self.battery_low.observe(sample, true);
        let crit = self.battery_critical.observe(sample, true);
        let (kind, a) = if let Some(a) = crit {
            ("crítica", a)
        } else if let Some(a) = low {
            ("fraca", a)
        } else {
            return None;
        };
        Some(loc_fmt(
            self.lang(),
            "{0}Bateria {1}: {2}%",
            &[
                if a.simulated {
                    tr(self.lang(), "TESTE SINTÉTICO • ")
                } else {
                    ""
                },
                tr(self.lang(), kind),
                &a.percent.to_string(),
            ],
        ))
    }
    fn sample_foreground(&mut self, exe: Option<&str>) -> Result<bool, String> {
        if self.dirty || !self.a.can_auto_select() {
            self.reset_auto_tracking();
            return Ok(false);
        }
        let rules = self
            .a
            .rules
            .iter()
            .map(|r| r.executable.clone())
            .collect::<Vec<_>>();
        if let Some(e) = exe {
            if !rules.iter().any(|r| platform::matches_executable(r, e)) {
                let _ = self.a.observe_foreground("");
            }
        }
        if let Some(e) = self.debounce.observe(true, exe, &rules) {
            match self.a.observe_foreground(&e)? {
                Some(n) => {
                    self.eqslot = (self.a.draft.active_eq_slot as usize) - 1;
                    self.draw();
                    self.note_localized(n);
                    return Ok(true);
                }
                None => {
                    self.reset_auto_tracking();
                }
            }
        }
        Ok(false)
    }
    fn show_window_local(&mut self) {
        self.hidden_to_tray = false;
        if !self.smoke {
            unsafe {
                ShowWindow(self.root, SW_RESTORE);
                SetForegroundWindow(self.root);
            }
        }
    }
    fn hide_window_local(&mut self) -> Result<(), String> {
        if self.a.hardware_busy()||self.a.is_live(){
            return Err("Desliga a sessão real antes de ocultar a janela.".into())
        }
        if !self.tray {
            return Err("Área de notificação indisponível. A janela continua acessível.".into());
        }
        self.hidden_to_tray = true;
        if !self.smoke {
            unsafe {
                ShowWindow(self.root, SW_HIDE);
            }
        }
        Ok(())
    }
    fn recover_tray(&mut self) {
        self.tray = if self.smoke {
            self.fixture.tray_recovery.take().unwrap_or(false)
        } else {
            notification(self.root, true)
        };
        if !self.tray {
            self.show_window_local();
            self.note("Área de notificação indisponível; a janela foi recuperada.")
        }
    }
    fn quick_menu(&mut self) -> Result<(), String> {
        if self.smoke {
            return Ok(());
        }
        let choice = unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return Err("Menu de notificação indisponível.".into());
            }
            AppendMenuW(
                menu,
                MF_STRING,
                980,
                w(tr(self.lang(), "Abrir Scape Local")).as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            for (i, p) in self.a.profiles.iter().enumerate() {
                let escaped = p.name.replace('&', "&&");
                let name = loc_fmt(self.lang(), "Selecionar local: {0}", &[&escaped]);
                AppendMenuW(
                    menu,
                    MF_STRING
                        | if i == self.a.selected_index {
                            MF_CHECKED
                        } else {
                            0
                        },
                    1200 + i,
                    w(&name).as_ptr(),
                );
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 989, w(tr(self.lang(), "Sair")).as_ptr());
            let mut cursor = POINT::default();
            let id = if GetCursorPos(&mut cursor) != 0 {
                SetForegroundWindow(self.root);
                TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                    cursor.x,
                    cursor.y,
                    0,
                    self.root,
                    null(),
                )
            } else {
                0
            };
            DestroyMenu(menu);
            PostMessageW(self.root, WM_NULL, 0, 0);
            id
        };
        if choice != 0 {
            unsafe {
                PostMessageW(self.root, ACTION, choice as usize, 0);
            }
        }
        Ok(())
    }
    fn file(&mut self, save: bool, title: &str) -> Result<Option<PathBuf>, String> {
        if self.smoke {
            return Ok(self.fixture.files.pop_front().flatten());
        }
        unsafe {
            let mut buf = vec![0u16; 32768];
            let filter = w(&format!(
                "{}\0*.json\0{}\0*.*\0",
                tr(self.lang(), "Ficheiros JSON (*.json)"),
                tr(self.lang(), "Todos os ficheiros")
            ));
            let ext = w("json");
            let title = w(tr(self.lang(), title));
            let mut d = OPENFILENAMEW::default();
            d.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            d.hwndOwner = self.root;
            d.lpstrFilter = filter.as_ptr();
            d.lpstrFile = buf.as_mut_ptr();
            d.nMaxFile = buf.len() as u32;
            d.lpstrDefExt = ext.as_ptr();
            d.lpstrTitle = title.as_ptr();
            d.Flags = OFN_EXPLORER
                | OFN_NOCHANGEDIR
                | OFN_PATHMUSTEXIST
                | OFN_DONTADDTORECENT
                | if save {
                    OFN_OVERWRITEPROMPT
                } else {
                    OFN_FILEMUSTEXIST
                };
            let ok = if save {
                GetSaveFileNameW(&mut d)
            } else {
                GetOpenFileNameW(&mut d)
            };
            if ok == 0 {
                let c = CommDlgExtendedError();
                return if c == 0 {
                    Ok(None)
                } else {
                    Err(format!(
                        "Não foi possível abrir o seletor de ficheiro ({c})."
                    ))
                };
            }
            use std::os::windows::ffi::OsStringExt;
            Ok(Some(
                std::ffi::OsString::from_wide(
                    &buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())],
                )
                .into(),
            ))
        }
    }
    fn act(&mut self, id: i32, notif: u32) -> Result<bool, String> {
        if ((LIVE_CONNECT..=LIVE_EQ_SAVE).contains(&id)||id==LIVE_EQ_INSPECT)&&notif==0{
            self.act_real(id)?;return Ok(true)
        }
        if id == 700 && notif == CBN_SELCHANGE {
            let mut p = self.a.appearance();
            p.theme = *AppearanceTheme::ALL
                .get(self.idx(700)?)
                .ok_or("Tema inválido.")?;
            self.switch_appearance(p, "Tema atualizado (localmente).")?;
            return Ok(true);
        }
        if id == 701 && notif == CBN_SELCHANGE {
            let mut p = self.a.appearance();
            p.language = *UiLanguage::ALL
                .get(self.idx(701)?)
                .ok_or("Idioma inválido.")?;
            self.switch_appearance(p, "Idioma atualizado (localmente).")?;
            return Ok(true);
        }
        if id == 702 && notif == 0 {
            let mut p = self.a.appearance();
            p.animations = self.checked(702);
            self.switch_appearance(p, "Animações atualizadas (localmente).")?;
            return Ok(true);
        }
        if id == 984 && notif == 0 && !self.smoke {
            let (hc, reduced) = system_visual_preferences();
            self.set_accessibility(hc, reduced);
            return Ok(true);
        }
        if (10..16).contains(&id) && notif == 0 {
            if self.dirty && self.page < 4 {
                self.capture()?;
            } else if self.dirty
                && !self.ask(
                    "Existem campos ainda por guardar. Mudar de página e cancelar esses campos?",
                )
            {
                self.note("Cancelado. Os campos ainda estão disponíveis.");
                return Ok(true);
            }
            let from = self.page;
            self.page = (id - 10) as usize;
            STYLE.with(|s| {
                if let Some(s) = s.borrow_mut().as_mut() {
                    s.nav_from = from;
                    s.nav_start = None;
                }
            });
            self.draw();
            // The clock starts only after the visible tree is committed.
            // No intermediate layout is animated, and retained buttons keep
            // both their positions and keyboard focus.
            if from != self.page {
                STYLE.with(|s| {
                    if let Some(s) = s.borrow_mut().as_mut() {
                        if !s.reduced() { s.nav_start = Some(Instant::now()); }
                    }
                });
                unsafe {
                    for index in [from, self.page] {
                        let h = self.h(10 + index as i32);
                        if !h.is_null() { InvalidateRect(h, null(), 0); }
                    }
                }
            }
            return Ok(true);
        }
        if self.page==1&&notif==0{
            match id{
                RGB_TAB_FRACTAL=>{self.switch_lighting_tab(LightingTab::Fractal)?;return Ok(true)}
                RGB_TAB_CUSTOM=>{self.switch_lighting_tab(LightingTab::Custom)?;return Ok(true)}
                RGB_OFF if self.lighting_tab==LightingTab::Fractal=>{self.choose_rgb_off()?;return Ok(true)}
                _ if self.lighting_tab==LightingTab::Fractal&&(FRACTAL_CARD_START..FRACTAL_CARD_START+FractalTheme::ALL.len() as i32).contains(&id)=>{
                    self.choose_fractal_theme(FractalTheme::ALL[(id-FRACTAL_CARD_START) as usize])?;return Ok(true)
                }
                _=>{}
            }
        }
        if self.page==2&&id==EQ_COMMUNITY_COMBO&&notif==CBN_SELCHANGE{
            let selected=self.idx(EQ_COMMUNITY_COMBO)?;
            if selected==0{return Ok(true)}
            // Reset the menu, including on rejected edits, so a preset can
            // be chosen again without retaining a fictitious active marker.
            {
                let _quiet=CommandSilence::enter();
                unsafe{SendMessageW(self.h(EQ_COMMUNITY_COMBO),CB_SETCURSEL,0,0);}
            }
            if !matches!(self.eqslot,1|2){
                return Err("Abre EQ 2 ou 3 para usar uma predefinição da comunidade.".into())
            }
            if self.a.hardware_busy(){return Err("Aguarda ou cancela a operação real em curso.".into())}
            let preset=eq::community_preset(selected-1)?;
            let name=community_eq_label(self.lang(),selected-1).unwrap_or(&preset.name).to_owned();
            // The same strict import/capture flow protects unfinished form
            // values; bit-exact decoded f32 settings refill only this draft.
            self.capture()?;
            let mut next=self.a.draft.clone();
            next.eq_presets[self.eqslot]=preset;
            self.a.replace_draft(next)?;
            self.draw();
            self.note_localized(loc_fmt(self.lang(),"Predefinição {0} carregada no rascunho local; nenhuma alteração enviada nem guardada nos auscultadores.",&[&name]));
            return Ok(true)
        }
        if self.page == 1 && self.lighting_tab==LightingTab::Custom && id == 202 && notif == CBN_SELCHANGE {
            let effect = *Effect::ALL.get(self.idx(202)?).ok_or("Efeito inválido.")?;
            let mut l = self.a.draft.lighting.clone();
            l.colors = self.lighting_palette.clone();
            l.set_effect(effect);
            self.lighting_palette = l.colors;
            self.dirty = true;
            self.refresh_swatches();
            self.preview();
            return Ok(true);
        }
        if self.page == 1
            && self.lighting_tab==LightingTab::Custom
            && notif == 0
            && (SWATCH_START..SWATCH_START + MAX_SWATCHES as i32).contains(&id)
        {
            self.select_swatch((id - SWATCH_START) as usize)?;
            return Ok(true);
        }
        let model_form = (self.page == 1 && self.lighting_tab==LightingTab::Custom && (201..207).contains(&id))
            || (self.page == 2 && ((303..350).contains(&id)))
            || (self.page == 3 && (401..404).contains(&id));
        let other_entry = (self.page == 2 && id == 351)
            || (self.page == 4 && id == 503)
            || (self.page == 5 && matches!(id, 603 | 609 | 610));
        if model_form || other_entry {
            if notif == EN_CHANGE || notif == CBN_SELCHANGE || notif == 0 {
                self.dirty = true;
                if self.page == 1 {
                    self.preview();
                }else if self.page==2{
                    self.refresh_eq_status();
                }
            }
            return Ok(true);
        }
        if notif != 0 {
            return Ok(true);
        }
        match id {
            80 => {
                if self.dirty {
                    self.draw();
                    self.reset_auto_tracking();
                    self.note("Campos por validar repostos. O histórico anterior foi preservado.");
                } else {
                    self.a.undo()?;
                    self.draw();
                    self.reset_auto_tracking();
                    self.note("Última alteração ao rascunho desfeita.");
                }
            }
            81 => {
                self.capture()?;
                if self.ask("Simular a aplicação deste rascunho? Não serão enviados comandos.")
                {
                    let n = self.a.apply_simulated()?;
                    STYLE.with(|s| {
                        if let Some(s) = s.borrow_mut().as_mut() {
                            s.apply_start = Some(Instant::now());
                        }
                    });
                    let h = self.h(81);
                    if !h.is_null() {
                        unsafe {
                            InvalidateRect(h, null(), 0);
                        }
                    }
                    self.note_localized(n);
                } else {
                    self.note("Cancelado. Nenhuma aplicação simulada efetuada.");
                }
            }
            82 => {
                self.capture()?;
                let name = self.a.draft.name.clone();
                if self.save_named(&name)? {
                    self.note("Perfil guardado na biblioteca local.");
                }
            }
            100 => {
                self.devices = if self.smoke {
                    "Inventário simulado • adaptador presente; rádio por confirmar".into()
                } else {
                    let ds = platform::enumerate_present()?;
                    if ds.is_empty() {
                        "Não foi encontrado um dispositivo Scape nos metadados do Windows.".into()
                    } else {
                        ds.into_iter()
                            .map(|x| x.label)
                            .collect::<Vec<_>>()
                            .join("\r\n")
                    }
                };
                self.set(101, &self.device_text());
                self.note(
                    "Inventário de metadados concluído; o estado físico permanece por confirmar.",
                );
            }
            103 => {
                let d = self.a.diagnostics();
                if !self.smoke {
                    unsafe {
                        MessageBoxW(
                            self.root,
                            w(&d).as_ptr(),
                            w(tr(self.lang(), "Diagnóstico local • Scape Local")).as_ptr(),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    }
                }
                self.note("Diagnóstico local preparado; sem comunicação física.");
            }
            104 => self.hide_window_local()?,
            207 | 350 | 404 => {
                self.capture()?;
                self.note("Rascunho atualizado. Nenhuma comunicação com o equipamento.");
            }
            301 => {
                let j = self.idx(300)?;
                self.capture()?;
                self.eqslot = j;
                self.draw();
            }
            302 => {
                self.capture()?;
                let mut d = self.a.draft.clone();
                d.active_eq_slot = self.eqslot as u8 + 1;
                self.a.replace_draft(d)?;
                self.draw();
                self.note("Posição EQ ativa alterada no rascunho local.");
            }
            352 => {
                let s = self.t(351);
                let preset = EqPreset::from_share_code(tr(self.lang(), "EQ importado"), s.trim())?;
                // Read the pending form before replacing the target EQ. A bad form
                // remains intact and no import is applied; a valid form is in history.
                self.capture()?;
                let mut d = self.a.draft.clone();
                d.eq_presets[self.eqslot] = preset;
                self.a.replace_draft(d)?;
                self.draw();
                self.note("Código EQ importado no rascunho local; edição anterior disponível em Desfazer.");
            }
            353 => {
                self.capture()?;
                let s = self.a.draft.eq_presets[self.eqslot].to_share_code()?;
                self.set(351, &s);
                self.note("Código EQ pronto para copiar.");
            }
            502 => {
                let i = self.idx(501)?;
                self.select_local_ui(i)?;
            }
            504 => {
                let name = self.t(503);
                if self.save_named(&name)? {
                    self.note("Perfil guardado.");
                }
            }
            505 => {
                let i = self.idx(501)?;
                let name = self.t(503);
                self.a.rename_profile(i, &name)?;
                self.draw();
                self.local_save()?;
                self.note("Perfil renomeado.");
            }
            506 => {
                if self.ask("Eliminar este perfil da biblioteca local?") {
                    self.a.delete_profile(self.idx(501)?)?;
                    self.reset_auto_tracking();
                    self.draw();
                    self.local_save()?;
                    self.note("Perfil eliminado da biblioteca.");
                } else {
                    self.note("Cancelado. O perfil não foi eliminado.");
                }
            }
            507 => {
                if self.ask("Repor os valores do rascunho local? O equipamento e o perfil guardado não mudam."){
                    self.a.reset_draft();self.reset_auto_tracking();self.draw();self.note("Rascunho reposto.");
                }else{self.note("Cancelado. O rascunho não foi reposto.");}
            }
            509 => {
                let a = self.idx(501)?;
                let b = self.idx(508)?;
                let text = self.a.compare_profiles(a, b)?;
                self.profile_report = ProfileReport::Comparison(a, b);
                self.set(511, &text.replace('\n', "\r\n"));
                self.note("Comparação dos dois perfis locais.");
            }
            510 => {
                self.profile_report = ProfileReport::History;
                self.set(511, &self.a.history_summary().replace('\n', "\r\n"));
                self.note("Histórico local do rascunho apresentado.");
            }
            512 | 513 | 514 | 515 => {
                let save = id == 513 || id == 514;
                let title = match id {
                    512 => "Importar perfil",
                    513 => "Exportar rascunho",
                    514 => "Criar cópia da biblioteca",
                    _ => "Restaurar biblioteca",
                };
                if let Some(path) = self.file(save, title)? {
                    match id {
                        512 => self.a.import_profile(&path)?,
                        513 => self.a.export_profile(&path)?,
                        514 => self.a.backup(&path)?,
                        _ => {
                            if !self.ask("Substituir a biblioteca local pela cópia selecionada?") {
                                self.note("Cancelado. A biblioteca não foi restaurada.");
                                return Ok(true);
                            }
                            self.a.restore(&path)?;
                            self.reset_auto_tracking();
                            let pair = battery_pair(
                                self.a.low_battery_threshold,
                                self.a.critical_battery_threshold,
                            )?;
                            (self.battery_low, self.battery_critical) = pair;
                            self.draw();
                            self.local_save()?;
                        }
                    }
                    self.draw();
                    self.note_localized(loc_fmt(
                        self.lang(),
                        "{0}: concluído localmente.",
                        &[tr(self.lang(), title)],
                    ));
                } else {
                    self.note_localized(loc_fmt(
                        self.lang(),
                        "{0}: cancelado. Nenhuma operação realizada.",
                        &[tr(self.lang(), title)],
                    ));
                }
            }
            601 => {
                self.a.set_auto_profiles(self.checked(601));
                self.reset_auto_tracking();
                self.local_save()?;
                self.note("Preferência de troca automática local guardada.");
            }
            602 => {
                if self.checked(602) {
                    STYLE.with(|s| {
                        if let Some(s) = s.borrow_mut().as_mut() {
                            s.pop_start = Some(Instant::now());
                        }
                    });
                }
                self.a.set_manual_override(self.checked(602));
                self.reset_auto_tracking();
                self.local_save()?;
                self.note("Bloqueio manual atualizado.");
            }
            605 | 607 => {
                let low = self.t(609);
                let critical = self.t(610);
                if id == 605 {
                    self.a.add_rule(&self.t(603), self.idx(604)?)?
                } else {
                    self.a.remove_rule(self.idx(606)?)?
                }
                self.reset_auto_tracking();
                self.draw();
                self.set(609, &low);
                self.set(610, &critical);
                self.dirty = low != self.a.low_battery_threshold.to_string()
                    || critical != self.a.critical_battery_threshold.to_string();
                self.local_save()?;
                self.note(if id == 605 {
                    "Regra guardada."
                } else {
                    "Regra removida."
                });
            }
            608 => {
                let enabled = self.checked(608);
                if self.smoke {
                    self.fixture.hotkey = enabled;
                } else if enabled && self.keys.is_empty() {
                    match HotkeyRegistration::register(self.root as isize, 8301, 3, u32::from(b'L'))
                    {
                        Ok(k) => self.keys.push(k),
                        Err(e) => {
                            unsafe {
                                SendMessageW(self.h(608), BM_SETCHECK, 0, 0);
                            }
                            return Err(e);
                        }
                    }
                } else if !enabled {
                    self.keys.clear();
                }
                self.note("Atalho global atualizado.");
            }
            611 => {
                let low: u8 = self
                    .t(609)
                    .trim()
                    .parse()
                    .map_err(|_| "Limite de bateria fraca inválido.")?;
                let critical: u8 = self
                    .t(610)
                    .trim()
                    .parse()
                    .map_err(|_| "Limite crítico inválido.")?;
                if !(1..=99).contains(&low) || critical == 0 || critical >= low {
                    return Err("Usa 0 < crítico < fraco < 100.".into());
                }
                let pair = battery_pair(low, critical)?;
                self.a.low_battery_threshold = low;
                self.a.critical_battery_threshold = critical;
                (self.battery_low, self.battery_critical) = pair;
                self.dirty = !self.t(603).trim().is_empty();
                self.local_save()?;
                self.note("Limiares de bateria guardados.");
            }
            612 => {
                let (mut low, mut crit) = battery_pair(
                    self.a.low_battery_threshold,
                    self.a.critical_battery_threshold,
                )?;
                let a = low
                    .observe(BatterySample::Simulated(self.a.low_battery_threshold), true)
                    .ok_or("Aviso fraco indisponível.")?;
                let b = crit
                    .observe(
                        BatterySample::Simulated(self.a.critical_battery_threshold),
                        true,
                    )
                    .ok_or("Aviso crítico indisponível.")?;
                self.note_localized(loc_fmt(self.lang(),"TESTE SINTÉTICO: fraca {0}%; crítica {1}%. O nível real permanece desconhecido.",&[&a.percent.to_string(),&b.percent.to_string()]));
            }
            980 => self.show_window_local(),
            981 => {
                if !self.hidden_to_tray && self.tray {
                    self.hide_window_local()?;
                } else {
                    self.show_window_local();
                }
            }
            982 => self.recover_tray(),
            983 => self.quick_menu()?,
            989 => {
                if self.pending_live.is_some(){
                    self.cancel_real_job();
                    return Ok(true);
                }
                if self.dirty || self.a.profiles.get(self.a.selected_index) != Some(&self.a.draft) {
                    if !self.ask("Sair sem guardar o rascunho local?") {
                        self.note("Cancelado. A janela continua aberta.");
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            1200..=1263 => {
                let i = (id - 1200) as usize;
                self.select_local_ui(i)?;
            }
            _ => {}
        }
        Ok(true)
    }
    fn tick(&mut self) {
        self.poll_real_job();
        self.timer_count = self.timer_count.wrapping_add(1);
        let visible =
            self.smoke || unsafe { IsWindowVisible(self.root) != 0 && IsIconic(self.root) == 0 };
        let reduced = STYLE.with(|s| s.borrow().as_ref().is_none_or(|s| s.reduced()));
        if visible && !reduced {
            if self.page == 1 {
                self.preview();
            } else if self.page == 2 || self.page == 0 && self.timer_count % 2 == 0 {
                STYLE.with(|s| {
                    if let Some(s) = s.borrow_mut().as_mut() {
                        s.seconds = self.start.elapsed().as_secs_f64();
                    }
                });
                let h = self.h(95);
                if !h.is_null() {
                    unsafe {
                        InvalidateRect(h, null(), 0);
                    }
                }
            }
        }
        if visible && !self.smoke {
            // Obtain the cursor first. An idle Aurora window must not
            // invalidate its whole shell on every 40 ms timer tick.
            let (client, cursor, target) = unsafe {
                let mut client = RECT::default();
                if GetClientRect(self.root, &mut client) == 0 {
                    (client, None, 0)
                } else {
                    let mut screen_point = POINT::default();
                    if GetCursorPos(&mut screen_point) == 0 {
                        (client, None, 0)
                    } else {
                        let under = WindowFromPoint(screen_point);
                        let mut local = screen_point;
                        if under.is_null() || (under != self.root && IsChild(self.root, under) == 0)
                            || ScreenToClient(self.root, &mut local) == 0
                            || !point_in_rect((local.x, local.y), client) {
                            (client, None, 0)
                        } else {
                            let target = self.items.iter().filter(|c| c.is_button).find(|c| {
                                let mut r = RECT::default();
                                GetWindowRect(c.h, &mut r) != 0
                                    && point_in_rect((screen_point.x, screen_point.y), r)
                            }).map_or(0, |c| c.id);
                            (client, Some((local.x, local.y)), target)
                        }
                    }
                }
            };
            let plan = STYLE.with(|s| {
                s.borrow_mut().as_mut().map_or_else(ShellMotionRepaint::default,
                    |s| s.plan_shell_motion(Instant::now(), cursor, client))
            });
            unsafe {
                // Invalidate the old and new bounded regions separately;
                // Windows unions them in its update region without erasing.
                for r in plan.root_regions.iter().flatten() {
                    InvalidateRect(self.root, r, 0);
                }
                for index in [plan.nav_from, plan.nav_to].into_iter().flatten() {
                    let h = self.h(10 + index as i32);
                    if !h.is_null() { InvalidateRect(h, null(), 0); }
                }
                if plan.apply {
                    let h = self.h(81);
                    if !h.is_null() { InvalidateRect(h, null(), 0); }
                }
            }
            let (old, new, changed) = STYLE.with(|s| {
                let mut b = s.borrow_mut();
                let Some(s) = b.as_mut() else {
                    return (0, 0, false);
                };
                let old = s.hover;
                let amount = s.hover_amount;
                if target != 0 && target != old {
                    s.hover = target;
                    s.hover_amount = 0.;
                }
                let next = if target == s.hover && target != 0 {
                    if s.reduced() {
                        1.
                    } else {
                        (s.hover_amount + 0.22).min(1.)
                    }
                } else if s.reduced() {
                    0.
                } else {
                    (s.hover_amount - 0.22).max(0.)
                };
                s.hover_amount = next;
                if next == 0. && target == 0 {
                    s.hover = 0;
                }
                (
                    old,
                    s.hover,
                    old != s.hover || (amount - next).abs() > 0.001,
                )
            });
            if changed {
                for id in [old, new] {
                    if id != 0 {
                        let h = self.h(id);
                        if !h.is_null() {
                            unsafe {
                                InvalidateRect(h, null(), 0);
                            }
                        }
                    }
                }
            }
        }
        if self.smoke || self.timer_count % 25 != 0 {
            return;
        }
        if self.dirty || !self.a.can_auto_select() {
            self.reset_auto_tracking();
        } else {
            let exe = platform::foreground_executable();
            if let Err(e) = self.sample_foreground(exe.as_deref()) {
                self.reset_auto_tracking();
                self.report_error(&e);
            }
        }
        // Status display ages locally; no timer query or stale battery alert.
        if self.a.hardware_candidate()&&visible{
            self.refresh_connection_indicator();
            self.refresh_dashboard_telemetry();
            if self.page==0{self.set(102,&self.telemetry());}
        }
    }
}

fn notification(h: HWND, add: bool) -> bool {
    unsafe {
        let mut n = NOTIFYICONDATAW::default();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = h;
        n.uID = 1;
        n.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
        n.uCallbackMessage = TRAY;
        n.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        let t = w(STYLE
            .with(|s| {
                s.borrow().as_ref().map_or_else(
                    || "Scape Local • abrir".to_owned(),
                    |s| tr(s.language, "Scape Local • abrir").to_owned(),
                )
            })
            .as_str());
        let nwords = t.len().min(n.szTip.len());
        n.szTip[..nwords].copy_from_slice(&t[..nwords]);
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &n) != 0
    }
}
fn update_tray_tip(h: HWND) {
    unsafe {
        let mut n = NOTIFYICONDATAW::default();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = h;
        n.uID = 1;
        n.uFlags = NIF_TIP;
        let t = STYLE.with(|s| {
            s.borrow().as_ref().map_or_else(
                || "Scape Local • abrir".to_owned(),
                |s| tr(s.language, "Scape Local • abrir").to_owned(),
            )
        });
        let t = w(&t);
        let count = t.len().min(n.szTip.len());
        n.szTip[..count].copy_from_slice(&t[..count]);
        Shell_NotifyIconW(NIM_MODIFY, &n);
    }
}
fn create(smoke: bool) -> Result<View, String> {create_mode(smoke,false)}
fn create_mode(smoke:bool,live_candidate:bool)->Result<View,String>{
    if smoke&&live_candidate{return Err("Comunicação real não autorizada nesta sessão.".into())}
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let a = if smoke {
            AppState::new()
        } else if live_candidate{
            AppState::load_live_candidate()?
        }else {
            AppState::load_default()?
        };
        let (battery_low, battery_critical) =
            battery_pair(a.low_battery_threshold, a.critical_battery_threshold)?;
        let notice = loc_notice(
            a.language(),
            a.storage_recovery_notice()
                .unwrap_or(if a.hardware_candidate(){"Candidato hardware não validado. Liga explicitamente; grava iluminação, seleciona EQ 2/3 e aplica prévia ou gravação EQ, microfone por ação. Perfis e automatismos continuam locais."}else{"Modo de simulação. O equipamento não será contactado."}),
        );
        if !smoke {
            TASKBAR_CREATED.store(
                RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),
                Ordering::Relaxed,
            );
        }
        STYLE.with(|s| *s.borrow_mut() = Some(PaintState::new(&a, smoke)));
        let inst = GetModuleHandleW(null());
        let name = w("ScapeLocalWindow");
        let preview = w("ScapeLocalPreview");
        let base = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hbrBackground: (COLOR_BTNFACE as usize + 1) as _,
            lpszClassName: name.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&base) == 0 && windows_sys::Win32::Foundation::GetLastError() != 1410 {
            return Err("Não foi possível registar a janela.".into());
        }
        let prev = WNDCLASSW {
            lpfnWndProc: Some(preview_proc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: preview.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&prev) == 0 && windows_sys::Win32::Foundation::GetLastError() != 1410 {
            return Err("Não foi possível registar a pré-visualização.".into());
        }
        // WS_CLIPCHILDREN makes the shell buffer exclude all native child
        // rectangles. Compose the entire descendant tree as well, so DWM
        // does not present shell/child paints as separate intermediate frames.
        // This class uses neither CS_OWNDC nor CS_CLASSDC; all paint DCs are
        // released in their WM_PAINT handlers and cached pixels use memory DCs.
        let root = CreateWindowExW(
            WS_EX_CONTROLPARENT | WS_EX_COMPOSITED,
            name.as_ptr(),
            w("Scape Local • Configuração dos auscultadores").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            800,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if root.is_null() {
            return Err("Não foi possível criar a janela principal.".into());
        }
        let mut v = View {
            root,
            items: vec![],
            fonts: None,
            staged_old_fonts: None,
            building_page: false,
            page: 0,
            eqslot: (a.draft.active_eq_slot as usize) - 1,
            eq_name_display:RefCell::new(None),
            a,
            notice,
            devices: "Inventário ainda não consultado.".into(),
            profile_report: ProfileReport::Draft,
            lighting_palette: vec![],
            lighting_tab:LightingTab::Fractal,
            custom_colors: [0x00ffffff; 16],
            start: Instant::now(),
            timer_count: 0,
            debounce: AppMatchDebounce::default(),
            keys: vec![],
            tray: !smoke && notification(root, true),
            hidden_to_tray: false,
            smoke,
            fixture: SmokeFixtures::default(),
            battery_low,
            battery_critical,
            pending_live:None,
            dirty: false,
        };
        v.draw();
        if !smoke {
            SetTimer(root, 1, 40, None);
            ShowWindow(root, SW_SHOW);
            UpdateWindow(root);
        }
        Ok(v)
    }
}
impl View {
    fn dispatch(&mut self, msg: &MSG) -> bool {
        if msg.hwnd == self.root {
            match msg.message {
                ACTION => {
                    let id = (msg.wParam & 0xffff) as i32;
                    let notif = ((msg.wParam >> 16) & 0xffff) as u32;
                    if msg.lParam != 0 && self.h(id) != msg.lParam as HWND {
                        return true;
                    }
                    match self.act(id, notif) {
                        Ok(stay) => return stay,
                        Err(e) => self.report_error(&e),
                    }
                    return true;
                }
                LAYOUT => {
                    self.layout();
                    return true;
                }
                TICK => {
                    self.tick();
                    return true;
                }
                _ => {}
            }
        }
        unsafe {
            if IsDialogMessageW(self.root, msg) == 0 {
                TranslateMessage(msg);
                DispatchMessageW(msg);
            }
        }
        true
    }
    fn close(&mut self) {
        if let Some(p)=self.pending_live.take(){p.cancel.store(true,Ordering::Release);}
        self.a.disconnect_live();
        unsafe {
            self.keys.clear();
            if self.tray {
                if !self.smoke {
                    notification(self.root, false);
                }
                self.tray = false;
            }
            KillTimer(self.root, 1);
            DestroyWindow(self.root);
        }
        self.items.clear();
        self.fonts = None;
        self.staged_old_fonts = None;
        STYLE.with(|s| *s.borrow_mut() = None);
        SCENE.with(|s| *s.borrow_mut() = Scene::default());
        SWATCHES.with(|s| s.borrow_mut().clear());
    }
}
pub fn run() -> Result<(), String> {run_mode(false)}
#[cfg(feature="live-hardware")]
pub fn run_live()->Result<(),String>{run_mode(true)}
fn run_mode(live_candidate:bool)->Result<(),String>{
    let mut v = match create_mode(false,live_candidate) {
        Ok(v) => v,
        Err(e) => {
            unsafe {
                MessageBoxW(
                    null_mut(),
                    w(&e).as_ptr(),
                    w("Scape Local • Não foi possível abrir").as_ptr(),
                    MB_OK | MB_ICONERROR,
                );
            }
            return Err(e);
        }
    };
    let mut m = MSG::default();
    let res = loop {
        let r = unsafe { GetMessageW(&mut m, null_mut(), 0, 0) };
        if r == -1 {
            break Err("Falha na fila de eventos do Windows.".into());
        }
        if r == 0 || !v.dispatch(&m) {
            break Ok(());
        }
    };
    v.close();
    res
}
/// Exercises actual hidden Win32 controls and the application's dispatcher.
/// No HID transport, process inventory, real global shortcuts, tray installation,
/// file access or foreground probing. Runs an in-memory library only.
pub fn smoke_gui() -> Result<usize, String> {
    let mut v = create(true)?;
    let res = (|| {
        if v.a.is_live() || v.a.hardware_candidate() || !v.h(LIVE_CONNECT).is_null() || v.tray || !v.keys.is_empty() {
            return Err("Inicialização não isolada.".into());
        }
        fn click(v: &mut View, id: i32) -> Result<(), String> {
            let c = v.h(id);
            if c.is_null() {
                return Err(format!("Controlo {id} em falta."));
            }
            unsafe {
                SendMessageW(c, BM_CLICK, 0, 0);
            }
            let mut msg = MSG::default();
            for _ in 0..2000 {
                if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                    return Ok(());
                }
                if !v.dispatch(&msg) {
                    return Err("Fecho inesperado durante o teste.".into());
                }
            }
            Err("Fila de mensagens excessiva.".into())
        }
        let shell_before = PERSISTENT_SHELL_IDS.map(|id| v.h(id));
        if shell_before.iter().any(|h| h.is_null()) {
            return Err("Missing persistent shell control.".into());
        }
        click(&mut v, 100)?;
        if !v.t(101).contains("simulado") {
            return Err("Consulta de inventário simulado falhou.".into());
        }
        click(&mut v, 11)?;
        click(&mut v, RGB_TAB_CUSTOM)?;
        v.set(203, "37");
        click(&mut v, 207)?;
        if v.a.draft.lighting.brightness != 37 {
            return Err("Rascunho RGB não atualizado.".into());
        }
        v.tick();
        click(&mut v, 12)?;
        click(&mut v, 353)?;
        let c = v.t(351);
        if c.is_empty() {
            return Err("Sem código EQ.".into());
        }
        click(&mut v, 352)?;
        if v.a.draft.eq_presets[v.eqslot].name != "EQ importado" {
            return Err("Importação para rascunho falhou.".into());
        }
        click(&mut v, 13)?;
        v.set(402, "50");
        click(&mut v, 404)?;
        if v.a.draft.mic.sidetone_percent != 50 {
            return Err("Rascunho do microfone não atualizado.".into());
        }
        click(&mut v, 14)?;
        v.set(503, "Teste offline");
        click(&mut v, 504)?;
        if v.a.draft.name != "Teste offline" {
            return Err("Perfil local não guardado.".into());
        }
        click(&mut v, 509)?;
        click(&mut v, 510)?;
        click(&mut v, 15)?;
        v.set(603, "jogo.exe");
        click(&mut v, 605)?;
        if v.a.rules.len() != 1 {
            return Err("Falta a regra local.".into());
        }
        click(&mut v, 10)?;
        v.fixture.answers.push_back(true);
        click(&mut v, 81)?;
        if !v.notice.contains("Simulação") || v.a.is_live() {
            return Err("Simulação de aplicação não confirmada.".into());
        }
        if PERSISTENT_SHELL_IDS.map(|id| v.h(id)) != shell_before || v.building_page {
            return Err("Page swaps reconstructed shell HWNDs or failed to commit.".into());
        }
        // Passive UI routes do not open even an inert live session.
        v.act(980, 0)?;
        v.act(981, 0)?;
        v.tick();
        if v.a.is_live() {
            return Err("Ligação real inesperada.".into());
        }
        Ok(6)
    })();
    v.close();
    res
}

/// Release-only interactivity regression. Real hidden controls, synthetic
/// focus/notification/confirmation/file-picker inputs. No physical device,
/// foreground process query, global hotkey or actual notification icon.
pub fn regression_gui() -> Result<usize, String> {
    fn require(ok: bool, what: &str) -> Result<(), String> {
        if ok { Ok(()) } else { Err(what.into()) }
    }
    fn pump(v: &mut View) -> Result<(), String> {
        let mut m = MSG::default();
        for _ in 0..4000 {
            if unsafe { PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                return Ok(());
            }
            if !v.dispatch(&m) {
                return Err("Fecho inesperado durante a regressão.".into());
            }
        }
        Err("Fila de mensagens excessiva.".into())
    }
    fn click(v: &mut View, id: i32) -> Result<(), String> {
        require(!v.h(id).is_null(), &format!("Controlo {id} em falta."))?;
        unsafe {
            SendMessageW(v.h(id), BM_CLICK, 0, 0);
        }
        pump(v)
    }
    fn input(v: &mut View, id: i32, text: &str) -> Result<(), String> {
        require(!v.h(id).is_null(), "Campo de teste em falta.")?;
        // Simulate user text input: unlike View::set, do not silence EN_CHANGE.
        unsafe {
            SetWindowTextW(v.h(id), w(text).as_ptr());
        }
        pump(v)
    }
    fn choice(v: &mut View, id: i32, idx: usize) -> Result<(), String> {
        let h = v.h(id);
        require(!h.is_null(), "Lista de teste inexistente.")?;
        let selected = unsafe { SendMessageW(h, CB_SETCURSEL, idx, 0) };
        require(
            selected == idx as isize,
            "Não foi possível escolher na lista.",
        )?;
        unsafe {
            SendMessageW(
                v.root,
                WM_COMMAND,
                id as usize | ((CBN_SELCHANGE as usize) << 16),
                h as isize,
            );
        }
        pump(v)
    }
    fn active(v: &View, i: usize) -> bool {
        v.a.selected_index == i
    }
    fn confirm(v: &mut View, yes: bool) {
        v.fixture.answers.push_back(yes)
    }
    fn path(v: &mut View, p: Option<PathBuf>) {
        v.fixture.files.push_back(p)
    }
    fn failed(v: &View) -> bool {
        v.notice.starts_with("Não concluído")
    }
    // Each path is created with create_new in the executable directory already
    // created by cargo; only files owned by this guard are ever deleted.
    struct Fixtures(Vec<PathBuf>);
    impl Drop for Fixtures {
        fn drop(&mut self) {
            for p in &self.0 {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    impl Fixtures {
        fn create() -> Result<Self, String> {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let dir = exe.parent().ok_or("Diretório do executável inexistente.")?;
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_nanos();
            let mut f = Self(vec![]);
            for label in ["export", "backup", "invalid"] {
                let p = dir.join(format!(
                    ".scape-ui-fixture-{}-{nonce}-{label}.json",
                    std::process::id()
                ));
                let file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&p)
                    .map_err(|e| e.to_string())?;
                drop(file);
                f.0.push(p);
            }
            std::fs::write(&f.0[2], b"{invalid json").map_err(|e| e.to_string())?;
            Ok(f)
        }
    }

    let mut v = create(true)?;
    let result = (|| -> Result<usize, String> {
        let mut passed = 0usize;
        pump(&mut v)?;
        require(
            !v.dirty && !v.a.is_live() && !v.tray && v.keys.is_empty(),
            "Arranque oculto e limpo falhou.",
        )?;
        require(
            unsafe { IsWindowVisible(v.root) } == 0,
            "A janela de regressão ficou visível.",
        )?;
        let initial = v.a.draft.clone();
        let history = v.a.history_summary();
        passed += 1;

        click(&mut v, 11)?;
        require(
            v.lighting_tab==LightingTab::Fractal && !v.dirty && v.h(202).is_null() &&
            !v.h(RGB_TAB_CUSTOM).is_null() && !v.h(RGB_OFF).is_null(),
            "Temas Fractal não são o painel de iluminação inicial.",
        )?;
        let library=v.a.profiles.clone();
        for (i,theme) in FractalTheme::ALL.into_iter().enumerate(){
            let id=FRACTAL_CARD_START+i as i32;
            let h=v.h(id);
            require(!h.is_null()&&v.t(id)==rgb_theme_label(v.lang(),theme),"Cartão Fractal em falta, fora de ordem ou não localizado.")?;
            let before=v.a.draft.clone();
            let previous_history=v.a.history_summary();
            click(&mut v,id)?;
            require(
                v.h(id)==h&&v.a.draft.lighting==theme.settings()&&v.a.draft.eq_presets==before.eq_presets&&
                v.a.draft.mic==before.mic&&v.a.profiles==library&&
                LIGHTING_PAINT.with(|c|c.get().selected==Some(theme)&&!c.get().off)&&
                v.t(id)==loc_fmt(v.lang(),"{0} (selecionado)",&[rgb_theme_label(v.lang(),theme)])&&
                SCENE.with(|c|c.borrow().leds.is_some())&&!v.a.is_live(),
                "Seleção Fractal alterou estado alheio, perdeu parâmetros ou recriou controlos.",
            )?;
            click(&mut v,80)?;
            require(v.a.draft==before&&v.a.history_summary()==previous_history,"Desfazer tema Fractal perdeu a configuração anterior.")?;
            passed+=1;
        }
        click(&mut v,FRACTAL_CARD_START+3)?; // Starfall
        let lit=v.a.draft.lighting.clone();
        click(&mut v,RGB_OFF)?;
        let mut off=lit.clone();off.enabled=false;
        require(
            v.a.draft.lighting==off&&LIGHTING_PAINT.with(|c|c.get().off&&c.get().selected.is_none())&&
            SCENE.with(|c|c.borrow().leds==Some([Rgb::BLACK;12])),
            "RGB Off não preservou o efeito ou não mostrou preto.",
        )?;
        let off_history=v.a.history_summary();
        click(&mut v,RGB_OFF)?;
        require(v.a.history_summary()==off_history,"RGB Off repetido criou histórico fictício.")?;
        click(&mut v,80)?;require(v.a.draft.lighting==lit,"Desfazer RGB Off não repôs Starfall.")?;
        click(&mut v,80)?;require(v.a.draft==initial&&v.a.history_summary()==history,"Histórico Fractal residual.")?;
        passed+=1;

        click(&mut v,FRACTAL_CARD_START+4)?; // Glistening ice: seeded mode 6 plan
        confirm(&mut v,true);click(&mut v,81)?;
        require(v.notice.contains("RGB: plano validado.")&&v.notice.contains("Nenhum comando foi enviado.")&&!v.a.is_live(),"Cartão Lava não validou o plano inerte ou alegou aplicação física.")?;
        click(&mut v,80)?;require(v.a.draft==initial,"Desfazer Lava Fractal falhou.")?;
        passed+=1;

        click(&mut v,FRACTAL_CARD_START)?; // Northern lights
        click(&mut v,RGB_TAB_CUSTOM)?;
        require(
            v.t(203)=="100"&&v.t(204)=="40"&&v.lighting_palette==FractalTheme::NorthernLights.colors().to_vec(),
            "Custom lighting não recebeu os parâmetros oficiais do cartão.",
        )?;
        input(&mut v,203,"99")?;click(&mut v,207)?;
        click(&mut v,RGB_TAB_FRACTAL)?;
        require(LIGHTING_PAINT.with(|c|c.get().selected.is_none()&&!c.get().off),"Edição personalizada manteve seleção Fractal falsa.")?;
        click(&mut v,80)?;
        require(LIGHTING_PAINT.with(|c|c.get().selected==Some(FractalTheme::NorthernLights)),"Undo não recuperou seleção Fractal por valor.")?;
        click(&mut v,80)?;require(v.a.draft==initial&&v.a.history_summary()==history,"Personalização Fractal não desfeita.")?;
        passed+=1;

        click(&mut v,RGB_TAB_CUSTOM)?;
        input(&mut v,203,"inválido")?;click(&mut v,RGB_TAB_FRACTAL)?;
        require(v.lighting_tab==LightingTab::Custom&&v.t(203)=="inválido"&&v.dirty&&v.a.draft==initial,
            "Mudar de sub-tab descartou campo inválido.")?;
        click(&mut v,80)?;
        require(
            !v.dirty && v.a.draft==initial && v.a.history_summary()==history,
            "Reconstrução do formulário marcou-o como editado.",
        )?;
        passed+=1;
        input(&mut v, 203, "inválido")?;

        require(v.dirty, "Edição de texto não marcou o formulário.")?;
        click(&mut v, 207)?;
        require(
            failed(&v) && v.a.draft == initial,
            "Formulário inválido mudou rascunho ou alegou sucesso.",
        )?;
        click(&mut v, 80)?;
        require(
            !v.dirty && v.a.draft == initial && v.a.history_summary() == history,
            "Desfazer campos com histórico vazio falhou.",
        )?;
        passed += 1;

        input(&mut v, 203, "31")?;
        click(&mut v, 207)?;
        require(
            v.a.draft.lighting.brightness == 31 && !v.dirty,
            "RGB válido não ficou no rascunho.",
        )?;
        let prior = v.a.history_summary();
        input(&mut v, 203, "82")?;
        click(&mut v, 80)?;
        require(
            !v.dirty && v.t(203) == "31" && v.a.history_summary() == prior,
            "Desfazer consumiu histórico antes de descartar o formulário.",
        )?;
        click(&mut v, 80)?;
        require(
            v.a.draft == initial,
            "Desfazer do histórico não repôs configuração original.",
        )?;
        passed += 1;

        choice(&mut v, 202, 0)?;
        require(
            v.lighting_palette.len() == 6 && v.h(205).is_null(),
            "Mudança para Shift não gerou seis cores.",
        )?;
        // Invalid palettes cannot be entered visually; inject a malformed
        // internal fixture to keep the pre-existing validation regression.
        let valid = v.lighting_palette.clone();
        v.lighting_palette.truncate(1);
        click(&mut v, 207)?;
        require(
            failed(&v) && v.a.draft == initial,
            "Paleta inválida alterou rascunho.",
        )?;
        v.lighting_palette = valid;
        v.refresh_swatches();
        for (i, rgb) in [
            Rgb::new(255, 0, 0),
            Rgb::new(0, 255, 0),
            Rgb::new(0, 0, 255),
            Rgb::new(18, 52, 86),
            Rgb::new(170, 170, 170),
            Rgb::new(0, 255, 255),
        ]
        .into_iter()
        .enumerate()
        {
            v.fixture.colors.push_back(Some(rgb));
            click(&mut v, SWATCH_START + i as i32)?;
        }
        click(&mut v, 207)?;
        require(
            v.a.draft.lighting.effect == Effect::Shift,
            "Paleta não aplicada ao rascunho.",
        )?;
        require(
            SCENE.with(|s| s.borrow().leds.is_some()),
            "Cena de 12 LEDs está ausente.",
        )?;
        click(&mut v, 201)?;
        click(&mut v, 207)?;
        require(
            SCENE.with(|s| {
                s.borrow()
                    .leds
                    .is_some_and(|x| x.into_iter().all(|c| c == Rgb::BLACK))
            }),
            "Iluminação desligada não está a preto.",
        )?;
        passed += 1;

        // Lava has its own frame-based mode 6 plan; simulated apply remains inert.
        click(&mut v, 201)?;
        choice(&mut v, 202, 5)?;
        click(&mut v, 207)?;
        require(
            v.a.draft.lighting.enabled
                && v.a.draft.lighting.effect == Effect::LavaLamp
                && SCENE.with(|s| s.borrow().leds.is_some()),
            "Lava não tem pré-visualização local.",
        )?;
        confirm(&mut v, true);
        click(&mut v, 81)?;
        require(
            v.notice.contains("RGB: plano validado.")&&v.notice.contains("Nenhum comando foi enviado.")&&!v.a.is_live(),
            "Lava não validou o plano inerte ou alegou persistência física.",
        )?;
        click(&mut v, 80)?;
        require(
            v.a.draft.lighting.effect == Effect::Shift,
            "Desfazer efeito de teste não restaurou o anterior.",
        )?;
        passed += 1;

        click(&mut v, 12)?;
        choice(&mut v, 300, 1)?;
        click(&mut v, 301)?;
        click(&mut v, 302)?;
        require(
            v.a.draft.active_eq_slot == 2 && v.t(302) == "EQ ativo",
            "Posição ativa não explícita.",
        )?;
        // All nine exact community codes enter only the chosen local slot.
        // Capture the rendered editable fields again to catch accidental float
        // rounding (notably the FPS gain, which is not a one-decimal value).
        let initial_eq=v.a.draft.clone();
        let initial_library=v.a.profiles.clone();
        for index in 0..eq::COMMUNITY_EQ_NAMES.len(){
            let preset=eq::community_preset(index)?;
            let mut expected=initial_eq.clone();expected.eq_presets[v.eqslot]=preset.clone();
            choice(&mut v,EQ_COMMUNITY_COMBO,index+1)?;
            require(v.a.draft==expected&&v.a.profiles==initial_library&&v.t(303)==eq_preset_label(v.lang(),&preset)&&!v.a.is_live(),
                "Predefinição da comunidade alterou outro domínio ou a biblioteca.")?;
            click(&mut v,350)?;
            require(v.a.draft.eq_presets[v.eqslot].to_share_code()?==preset.to_share_code()?&&
                v.a.draft.eq_presets[v.eqslot].preset_uid()?==preset.preset_uid()?&&v.a.draft.eq_presets[v.eqslot].name==preset.name,
                "Campos EQ quantizaram o código ou gravaram o nome traduzido.")?;
            click(&mut v,80)?;
            require(v.a.draft==initial_eq,"Desfazer não repôs o EQ anterior à predefinição.")?;
        }
        passed+=1;
        let share = v.a.draft.eq_presets[v.eqslot].to_share_code()?;
        input(&mut v, 303, "Configuração pendente")?;
        input(&mut v, 351, &share)?;
        click(&mut v, 352)?;
        require(
            v.a.draft.eq_presets[v.eqslot].name == "EQ importado",
            "Importação válida não atualizou o alvo local.",
        )?;
        click(&mut v, 80)?;
        require(
            v.a.draft.eq_presets[v.eqslot].name == "Configuração pendente",
            "Importação não preservou edição anterior em Desfazer.",
        )?;
        passed += 1;

        let before = v.a.draft.clone();
        input(&mut v, 351, "!!não-código!!")?;
        require(
            v.dirty,
            "Código EQ por importar não protege edição pendente.",
        )?;
        click(&mut v, 352)?;
        require(
            failed(&v) && v.a.draft == before,
            "Código EQ inválido alterou rascunho.",
        )?;
        // Ensure one actual band exists (factory slot 2), then invalidate frequency.
        require(
            !v.a.draft.eq_presets[v.eqslot].bands.is_empty(),
            "A fixture EQ não contém bandas.",
        )?;
        input(&mut v, 312, "0")?;
        input(&mut v, 351, &share)?;
        click(&mut v, 352)?;
        require(
            failed(&v) && v.a.draft == before && v.t(312) == "0",
            "Importação sobre formulário inválido não foi recusada.",
        )?;
        click(&mut v, 80)?;
        require(
            SCENE.with(|s| s.borrow().curve.len() == 160),
            "Curva logarítmica local ausente.",
        )?;
        passed += 1;

        click(&mut v, 14)?;
        input(&mut v, 503, "Perfil ronda robusta")?;
        click(&mut v, 504)?;
        let new_index = v.a.selected_index;
        require(
            v.a.draft.name == "Perfil ronda robusta" && new_index >= 3,
            "Guardar novo perfil falhou.",
        )?;
        choice(&mut v, 501, 0)?;
        choice(&mut v, 508, new_index)?;
        click(&mut v, 509)?;
        require(
            v.t(511).contains("Perfil ronda robusta") && v.t(511).contains(&initial.name),
            "Comparação não contém os dois perfis selecionados.",
        )?;
        click(&mut v, 510)?;
        require(!v.t(511).is_empty(), "Histórico não apresentado.")?;
        passed += 1;

        let old0 = v.a.profiles[0].clone();
        input(&mut v, 503, &old0.name)?;
        confirm(&mut v, false);
        click(&mut v, 504)?;
        require(
            v.notice.starts_with("Cancelado") && v.a.profiles[0] == old0 && active(&v, new_index),
            "Cancelamento de sobrescrita alterou a biblioteca.",
        )?;
        confirm(&mut v, true);
        click(&mut v, 504)?;
        require(
            active(&v, 0) && v.a.profiles[0].lighting != old0.lighting && !failed(&v),
            "Sobrescrita explícita não concluída.",
        )?;
        passed += 1;

        let f = Fixtures::create()?;
        let exported = v.a.draft.clone();
        path(&mut v, Some(f.0[0].clone()));
        click(&mut v, 513)?;
        let got: crate::app::Profile =
            serde_json::from_slice(&std::fs::read(&f.0[0]).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        require(
            got == exported && !failed(&v),
            "Exportação JSON pelo comando UI não corresponde ao rascunho.",
        )?;
        let saved = v.a.profiles.clone();
        path(&mut v, Some(f.0[1].clone()));
        click(&mut v, 514)?;
        require(
            std::fs::metadata(&f.0[1]).map_err(|e| e.to_string())?.len() > 0 && !failed(&v),
            "Backup da biblioteca não escrito.",
        )?;
        path(&mut v, Some(f.0[2].clone()));
        click(&mut v, 512)?;
        require(
            failed(&v) && v.a.draft == exported && v.a.profiles == saved,
            "Importação inválida alterou estado.",
        )?;
        path(&mut v, None);
        click(&mut v, 513)?;
        require(
            v.notice.contains("cancelado"),
            "Seletor cancelado deixou sucesso anterior.",
        )?;
        passed += 1;

        choice(&mut v, 501, 1)?;
        click(&mut v, 502)?;
        require(
            active(&v, 1) && v.a.draft == v.a.profiles[1],
            "Selecionar perfil da lista falhou.",
        )?;
        let library = v.a.profiles.clone();
        path(&mut v, Some(f.0[0].clone()));
        click(&mut v, 512)?;
        require(
            v.a.draft == exported && v.a.profiles == library,
            "Importar alterou a biblioteca em vez do rascunho.",
        )?;
        input(&mut v, 503, "Perfil temporário fixture")?;
        click(&mut v, 504)?;
        let changed = v.a.profiles.clone();
        path(&mut v, Some(f.0[1].clone()));
        confirm(&mut v, false);
        click(&mut v, 515)?;
        require(
            v.notice.starts_with("Cancelado") && v.a.profiles == changed,
            "Restauro cancelado alterou biblioteca.",
        )?;
        path(&mut v, Some(f.0[1].clone()));
        confirm(&mut v, true);
        click(&mut v, 515)?;
        require(
            !failed(&v) && v.a.profiles == saved,
            "Restauro confirmado não repôs backup válido.",
        )?;
        passed += 1;
        drop(f);

        click(&mut v, 15)?;
        if !v.checked(601) {
            click(&mut v, 601)?;
        }
        if v.checked(602) {
            click(&mut v, 602)?;
        }
        input(&mut v, 603, "jogo.exe")?;
        choice(&mut v, 604, 1)?;
        click(&mut v, 605)?;
        input(&mut v, 603, "editor.exe")?;
        choice(&mut v, 604, 2)?;
        click(&mut v, 605)?;
        if v.checked(602) {
            click(&mut v, 602)?;
        }
        require(
            v.a.can_auto_select(),
            "Fixture automática deveria estar disponível.",
        )?;
        require(
            !v.sample_foreground(Some("jogo.exe"))?,
            "Foco não estável selecionou.",
        )?;
        require(
            v.sample_foreground(Some("jogo.exe"))? && active(&v, 1),
            "Dois focos estáveis não selecionaram.",
        )?;
        click(&mut v, 602)?;
        require(v.a.manual_override(), "Fixação manual não ativada.")?;
        for _ in 0..3 {
            require(
                !v.sample_foreground(Some("editor.exe"))?,
                "Pin permitiu seleção automática.",
            )?;
        }
        click(&mut v, 602)?;
        require(!v.a.manual_override(), "Fixação manual não desativada.")?;
        require(
            !v.sample_foreground(Some("editor.exe"))?
                && v.sample_foreground(Some("editor.exe"))?
                && active(&v, 2),
            "Desfixar não rearmou a regra.",
        )?;
        passed += 1;

        input(&mut v, 603, "campo ainda não guardado")?;
        for _ in 0..3 {
            require(
                !v.sample_foreground(Some("jogo.exe"))?,
                "Formulário alterado permitiu troca automática.",
            )?;
        }
        click(&mut v, 80)?;
        require(
            !v.sample_foreground(Some("jogo.exe"))?
                && v.sample_foreground(Some("jogo.exe"))?
                && active(&v, 1),
            "Regra não rearmou depois de cancelar edição.",
        )?;
        input(&mut v, 603, "jogo.exe")?;
        choice(&mut v, 604, 0)?;
        click(&mut v, 605)?;
        require(
            !v.sample_foreground(Some("jogo.exe"))?
                && v.sample_foreground(Some("jogo.exe"))?
                && active(&v, 0),
            "Alterar a regra com foco constante não rearmou.",
        )?;
        passed += 1;

        let battery_before = v.a.status.clone();
        let low = v.a.low_battery_threshold;
        let critical = v.a.critical_battery_threshold;
        require(
            v.battery_alert(BatterySample::Unknown).is_none(),
            "Estado desconhecido emitiu aviso.",
        )?;
        require(
            v.battery_alert(BatterySample::Simulated(low))
                .is_some_and(|s| s.contains("TESTE SINTÉTICO")),
            "Aviso simulado fraco incorreto.",
        )?;
        require(
            v.battery_alert(BatterySample::Simulated(low)).is_none(),
            "Aviso fraco repetido.",
        )?;
        require(
            v.battery_alert(BatterySample::Simulated(critical))
                .is_some_and(|s| s.contains("crítica")),
            "Aviso crítico sintético ausente.",
        )?;
        require(
            v.battery_alert(BatterySample::Unknown).is_none()
                && v.battery_alert(BatterySample::Simulated(critical))
                    .is_none(),
            "Desconhecido rearmou indevidamente.",
        )?;
        require(
            v.battery_alert(BatterySample::Simulated(100)).is_none()
                && v.battery_alert(BatterySample::Simulated(low)).is_some(),
            "Histerese não rearmou.",
        )?;
        click(&mut v, 612)?;
        require(
            v.notice.contains("TESTE SINTÉTICO") && v.a.status == battery_before,
            "Teste de aviso falsificou telemetria.",
        )?;
        passed += 1;

        click(&mut v, 608)?;
        require(
            v.fixture.hotkey && v.keys.is_empty(),
            "Atalho sintético acionou/omitiu inscrição local.",
        )?;
        click(&mut v, 608)?;
        require(
            !v.fixture.hotkey && v.keys.is_empty(),
            "Atalho sintético não desligou.",
        )?;
        click(&mut v, 10)?;
        v.tray = true;
        click(&mut v, 104)?;
        require(v.hidden_to_tray, "Recolher na área de notificação falhou.")?;
        v.act(981, 0)?;
        require(!v.hidden_to_tray, "Atalho não recuperou janela lógica.")?;
        click(&mut v, 104)?;
        v.fixture.tray_recovery = Some(false);
        v.act(982, 0)?;
        require(
            !v.tray && !v.hidden_to_tray && v.notice.contains("recuperada"),
            "Falha do tray deixou janela inacessível.",
        )?;
        v.fixture.tray_recovery = Some(true);
        v.act(982, 0)?;
        require(v.tray, "Recuperação sintética do tray falhou.")?;
        v.act(1201, 0)?;
        require(
            active(&v, 1) && !v.a.is_live(),
            "Menu rápido selecionou fora da biblioteca local.",
        )?;
        passed += 1;

        let mut min = MINMAXINFO::default();
        unsafe {
            SendMessageW(v.root, WM_GETMINMAXINFO, 0, &mut min as *mut _ as isize);
        }
        require(
            min.ptMinTrackSize.x >= 760 && min.ptMinTrackSize.y >= 530,
            "Janela admite dimensão mínima demasiado pequena.",
        )?;
        confirm(&mut v, false);
        click(&mut v, 81)?;
        require(
            v.notice.starts_with("Cancelado"),
            "Confirmação recusada não indicada.",
        )?;
        confirm(&mut v, true);
        click(&mut v, 81)?;
        require(
            v.notice.contains("Simulação")
                && !v.a.is_live()
                && v.keys.is_empty()
                && v.fixture.answers.is_empty()
                && v.fixture.files.is_empty()
                && v.fixture.colors.is_empty()
                && unsafe { IsWindowVisible(v.root) } == 0,
            "Aplicação simulada ou isolamento falhou.",
        )?;
        passed += 1;
        Ok(passed)
    })();
    v.close();
    result
}

/// Proof renderer uses only the hidden application's own HWNDs and its real
/// painting routines. It never captures the desktop or any other window.
struct ClientPicture {
    width: i32,
    height: i32,
    bgra: Vec<u8>,
}
impl ClientPicture {
    fn pixel(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        let at = ((y * self.width + x) * 4) as usize;
        u32::from(self.bgra[at + 2])
            | (u32::from(self.bgra[at + 1]) << 8)
            | (u32::from(self.bgra[at]) << 16)
    }
    fn save_bmp(&self, path: &std::path::Path) -> Result<(), String> {
        use std::io::Write;
        let size = u32::try_from(self.bgra.len()).map_err(|e| e.to_string())?;
        let mut bytes = Vec::with_capacity(54);
        bytes.extend(b"BM");
        bytes.extend((54 + size).to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(54u32.to_le_bytes());
        bytes.extend(40u32.to_le_bytes());
        bytes.extend(self.width.to_le_bytes());
        bytes.extend((-self.height).to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(32u16.to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        bytes.extend(size.to_le_bytes());
        bytes.extend([0; 16]);
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        f.write_all(&bytes)
            .and_then(|_| f.write_all(&self.bgra))
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())
    }
}
fn child_client_bounds(root: HWND, child: HWND) -> Option<RECT> {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(child, &mut r) == 0 {
            return None;
        }
        let mut p1 = POINT {
            x: r.left,
            y: r.top,
        };
        let mut p2 = POINT {
            x: r.right,
            y: r.bottom,
        };
        if ScreenToClient(root, &mut p1) == 0 || ScreenToClient(root, &mut p2) == 0 {
            return None;
        }
        Some(rect(p1.x, p1.y, p2.x, p2.y))
    }
}
/// WM_PRINT can omit the text of hidden native single-line EDIT controls.
/// For the explicitly synthetic README proof only, paint their real fixture
/// window text with the same field brush, font and contrast. This does not
/// synthesize values, change any HWND, affect ordinary paint, or read any
/// other application's windows. Multiline native controls stay untouched.
unsafe fn paint_hidden_edit_proof(v:&View,c:&Item,dc:HDC,outer:RECT){
    let mut cls=[0u16;16];
    let len=GetClassNameW(c.h,cls.as_mut_ptr(),cls.len() as i32).max(0) as usize;
    if !String::from_utf16_lossy(&cls[..len]).eq_ignore_ascii_case("Edit")
        ||GetWindowLongPtrW(c.h,GWL_STYLE)&ES_MULTILINE as isize!=0{return}
    let mut client=RECT::default();
    let mut origin=POINT{x:0,y:0};
    if GetClientRect(c.h,&mut client)==0||ClientToScreen(c.h,&mut origin)==0||ScreenToClient(v.root,&mut origin)==0{return}
    let x=origin.x-outer.left;let y=origin.y-outer.top;
    let r=rect(x,y,x+client.right,y+client.bottom);
    if r.right<=r.left||r.bottom<=r.top{return}
    let value=window_text(c.h);
    STYLE.with(|s|{
        let s=s.borrow();let Some(s)=s.as_ref()else{return};
        FillRect(dc,&r,s.brushes.brush(3));
        if value.is_empty(){return}
        let font=SendMessageW(c.h,WM_GETFONT,0,0) as HFONT;
        let old=if font.is_null(){null_mut()}else{SelectObject(dc,font)};
        let ink=if s.high_contrast{GetSysColor(COLOR_WINDOWTEXT)}else{s.brushes.palette.text};
        ui_text(dc,&value,rect(r.left+3,r.top,r.right-3,r.bottom),ink,
            DT_SINGLELINE|DT_LEFT|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
        if !old.is_null(){SelectObject(dc,old);}
    });
}
fn capture_client(v: &View) -> Result<ClientPicture, String> {
    capture_client_impl(v,false)
}
fn capture_client_impl(v:&View,readme_fields:bool)->Result<ClientPicture,String>{
    unsafe {
        if !v.smoke || IsWindowVisible(v.root) != 0 {
            return Err("Proof render requires a hidden synthetic window.".into());
        }
        let mut bounds = RECT::default();
        GetClientRect(v.root, &mut bounds);
        let (width, height) = (bounds.right, bounds.bottom);
        if width <= 0 || height <= 0 || width > 2500 || height > 1800 {
            return Err("Invalid hidden render size.".into());
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return Err("Could not allocate proof DC.".into());
        }
        let mut bits: *mut core::ffi::c_void = null_mut();
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        };
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            return Err("Could not allocate proof pixels.".into());
        }
        let previous = SelectObject(dc, bmp);
        if previous.is_null() {
            DeleteObject(bmp);
            DeleteDC(dc);
            return Err("Could not select proof bitmap.".into());
        }
        let result = (|| -> Result<ClientPicture, String> {
            let length = (width as usize) * (height as usize) * 4;
            std::ptr::write_bytes(bits.cast::<u8>(), 0, length);
            if !paint_shell_buffered(v.root, dc, bounds) {
                return Err("Could not buffer hidden shell proof.".into());
            }
            for c in &v.items {
                if GetWindowLongPtrW(c.h, GWL_STYLE) & WS_VISIBLE as isize == 0 {
                    continue;
                }
                let r = child_client_bounds(v.root, c.h).ok_or("Child bounds unavailable.")?;
                if r.right <= r.left || r.bottom <= r.top {
                    continue;
                }
                let saved = SaveDC(dc);
                if saved == 0 {
                    return Err("Could not save proof DC.".into());
                }
                SetViewportOrgEx(dc, r.left, r.top, null_mut());
                IntersectClipRect(dc, 0, 0, r.right - r.left, r.bottom - r.top);
                if c.id==1{
                    render_brand(dc,rect(0,0,r.right-r.left,r.bottom-r.top));
                }else if c.id == 95 {
                    render_preview(c.h, dc);
                } else if c.is_button {
                    let d = DRAWITEMSTRUCT {
                        CtlType: ODT_BUTTON,
                        CtlID: c.id as u32,
                        itemID: 0,
                        itemAction: windows_sys::Win32::UI::Controls::ODA_DRAWENTIRE,
                        itemState: 0,
                        hwndItem: c.h,
                        hDC: dc,
                        rcItem: rect(0, 0, r.right - r.left, r.bottom - r.top),
                        itemData: 0,
                    };
                    paint_button(&d as *const _ as isize);
                } else {
                    SendMessageW(
                        c.h,
                        WM_PRINT,
                        dc as usize,
                        (PRF_CLIENT | PRF_NONCLIENT | PRF_ERASEBKGND | PRF_CHILDREN) as isize,
                    );
                    if c.is_combo {
                        let choice = SendMessageW(c.h, CB_GETCURSEL, 0, 0);
                        let face = rect(
                            3,
                            3,
                            (r.right - r.left - 25).max(4),
                            (r.bottom - r.top - 3).max(4),
                        );
                        let d = DRAWITEMSTRUCT {
                            CtlType: windows_sys::Win32::UI::Controls::ODT_COMBOBOX,
                            CtlID: c.id as u32,
                            itemID: if choice < 0 { u32::MAX } else { choice as u32 },
                            itemAction: windows_sys::Win32::UI::Controls::ODA_DRAWENTIRE,
                            itemState: windows_sys::Win32::UI::Controls::ODS_COMBOBOXEDIT,
                            hwndItem: c.h,
                            hDC: dc,
                            rcItem: face,
                            itemData: 0,
                        };
                        paint_combo(&d as *const _ as isize);
                    }else if readme_fields{
                        paint_hidden_edit_proof(v,c,dc,r);
                    }
                }
                RestoreDC(dc, saved);
            }
            GdiFlush();
            let mut data = std::slice::from_raw_parts(bits.cast::<u8>(), length).to_vec();
            for p in data.chunks_exact_mut(4) {
                p[3] = 255;
            }
            Ok(ClientPicture {
                width,
                height,
                bgra: data,
            })
        })();
        SelectObject(dc, previous);
        DeleteObject(bmp);
        DeleteDC(dc);
        result
    }
}
fn pump_hidden(v: &mut View) -> Result<(), String> {
    let mut m = MSG::default();
    for _ in 0..8000 {
        if unsafe { PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) } == 0 {
            return Ok(());
        }
        if !v.dispatch(&m) {
            return Err("Unexpected termination of hidden theme fixture.".into());
        }
    }
    Err("Hidden fixture event queue overflow.".into())
}
fn combo_input_hidden(v: &mut View, id: i32, index: usize) -> Result<(), String> {
    unsafe {
        let h = v.h(id);
        if h.is_null() || SendMessageW(h, CB_SETCURSEL, index, 0) != index as isize {
            return Err(format!("Missing selection {id}/{index}."));
        }
        SendMessageW(
            v.root,
            WM_COMMAND,
            id as usize | ((CBN_SELCHANGE as usize) << 16),
            h as isize,
        );
        pump_hidden(v)
    }
}
fn text_input_hidden(v: &mut View, id: i32, txt: &str) -> Result<(), String> {
    unsafe {
        if v.h(id).is_null() {
            return Err(format!("Missing text control {id}."));
        }
        SetWindowTextW(v.h(id), w(txt).as_ptr());
        pump_hidden(v)
    }
}
fn click_hidden(v: &mut View, id: i32) -> Result<(), String> {
    unsafe {
        if v.h(id).is_null() {
            return Err(format!("Missing button {id}."));
        }
        SendMessageW(v.h(id), BM_CLICK, 0, 0);
        pump_hidden(v)
    }
}
fn list_text(v: &View, id: i32, index: usize) -> String {
    unsafe {
        let h = v.h(id);
        let size = SendMessageW(h, CB_GETLBTEXTLEN, index, 0);
        if size < 0 || size > 10000 {
            return String::new();
        }
        let mut words = vec![0u16; size as usize + 1];
        let n = SendMessageW(h, CB_GETLBTEXT, index, words.as_mut_ptr() as isize);
        if n < 0 {
            return String::new();
        }
        String::from_utf16_lossy(&words[..n as usize])
    }
}
fn require_theme(ok: bool, what: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what.into()) }
}
fn gui_resources() -> (u32, u32) {
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GR_GDIOBJECTS, GR_USEROBJECTS, GetCurrentProcess, GetGuiResources,
        };
        let p = GetCurrentProcess();
        (
            GetGuiResources(p, GR_GDIOBJECTS),
            GetGuiResources(p, GR_USEROBJECTS),
        )
    }
}

/// Re-render all 3×6×6 combinations using existing native controls. All file,
/// focus, notification and device data in this fixture is synthetic.
pub fn appearance_regression() -> Result<(usize, usize), String> {
    let mut v = create(true)?;
    v.lighting_tab=LightingTab::Custom; // preserve the full existing editor matrix
    let result = (|| {
        pump_hidden(&mut v)?;
        let _ = capture_client(&v)?;
        // The cold overview has not yet instantiated the editor, colour
        // swatch or dropdown control classes. Compare like-for-like warmed
        // states and require a second identical pass to stabilize before
        // running the full matrix. Retain the original +12 bound below.
        fn warm_controls(v: &mut View) -> Result<(), String> {
            for page in 0..6 {
                v.page = page;
                v.draw();
                pump_hidden(v)?;
                if page == 1 {
                    for slot in 0..Effect::ALL.len() {
                        combo_input_hidden(v, 202, slot)?;
                        let _ = capture_client(v)?;
                    }
                } else {
                    let _ = capture_client(v)?;
                }
            }
            v.page = 0;
            v.draw();
            pump_hidden(v)?;
            let _ = capture_client(v)?;
            Ok(())
        }
        let cold = gui_resources();
        warm_controls(&mut v)?;
        let warm = gui_resources();
        warm_controls(&mut v)?;
        let before_resources = gui_resources();
        println!(
            "Hidden GUI warm-up (GDI,USER): {:?} -> {:?} -> {:?}",
            cold, warm, before_resources
        );
        require_theme(
            before_resources.0 <= warm.0 + 2 && before_resources.1 <= warm.1 + 2,
            "Repeated identical native-control warm-up did not stabilize.",
        )?;
        let defaults = v.a.appearance();
        let initial = v.a.draft.clone();
        let mut matrix = 0;
        for page in 0..6 {
            v.a.set_appearance(defaults);
            v.page = page;
            v.draw();
            pump_hidden(&mut v)?;
            let texts: &[(i32, &str)] = match page {
                1 => &[(203, "invalido")],
                2 => &[(303, "Nome próprio 🛰 Ä"), (312, "0"), (351, "USER-CODE-✦")],
                3 => &[(402, "12 inválido")],
                4 => &[(503, "Perfil do utilizador 🛰")],
                5 => &[(603, "jogo.exe 🛰"), (609, "errado"), (610, "13")],
                _ => &[],
            };
            for (id, text) in texts {
                text_input_hidden(&mut v, *id, text)?;
            }
            let combos: &[(i32, usize)] = match page {
                1 => &[(202, 0)],
                2 => &[(300, 2), (311, 1)],
                4 => &[(501, 0), (508, 1)],
                5 => &[(604, 1)],
                _ => &[],
            };
            for (id, i) in combos {
                combo_input_hidden(&mut v, *id, *i)?;
            }
            if page == 1 {
                click_hidden(&mut v, 201)?;
                v.fixture.colors.push_back(Some(Rgb::new(18, 123, 207)));
                click_hidden(&mut v, SWATCH_START)?;
            }
            if page == 3 {
                click_hidden(&mut v, 403)?;
            }
            if page == 4 {
                click_hidden(&mut v, 509)?;
            }
            if let Some((id, _)) = texts.first() {
                unsafe {
                    SendMessageW(v.h(*id), windows_sys::Win32::UI::Controls::EM_SETSEL, 0, 2);
                }
            }
            let caret = texts.first().map(|(id, _)| unsafe {
                SendMessageW(v.h(*id), windows_sys::Win32::UI::Controls::EM_GETSEL, 0, 0)
            });
            let hwnds = v.items.iter().map(|c| (c.id, c.h)).collect::<Vec<_>>();
            let dirty = v.dirty;
            let visual_palette = v.lighting_palette.clone();
            let draft = v.a.draft.clone();
            let profiles = v.a.profiles.clone();
            let rules = v.a.rules.clone();
            let history = v.a.history_summary();
            let active_eq = v.a.draft.active_eq_slot;
            let checkbox = if page == 1 {
                Some((201, v.checked(201)))
            } else if page == 3 {
                Some((403, v.checked(403)))
            } else {
                None
            };
            for ti in 0..AppearanceTheme::ALL.len() {
                for li in 0..UiLanguage::ALL.len() {
                    combo_input_hidden(&mut v, 700, ti)?;
                    combo_input_hidden(&mut v, 701, li)?;
                    let lang = UiLanguage::ALL[li];
                    let theme = AppearanceTheme::ALL[ti];
                    require_theme(
                        v.a.appearance().theme == theme && v.a.language() == lang,
                        "Theme/language selector did not apply.",
                    )?;
                    require_theme(
                        v.items.iter().map(|c| (c.id, c.h)).collect::<Vec<_>>() == hwnds,
                        "Appearance change reconstructed controls.",
                    )?;
                    require_theme(
                        v.a.draft == draft
                            && v.a.profiles == profiles
                            && v.a.rules == rules
                            && v.dirty == dirty
                            && v.a.draft.active_eq_slot == active_eq,
                        "Appearance change altered draft/library/rules or dirty state.",
                    )?;
                    if page == 1 {
                        require_theme(
                            v.lighting_palette == visual_palette && v.h(205).is_null(),
                            "A theme/language switch altered the staged visual palette.",
                        )?;
                    }
                    for (id, value) in texts {
                        require_theme(
                            v.t(*id) == *value,
                            &format!("User field {id} lost text on theme/language switch."),
                        )?;
                    }
                    for (id, index) in combos {
                        require_theme(
                            v.idx(*id)? == *index,
                            &format!("Combo {id} lost selection."),
                        )?;
                    }
                    if let Some((id, b)) = checkbox {
                        require_theme(
                            v.checked(id) == b,
                            "Checkbox changed during appearance switch.",
                        )?;
                    }
                    if let Some((id, _)) = texts.first() {
                        require_theme(
                            Some(unsafe {
                                SendMessageW(
                                    v.h(*id),
                                    windows_sys::Win32::UI::Controls::EM_GETSEL,
                                    0,
                                    0,
                                )
                            }) == caret,
                            "Text selection changed during appearance switch.",
                        )?;
                    }
                    require_theme(
                        v.t(10 + page as i32) == tr(lang, PAGES[page])
                            && v.t(2) == tr(lang, "SIMULAÇÃO OFFLINE"),
                        "Visible navigation or simulation label not localized.",
                    )?;
                    if page == 4 {
                        require_theme(
                            v.t(511).contains(&profiles[0].name)
                                && v.t(511).contains(&profiles[1].name),
                            "Comparison lost user profile names.",
                        )?;
                    }
                    if page == 5 && rules.is_empty() {
                        require_theme(
                            list_text(&v, 606, 0) == tr(lang, "Sem regras"),
                            "Empty rule sentinel not localized.",
                        )?;
                    }
                    let (ww, hh) = match (ti + li + page) % 3 {
                        0 => (960, 640),
                        1 => (1280, 800),
                        _ => (1440, 900),
                    };
                    unsafe {
                        SetWindowPos(
                            v.root,
                            null_mut(),
                            0,
                            0,
                            ww,
                            hh,
                            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
                        );
                    }
                    pump_hidden(&mut v)?;
                    let mut bounds = RECT::default();
                    unsafe {
                        GetClientRect(v.root, &mut bounds);
                    }
                    for c in &v.items {
                        let r = child_client_bounds(v.root, c.h)
                            .ok_or("Hidden control bounds unavailable.")?;
                        require_theme(
                            r.left >= 0
                                && r.top >= 0
                                && r.right <= bounds.right + 1
                                && r.bottom <= bounds.bottom + 1
                                && r.right > r.left
                                && r.bottom > r.top,
                            &format!(
                                "Control {} outside the client in page {page}, theme {ti}, language {li}: [{},{},{},{}]",
                                c.id, r.left, r.top, r.right, r.bottom
                            ),
                        )?;
                    }
                    let pic = capture_client(&v)?;
                    let expected = appearance::effective_palette(theme, false).background;
                    require_theme(
                        pic.pixel(pic.width - 2, pic.height - 2) == expected,
                        "Real hidden paint did not show the selected theme palette.",
                    )?;
                    // Exercise the real logo renderer inside the stable header
                    // at every theme/language/size, not a text placeholder.
                    let logo=child_client_bounds(v.root,v.h(1)).ok_or("Brand bounds missing.")?;
                    let style=unsafe{GetWindowLongPtrW(v.h(1),GWL_STYLE)} as u32;
                    require_theme(v.t(1)=="Scape Local"&&style&0x1f==BRAND_STATIC_STYLE,
                        "Brand lost its native accessible name or owner-drawn static.")?;
                    let side=(logo.bottom-logo.top).min(logo.right-logo.left);
                    let panel=appearance::effective_palette(theme,false).panel;
                    let mark_pixels=(logo.top..logo.bottom).flat_map(|y|
                        (logo.left..logo.left+side).map(move|x|(x,y)))
                        .filter(|&(x,y)|pic.pixel(x,y)!=panel).count();
                    require_theme(mark_pixels>8,"Vector brand mark missing in the actual header.")?;
                    require_theme(
                        list_text(&v, 700, ti) == appearance_theme_label(lang,theme)
                            && list_text(&v, 701, li) == endonym(lang),
                        "Selected combo text did not match theme/language.",
                    )?;
                    let field = appearance::effective_palette(theme, false).button;
                    for id in [700, 701] {
                        let r = child_client_bounds(v.root, v.h(id))
                            .ok_or("Header combo bounds missing.")?;
                        let mut ink = 0usize;
                        for y in (r.top + 5)..(r.bottom - 5) {
                            for x in (r.left + 8)..(r.right - 30) {
                                if pic.pixel(x, y) != field {
                                    ink += 1
                                }
                            }
                        }
                        require_theme(ink > 10, "Selected combo face has no visible text pixels.")?;
                    }
                    if theme == AppearanceTheme::PulseControl {
                        let heading =
                            child_client_bounds(v.root, v.h(5)).ok_or("Heading bounds missing.")?;
                        let profile = child_client_bounds(v.root, v.h(3))
                            .ok_or("Profile heading bounds missing.")?;
                        require_theme(
                            heading.right <= profile.left,
                            "Pulse title overlaps selected profile.",
                        )?;
                    }
                    require_theme(
                        !v.a.is_live()
                            && !v.tray
                            && v.keys.is_empty()
                            && unsafe { IsWindowVisible(v.root) } == 0,
                        "Physical/visible state leaked from appearance fixture.",
                    )?;
                    matrix += 1;
                }
            }
            combo_input_hidden(&mut v, 701, 0)?;
            require_theme(
                v.a.history_summary() == history,
                "Appearance change modified history.",
            )?;
        }
        // Verify animation state and genuine, unmodified model data.
        v.a.set_appearance(defaults);
        v.page = 1;
        v.draw();
        let mut p = v.a.draft.clone();
        p.lighting.enabled = true;
        p.lighting.set_effect(Effect::Shift);
        v.a.replace_draft(p)?;
        v.draw();
        if v.a.appearance().animations {
            click_hidden(&mut v, 702)?;
        }
        let frozen = SCENE.with(|s| s.borrow().leds);
        for _ in 0..5 {
            v.tick();
        }
        require_theme(
            !v.a.appearance().animations
                && SCENE.with(|s| s.borrow().leds) == frozen
                && STYLE.with(|s| {
                    s.borrow()
                        .as_ref()
                        .is_some_and(|s| s.reduced() && s.seconds == 0.)
                }),
            "Animation off did not freeze preview.",
        )?;
        click_hidden(&mut v, 702)?;
        v.start = Instant::now() - std::time::Duration::from_secs(2);
        v.preview();
        require_theme(
            v.a.appearance().animations && SCENE.with(|s| s.borrow().leds) != frozen,
            "Animated local RGB preview did not advance.",
        )?;
        v.set_accessibility(false, true);
        v.preview();
        require_theme(
            STYLE.with(|s| {
                s.borrow()
                    .as_ref()
                    .is_some_and(|s| s.reduced() && s.seconds == 0.)
            }),
            "System reduced motion not respected.",
        )?;
        v.set_accessibility(true, false);
        v.preview();
        require_theme(
            STYLE.with(|s| {
                s.borrow()
                    .as_ref()
                    .is_some_and(|s| s.reduced() && s.high_contrast && s.seconds == 0.)
            }),
            "High contrast not respected.",
        )?;
        let hc = capture_client(&v)?;
        require_theme(
            hc.pixel(hc.width - 2, hc.height - 2)
                == appearance::effective_palette(v.a.appearance().theme, true).background,
            "High contrast rendering did not use system palette.",
        )?;
        let logo=child_client_bounds(v.root,v.h(1)).ok_or("High-contrast brand bounds missing.")?;
        let logo_palette=appearance::effective_palette(v.a.appearance().theme,true);
        require_theme(v.t(1)=="Scape Local","High-contrast brand lost its accessible name.")?;
        if logo_palette.text!=logo_palette.panel{
            let side=(logo.bottom-logo.top).min(logo.right-logo.left);
            let visible=(logo.top..logo.bottom).flat_map(|y|(logo.left..logo.left+side).map(move|x|(x,y)))
                .any(|(x,y)|hc.pixel(x,y)==logo_palette.text);
            require_theme(visible,"Vector brand ignored high-contrast system text color.")?;
        }
        v.set_accessibility(false, false);
        v.page = 2;
        v.draw();
        let curve = SCENE.with(|s| s.borrow().curve.clone());
        v.tick();
        v.tick();
        require_theme(
            SCENE.with(|s| s.borrow().curve == curve),
            "Decorative motion altered real local EQ curve.",
        )?;
        // Resize down to the old compact footprint as an explicit synthetic
        // render; smaller than the new preferred minimum is not a real user DPI test.
        unsafe {
            SetWindowPos(
                v.root,
                null_mut(),
                0,
                0,
                760,
                530,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            );
        }
        pump_hidden(&mut v)?;
        let _ = capture_client(&v)?;
        v.a.set_appearance(defaults);
        v.a.replace_draft(initial)?;
        v.page = 0;
        v.draw();
        unsafe {
            SetWindowPos(
                v.root,
                null_mut(),
                0,
                0,
                1280,
                800,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            );
        }
        pump_hidden(&mut v)?;
        let _ = capture_client(&v)?;
        let after_resources = gui_resources();
        println!(
            "Hidden GUI resources (GDI,USER): {:?} -> {:?}",
            before_resources, after_resources
        );
        require_theme(
            after_resources.0 <= before_resources.0 + 12
                && after_resources.1 <= before_resources.1 + 12,
            &format!(
                "GUI resource growth exceeded tolerance: {before_resources:?}→{after_resources:?}"
            ),
        )?;
        require_theme(!v.a.is_live(), "Hardware boundary became active.")?;
        Ok((matrix, 9))
    })();
    v.close();
    result
}

/// Off-screen client proofs of the actual native app, using a local mock draft
/// with colorful RGB and a stock non-flat EQ. No capture of the user's screen.
pub fn theme_screenshots() -> Result<Vec<PathBuf>, String> {
    let mut v = create(true)?;
    let result = (|| {
        let mut profile = v.a.draft.clone();
        profile.name = "Demonstração local".into();
        profile.lighting.set_effect(Effect::Shift);
        profile.lighting.enabled = true;
        profile.lighting.brightness = 75;
        profile.lighting.speed = 55;
        profile.active_eq_slot = 2;
        v.a.replace_draft(profile)?;
        v.page = 0;
        v.draw();
        unsafe {
            SetWindowPos(
                v.root,
                null_mut(),
                0,
                0,
                1280,
                800,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            );
        }
        pump_hidden(&mut v)?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let parent = exe.parent().ok_or("No proof output directory.")?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let mut paths = Vec::new();
        for (i, key) in ["aurora-glass", "spectrum-studio", "pulse-control"]
            .iter()
            .enumerate()
        {
            combo_input_hidden(&mut v, 700, i)?;
            // Freeze screenshot phase only. The persisted preference is not edited.
            v.set_accessibility(false, true);
            pump_hidden(&mut v)?;
            let pic = capture_client(&v)?;
            let path = parent.join(format!("scape-0.2.0-proof-{key}-{stamp}.bmp"));
            pic.save_bmp(&path)?;
            paths.push(path);
        }
        Ok(paths)
    })();
    v.close();
    result
}

/// The README images are generated by the exact native controls in a hidden
/// simulated fixture. No configuration is loaded or persisted, no desktop
/// capture occurs, and no hardware session can be created. Example EQ values
/// are original display-only numbers, not a community share or factory trace.
pub fn readme_screenshots()->Result<Vec<PathBuf>,String>{
    let mut v=create(true)?;
    let result=(||->Result<Vec<PathBuf>,String>{
        v.a.set_language(UiLanguage::En);
        let mut profile=Profile::default();
        profile.name="Local demo".into();
        profile.lighting.set_effect(Effect::Shift);
        profile.lighting.colors=vec![
            Rgb::new(22,217,194),Rgb::new(39,174,255),Rgb::new(155,93,245),
            Rgb::new(255,94,156),Rgb::new(255,179,107),Rgb::new(115,226,167),
        ];
        profile.lighting.enabled=true;
        profile.lighting.brightness=75;
        profile.lighting.speed=55;
        profile.active_eq_slot=2;
        profile.eq_presets[1]=EqPreset{name:"Example EQ".into(),bands:vec![
            EqBand{filter:EqFilter::LowShelf,freq_hz:110,gain_db:2.5,q:0.75},
            EqBand{filter:EqFilter::Peak,freq_hz:300,gain_db:-1.5,q:1.1},
            EqBand{filter:EqFilter::Peak,freq_hz:1200,gain_db:1.8,q:1.3},
            EqBand{filter:EqFilter::Peak,freq_hz:3800,gain_db:-2.0,q:1.8},
            EqBand{filter:EqFilter::HighShelf,freq_hz:8500,gain_db:2.0,q:0.7},
        ]};
        // Save only into the freshly-created in-memory demo library. Never
        // call persist/load_default or load_live_candidate from this route.
        v.a.replace_draft(profile)?;
        v.a.save_profile("Local demo")?;
        v.eqslot=1;
        v.page=0;
        v.draw();
        unsafe{
            let mut outer=RECT::default();
            let mut client=RECT::default();
            if GetWindowRect(v.root,&mut outer)==0||GetClientRect(v.root,&mut client)==0{
                return Err("Hidden proof bounds unavailable.".into())
            }
            let w=1280+(outer.right-outer.left)-(client.right-client.left);
            let h=800+(outer.bottom-outer.top)-(client.bottom-client.top);
            if SetWindowPos(v.root,null_mut(),0,0,w,h,SWP_NOACTIVATE|SWP_NOMOVE|SWP_NOZORDER)==0{
                return Err("Could not size hidden README proof.".into())
            }
        }
        pump_hidden(&mut v)?;
        let exe=std::env::current_exe().map_err(|e|e.to_string())?;
        let parent=exe.parent().ok_or("No proof output directory.")?;
        let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
        let mut paths=Vec::new();
        let mut proof=|view:&mut View,key:&str|->Result<(),String>{
            view.set_accessibility(false,true);
            view.note_localized("Local demo · offline simulation. No device I/O.".into());
            pump_hidden(view)?;
            if view.a.is_live()||view.a.hardware_candidate()||!view.smoke{
                return Err("Synthetic README proof refused an unexpected hardware session.".into())
            }
            let pic=capture_client_impl(view,true)?;
            let path=parent.join(format!("scape-readme-proof-{key}-{stamp}.bmp"));
            pic.save_bmp(&path)?;
            paths.push(path);
            Ok(())
        };
        for (i,key) in ["dashboard-aurora","dashboard-orbit","dashboard-noir"].into_iter().enumerate(){
            combo_input_hidden(&mut v,700,i)?;
            proof(&mut v,key)?;
        }
        // Consistent theme for the additional functional-page examples.
        combo_input_hidden(&mut v,700,0)?;
        v.page=1;
        v.lighting_tab=LightingTab::Fractal;
        v.draw();
        proof(&mut v,"lighting-fractal")?;
        v.lighting_tab=LightingTab::Custom;
        v.draw();
        proof(&mut v,"lighting-custom")?;
        v.page=2;
        v.eqslot=1;
        v.draw();
        // Closed native catalog list; no share codes or community preset
        // parameters are exposed. The editable values are the Example EQ.
        proof(&mut v,"equalizer-demo")?;
        drop(proof);
        Ok(paths)
    })();
    v.close();
    result
}

/// Test the actual visual swatch controls and the application event route,
/// using a synthetic color-dialog response. The native modal is never opened
/// in this fixture; the owner window remains hidden and no device is accessed.
pub fn colour_regression() -> Result<(usize, usize), String> {
    let mut v = create(true)?;
    v.lighting_tab=LightingTab::Custom;
    let result = (|| {
        pump_hidden(&mut v)?;
        let initial = v.a.draft.clone();
        let initial_history = v.a.history_summary();
        let default_appearance = v.a.appearance();
        let mut matrix = 0;
        for ti in 0..AppearanceTheme::ALL.len() {
            for li in 0..UiLanguage::ALL.len() {
                v.page = 1;
                v.draw();
                pump_hidden(&mut v)?;
                combo_input_hidden(&mut v, 700, ti)?;
                combo_input_hidden(&mut v, 701, li)?;
                let lang = UiLanguage::ALL[li];
                for (ei, effect) in Effect::ALL.into_iter().enumerate() {
                    v.draw();
                    pump_hidden(&mut v)?;
                    let before = v.a.draft.clone();
                    let history = v.a.history_summary();
                    combo_input_hidden(&mut v, 202, ei)?;
                    let count = effect.color_count();
                    require_theme(
                        v.h(205).is_null() && v.lighting_palette.len() == count,
                        "Lighting shows hex control or invalid visual palette count.",
                    )?;
                    for j in 0..MAX_SWATCHES {
                        let h = v.h(SWATCH_START + j as i32);
                        let shown =
                            unsafe { GetWindowLongPtrW(h, GWL_STYLE) } & WS_VISIBLE as isize != 0;
                        let enabled = unsafe {
                            windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(h)
                        } != 0;
                        require_theme(
                            shown == (j < count) && enabled == (j < count),
                            "Visible/selectable swatches do not match selected effect.",
                        )?;
                        if j < count {
                            let expected = loc_fmt(lang, "Cor {0}", &[&(j + 1).to_string()]);
                            require_theme(
                                v.t(SWATCH_START + j as i32) == expected,
                                "Swatch accessible label is not localized.",
                            )?;
                        }
                    }
                    let slot = count - 1;
                    let id = SWATCH_START + slot as i32;
                    let original = v.lighting_palette.clone();
                    let dirty = v.dirty;
                    v.fixture.colors.push_back(None);
                    click_hidden(&mut v, id)?;
                    require_theme(
                        v.lighting_palette == original
                            && v.dirty == dirty
                            && v.a.draft == before
                            && v.a.history_summary() == history,
                        "Cancel changed visual palette, local draft, or history.",
                    )?;
                    require_theme(
                        v.notice == tr(lang, "Seleção de cor cancelada. Nenhuma alteração."),
                        "Cancel message was not localized.",
                    )?;
                    let mut rgb = Rgb::new(
                        (17 + ti * 47 + ei * 11) as u8,
                        (31 + li * 23) as u8,
                        (211 - ei * 17) as u8,
                    );
                    if rgb == original[slot] {
                        rgb.r = rgb.r.wrapping_add(1);
                    }
                    // Swatch uses a Windows COLORREF round trip, not hex.
                    require_theme(
                        rgb_from_colorref(colorref(rgb)) == rgb,
                        "COLORREF round trip changed the color.",
                    )?;
                    v.fixture.colors.push_back(Some(rgb));
                    click_hidden(&mut v, id)?;
                    let mut expected_colors = original.clone();
                    expected_colors[slot] = rgb;
                    require_theme(
                        v.lighting_palette == expected_colors
                            && v.dirty
                            && v.a.draft == before
                            && v.a.history_summary() == history,
                        "Picker edited a different slot or committed pending state.",
                    )?;
                    let secs = STYLE.with(|s| s.borrow().as_ref().map_or(0., |s| s.seconds as f32));
                    let expected_leds = v.preview_lighting().and_then(|l| l.preview(secs).ok());
                    require_theme(
                        expected_leds.is_some() && SCENE.with(|s| s.borrow().leds) == expected_leds,
                        "Chosen color was not immediately reflected in the local preview.",
                    )?;
                    require_theme(
                        v.notice == tr(lang, "Cor atualizada na pré-visualização local."),
                        "Color completion message not localized.",
                    )?;
                    let picture = capture_client(&v)?;
                    let rect =
                        child_client_bounds(v.root, v.h(id)).ok_or("Swatch geometry missing.")?;
                    let sample = picture.pixel((rect.left + rect.right) / 2, rect.top + 9);
                    require_theme(
                        sample == colorref(rgb),
                        &format!(
                            "Actual swatch pixel mismatch: {sample:06X} != {:06X}; theme {ti}, language {li}, effect {ei}",
                            colorref(rgb)
                        ),
                    )?;
                    v.fixture.colors.push_back(Some(rgb));
                    click_hidden(&mut v, id)?;
                    require_theme(
                        v.lighting_palette == expected_colors && v.dirty && v.a.draft == before,
                        "Selecting the same color altered the draft.",
                    )?;
                    click_hidden(&mut v, 207)?;
                    require_theme(
                        !v.dirty
                            && v.a.draft.lighting.effect == effect
                            && v.a.draft.lighting.colors == expected_colors,
                        "Confirmed local preview did not preserve the exact colors.",
                    )?;
                    click_hidden(&mut v, 80)?;
                    require_theme(
                        v.a.draft == before
                            && v.lighting_palette == before.lighting.colors
                            && v.a.history_summary() == history,
                        "Undo did not restore original local colors/history.",
                    )?;
                    require_theme(
                        v.fixture.colors.is_empty()
                            && !v.a.is_live()
                            && unsafe { IsWindowVisible(v.root) } == 0,
                        "A color fixture leaked physical or visible state.",
                    )?;
                    matrix += 1;
                }
            }
        }
        // Render the actual Fractal catalog in all three shells and six languages.
        // Each card is native owner-drawn; no screenshot or web resource is loaded.
        let mut grid_matrix=0;
        v.lighting_tab=LightingTab::Fractal;
        v.draw();pump_hidden(&mut v)?;
        for (ti,app_theme) in AppearanceTheme::ALL.into_iter().enumerate(){
            for (li,lang) in UiLanguage::ALL.into_iter().enumerate(){
                combo_input_hidden(&mut v,700,ti)?;
                combo_input_hidden(&mut v,701,li)?;
                require_theme(v.a.appearance().theme==app_theme&&v.a.language()==lang,"Fractal grid preferences failed.")?;
                require_theme(
                    v.t(RGB_TAB_FRACTAL).contains(tr(lang,"Temas Fractal"))&&
                    v.t(RGB_TAB_CUSTOM)==tr(lang,"Iluminação personalizada")&&
                    v.t(RGB_OFF)==tr(lang,"RGB desligado"),
                    "Fractal tabs or RGB Off are not localized.",
                )?;
                let pic=capture_client(&v)?;
                let mut geometry=Vec::new();
                for (i,theme) in FractalTheme::ALL.into_iter().enumerate(){
                    let id=FRACTAL_CARD_START+i as i32;
                    require_theme(v.t(id)==rgb_theme_label(lang,theme),"Official card label or order is incorrect.")?;
                    let r=child_client_bounds(v.root,v.h(id)).ok_or("Fractal card bounds missing.")?;
                    require_theme(r.left>=0&&r.top>=0&&r.right<=pic.width&&r.bottom<=pic.height&&r.right>r.left&&r.bottom>r.top,
                        "Fractal card is clipped.")?;
                    let y=r.top+(r.bottom-r.top)/3;
                    let samples=[1,2,3].map(|x|pic.pixel(r.left+(r.right-r.left)*x/4,y));
                    require_theme(samples[0]!=samples[1]||samples[1]!=samples[2],"Fractal card gradient did not paint.")?;
                    geometry.push(r);
                }
                for i in [0usize,5]{
                    for j in i+1..i+5{
                        require_theme(geometry[j].top==geometry[i].top&&geometry[j-1].right<=geometry[j].left,"Fractal grid row overlaps.")?;
                    }
                }
                require_theme(geometry[0].bottom<=geometry[5].top,"Fractal grid rows overlap.")?;
                let i=(ti*UiLanguage::ALL.len()+li)%FractalTheme::ALL.len();
                let theme=FractalTheme::ALL[i];
                let prior=v.a.draft.clone();
                click_hidden(&mut v,FRACTAL_CARD_START+i as i32)?;
                require_theme(
                    v.a.draft.lighting==theme.settings()&&
                    v.t(FRACTAL_CARD_START+i as i32)==loc_fmt(lang,"{0} (selecionado)",&[rgb_theme_label(lang,theme)])&&
                    LIGHTING_PAINT.with(|c|c.get().selected==Some(theme)),
                    "Fractal selection not reflected in actual native control.",
                )?;
                click_hidden(&mut v,80)?;
                require_theme(v.a.draft==prior&&!v.a.is_live()&&unsafe{IsWindowVisible(v.root)}==0,
                    "Fractal catalog test changed another profile or visible/physical state.")?;
                grid_matrix+=1;
            }
        }
        v.lighting_tab=LightingTab::Custom;
        // One deliberately unfinished number protects its exact text. Picking a
        // swatch must preserve the invalid input and use last accepted values
        // only for local preview until the user validates the form.
        v.a.set_appearance(default_appearance);
        v.draw();
        pump_hidden(&mut v)?;
        text_input_hidden(&mut v, 203, "inválido")?;
        let original = v.a.draft.clone();
        let color = Rgb::new(1, 87, 233);
        v.fixture.colors.push_back(Some(color));
        click_hidden(&mut v, SWATCH_START)?;
        require_theme(
            v.t(203) == "inválido"
                && v.lighting_palette[0] == color
                && v.a.draft == original
                && v.dirty,
            "Color picker discarded another unfinished field.",
        )?;
        click_hidden(&mut v, 207)?;
        require_theme(
            v.notice.starts_with("Não concluído")
                && v.a.draft == original
                && v.lighting_palette[0] == color,
            "Invalid form silently committed a color.",
        )?;
        click_hidden(&mut v, 80)?;
        require_theme(
            v.a.draft == original && v.lighting_palette == original.lighting.colors && !v.dirty,
            "Undo did not cancel pending color/form edits.",
        )?;
        // High contrast may change framing, never the RGB shown.
        v.fixture.colors.push_back(Some(color));
        click_hidden(&mut v, SWATCH_START)?;
        v.set_accessibility(true, false);
        let pic = capture_client(&v)?;
        let r = child_client_bounds(v.root, v.h(SWATCH_START)).ok_or("HC swatch missing.")?;
        require_theme(
            pic.pixel((r.left + r.right) / 2, r.top + 9) == colorref(color),
            "High contrast substituted the requested swatch color.",
        )?;
        v.set_accessibility(false, false);
        click_hidden(&mut v, 80)?;
        require_theme(
            v.a.draft == initial
                && v.a.history_summary() == initial_history
                && !v.a.is_live()
                && v.fixture.colors.is_empty(),
            "Fixture modified global draft/history or hardware.",
        )?;
        Ok((matrix, 2+grid_matrix))
    })();
    v.close();
    result
}

/// Off-screen proof of the improved lighting panel only, with six synthetic
/// colors. It uses the actual native swatch painter and does not read the desktop.
pub fn colour_preview_proof() -> Result<PathBuf, String> {
    let mut v = create(true)?;
    let result = (|| {
        let mut profile = v.a.draft.clone();
        profile.name = "Demonstração local".into();
        profile.lighting.set_effect(Effect::Shift);
        profile.lighting.colors = vec![
            Rgb::new(255, 60, 55),
            Rgb::new(255, 177, 41),
            Rgb::new(75, 230, 110),
            Rgb::new(38, 190, 255),
            Rgb::new(109, 76, 255),
            Rgb::new(235, 66, 182),
        ];
        profile.lighting.enabled = true;
        profile.lighting.brightness = 75;
        profile.lighting.speed = 55;
        v.a.replace_draft(profile)?;
        v.page = 1;
        v.lighting_tab=LightingTab::Custom;
        v.draw();
        v.set_accessibility(false, true);
        pump_hidden(&mut v)?;
        let capture = capture_client(&v)?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let parent = exe.parent().ok_or("No proof directory.")?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let path = parent.join(format!("scape-colour-ui-proof-{stamp}.bmp"));
        capture.save_bmp(&path)?;
        Ok(path)
    })();
    v.close();
    result
}

#[cfg(test)]
mod shell_motion_tests {
    #[test]
    fn displayed_eq_name_resolves_to_canonical_and_preserves_personal_input(){
        let preset=crate::eq::community_preset(8).unwrap();
        for lang in crate::app::UiLanguage::ALL{
            let display=super::DisplayedEqName::new(lang,1,&preset);
            assert_eq!(display.canonical_input(1,&preset,&display.shown),preset.name);
            assert_eq!(display.canonical_input(1,&preset,&format!("{} ",display.shown)),preset.name);
            assert_eq!(display.canonical_input(1,&preset,"Nome pessoal"),"Nome pessoal");
            let mut custom=preset.clone();custom.bands[0].gain_db=0.25;
            let custom_display=super::DisplayedEqName::new(lang,1,&custom);
            assert_eq!(custom_display.shown,custom.name);
        }
    }
    #[test]
    fn live_eq_selection_and_save_are_separate_and_factory_slot_never_editable(){
        use super::live_eq_actions;
        assert_eq!(live_eq_actions(1,true,Some(1),false),(false,false));
        assert_eq!(live_eq_actions(1,true,Some(2),false),(false,false));
        assert_eq!(live_eq_actions(2,true,None,false),(false,false));
        assert_eq!(live_eq_actions(2,false,Some(2),false),(false,false));
        assert_eq!(live_eq_actions(2,true,Some(2),true),(false,false));
        assert_eq!(live_eq_actions(2,true,Some(1),false),(true,false));
        assert_eq!(live_eq_actions(2,true,Some(2),false),(false,true));
        assert_eq!(live_eq_actions(3,true,Some(2),false),(true,false));
    }
    #[test]
    fn connection_lamp_requires_recent_headset_observation(){
        use super::{connection_lamp,ConnectionLamp::*};
        assert_eq!(connection_lamp(false,false,false,None,None),Simulation);
        assert_eq!(connection_lamp(true,false,false,Some(true),Some(0)),Unknown);
        assert_eq!(connection_lamp(true,false,true,None,Some(0)),Unknown);
        assert_eq!(connection_lamp(true,false,true,Some(false),Some(0)),Unknown);
        assert_eq!(connection_lamp(true,true,false,None,None),Checking);
        assert_eq!(connection_lamp(true,false,true,Some(true),Some(0)),Confirmed);
        assert_eq!(connection_lamp(true,false,true,Some(true),Some(31)),Stale);
        assert_eq!(connection_lamp(true,false,true,Some(true),None),Stale);
    }
    use super::*;
    use std::time::Duration;

    fn state(theme: AppearanceTheme) -> PaintState {
        let mut a = AppState::new();
        let mut prefs = a.appearance();
        prefs.theme = theme;
        prefs.animations = true;
        a.set_appearance(prefs);
        PaintState::new(&a, true)
    }
    fn bounds(r: RECT) -> (i32,i32,i32,i32) { (r.left,r.top,r.right,r.bottom) }
    fn root_regions(plan: &ShellMotionRepaint) -> Vec<(i32,i32,i32,i32)> {
        plan.root_regions.iter().flatten().map(|r| bounds(*r)).collect()
    }
    #[test]
    fn stationary_aurora_has_no_shell_repaint_and_leaving_clears_previous_region() {
        let mut s = state(AppearanceTheme::AuroraGlass);
        let now = Instant::now();
        let client = rect(0,0,1000,700);
        let first = s.plan_shell_motion(now,Some((400,300)),client);
        assert_eq!(root_regions(&first),vec![(203,103,598,498)]);
        for _ in 0..100 {
            let still = s.plan_shell_motion(now,Some((400,300)),client);
            assert!(root_regions(&still).is_empty());
            assert!(still.nav_from.is_none() && !still.apply);
        }
        let moved = s.plan_shell_motion(now,Some((900,650)),client);
        assert_eq!(root_regions(&moved),vec![(203,103,598,498),(703,453,1000,700)]);
        let left = s.plan_shell_motion(now,Some((1000,650)),client);
        assert_eq!(root_regions(&left),vec![(703,453,1000,700)]);
        assert!(root_regions(&s.plan_shell_motion(now,None,client)).is_empty());
    }
    #[test]
    fn other_themes_reduced_motion_and_failed_buffer_never_poll_spotlight() {
        let now = Instant::now();
        let client = rect(0,0,1000,700);
        for theme in [AppearanceTheme::SpectrumStudio,AppearanceTheme::PulseControl] {
            let mut s = state(theme);
            assert!(root_regions(&s.plan_shell_motion(now,Some((400,300)),client)).is_empty());
        }
        let mut s = state(AppearanceTheme::AuroraGlass);
        s.plan_shell_motion(now,Some((400,300)),client);
        s.animations = false;
        assert_eq!(root_regions(&s.plan_shell_motion(now,Some((410,310)),client)),
                   vec![(203,103,598,498)]);
        assert!(root_regions(&s.plan_shell_motion(now,Some((420,320)),client)).is_empty());
        s.animations = true;
        s.high_contrast = true;
        assert!(root_regions(&s.plan_shell_motion(now,Some((430,330)),client)).is_empty());
        s.high_contrast = false;
        s.shell_motion_available = false;
        assert!(root_regions(&s.plan_shell_motion(now,Some((440,340)),client)).is_empty());
    }
    #[test]
    fn navigation_apply_and_pop_repaint_only_own_regions_including_expiry() {
        let mut s = state(AppearanceTheme::PulseControl);
        let now = Instant::now();
        let client = rect(0,0,1000,700);
        s.geometry.page = 3;
        s.geometry.body = rect(20,130,980,690);
        s.nav_from = 1;
        s.nav_start = Some(now);
        s.apply_start = Some(now);
        s.pop_start = Some(now);
        let active = s.plan_shell_motion(now + Duration::from_millis(100),None,client);
        assert_eq!(active.nav_from,Some(1));
        assert_eq!(active.nav_to,Some(3));
        assert!(active.apply);
        assert_eq!(root_regions(&active),vec![(903,125,974,196)]);
        let expired = s.plan_shell_motion(now + Duration::from_secs(2),None,client);
        assert_eq!(expired.nav_from,Some(1));
        assert_eq!(expired.nav_to,Some(3));
        assert!(expired.apply);
        assert_eq!(root_regions(&expired),vec![(903,125,974,196)]);
        let idle = s.plan_shell_motion(now + Duration::from_secs(3),None,client);
        assert!(idle.nav_from.is_none() && idle.nav_to.is_none() && !idle.apply);
        assert!(root_regions(&idle).is_empty());
    }
}

#[cfg(test)]
mod page_transition_tests {
    use super::*;
    #[test]
    fn animated_plates_never_leave_the_fixed_control() {
        let r = rect(1,1,145,35);
        for nav in [false,true] {
            for primary in [false,true] {
                for i in 0..=100 {
                    let e = i as f64 / 100.0;
                    let p = animated_button_plate(r, nav, primary, Some(e), Some(e * 1.1));
                    assert!(p.left >= r.left && p.right <= r.right && p.left < p.right);
                    assert_eq!((p.top,p.bottom),(r.top,r.bottom));
                }
            }
        }
        let start = animated_button_plate(r,true,false,Some(0.0),None);
        let middle = animated_button_plate(r,true,false,Some(0.5),None);
        let settled = animated_button_plate(r,true,false,None,None);
        assert!(middle.left < start.left && middle.right > start.right);
        assert_eq!((start.left,start.right),(settled.left,settled.right));
        let end = animated_button_plate(r,true,false,Some(1.0),None);
        assert_eq!((end.left,end.right),(settled.left,settled.right));
    }
    #[test]
    fn page_swap_keeps_navigation_and_only_reveals_present_swatches() {
        for id in PERSISTENT_SHELL_IDS {
            assert!(persistent_shell_id(id));
        }
        for id in [5,80,81,82,90,95,100,201,300,401,501,601] {
            assert!(!persistent_shell_id(id));
            assert!(staged_item_visible(id,1));
        }
        for n in 0..=MAX_SWATCHES {
            for i in 0..MAX_SWATCHES {
                assert_eq!(staged_item_visible(SWATCH_START+i as i32,n),i<n);
            }
        }
    }
}

