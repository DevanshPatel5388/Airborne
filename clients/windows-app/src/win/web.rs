//! A window whose content is one of our own pages, in WebView2. The page can
//! go nowhere: no navigation, no new windows, no downloads, no permissions,
//! no context menu, developer tools, saved passwords or network of its own.

use std::cell::Cell;
use std::ffi::c_void;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::channel;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CoTaskMemPWSTR, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, WebMessageReceivedEventHandler,
};
use windows::Win32::Foundation::{E_POINTER, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW, DWMWA_CAPTION_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
    DwmSetWindowAttribute,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClientRect, GetForegroundWindow, HWND_TOPMOST, IsIconic, IsWindowVisible,
    SW_HIDE, SW_RESTORE, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowDisplayAffinity,
    SetWindowPos, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WINDOW_EX_STYLE, WS_CAPTION, WS_CLIPCHILDREN,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};
use windows::core::{HSTRING, Interface, PWSTR};

use super::{CLASS, Ev, instance, queue, work_area};
use crate::pages;

pub type Env = ICoreWebView2Environment;

fn fail(what: &'static str) -> impl Fn(webview2_com::Error) -> String {
    move |e| format!("{what}: {e}")
}

/// One browser environment for all windows, with its data in `dir`.
pub fn environment(dir: &Path) -> Result<Env, String> {
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: set before the options are shared with WebView2.
    unsafe {
        options.set_additional_browser_arguments(
            "--disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync \
             --disable-features=msSmartScreenProtection,msWebOOUI,msPdfOOUI,Translate,OptimizationHints \
             --no-first-run --host-resolver-rules=\"MAP * ~NOTFOUND\""
                .into(),
        );
        // Crash reports stay on this PC.
        options.set_is_custom_crash_reporting_enabled(true);
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let (tx, rx) = channel();
    let folder = HSTRING::from(dir);
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |done| {
            // SAFETY: plain creation; the handler lives until it is called.
            unsafe { CreateCoreWebView2EnvironmentWithOptions(None, &folder, &options, &done) }
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |code, env| {
            code?;
            let _ = tx.send(env.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )
    .map_err(fail(
        "WebView2 is missing or broken. Install \"WebView2 Runtime\" from microsoft.com",
    ))?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("WebView2: {e}"))
}

pub struct Web {
    pub name: &'static str,
    pub hwnd: HWND,
    view: ICoreWebView2,
    control: ICoreWebView2Controller,
    size: (i32, i32),
    sent: String,
    /// The page's own `hello`: it can take state.
    pub ready: bool,
    /// What to show once the page is there: it hears nothing before that.
    waiting: Option<String>,
    /// Windows blurs behind it.
    pub glass: bool,
}

const FRAME: u32 = WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_CLIPCHILDREN.0;

impl Web {
    pub fn new(
        env: &Env,
        name: &'static str,
        dark: bool,
        glass: bool,
        hidden: bool,
        icon: isize,
    ) -> Result<Web, String> {
        let (_, title, w, h) = *pages::WINDOWS.iter().find(|w| w.0 == name).ok_or("no such window")?;
        let panel = name == "panel";
        let (style, ex) = if panel {
            (WS_POPUP.0 | WS_CLIPCHILDREN.0, WS_EX_TOPMOST | WS_EX_TOOLWINDOW)
        } else {
            (FRAME, WINDOW_EX_STYLE(0))
        };
        let e = |what: &'static str| move |e: windows::core::Error| format!("{what}: {e}");
        // SAFETY: windows and COM objects of this thread; every handler only
        // touches the event queue.
        unsafe {
            let hwnd = CreateWindowExW(
                ex,
                CLASS,
                &HSTRING::from(title),
                windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(style),
                0,
                0,
                w,
                h,
                None,
                None,
                Some(instance()),
                None,
            )
            .map_err(e("window"))?;
            for kind in [0usize, 1] {
                windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::WM_SETICON,
                    Some(windows::Win32::Foundation::WPARAM(kind)),
                    Some(windows::Win32::Foundation::LPARAM(icon)),
                );
            }
            let (tx, rx) = channel();
            let made = env.clone();
            CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                Box::new(move |done| {
                    made.CreateCoreWebView2Controller(hwnd, &done)
                        .map_err(webview2_com::Error::WindowsError)
                }),
                Box::new(move |code, c| {
                    code?;
                    let _ = tx.send(c.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                    Ok(())
                }),
            )
            .map_err(fail("WebView2 window"))?;
            let control = rx.recv().map_err(|e| e.to_string())?.map_err(e("WebView2 window"))?;
            let view = control.CoreWebView2().map_err(e("WebView2"))?;
            let s = view.Settings().map_err(e("WebView2"))?;
            let _ = s.SetAreDefaultContextMenusEnabled(cfg!(debug_assertions));
            let _ = s.SetAreDevToolsEnabled(false);
            let _ = s.SetIsStatusBarEnabled(false);
            let _ = s.SetIsZoomControlEnabled(false);
            let _ = s.SetAreHostObjectsAllowed(false);
            if let Ok(s) = s.cast::<ICoreWebView2Settings3>() {
                let _ = s.SetAreBrowserAcceleratorKeysEnabled(false);
            }
            if let Ok(s) = s.cast::<ICoreWebView2Settings4>() {
                let _ = s.SetIsPasswordAutosaveEnabled(false);
                let _ = s.SetIsGeneralAutofillEnabled(false);
            }
            if let Ok(s) = s.cast::<ICoreWebView2Settings8>() {
                let _ = s.SetIsReputationCheckingRequired(false);
            }
            let mut token = 0;
            let id = hwnd.0 as isize;
            let _ = view.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let mut m = PWSTR::null();
                        args.WebMessageAsJson(&mut m)?;
                        if let Ok(v) = serde_json::from_str(&CoTaskMemPWSTR::from(m).to_string()) {
                            queue(Ev::Page(id, v));
                        }
                    }
                    Ok(())
                })),
                &mut token,
            );
            let first = Rc::new(Cell::new(true));
            let _ = view.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if !first.replace(false)
                        && let Some(a) = args
                    {
                        a.SetCancel(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            );
            let _ = view.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetHandled(true)?;
                    }
                    Ok(())
                })),
                &mut token,
            );
            let _ = view.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                    }
                    Ok(())
                })),
                &mut token,
            );
            let mut me = Web {
                name,
                hwnd,
                view,
                control,
                size: (w, h),
                sent: String::new(),
                ready: false,
                waiting: None,
                glass: false,
            };
            me.glass = me.theme(dark, glass);
            me.hidden(hidden);
            me.place();
            let nonce = airborne_client_core::owner::random_hex()?;
            me.view
                .NavigateToString(&HSTRING::from(pages::page(name, &nonce)))
                .map_err(e("page"))?;
            Ok(me)
        }
    }

    /// Size for the monitor's scale: the panel by the clock, others centred.
    pub fn place(&mut self) {
        // SAFETY: plain calls on our own window with valid out pointers.
        unsafe {
            let area = work_area(self.hwnd, self.name == "panel");
            let dpi = GetDpiForWindow(self.hwnd).max(96);
            let px = |v: i32| (v as i64 * dpi as i64 / 96) as i32;
            let (w, h) = (px(self.size.0), px(self.size.1));
            let room = area.bottom - area.top - px(24);
            let mut r = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h.min(room),
            };
            if self.name != "panel" {
                let _ = AdjustWindowRectExForDpi(
                    &mut r,
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(FRAME),
                    false,
                    WINDOW_EX_STYLE(0),
                    dpi,
                );
            }
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let (x, y, after) = if self.name == "panel" {
                (area.right - w - px(12), area.bottom - h - px(12), Some(HWND_TOPMOST))
            } else {
                (
                    (area.left + area.right - w) / 2,
                    ((area.top + area.bottom - h) / 2).max(area.top),
                    None,
                )
            };
            let flags = if after.is_some() {
                SWP_NOACTIVATE
            } else {
                SWP_NOACTIVATE | SWP_NOZORDER
            };
            let _ = SetWindowPos(self.hwnd, after, x, y, w, h, flags);
        }
        self.fill();
    }

    /// The page fills the window's client area.
    pub fn fill(&self) {
        let mut r = RECT::default();
        // SAFETY: as above.
        unsafe {
            if GetClientRect(self.hwnd, &mut r).is_ok() {
                let _ = self.control.SetBounds(r);
            }
        }
    }

    /// The panel's page says how tall it is.
    pub fn fit(&mut self, height: i32) {
        if self.name == "panel" && self.size.1 != height {
            self.size.1 = height.clamp(120, 2000);
            self.place();
        }
    }

    /// Colours for light or dark, and Windows 11's acrylic behind the page
    /// when `glass`. Returns whether Windows took it (Windows 10 does not):
    /// if not, the page paints its own solid surface.
    pub fn theme(&self, dark: bool, glass: bool) -> bool {
        let on = dark as u32;
        let round = DWMWCP_ROUND.0;
        // SAFETY: each attribute gets a value of its documented size.
        unsafe {
            let set = |a, v: *const c_void| DwmSetWindowAttribute(self.hwnd, a, v, 4).is_ok();
            set(DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const u32 as _);
            set(DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as _);
            let kind = if glass { DWMSBT_TRANSIENTWINDOW } else { DWMSBT_NONE }.0;
            let taken = set(DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const i32 as _) && glass;
            let edge = if taken { -1 } else { 0 };
            let margins = MARGINS {
                cxLeftWidth: edge,
                cxRightWidth: edge,
                cyTopHeight: edge,
                cyBottomHeight: edge,
            };
            let taken = DwmExtendFrameIntoClientArea(self.hwnd, &margins).is_ok() && taken;
            // COLORREF is 0x00BBGGRR: the page's own surface. On glass the
            // title bar is part of it.
            let caption = match (taken, dark) {
                (true, _) => DWMWA_COLOR_DEFAULT,
                (_, true) => 0x002C_1A13,
                _ => 0x00FE_F8F5,
            };
            set(DWMWA_CAPTION_COLOR, &caption as *const u32 as _);
            if let Ok(c) = self.control.cast::<ICoreWebView2Controller2>() {
                let v = if dark { [0x13, 0x1A, 0x2C] } else { [0xF5, 0xF8, 0xFE] };
                let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: if taken { 0 } else { 255 },
                    R: v[0],
                    G: v[1],
                    B: v[2],
                });
            }
            taken
        }
    }

    /// Leave this window out of every screen capture.
    pub fn hidden(&self, on: bool) {
        // SAFETY: our own window.
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
        }
    }

    pub fn visible(&self) -> bool {
        // SAFETY: plain query.
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    pub fn show(&mut self, extra: &serde_json::Value) {
        // SAFETY: our own window and view.
        unsafe {
            if !self.visible() {
                self.place();
            }
            self.memory(false);
            let _ = self.control.SetIsVisible(true);
            let _ = ShowWindow(
                self.hwnd,
                if IsIconic(self.hwnd).as_bool() {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            let _ = SetForegroundWindow(self.hwnd);
            self.focus();
        }
        let show = serde_json::json!({ "show": extra }).to_string();
        if self.ready {
            self.post(&show);
        } else {
            self.waiting = Some(show);
        }
    }
    /// The page has its state: show what was asked for while it loaded, and
    /// let the keys reach it.
    pub fn shown(&mut self) {
        if let Some(show) = self.waiting.take() {
            self.post(&show);
            // SAFETY: a plain query.
            if unsafe { GetForegroundWindow() } == self.hwnd {
                self.focus();
            }
        }
    }

    pub fn focus(&self) {
        // SAFETY: as above.
        unsafe {
            let _ = self.control.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    pub fn hide(&self) {
        // SAFETY: as above.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = self.control.SetIsVisible(false);
        }
        self.memory(true);
    }

    /// A hidden page gives its memory back.
    fn memory(&self, low: bool) {
        if let Ok(v) = self.view.cast::<ICoreWebView2_19>() {
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            // SAFETY: a plain setter.
            unsafe {
                let _ = v.SetMemoryUsageTargetLevel(level);
            }
        }
    }

    fn post(&self, json: &str) {
        // SAFETY: the text is copied by the call.
        unsafe {
            let _ = self.view.PostWebMessageAsJson(&HSTRING::from(json));
        }
    }

    pub fn state(&mut self, json: &str) {
        if self.ready && json != self.sent {
            self.sent = json.to_string();
            self.post(json);
        }
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        // SAFETY: closed once, on its own thread.
        unsafe {
            let _ = self.control.Close();
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
