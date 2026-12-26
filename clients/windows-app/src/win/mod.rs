//! The Windows shell: one thread owns every window. Window procedures only
//! queue what happened; the main loop handles it with the whole app in hand,
//! so nothing is ever entered twice.

pub mod echo;
pub mod hear;
mod host;
mod mic;
mod overlay;
mod player;
mod sys;
mod web;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use airborne_client_core::safety::EVENT_TAG;
use airborne_windows::win::probe;
use airborne_windows::winlist;
use serde_json::{Value, json};
use tiny_skia::Pixmap;
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    BLACK_BRUSH, GetMonitorInfoW, GetStockObject, HBRUSH, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::Win32::UI::Input::{GetCurrentInputMessageSource, IMO_INJECTED, INPUT_MESSAGE_SOURCE};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use self::overlay::Overlay;
use self::web::Web;
use crate::buddy::{Buddy, Pt, State};
use crate::data::{Shortcut, Store};
use crate::model::{Act, App};
use crate::paint::{self, Canvas, Fonts, Pill};
use crate::text;
use crate::voice::Gate;
use crate::worker::{Cmd, Out, Worker};

const CLASS: PCWSTR = w!("AirborneWindow");
const MAIN: PCWSTR = w!("AirborneMain");
/// Messages to the main window.
const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
const WM_OPEN: u32 = WM_APP + 3;

enum Ev {
    Page(isize, Value),
    Close(isize),
    Unfocused(isize),
    Focused(isize),
    Scaled(isize),
    Tray(u32),
    Hotkey(i32),
    Click(Pt),
    Tick,
    Open,
    Theme,
    TrayLost,
    Quit,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
}

fn queue(e: Ev) {
    QUEUE.with(|q| q.borrow_mut().push_back(e));
}

fn instance() -> HINSTANCE {
    // SAFETY: the running program's own module.
    unsafe { GetModuleHandleW(None) }
        .map(|m| HINSTANCE(m.0))
        .unwrap_or_default()
}

/// Physical pixels.
fn pointer() -> Pt {
    let mut p = POINT::default();
    // SAFETY: a valid out pointer.
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (f64::from(p.x), f64::from(p.y))
}

fn monitor_area(m: HMONITOR) -> RECT {
    let mut i = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: a valid out structure.
    unsafe {
        let _ = GetMonitorInfoW(m, &mut i);
    }
    i.rcWork
}

/// Where windows may go: the panel on the monitor with the clock (the first
/// one), others where they are.
fn work_area(h: HWND, first: bool) -> RECT {
    // SAFETY: plain queries.
    monitor_area(unsafe {
        if first {
            MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
        }
    })
}

fn scale_at(p: Pt) -> f64 {
    let (mut x, mut y) = (96, 96);
    // SAFETY: valid out pointers.
    unsafe {
        let m = MonitorFromPoint(
            POINT {
                x: p.0 as i32,
                y: p.1 as i32,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    f64::from(x.max(96)) / 96.0
}

unsafe extern "system" fn main_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TRAY => queue(Ev::Tray(lp.0 as u32 & 0xFFFF)),
        WM_HOTKEY => queue(Ev::Hotkey(wp.0 as i32)),
        WM_TIMER => queue(Ev::Tick),
        WM_OPEN => queue(Ev::Open),
        WM_WAKE => {}
        WM_SETTINGCHANGE => queue(Ev::Theme),
        WM_ENDSESSION | WM_CLOSE => queue(Ev::Quit),
        m if m == taskbar_created() => queue(Ev::TrayLost),
        // SAFETY: default handling of this window's own message.
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    LRESULT(0)
}

/// Explorer restarted: every tray icon has to be added again.
fn taskbar_created() -> u32 {
    static ID: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    // SAFETY: a plain registration.
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

unsafe extern "system" fn window_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let id = h.0 as isize;
    match msg {
        WM_CLOSE => {
            queue(Ev::Close(id));
            return LRESULT(0);
        }
        WM_ACTIVATE => queue(if wp.0 & 0xFFFF == 0 {
            Ev::Unfocused(id)
        } else {
            Ev::Focused(id)
        }),
        WM_DPICHANGED => {
            queue(Ev::Scaled(id));
            return LRESULT(0);
        }
        WM_MOUSEACTIVATE => {
            // The overlay never takes focus from the user's app.
            // SAFETY: plain query.
            if unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } & WS_EX_NOACTIVATE.0 as isize != 0 {
                return LRESULT(MA_NOACTIVATE as isize);
            }
        }
        WM_LBUTTONDOWN => {
            // Only a hand on the mouse presses these buttons, never injected input.
            let mut from = INPUT_MESSAGE_SOURCE::default();
            // SAFETY: a valid out structure; the tag is a plain value.
            let injected = unsafe {
                GetMessageExtraInfo().0 as i64 == EVENT_TAG
                    || (GetCurrentInputMessageSource(&mut from).is_ok() && from.originId == IMO_INJECTED)
            };
            if !injected {
                queue(Ev::Click(pointer()));
            }
        }
        _ => {}
    }
    // SAFETY: as above.
    unsafe { DefWindowProcW(h, msg, wp, lp) }
}

const TALK: i32 = 1;
const OPEN: i32 = 2;
const PAUSE: i32 = 3;
const STOP: i32 = 4;

/// What the brain said about the notes; None: it did not answer.
type Notes = Option<Value>;
/// A key check that finished: the provider and what to say.
type Checked = (&'static str, String);
/// What was said, or why it is not known.
type Words = Result<String, String>;

/// Two minutes of PCM16 at 24 kHz.
const LONGEST_RECORDING: usize = 120 * 48_000;

struct Shell {
    main: HWND,
    app: App,
    to_worker: Sender<Cmd>,
    from_worker: Receiver<Out>,
    stops: Arc<AtomicU64>,
    checks: (Sender<Checked>, Receiver<Checked>),
    notes: (Sender<Notes>, Receiver<Notes>),
    words: (Sender<Words>, Receiver<Words>),
    /// The recording for the recognizer on this PC.
    said: Arc<Mutex<Vec<u8>>>,
    front: Arc<AtomicIsize>,
    env: Option<web::Env>,
    webs: Vec<Web>,
    keshav: Overlay,
    ink: Overlay,
    ink_drawn: usize,
    fonts: Option<Fonts>,
    icon: HICON,
    voice: sys::Voice,
    player: player::Player,
    mic: Option<mic::Mic>,
    /// The level bar in Settings, until then.
    trying: Option<Instant>,
    talk_held: bool,
    recording: bool,
    scale: f64,
    pill: Option<Pill>,
    dir: PathBuf,
    started: Instant,
    panel_hidden: Instant,
    looked: Instant,
    pushed: Instant,
    drawn: (i32, i32, bool, State, String),
    every: u32,
    dirty: bool,
    quit: bool,
}

fn data_dir() -> PathBuf {
    std::env::var_os("AIRBORNE_APP_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Airborne"))
}

pub fn main() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(e) => {
            // SAFETY: a plain message box; there may be no window yet.
            unsafe {
                MessageBoxW(None, &HSTRING::from(e), w!("Airborne"), MB_OK | MB_ICONERROR);
            }
            1
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let err = |what: &'static str| move |e: windows::core::Error| format!("{what}: {e}");
    if let Some(i) = args.iter().position(|a| a == "--write-icon") {
        let path = args.get(i + 1).ok_or("--write-icon PATH")?;
        return std::fs::write(path, paint::ico()).map_err(|e| e.to_string());
    }
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // SAFETY: one-time process and thread setup, then plain window creation
    // on this thread; the mutex is held until the process ends.
    let (main, icon) = unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // The handle is never closed: Windows frees it when the process ends.
        CreateMutexW(None, true, w!("Local\\AirborneApp")).map_err(err("start"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(MAIN, None) {
                let _ = PostMessageW(Some(h), WM_OPEN, WPARAM(0), LPARAM(0));
            }
            return Ok(());
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(err("COM"))?;
        let icon = paint::mark(64).and_then(|p| sys::icon(&p)).unwrap_or_default();
        for (name, proc) in [
            (
                CLASS,
                window_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            ),
            (MAIN, main_proc),
        ] {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: instance(),
                hIcon: icon,
                // Black is see-through where the frame reaches into the window.
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: name,
                ..Default::default()
            };
            if RegisterClassExW(&class) == 0 {
                return Err(format!("window class: {}", windows::core::Error::from_thread()));
            }
        }
        // A real (never shown) top-level window: TaskbarCreated and theme
        // changes do not reach message-only ones.
        let main = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            MAIN,
            w!("Airborne"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance()),
            None,
        )
        .map_err(err("window"))?;
        (main, icon)
    };

    let started = Instant::now();
    let scale = scale_at(pointer());
    let at = pointer();
    let buddy = Buddy::new((at.0 / scale, at.1 / scale), 0.0);
    let mut app = App::load(Store { dir: Some(dir.clone()) }, buddy);
    app.dark = sys::dark();
    app.keys = stored_keys();
    app.mcp = host::mcp_entry();
    app.system = sys::windows_version();
    let front = Arc::new(AtomicIsize::new(0));
    let stops = Arc::new(AtomicU64::new(0));
    let (to_worker, cmds) = channel();
    let (out, from_worker) = channel();
    let (f, s, settings, wake) = (front.clone(), stops.clone(), app.settings.clone(), main.0 as isize);
    let worker = std::thread::Builder::new()
        .name("airborne-worker".into())
        .spawn(move || {
            let tell = move |o| {
                let _ = out.send(o);
                // SAFETY: a posted message; a window that is gone only fails it.
                unsafe {
                    let _ = PostMessageW(Some(probe::hwnd(wake)), WM_WAKE, WPARAM(0), LPARAM(0));
                }
            };
            Worker::new(host::WinHost::new(f), settings, s, Box::new(tell)).run(cmds);
        })
        .map_err(|e| e.to_string())?;

    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let font = |a: &str, b: &str| Fonts::load(&format!("{windir}\\Fonts\\{a}"), &format!("{windir}\\Fonts\\{b}"));
    let mut shell = Shell {
        main,
        to_worker,
        from_worker,
        stops,
        checks: channel(),
        notes: channel(),
        words: channel(),
        said: Arc::default(),
        front,
        env: None,
        webs: Vec::new(),
        keshav: Overlay::new().map_err(err("overlay"))?,
        ink: Overlay::new().map_err(err("overlay"))?,
        ink_drawn: 0,
        fonts: font("segoeui.ttf", "seguisb.ttf")
            .or_else(|_| font("arial.ttf", "arialbd.ttf"))
            .ok(),
        icon,
        voice: sys::Voice::new(),
        player: player::Player::new(),
        mic: None,
        trying: None,
        talk_held: false,
        recording: false,
        scale,
        pill: None,
        dir,
        started,
        panel_hidden: started,
        looked: started,
        pushed: started,
        drawn: (i32::MIN, 0, false, State::Idle, String::new()),
        every: 0,
        dirty: true,
        quit: false,
        app,
    };
    shell.devices();
    shell.hide_from_capture();
    shell.follow_front();
    shell.tray(NIM_ADD);
    shell.hotkeys();
    if !shell.app.settings.onboarded {
        shell.open("setup", &json!({}))?;
    } else {
        shell.send(Cmd::Connect);
        if !args.iter().any(|a| a == "--tray") {
            shell.open("panel", &json!({}))?;
        }
    }
    shell.pace();
    shell.run_loop();

    shell.tray(NIM_DELETE);
    shell.mic = None;
    shell.stops.fetch_add(1, Ordering::SeqCst);
    shell.send(Cmd::Stop);
    shell.send(Cmd::Quit);
    drop(shell);
    let _ = worker.join(); // stops the brain
    Ok(())
}

fn stored_keys() -> Vec<&'static str> {
    text::PROVIDERS
        .iter()
        .filter(|p| p.key.is_some_and(|k| sys::read_key(k).is_some()))
        .map(|p| p.name)
        .collect()
}

impl Shell {
    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64() + 1.0
    }

    fn send(&self, c: Cmd) {
        let _ = self.to_worker.send(c);
    }

    fn run_loop(&mut self) {
        let mut msg = MSG::default();
        // SAFETY: the standard message loop of this thread.
        while !self.quit && unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            while let Some(e) = QUEUE.with(|q| q.borrow_mut().pop_front()) {
                self.on(e);
            }
            while let Ok(o) = self.from_worker.try_recv() {
                let o = self.to_points(o);
                let acts = self.app.worker(o, self.now());
                self.do_all(acts);
                self.dirty = true;
            }
            while let Ok((name, why)) = self.checks.1.try_recv() {
                self.app.keys = stored_keys();
                self.app.key_note = why;
                if self.app.settings.onboarded && self.app.settings.provider().name == name {
                    self.send(Cmd::Connect);
                }
                self.dirty = true;
            }
            while let Ok(v) = self.notes.1.try_recv() {
                self.app.got_notes(v);
                self.dirty = true;
            }
            while let Ok(words) = self.words.1.try_recv() {
                let acts = self.app.heard(words, self.now());
                self.do_all(acts);
                self.dirty = true;
            }
            self.push(false);
        }
    }

    /// The worker speaks physical pixels, the companion points.
    fn to_points(&self, o: Out) -> Out {
        use crate::buddy::Shape;
        let s = self.scale;
        let p = |p: Pt| (p.0 / s, p.1 / s);
        match o {
            Out::Preview(a) => Out::Preview(p(a)),
            Out::Acted(a) => Out::Acted(p(a)),
            Out::Point(a, t) => Out::Point(p(a), t),
            Out::Draw(shape, ttl) => Out::Draw(
                match shape {
                    Shape::Circle(r) => Shape::Circle(r.map(|v| v / s)),
                    Shape::Rect(r) => Shape::Rect(r.map(|v| v / s)),
                    Shape::Arrow(a, b) => Shape::Arrow(p(a), p(b)),
                    Shape::Line(a, b) => Shape::Line(p(a), p(b)),
                    Shape::Text(a, t) => Shape::Text(p(a), t),
                },
                ttl,
            ),
            o => o,
        }
    }

    fn on(&mut self, e: Ev) {
        match e {
            Ev::Tick => return self.tick(),
            Ev::Page(id, m) => self.page(id, &m),
            Ev::Close(id) => {
                if let Some(w) = self.web(id).map(|w| w.name) {
                    self.close(w);
                }
            }
            Ev::Unfocused(id) => {
                // Like the Mac's popover: a click elsewhere puts it away.
                if self.web(id).is_some_and(|w| w.name == "panel") {
                    self.close("panel");
                }
            }
            Ev::Focused(id) => {
                if let Some(w) = self.web(id) {
                    w.focus();
                }
                self.devices();
            }
            Ev::Scaled(id) => {
                if let Some(w) = self.web(id) {
                    w.place();
                }
            }
            Ev::Tray(m) => match m {
                WM_LBUTTONUP => self.toggle_panel(),
                WM_RBUTTONUP => self.menu(),
                _ => return,
            },
            Ev::Hotkey(id) => self.hotkey(id),
            Ev::Click(p) => self.click(p),
            Ev::Open => {
                let w = if self.app.settings.onboarded { "panel" } else { "setup" };
                self.do_all(vec![Act::Open(w)]);
            }
            Ev::Theme => {
                self.look();
            }
            Ev::TrayLost => self.tray(NIM_ADD),
            Ev::Quit => self.quit = true,
        }
        self.dirty = true;
    }

    fn web(&mut self, id: isize) -> Option<&mut Web> {
        self.webs.iter_mut().find(|w| w.hwnd.0 as isize == id)
    }

    fn page(&mut self, id: isize, m: &Value) {
        match m["do"].as_str().unwrap_or("") {
            "hello" => {
                if let Some(w) = self.web(id) {
                    w.ready = true;
                }
                self.push(true);
                if let Some(w) = self.web(id) {
                    w.shown();
                }
                return;
            }
            "fit" => {
                let h = m["height"].as_f64().unwrap_or(0.0) as i32;
                if let Some(w) = self.web(id) {
                    w.fit(h);
                }
                self.above();
                return;
            }
            "hide" => return self.close("panel"),
            "recording" => {
                // While a shortcut is recorded, the keys go to the page.
                self.recording = m["on"] == true;
                return self.hotkeys();
            }
            _ => {}
        }
        let acts = self.app.ui(m, self.now());
        // "Settings, on this page".
        if let (Some(pane), Some(Act::Open("settings"))) = (m["pane"].as_str(), acts.first()) {
            let _ = self.open("settings", &json!({ "pane": pane }));
            self.ask_notes(vec!["list".into()]);
            return;
        }
        if m["name"] == "language" {
            self.app.hears = hear::ready(&self.app.settings.language);
        }
        let look = m["name"] == "glass";
        let private = matches!(m["name"].as_str(), Some("let_model_see" | "show_buddy"));
        self.do_all(acts);
        if private {
            self.hide_from_capture();
        }
        if look {
            self.look();
        }
    }

    /// He and what he says stay above our own windows.
    fn above(&self) {
        self.ink.raise();
        self.keshav.raise();
    }

    /// Light or dark, glass or solid, as Windows and the settings say now.
    fn look(&mut self) {
        self.app.dark = sys::dark();
        let want = self.app.settings.glass && sys::transparency();
        for w in &mut self.webs {
            w.glass = w.theme(self.app.dark, want);
        }
        self.app.glass = want && self.webs.first().is_none_or(|w| w.glass);
    }

    fn do_all(&mut self, acts: Vec<Act>) {
        for a in acts {
            match a {
                Act::Worker(c) => {
                    if matches!(c, Cmd::Stop) {
                        self.stops.fetch_add(1, Ordering::SeqCst);
                    }
                    if matches!(
                        c,
                        Cmd::Run { .. } | Cmd::TalkStart { .. } | Cmd::Live(true, _) | Cmd::Insert(_)
                    ) && self.app.settings.mode == "drive"
                    {
                        self.give_back_focus();
                    }
                    self.send(c);
                }
                Act::Open(w) => {
                    if let Err(e) = self.open(w, &json!({})) {
                        // SAFETY: a plain message box.
                        unsafe {
                            MessageBoxW(None, &HSTRING::from(e), w!("Airborne"), MB_OK | MB_ICONERROR);
                        }
                    }
                }
                Act::Close(w) => {
                    self.close(w);
                    if w == "setup" && self.app.settings.onboarded {
                        self.send(Cmd::Connect); // ready before the first request
                    }
                }
                Act::Url(u) => sys::open_url(u),
                Act::Copy(t) => sys::copy(self.main, &t),
                Act::Speak(t) => self.voice.say(&t, self.app.settings.speak_rate),
                Act::Hush => self.voice.hush(),
                Act::Play(pcm) => self.player.say(pcm),
                Act::Mute => self.player.mute(),
                Act::Notes(args) => self.ask_notes(args),
                Act::SaveKey(name, value) => self.save_key(name, value),
                Act::DeleteKey(name) => {
                    if let Some(k) = text::provider(name).key {
                        sys::delete_key(k);
                    }
                    self.app.keys = stored_keys();
                    self.app.key_note = "Key removed.".into();
                    if self.app.settings.onboarded {
                        self.send(Cmd::Connect);
                    }
                }
                Act::Shortcuts => self.hotkeys(),
                Act::StartAtLogin(on) => sys::start_at_login(on),
                Act::Hear(true) => {
                    self.trying = None;
                    let said = Arc::<Mutex<Vec<u8>>>::default();
                    self.said = said.clone();
                    self.mic = Some(mic::Mic::start(&self.app.settings.microphone, move |pcm| {
                        let mut s = said.lock().unwrap_or_else(|e| e.into_inner());
                        if s.len() < LONGEST_RECORDING {
                            s.extend(pcm);
                        }
                    }));
                }
                Act::Hear(false) => {
                    self.mic = None; // the last piece is in
                    self.app.buddy.set_mic(0.0);
                    self.work_out();
                }
                Act::Talk(true) => {
                    self.trying = None;
                    let to = self.to_worker.clone();
                    let speaking = self.player.speaking.clone();
                    let cancel = self.app.live && self.app.settings.talk_over;
                    let mut gate = Gate::default();
                    self.mic = Some(mic::Mic::open(
                        &self.app.settings.microphone,
                        cancel,
                        move |pcm, cancelled| {
                            // Its own voice from the speakers never goes back to it.
                            let pcm = gate.pass(pcm, speaking.load(Ordering::SeqCst), cancelled);
                            let _ = to.send(Cmd::Audio(pcm));
                        },
                    ));
                }
                Act::Talk(false) => {
                    self.mic = None;
                    self.app.buddy.set_mic(0.0);
                }
                Act::TryMic => {
                    if self.mic.is_none() {
                        self.mic = Some(mic::Mic::start(&self.app.settings.microphone, |_| {}));
                        self.trying = Some(Instant::now() + Duration::from_secs(4));
                    }
                }
                Act::Quit => self.quit = true,
            }
        }
        self.pace();
    }

    /// What was just recorded, as text, on a thread of its own.
    fn work_out(&mut self) {
        let said = std::mem::take(&mut *self.said.lock().unwrap_or_else(|e| e.into_inner()));
        let language = self.app.settings.language.clone();
        let (tell, main) = (self.words.0.clone(), self.main.0 as isize);
        std::thread::spawn(move || {
            let _ = tell.send(hear::words(&said, &language));
            // SAFETY: a posted message.
            unsafe {
                let _ = PostMessageW(Some(probe::hwnd(main)), WM_WAKE, WPARAM(0), LPARAM(0));
            }
        });
    }

    /// On its own thread: the brain's Python takes a moment to start.
    fn ask_notes(&self, args: Vec<String>) {
        let (tell, main) = (self.notes.0.clone(), self.main.0 as isize);
        std::thread::spawn(move || {
            let _ = tell.send(host::notes(&args));
            // SAFETY: a posted message.
            unsafe {
                let _ = PostMessageW(Some(probe::hwnd(main)), WM_WAKE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn save_key(&mut self, name: &'static str, value: String) {
        let (tell, main) = (self.checks.0.clone(), self.main.0 as isize);
        std::thread::spawn(move || {
            // SAFETY: COM for this thread; released with it.
            unsafe {
                let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let p = text::provider(name);
            let checked = sys::key_works(p, &value);
            let note = match (&checked, p.key) {
                (Ok(false), _) => format!("{name} refused that key. Copy it again and paste the whole key."),
                (_, Some(account)) => match (sys::save_key(account, &value), checked) {
                    (Err(e), _) => format!("Could not save the key. {e}"),
                    (_, Err(e)) => format!("Key saved, not verified: {e}."),
                    _ => "Key checked and saved.".into(),
                },
                _ => String::new(),
            };
            let _ = tell.send((name, note));
            // SAFETY: a posted message.
            unsafe {
                let _ = PostMessageW(Some(probe::hwnd(main)), WM_WAKE, WPARAM(0), LPARAM(0));
            }
        });
    }

    fn open(&mut self, name: &'static str, extra: &Value) -> Result<(), String> {
        self.devices();
        if name != "panel" {
            self.close("panel");
        }
        if !self.webs.iter().any(|w| w.name == name) {
            if self.env.is_none() {
                self.env = Some(web::environment(&self.dir.join("WebView2"))?);
            }
            let env = self.env.as_ref().ok_or("WebView2")?;
            let hidden = !self.app.settings.let_model_see;
            let glass = self.app.settings.glass && sys::transparency();
            let made = Web::new(env, name, self.app.dark, glass, hidden, self.icon.0 as isize)?;
            self.app.glass = made.glass;
            self.webs.push(made);
        }
        self.dirty = true;
        let state = self.app.view(self.now()).to_string();
        if let Some(w) = self.webs.iter_mut().find(|w| w.name == name) {
            w.state(&state);
            w.show(extra);
        }
        self.above();
        Ok(())
    }

    fn close(&mut self, name: &str) {
        self.recording = false;
        let Some(i) = self.webs.iter().position(|w| w.name == name) else {
            return;
        };
        if name == "panel" {
            // Kept, asleep: it opens at once next time.
            if self.webs[i].visible() {
                self.webs[i].hide();
                self.panel_hidden = Instant::now();
            }
        } else {
            self.webs.remove(i);
            self.hotkeys();
        }
    }

    fn toggle_panel(&mut self) {
        let name = if self.app.settings.onboarded { "panel" } else { "setup" };
        // The click on the tray icon already put an open panel away.
        if name == "panel" && self.panel_hidden.elapsed() < Duration::from_millis(350) {
            return;
        }
        self.do_all(vec![Act::Open(name)]);
    }

    /// Drive types into the window in front: that must be the user's app.
    fn give_back_focus(&mut self) {
        self.close("panel");
        let h = probe::hwnd(self.front.load(Ordering::SeqCst));
        // SAFETY: a stale handle only fails.
        unsafe {
            let _ = SetForegroundWindow(h);
        }
    }

    fn menu(&mut self) {
        let mode = self.app.settings.mode.clone();
        let items: [(usize, &str, bool); 9] = [
            (1, "Open Airborne", false),
            (2, if self.app.paused { "Resume" } else { "Pause" }, false),
            (3, "Stop", false),
            (0, "", false),
            (10, "Dry-run", mode == "dry-run"),
            (11, "Background", mode == "background"),
            (12, "Guide", mode == "guide"),
            (0, "", false),
            (4, "Settings", false),
        ];
        // SAFETY: a menu of our own, destroyed after use.
        let picked = unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            for (id, label, on) in
                items
                    .into_iter()
                    .chain([(5, "History", false), (0, "", false), (6, "Quit Airborne", false)])
            {
                let flags = match (id, on) {
                    (0, _) => MF_SEPARATOR,
                    (_, true) => MF_STRING | MF_CHECKED,
                    _ => MF_STRING,
                };
                let _ = AppendMenuW(m, flags, id, &HSTRING::from(label));
            }
            let p = pointer();
            let _ = SetForegroundWindow(self.main); // so a click elsewhere closes it
            let r = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
                p.0 as i32,
                p.1 as i32,
                None,
                self.main,
                None,
            );
            let _ = DestroyMenu(m);
            r.0
        };
        let mode = |m: &str| json!({ "do": "set", "name": "mode", "value": m });
        let acts = match picked {
            1 => vec![Act::Open(if self.app.settings.onboarded { "panel" } else { "setup" })],
            2 => self.app.pause(self.now()),
            3 => self.app.stop(),
            4 => vec![Act::Open("settings")],
            5 => vec![Act::Open("history")],
            6 => vec![Act::Quit],
            10 => self.app.ui(&mode("dry-run"), self.now()),
            11 => self.app.ui(&mode("background"), self.now()),
            12 => self.app.ui(&mode("guide"), self.now()),
            _ => return,
        };
        self.do_all(acts);
    }

    fn tray(&self, what: windows::Win32::UI::Shell::NOTIFY_ICON_MESSAGE) {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.main,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        // What the tray icon says is always true: is anything shared now?
        let tip = match (self.app.paused, self.app.active) {
            (true, _) => "Airborne: paused, sharing nothing".to_string(),
            (_, true) => format!("Airborne: {}", text::sending(&self.app.settings, true)),
            _ => "Airborne: ready, sharing nothing".into(),
        };
        for (o, c) in d.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *o = c;
        }
        // SAFETY: a complete structure of the stated size.
        unsafe {
            let _ = Shell_NotifyIconW(what, &d);
        }
    }

    fn hotkeys(&mut self) {
        let s = &self.app.settings;
        let talk = (s.speech != "off").then_some(s.talk);
        let mut taken = Vec::new();
        for (id, key) in [(TALK, talk), (OPEN, s.open), (PAUSE, s.pause), (STOP, s.stop)] {
            // SAFETY: plain calls on our own window.
            unsafe {
                let _ = UnregisterHotKey(Some(self.main), id);
                if let Some(k) = key.filter(|_| !self.recording)
                    && RegisterHotKey(Some(self.main), id, modifiers(k), k.vk).is_err()
                {
                    taken.push(k.display());
                }
            }
        }
        if !self.recording {
            self.app.shortcut_note = match &taken[..] {
                [] => String::new(),
                some => format!(
                    "Another app already uses {}. Pick another in Settings > Shortcuts.",
                    some.join(" and ")
                ),
            };
        }
        self.dirty = true;
    }

    fn hotkey(&mut self, id: i32) {
        // In Drive the agent types with the real keyboard: it must not reach
        // these, only the stopping ones.
        let driving = self.app.active && self.app.settings.mode == "drive";
        let acts = match id {
            TALK if !driving => {
                self.talk_held = true;
                self.app.talk(true, self.now())
            }
            OPEN if !driving => {
                let open = self.webs.iter().any(|w| w.name == "panel" && w.visible());
                vec![if open {
                    Act::Close("panel")
                } else {
                    Act::Open(if self.app.settings.onboarded { "panel" } else { "setup" })
                }]
            }
            PAUSE => self.app.pause(self.now()),
            STOP => self.app.stop(),
            _ => return,
        };
        self.do_all(acts);
    }

    fn click(&mut self, p: Pt) {
        let p = (p.0 / self.scale, p.1 / self.scale);
        let Some(pill) = self.pill else { return };
        let hit = |r: Option<[f64; 4]>| r.is_some_and(|r| paint::inside(r, p));
        let now = self.now();
        let acts = if hit(pill.stop) {
            self.app.stop()
        } else if hit(pill.cancel) || hit(pill.now) {
            let a = self.app.buddy.answer(hit(pill.now), now);
            a.map(|a| vec![self.app.answered(a)]).unwrap_or_default()
        } else {
            return;
        };
        self.do_all(acts);
    }

    fn devices(&mut self) {
        self.app.mics = mic::names();
        self.app.mic_access = sys::mic_access(!self.app.mics.is_empty());
        self.app.hears = hear::ready(&self.app.settings.language);
        let mut apps: Vec<String> = Vec::new();
        for (_, w) in probe::windows() {
            if w.on_screen
                && w.owner.pid != std::process::id()
                && let Some(n) = probe::app_name(w.owner.pid)
                && !apps.contains(&n)
            {
                apps.push(n);
            }
        }
        apps.sort_by_key(|a| a.to_lowercase());
        self.app.apps = apps;
    }

    fn hide_from_capture(&self) {
        let on = !self.app.settings.let_model_see;
        for w in &self.webs {
            w.hidden(on);
        }
        for o in [&self.keshav, &self.ink] {
            // SAFETY: our own windows.
            unsafe {
                let _ = SetWindowDisplayAffinity(o.hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
            }
        }
    }

    /// The timer runs fast while something moves, slowly otherwise.
    fn pace(&mut self) {
        let every = if self.app.buddy.animating() || self.app.active || self.mic.is_some() {
            15
        } else {
            40
        };
        if every != self.every {
            self.every = every;
            // SAFETY: a timer of our own window; the same id replaces it.
            unsafe {
                SetTimer(Some(self.main), 1, every, None);
            }
        }
    }

    fn tick(&mut self) {
        let now = self.now();
        let at = pointer();
        if self.looked.elapsed() > Duration::from_millis(200) {
            self.looked = Instant::now();
            self.follow_front();
            if self.webs.iter().any(|w| w.name == "panel" && w.visible()) {
                self.above(); // a click on the panel had put it in front
            }
        }
        // The talk keys are up as soon as either of them is.
        if self.talk_held {
            let k = self.app.settings.talk;
            // SAFETY: plain key state queries.
            let down = |vk: u32| unsafe { GetAsyncKeyState(vk as i32) } < 0;
            let held = down(k.vk) && (!k.ctrl || down(0x11)) && (!k.alt || down(0x12)) && (!k.shift || down(0x10));
            if !held {
                self.talk_held = false;
                let acts = self.app.talk(false, now);
                self.do_all(acts);
                self.dirty = true;
            }
        }
        let clear = self.app.live && self.mic.as_ref().is_some_and(|m| m.cancelled.load(Ordering::SeqCst));
        if clear != self.app.clear {
            self.app.clear = clear;
            self.dirty = true;
        }
        if let Some(m) = &self.mic {
            let level = f64::from(m.level.load(Ordering::Relaxed)) / 1000.0;
            let failed = m.failed.load(Ordering::SeqCst);
            if self.trying.is_some() {
                self.app.mic_level = level;
                self.dirty = true;
            } else {
                self.app.buddy.set_mic(level);
            }
            if failed || self.trying.is_some_and(|t| Instant::now() > t) {
                let talking = self.trying.take().is_none();
                self.mic = None;
                self.app.mic_level = 0.0;
                if talking {
                    let mut acts = self.app.stop();
                    self.app.note = "The microphone did not open. Check Settings > Voice.".into();
                    acts.push(Act::Open("panel"));
                    self.do_all(acts);
                } else if failed {
                    self.app.note = "The microphone did not open.".into();
                }
            }
        }
        // Keep him in place when the pointer crosses to a monitor with another scale.
        let scale = scale_at(at);
        if scale != self.scale {
            let k = self.scale / scale;
            let tip = &mut self.app.buddy.pose.tip;
            *tip = (tip.0 * k, tip.1 * k);
            self.scale = scale;
        }
        let was = self.app.buddy.confirm.is_some();
        if let Some(a) = self.app.buddy.advance((at.0 / scale, at.1 / scale), now) {
            let a = self.app.answered(a);
            self.do_all(vec![a]);
        }
        if was || self.app.buddy.confirm.is_some() {
            self.dirty = true; // the countdown in the panel
        }
        self.draw(at, now);
        self.pace();
    }

    fn follow_front(&mut self) {
        // SAFETY: plain queries.
        let (h, known) = unsafe {
            let known = probe::hwnd(self.front.load(Ordering::SeqCst));
            (GetForegroundWindow(), IsWindow(Some(known)).as_bool())
        };
        if !known {
            // Nothing seen yet (Airborne opened on its own panel), or that
            // app has closed: the topmost app window is the one they mean.
            let own = std::process::id();
            let top = probe::raw_windows().into_iter().find(|w| {
                w.on_screen() && w.pid != own && !winlist::is_shell_window(&w.class) && !probe::title(w.hwnd).is_empty()
            });
            self.front.store(top.map_or(0, |w| w.hwnd), Ordering::SeqCst);
        }
        if h.0.is_null() || probe::pid_of(h) == std::process::id() || winlist::is_shell_window(&probe::class_name(h)) {
            return;
        }
        let class = probe::class_name(h);
        // Start, search, the tray's overflow and the task switcher.
        if class.starts_with("Xaml") || class.contains("NotifyIcon") || class == "Windows.UI.Core.CoreWindow" {
            return;
        }
        self.front.store(h.0 as isize, Ordering::SeqCst);
    }

    fn draw(&mut self, at: Pt, now: f64) {
        let (s, palette) = (self.scale, if self.app.dark { paint::DARK } else { paint::LIGHT });
        let b = &self.app.buddy;
        let Some(fonts) = &self.fonts else { return };
        // A question shows even when he is switched off.
        if !(self.app.settings.show_buddy || b.confirm.is_some()) {
            self.keshav.hide();
            self.ink.hide();
            self.pill = None;
            return;
        }
        let area = {
            // SAFETY: a plain query.
            let m = unsafe {
                MonitorFromPoint(
                    POINT {
                        x: (b.pose.tip.0 * s) as i32,
                        y: (b.pose.tip.1 * s) as i32,
                    },
                    MONITOR_DEFAULTTONEAREST,
                )
            };
            monitor_area(m)
        };
        let flip = b.pose.tip.0 + 300.0 > f64::from(area.right) / s;
        let still = !b.animating() && b.pose.breath == 0.0;
        // Everything a still picture of him depends on.
        let place = (
            (b.pose.tip.0 * s) as i32,
            (b.pose.tip.1 * s) as i32,
            self.app.dark,
            b.state,
            b.label.clone(),
        );
        if !(still && self.drawn == place && self.keshav.shown) {
            self.drawn = place;
            let [x, y, w, h] = paint::bounds(b, flip);
            // Whole physical pixels, so text stays sharp.
            let left = (x * s).floor();
            let top = (y * s).floor();
            if let Some(px) = Pixmap::new((w * s).ceil() as u32, (h * s).ceil() as u32) {
                let mut c = Canvas {
                    px,
                    origin: (left / s, top / s),
                    scale: s,
                    fonts,
                    p: palette,
                };
                c.buddy(b, now);
                self.pill = c.pill(b, now);
                // The open panel shows the same words; he would cover them.
                let told = self.webs.iter().any(|w| w.name == "panel" && w.visible());
                if !told || self.app.settings.mode == "guide" {
                    c.bubble(b, now, flip);
                }
                self.keshav.show(&c.px, (left as i32, top as i32));
            }
        }
        // Guide drawings: their own window, redrawn when they change or fade.
        if b.ink.is_empty() {
            self.ink.hide();
            self.ink_drawn = 0;
        } else {
            let fading = b.ink.iter().any(|i| i.opacity(now) < 1.0);
            if self.ink_drawn != b.ink.len() || fading {
                self.ink_drawn = b.ink.len();
                let [x, y, w, h] = paint::ink_bounds(b);
                let (left, top) = ((x * s).floor(), (y * s).floor());
                if let Some(px) = Pixmap::new(
                    ((w * s).ceil() as u32).clamp(1, 8000),
                    ((h * s).ceil() as u32).clamp(1, 8000),
                ) {
                    let mut c = Canvas {
                        px,
                        origin: (left / s, top / s),
                        scale: s,
                        fonts,
                        p: palette,
                    };
                    c.ink(b, now);
                    self.ink.show(&c.px, (left as i32, top as i32));
                }
            }
        }
        let p = (at.0 / s, at.1 / s);
        let over = |r: Option<[f64; 4]>| r.is_some_and(|r| paint::inside(r, p));
        let pill = self.pill;
        self.keshav
            .clickable(pill.is_some_and(|k| over(k.stop) || over(k.cancel) || over(k.now)));
        self.app.buddy.hover(pill.is_some_and(|k| over(Some(k.rect))), now);
    }

    /// Send the state to every open window, at most 12 times a second.
    fn push(&mut self, now: bool) {
        if !now && (!self.dirty || self.pushed.elapsed() < Duration::from_millis(80)) {
            return;
        }
        self.dirty = false;
        self.pushed = Instant::now();
        let state = self.app.view(self.now()).to_string();
        for w in &mut self.webs {
            if w.visible() {
                w.state(&state);
            }
        }
        self.tray(NIM_MODIFY);
    }
}

fn modifiers(k: Shortcut) -> HOT_KEY_MODIFIERS {
    let mut m = MOD_NOREPEAT;
    for (on, f) in [
        (k.ctrl, MOD_CONTROL),
        (k.alt, MOD_ALT),
        (k.shift, MOD_SHIFT),
        (k.win, MOD_WIN),
    ] {
        if on {
            m |= f;
        }
    }
    m
}
