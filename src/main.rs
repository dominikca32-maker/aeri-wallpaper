//! Aeri's cover colours and visualizer as the Windows desktop background, behind the icons.
//!
//! One thread draws and answers Windows, a second one waits for Aeri's messages. Nothing is
//! drawn while the music is paused, windows cover the desktop, or the screen is locked or off.
#![windows_subsystem = "windows"]

mod aeri;
mod art;
mod card;
mod desk;
mod gpu;
mod settings;
mod sound;

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{POWERBROADCAST_SETTING, RegisterPowerSettingNotification};
use windows::Win32::System::RemoteDesktop::{NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, PCWSTR, Result, w};

use art::Art;
use card::Card;
use desk::{Monitor, Place};
use gpu::{Frame, Gpu, Surface};
use settings::Settings;

const MAIN: PCWSTR = w!("AeriWallpaper");
const SCREEN: PCWSTR = w!("AeriWallpaperScreen");
const MSG_AERI: u32 = WM_APP + 1;
const MSG_TRAY: u32 = WM_APP + 2;
/// A menu entry's number, from `--switch`.
const MSG_SWITCH: u32 = WM_APP + 3;
static SWITCH: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// What the window procedures saw, for the loop to act on.
static EVENTS: AtomicU32 = AtomicU32::new(0);
const NEWS: u32 = 1;
const REBUILD: u32 = 2;
const CHECK: u32 = 4;
const MENU: u32 = 8;
const QUIT: u32 = 16;
const TRAY: u32 = 32;
/// Our own windows are being closed by us.
static CLOSING: AtomicBool = AtomicBool::new(false);
static LOCKED: AtomicBool = AtomicBool::new(false);
static SCREEN_OFF: AtomicBool = AtomicBool::new(false);
/// `--always`: draws behind windows too, for measuring.
static ALWAYS: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

const DISPLAY_STATE: GUID = GUID::from_u128(0x6fe69556_704a_47a0_8f24_c28d936fda47);

/// A song's colours take this long to come in, as in Aeri.
const CROSSFADE: f32 = 1.4;
/// Over the ordinary wallpaper, when Aeri starts or ends.
const APPEAR: f32 = 1.2;

pub fn beside(name: &str) -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name(name)
}

pub fn log(line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(beside("aeri-wallpaper.log")) {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let _ = writeln!(f, "{:02}.{:02}. {:02}:{:02}:{:02} {line}", t.wDay, t.wMonth, t.wHour, t.wMinute, t.wSecond);
    }
}

const DARK: [(f32, PCWSTR, PCWSTR); 3] = [(1.1, w!("As in Aeri"), w!("Wie in Aeri")), (0.8, w!("A little darker"), w!("Etwas dunkler")), (0.5, w!("Dark"), w!("Dunkel"))];

/// The menu is in German where Windows is, else in English.
fn t(en: PCWSTR, de: PCWSTR) -> PCWSTR {
    // SAFETY: only asks for a number; its lower ten bits are the language, 7 is German.
    if unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3FF == 7 { de } else { en }
}
/// The menu entry a word after `--switch` stands for.
fn entry(word: &str) -> Option<usize> {
    Some(match word.to_lowercase().as_str() {
        "background" => 1,
        "bars" => 2,
        "pulse" => 3,
        "cover" => 7,
        _ => return None,
    })
}

struct Screen {
    hwnd: HWND,
    monitor: Monitor,
    surface: Surface,
    covered: bool,
    /// Something changed that this screen doesn't show yet.
    stale: bool,
    shown: bool,
}

struct App {
    main: HWND,
    set: Settings,
    gpu: Option<Gpu>,
    place: Option<Place>,
    screens: Vec<Screen>,
    sound: sound::Sound,
    /// The song's cover as it came, to work the colours out again at another brightness.
    cover: Option<Vec<art::Px>>,
    now: Art,
    before: Art,
    title: String,
    artist: String,
    card: Card,
    card_before: Card,
    /// 0..1: how much of the card shows.
    card_alpha: f32,
    song: bool,
    playing: bool,
    /// 0..1: from the last song's colours to this one's.
    blend: f32,
    /// 0..1: how much of this shows over the ordinary wallpaper.
    alpha: f32,
    /// 0..1: how fast the picture moves; it slows to a stop on pause.
    motion: f32,
    bars: f32,
    time: f32,
    last: Instant,
    looked: Instant,
    built: Instant,
}

/// How big the cover is shown; for several screens, on the one where it's biggest.
fn side_of(monitors: &[Monitor]) -> f32 {
    let side = |m: &Monitor| ((m.rect.right - m.rect.left).min(m.rect.bottom - m.rect.top) as f32 * 0.3).round();
    monitors.iter().map(side).fold(1.0, f32::max)
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 }
}

fn toward(v: &mut f32, to: f32, step: f32) {
    *v = if *v < to { (*v + step).min(to) } else { (*v - step).max(to) };
}

impl App {
    fn new(main: HWND) -> Self {
        let set = Settings::load();
        let idle = art::idle(set.brightness);
        let now = Instant::now();
        Self { main, gpu: None, place: None, screens: Vec::new(), sound: sound::Sound::new(), cover: None, now: idle.clone(), before: idle, title: String::new(), artist: String::new(), card: Card::default(), card_before: Card::default(), card_alpha: set.cover as u8 as f32, song: false, playing: false, blend: 1.0, alpha: 0.0, motion: 0.0, bars: 0.0, time: 0.0, last: now, looked: now, built: now, set }
    }

    fn colours(&self) -> Art {
        self.cover.as_ref().map_or_else(|| art::idle(self.set.brightness), |c| art::process(c, self.set.brightness))
    }

    fn change_colours(&mut self) {
        let k = ease(self.blend);
        self.before = art::between(&self.before, &self.now, k);
        self.card_before = if k >= 1.0 { self.card.clone() } else { Card::between(&self.card_before, &self.card, k) };
        self.now = self.colours();
        self.blend = 0.0;
        self.upload();
    }

    fn upload(&self) {
        if let Some(gpu) = &self.gpu {
            gpu.upload(0, &self.now);
            gpu.upload(1, &self.before);
            if let Err(e) = gpu.cards(&self.card, &self.card_before) {
                log(&format!("cover: {e}"));
            }
        }
    }

    fn news(&mut self) {
        let mut now = aeri::NOW.lock().unwrap();
        let new = now.new.take();
        (self.song, self.playing) = (now.song, now.playing);
        drop(now);
        if let Some(new) = new {
            let (small, big) = new.cover.map_or((None, Vec::new()), |mut c| {
                let light = (art::cover_light(&c.small) * 256.0) as u32;
                c.big.chunks_exact_mut(4).flat_map(|p| &mut p[..3]).for_each(|v| *v = (*v as u32 * light / 256) as u8);
                (Some(c.small), c.big)
            });
            (self.cover, self.title, self.artist) = (small, new.title, new.artist);
            self.change_colours();
            self.card.cover = big;
            self.write_text(side_of(&desk::monitors()));
            self.upload();
            if self.alpha == 0.0 {
                self.blend = 1.0;
            }
        }
    }

    fn write_text(&mut self, side: f32) {
        (self.card.text, self.card.size) = card::text(&self.title, &self.artist, side);
    }

    fn wanted(&self) -> bool {
        self.song && self.set.show
    }

    fn close_screens(&mut self) {
        CLOSING.store(true, Relaxed);
        for s in self.screens.drain(..) {
            // SAFETY: windows of this thread; one Explorer already took down only fails.
            let _ = unsafe { DestroyWindow(s.hwnd) };
        }
        CLOSING.store(false, Relaxed);
        self.place = None;
        EVENTS.fetch_and(!REBUILD, Relaxed);
    }

    /// The screens to draw on.
    fn monitors(&self) -> Vec<Monitor> {
        desk::monitors().into_iter().filter(|m| m.main || !self.set.main_only).collect()
    }

    fn build(&mut self) -> Result<()> {
        self.close_screens();
        self.built = Instant::now();
        if self.gpu.is_none() {
            self.gpu = Some(Gpu::new()?);
            self.upload();
        }
        let gpu = self.gpu.as_ref().expect("just made");
        let place = desk::place().ok_or_else(|| windows::core::Error::new(E_FAIL, "no desktop found"))?;
        for monitor in self.monitors() {
            let (w, h) = (monitor.rect.right - monitor.rect.left, monitor.rect.bottom - monitor.rect.top);
            // SAFETY: a child of Explorer's window, of a class registered at the start.
            let hwnd = unsafe { CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOPARENTNOTIFY | WS_EX_NOACTIVATE, SCREEN, w!(""), WS_CHILD, 0, 0, w, h, Some(place.parent), None, None, None)? };
            place.put(hwnd, monitor.rect, false);
            match gpu.surface(hwnd, w as u32, h as u32) {
                Ok(surface) => self.screens.push(Screen { hwnd, monitor, surface, covered: false, stale: true, shown: false }),
                Err(e) => {
                    // SAFETY: just made.
                    let _ = unsafe { DestroyWindow(hwnd) };
                    return Err(e);
                }
            }
        }
        log(&format!("{} screen(s): {:?}", self.screens.len(), self.screens.iter().map(|s| (s.monitor.rect.right - s.monitor.rect.left, s.monitor.rect.bottom - s.monitor.rect.top, s.monitor.scale)).collect::<Vec<_>>()));
        // The text is drawn for the size it's shown at, which may have changed.
        let side = side_of(&self.screens.iter().map(|s| s.monitor).collect::<Vec<_>>());
        if card::text_size(side) != self.card.size {
            self.write_text(side);
            self.upload();
        }
        self.place = Some(place);
        self.look();
        Ok(())
    }

    /// Which screens' desktops can be seen, and whether ours is still in its place.
    fn look(&mut self) {
        self.looked = Instant::now();
        let monitors: Vec<Monitor> = self.screens.iter().map(|s| s.monitor).collect();
        for (s, c) in self.screens.iter_mut().zip(desk::covered(&monitors)) {
            s.covered = c && !ALWAYS.load(Relaxed);
        }
        let Some(place) = &self.place else { return };
        let ours: Vec<HWND> = self.screens.iter().map(|s| s.hwnd).collect();
        if !place.alive() {
            log("the desktop was rebuilt");
            EVENTS.fetch_or(REBUILD, Relaxed);
        } else if !place.in_order(&ours) {
            self.screens.iter().for_each(|s| place.put(s.hwnd, s.monitor.rect, s.shown));
        }
    }

    /// Whether there's anything left to draw or to wait for.
    fn active(&self) -> bool {
        self.moving() || (self.wanted() && (self.screens.is_empty() || self.screens.iter().any(|s| s.stale)))
    }

    fn moving(&self) -> bool {
        let to = if self.wanted() { 1.0 } else { 0.0 };
        self.alpha != to || (to > 0.0 && (self.playing || self.motion > 0.0 || self.bars > 0.0 || self.blend < 1.0 || self.card_alpha != self.set.cover as u8 as f32))
    }

    fn visible(&self) -> bool {
        !LOCKED.load(Relaxed) && !SCREEN_OFF.load(Relaxed) && self.screens.iter().any(|s| !s.covered)
    }

    fn frame(&self, m: &Monitor) -> Frame {
        let (w, h) = ((m.rect.right - m.rect.left) as f32, (m.rect.bottom - m.rect.top) as f32);
        let gap = 4.0 * m.scale;
        let blend = ease(self.blend);
        // In the middle of what's over the bars, whether they show or not.
        let side = side_of(std::slice::from_ref(m));
        let (tw, th) = card::text_size(side);
        let (top, bottom) = ((m.work.top - m.rect.top) as f32, (m.work.bottom - m.rect.top) as f32 - h * 0.22);
        let below = side * 1.07;
        let y = (top + (bottom - top - below - th as f32) / 2.0).round();
        let level = if self.set.pulse { self.sound.meter.level.min(0.5) * self.motion } else { 0.0 };
        Frame {
            blend,
            time: self.time,
            intensity: 1.0,
            zoom: 1.2 + level * 0.12,
            saturation: 1.5,
            dim_a: self.now.dim,
            dim_b: self.before.dim,
            alpha: self.alpha,
            resolution: [w, h],
            dither: 0.006,
            bars_alpha: self.bars,
            gap,
            bar_w: (w - gap * (sound::BARS + 1) as f32) / sound::BARS as f32,
            bar_bottom: (m.work.bottom - m.rect.top) as f32,
            bar_max: h * 0.22,
            accent: std::array::from_fn(|c| self.before.accent[c] + (self.now.accent[c] - self.before.accent[c]) * blend),
            radius: 3.0 * m.scale,
            bars: self.sound.meter.bars,
            cover: [((w - side) / 2.0).round(), y, side, side * 0.035],
            text: [((w - tw as f32) / 2.0).round(), (y + below).round(), tw as f32, th as f32],
            card_alpha: ease(self.card_alpha),
            _pad: [0.0; 3],
        }
    }

    /// One step: moves everything on and draws the screens that can be seen.
    fn step(&mut self) {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        if self.wanted() && self.screens.is_empty() {
            if self.built.elapsed() > Duration::from_secs(1) || self.gpu.is_none() {
                if let Err(e) = self.build() {
                    log(&format!("building: {e}"));
                    self.close_screens();
                }
            }
            return;
        }
        if self.looked.elapsed() > Duration::from_millis(400) {
            self.look();
        }
        let visible = self.visible();
        // What nobody sees needs no fading.
        let dt = if visible { dt.min(0.1) } else { 10.0 };
        let to = if self.wanted() { 1.0 } else { 0.0 };
        toward(&mut self.alpha, to, dt / APPEAR);
        toward(&mut self.blend, 1.0, dt / CROSSFADE);
        toward(&mut self.card_alpha, self.set.cover as u8 as f32, dt / 0.6);
        toward(&mut self.motion, if self.playing { 1.0 } else { 0.0 }, dt / 0.8);
        if visible {
            self.time += dt * self.set.speed * self.motion;
        }
        if visible && self.playing && self.wanted() && (self.set.bars || self.set.pulse) {
            self.sound.poll();
        } else if !self.playing || !visible {
            // Kept through the bars' own fade on pause.
            if self.bars == 0.0 || !visible {
                self.sound.stop();
            }
        }
        toward(&mut self.bars, if self.set.bars && self.playing && self.sound.meter.sounding() { 1.0 } else { 0.0 }, dt / 0.5);

        let mut lost = None;
        for i in 0..self.screens.len() {
            let s = &self.screens[i];
            if s.covered || !visible {
                let shown = s.shown;
                self.screens[i].stale = true;
                // Gone behind windows: hidden at once, or the old picture would be there later.
                if self.alpha == 0.0 && shown {
                    self.show(i, false);
                }
                continue;
            }
            let frame = self.frame(&s.monitor);
            if let Err(e) = self.gpu.as_ref().expect("screens need it").draw(&s.surface, &frame) {
                lost = Some(e);
                break;
            }
            self.screens[i].stale = false;
            if self.screens[i].shown != (self.alpha > 0.0) {
                self.show(i, self.alpha > 0.0);
            }
        }
        if let Some(e) = lost {
            // The driver was updated or restarted: everything anew.
            log(&format!("drawing: {e}"));
            self.close_screens();
            self.gpu = None;
            self.built = Instant::now();
        }
        if self.alpha == 0.0 && !self.wanted() {
            // Aeri is closed: the memory goes back too.
            self.close_screens();
            self.gpu = None;
            self.sound.stop();
        }
    }

    fn show(&mut self, i: usize, on: bool) {
        self.screens[i].shown = on;
        // SAFETY: a window of this thread.
        let _ = unsafe { ShowWindow(self.screens[i].hwnd, if on { SW_SHOWNA } else { SW_HIDE }) };
    }

    /// How long until the next step; `None`: until something happens.
    fn pause(&self) -> Option<Duration> {
        if !self.active() {
            None
        } else if self.screens.is_empty() || !self.visible() || !self.moving() {
            Some(Duration::from_millis(500))
        } else if self.bars > 0.0 || self.alpha < 1.0 || self.blend < 1.0 || self.card_alpha != self.set.cover as u8 as f32 {
            Some(Duration::from_micros(33_333))
        } else {
            // Only the slow drift.
            Some(Duration::from_millis(50))
        }
    }

    fn menu(&mut self) {
        let auto = settings::autostart();
        let tick = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
        // SAFETY: the menu is made, shown and destroyed here.
        let picked = unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let _ = AppendMenuW(menu, tick(self.set.show), 1, t(w!("Show background"), w!("Hintergrund zeigen")));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, tick(self.set.bars), 2, t(w!("Bars to the music"), w!("Balken zur Musik")));
            let _ = AppendMenuW(menu, tick(self.set.pulse), 3, t(w!("Pulse with the music"), w!("Mit der Musik pulsieren")));
            let _ = AppendMenuW(menu, tick(self.set.cover), 7, t(w!("Cover with title and artist"), w!("Cover mit Titel und Künstler")));
            let _ = AppendMenuW(menu, tick(self.set.main_only), 4, t(w!("Main screen only"), w!("Nur auf dem Hauptbildschirm")));
            if let Ok(dark) = CreatePopupMenu() {
                for (i, (v, en, de)) in DARK.iter().enumerate() {
                    let _ = AppendMenuW(dark, tick((self.set.brightness - v).abs() < 0.01), 10 + i, t(*en, *de));
                }
                let _ = AppendMenuW(menu, MF_POPUP, dark.0 as usize, t(w!("Brightness"), w!("Helligkeit")));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, tick(auto), 5, t(w!("Start with Windows"), w!("Mit Windows starten")));
            let _ = AppendMenuW(menu, MF_STRING, 6, t(w!("Exit"), w!("Beenden")));
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            let _ = SetForegroundWindow(self.main);
            let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, self.main, None);
            let _ = DestroyMenu(menu);
            picked.0
        };
        self.choose(picked);
    }

    /// What the menu entry `picked` does, picked there or from outside.
    fn choose(&mut self, picked: i32) {
        match picked {
            1 => self.set.show = !self.set.show,
            2 => self.set.bars = !self.set.bars,
            3 => self.set.pulse = !self.set.pulse,
            7 => self.set.cover = !self.set.cover,
            4 => {
                self.set.main_only = !self.set.main_only;
                EVENTS.fetch_or(REBUILD, Relaxed);
            }
            5 => settings::set_autostart(!settings::autostart()),
            6 => _ = EVENTS.fetch_or(QUIT, Relaxed),
            10..=12 => {
                self.set.brightness = DARK[picked as usize - 10].0;
                self.change_colours();
            }
            _ => return,
        }
        self.set.save();
    }
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let flag = |f: u32| _ = EVENTS.fetch_or(f, Relaxed);
    match msg {
        MSG_AERI => flag(NEWS),
        MSG_SWITCH => SWITCH.lock().unwrap().push(wp.0),
        MSG_TRAY if matches!(lp.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP) => flag(MENU),
        WM_CLOSE => flag(QUIT),
        WM_ENDSESSION if wp.0 != 0 => flag(QUIT),
        // Often sent with nothing changed: the loop compares before it builds anew.
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => flag(CHECK),
        WM_WTSSESSION_CHANGE => match wp.0 as u32 {
            WTS_SESSION_LOCK => LOCKED.store(true, Relaxed),
            WTS_SESSION_UNLOCK => LOCKED.store(false, Relaxed),
            _ => {}
        },
        WM_POWERBROADCAST if wp.0 as u32 == PBT_POWERSETTINGCHANGE && lp.0 != 0 => {
            // SAFETY: that's what this message carries.
            let s = unsafe { &*(lp.0 as *const POWERBROADCAST_SETTING) };
            if s.PowerSetting == DISPLAY_STATE {
                SCREEN_OFF.store(s.Data[0] == 0, Relaxed);
            }
            return LRESULT(1);
        }
        _ if msg == TASKBAR_CREATED.load(Relaxed) && msg != 0 => flag(REBUILD | TRAY),
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

unsafe extern "system" fn screen_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // Explorer took its windows down, ours with them.
        WM_DESTROY if CLOSING.load(Relaxed) => {}
        WM_DESTROY => {
            log("Explorer closed our window");
            _ = EVENTS.fetch_or(REBUILD, Relaxed);
        }
        WM_NCHITTEST => return LRESULT(HTTRANSPARENT as isize),
        // SAFETY: passed on as it came.
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    LRESULT(0)
}

/// Five bars, drawn rather than shipped as a file.
fn icon() -> HICON {
    const N: usize = 32;
    let heights = [12, 22, 30, 18, 25];
    let mut px = vec![0u8; N * N * 4];
    for (i, h) in heights.iter().enumerate() {
        for y in N - 1 - h..N - 1 {
            for x in 1 + i * 6..1 + i * 6 + 5 {
                let k = y as f32 / N as f32;
                px[(y * N + x) * 4..][..4].copy_from_slice(&[255, (90.0 + 110.0 * k) as u8, (225.0 - 120.0 * k) as u8, 255]);
            }
        }
    }
    // SAFETY: a mask of 1 and a picture of 32 bits a pixel, as passed.
    unsafe { CreateIcon(None, N as i32, N as i32, 1, 32, [0u8; N * N / 8].as_ptr(), px.as_ptr()) }.unwrap_or_default()
}

fn tray(hwnd: HWND, icon: HICON, action: NOTIFY_ICON_MESSAGE) {
    let mut data = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: MSG_TRAY, hIcon: icon, ..Default::default() };
    for (to, c) in data.szTip.iter_mut().zip("Aeri Wallpaper".encode_utf16()) {
        *to = c;
    }
    // SAFETY: a filled-in structure of the size it says.
    let _ = unsafe { Shell_NotifyIconW(action, &data) };
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // SAFETY: start-up calls on the main thread; every pointer passed lives for its call, the
    // classes and the window until the end.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Some(i) = args.iter().position(|a| a == "--picture") {
            return picture(args.get(i + 1).map_or("picture.bmp", String::as_str));
        }
        if let Some(i) = args.iter().position(|a| a == "--switch") {
            // 1: not running, 2: no such thing to switch.
            let Some(entry) = args.get(i + 1).and_then(|w| entry(w)) else { std::process::exit(2) };
            let Ok(h) = FindWindowW(MAIN, None) else { std::process::exit(1) };
            return PostMessageW(Some(h), MSG_SWITCH, WPARAM(entry), LPARAM(0));
        }
        if args.iter().any(|a| a == "--exit") {
            if let Ok(h) = FindWindowW(MAIN, None) {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            return Ok(());
        }
        ALWAYS.store(args.iter().any(|a| a == "--always"), Relaxed);
        let _only = CreateMutexW(None, true, w!("Local\\AeriWallpaper"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _ = std::fs::remove_file(beside("aeri-wallpaper.log"));
        let module = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(main_proc), hInstance: module, lpszClassName: MAIN, ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(screen_proc), hInstance: module, lpszClassName: SCREEN, ..Default::default() });
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Relaxed);
        // Never shown, but a real top-level window: only those are told of display changes.
        let main = CreateWindowExW(WS_EX_TOOLWINDOW, MAIN, w!("Aeri Wallpaper"), WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
        let _ = WTSRegisterSessionNotification(main, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(HANDLE(main.0), &DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let icon = icon();
        tray(main, icon, NIM_ADD);
        aeri::start(main, MSG_AERI);

        // The ordinary timers are only good to 16 ms, which would show as a stutter.
        let timer = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?;
        let mut app = App::new(main);
        let mut due = Instant::now();
        loop {
            let pause = app.pause();
            if let Some(pause) = pause {
                // From the last due time, so the pace holds; not catching up after a hold-up.
                due = (due + pause).max(Instant::now());
                let wait = -((due - Instant::now()).as_nanos() as i64 / 100).max(1);
                SetWaitableTimer(timer, &wait, 0, None, None, false)?;
            }
            let handles = [timer];
            let waiting = if pause.is_some() { &handles[..] } else { &[] };
            let woke = MsgWaitForMultipleObjectsEx(Some(waiting), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            let timed = pause.is_some() && woke == WAIT_OBJECT_0;
            let events = EVENTS.swap(0, Relaxed);
            if events & NEWS != 0 {
                app.news();
            }
            if events & TRAY != 0 {
                tray(main, icon, NIM_ADD);
            }
            for picked in std::mem::take(&mut *SWITCH.lock().unwrap()) {
                app.choose(picked as i32);
            }
            if events & MENU != 0 {
                app.menu();
            }
            if events & CHECK != 0 {
                // The taskbar moved, or another wallpaper was picked.
                let new = app.monitors();
                if !app.screens.is_empty() && !new.iter().eq(app.screens.iter().map(|s| &s.monitor)) {
                    log("the screens changed");
                    EVENTS.fetch_or(REBUILD, Relaxed);
                }
                app.look();
            }
            if (events | EVENTS.load(Relaxed)) & REBUILD != 0 {
                app.close_screens();
            }
            if (events | EVENTS.load(Relaxed)) & QUIT != 0 {
                app.close_screens();
                tray(main, icon, NIM_DELETE);
                return Ok(());
            }
            if timed {
                app.step();
            } else if pause.is_some() {
                // Woken early by a message: the step is still to come at its time.
                due -= pause.unwrap_or_default();
            }
        }
    }
}

/// `--picture file.bmp`: the background for what Aeri plays now, as a picture file; `--bars`
/// adds some without music.
fn picture(path: &str) -> Result<()> {
    aeri::start(HWND::default(), WM_NULL);
    let mut app = App::new(HWND::default());
    let until = Instant::now() + Duration::from_secs(8);
    while Instant::now() < until && aeri::NOW.lock().unwrap().new.is_none() {
        std::thread::sleep(Duration::from_millis(50));
    }
    app.news();
    (app.blend, app.alpha, app.motion, app.time) = (1.0, 1.0, 1.0, 20.0);
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        app.sound.poll();
        std::thread::sleep(Duration::from_millis(33));
    }
    if std::env::args().any(|a| a == "--bars") {
        // Made up, for pictures without music.
        app.sound.meter.bars = std::array::from_fn(|i| 0.25 + 0.6 * ((i * i * 7 + i * 5) % 23) as f32 / 23.0);
        app.sound.meter.level = 0.3;
    }
    app.bars = if std::env::args().any(|a| a == "--bars") || app.sound.meter.sounding() { 1.0 } else { 0.0 };
    log(&format!("picture: sound {}, level {:.2}, bars {:.2?}", app.sound.meter.sounding(), app.sound.meter.level, app.sound.meter.bars));
    let gpu = Gpu::new()?;
    app.gpu = Some(gpu);
    app.upload();
    let m = desk::monitors().into_iter().find(|m| m.main).expect("a main screen");
    let (w, h) = ((m.rect.right - m.rect.left) as u32, (m.rect.bottom - m.rect.top) as u32);
    let px = app.gpu.as_ref().expect("just made").picture(w, h, &app.frame(&m))?;
    let mut bmp = Vec::with_capacity(54 + px.len());
    bmp.extend_from_slice(b"BM");
    for v in [54 + px.len() as u32, 0, 54, 40, w, (-(h as i32)) as u32, 1 | 32 << 16, 0, px.len() as u32, 0, 0, 0, 0] {
        bmp.extend_from_slice(&v.to_le_bytes());
    }
    bmp.extend_from_slice(&px);
    std::fs::write(path, bmp)?;
    Ok(())
}
