//! Finds what to black out in a frame on Windows; `airborne_client_core::mask`
//! decides and paints. Three sources:
//!
//! - windows of banks, payment, tax, wallet and password apps, by program,
//!   title and the address a browser shows: their visible part, whole;
//! - password fields, fields named like a secret and fields that hold a
//!   private value, through UI Automation;
//! - everything else in the picture, through the text recognition built into
//!   Windows (Windows.Media.Ocr: offline, no download, no model of ours).
//!   Only rows that changed since the last frame are read again.
//!
//! Anything that cannot be checked is not sent: a window that does not answer
//! is blacked out, and a failed recognition holds the frame.

use std::collections::HashMap;

use airborne_client_core::backend::{NOT_MASKED, Place};
use airborne_client_core::hide;
use airborne_client_core::mask::{self, Box4, Word};
use airborne_client_core::privacy::TargetBinding;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationCacheRequest, IUIAutomationCondition,
    TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_IsPasswordPropertyId, UIA_NamePropertyId, UIA_ValueValuePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GWL_EXSTYLE, GetAncestor, GetForegroundWindow, GetWindowDisplayAffinity, GetWindowLongPtrW, IsWindow,
    WDA_NONE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};
use windows::core::{BSTR, Interface};

use super::probe;
use crate::frame::Bgra;
use crate::winlist;

/// How long one window may take to answer.
const UIA_TIMEOUT_MS: u32 = 1000;
/// Rows read around a change, so a line of text is never cut.
const MARGIN: u32 = 48;
/// Tiles of a picture wider or higher than recognition takes overlap this much.
const OVERLAP: u32 = 480;
const MIN_SIDE: u32 = 40; // the smallest picture Windows.Media.Ocr takes

const BROWSERS: [&str; 8] = [
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "arc.exe",
    "chromium.exe",
];

const NO_LANGUAGE: &str = "Windows has no text recognition language, so private areas of the screen cannot be hidden \
     and nothing is sent. Fix: Settings > Time & language > Language & region > your language > Language options, \
     and add \"Optical character recognition\"";

fn held(what: &'static str) -> impl Fn(windows::core::Error) -> String {
    move |e| format!("{NOT_MASKED}{what}: {e}")
}

/// One window on screen, topmost first.
#[derive(Debug, Clone)]
struct Seen {
    hwnd: isize,
    pid: u32,
    rect: Box4,
    /// Hides what is behind it (not layered, not see-through).
    solid: bool,
    shell: bool,
    browser: bool,
    protected: bool,
    /// One of this process's own windows that takes clicks (the app's panel).
    ours: bool,
}

/// Left out of every capture (the app's own windows): the picture shows what
/// is behind it, so it covers nothing.
fn unseen(h: isize) -> bool {
    let mut affinity = 0u32;
    // SAFETY: a read-only query with a valid out pointer; a stale handle fails.
    unsafe { GetWindowDisplayAffinity(probe::hwnd(h), &mut affinity) }.is_ok() && affinity != WDA_NONE.0
}

/// The windows as they were just before a capture.
pub struct Look(Vec<Seen>);

/// What was read from the last picture.
struct Last {
    width: u32,
    height: u32,
    origin: [i64; 2],
    data: Vec<u8>,
    words: Vec<Word>,
}

pub struct Masker {
    ocr: OcrEngine,
    max_side: u32,
    uia: IUIAutomation,
    fields: IUIAutomationCondition,
    cache: IUIAutomationCacheRequest,
    last: Option<Last>,
    /// Browser windows that showed a protected address, with their title then.
    by_address: HashMap<isize, String>,
    /// The windows of the last frame, for `protected`.
    seen: Vec<Seen>,
}

impl Masker {
    pub fn new() -> Result<Masker, String> {
        let ocr = OcrEngine::TryCreateFromUserProfileLanguages()
            .or_else(|_| first_language())
            .map_err(|_| format!("capture: {NO_LANGUAGE}"))?;
        let max_side = OcrEngine::MaxImageDimension().unwrap_or(2600).max(1000);
        let err = |what: &'static str| move |e: windows::core::Error| format!("capture: {what}: {e}");
        // SAFETY: COM is initialized (MTA) by win::init; plain UIA client calls.
        unsafe {
            let uia: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(err("UI Automation"))?;
            uia.SetConnectionTimeout(UIA_TIMEOUT_MS)
                .map_err(err("UI Automation timeout"))?;
            uia.SetTransactionTimeout(UIA_TIMEOUT_MS)
                .map_err(err("UI Automation timeout"))?;
            let uia: IUIAutomation = uia.cast().map_err(err("UI Automation"))?;
            let password = uia
                .CreatePropertyCondition(UIA_IsPasswordPropertyId, &VARIANT::from(true))
                .map_err(err("password condition"))?;
            let edit = uia
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0))
                .map_err(err("field condition"))?;
            let fields = uia
                .CreateOrCondition(&password, &edit)
                .map_err(err("field condition"))?;
            let cache = uia.CreateCacheRequest().map_err(err("cache request"))?;
            for id in [
                UIA_NamePropertyId,
                UIA_AutomationIdPropertyId,
                UIA_IsPasswordPropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_ValueValuePropertyId,
            ] {
                cache.AddProperty(id).map_err(err("cache property"))?;
            }
            Ok(Masker {
                ocr,
                max_side,
                uia,
                fields,
                cache,
                last: None,
                by_address: HashMap::new(),
                seen: Vec::new(),
            })
        }
    }

    /// The windows on screen now. `only`: Private mode, that app's windows.
    pub fn look(&self, only: Option<TargetBinding>) -> Look {
        let mut out = Vec::new();
        for w in probe::raw_windows() {
            if !w.on_screen() {
                continue;
            }
            let (pid, _) = winlist::owner(&w);
            if only.is_some_and(|t| t.pid != pid) {
                continue;
            }
            // SAFETY: a read-only query; a stale handle yields 0.
            let ex = unsafe { GetWindowLongPtrW(probe::hwnd(w.hwnd), GWL_EXSTYLE) } as u32;
            let exe = probe::image_path(pid).unwrap_or_default();
            let title = probe::title(w.hwnd);
            let file = exe.rsplit('\\').next().unwrap_or("").to_lowercase();
            let protected = hide::protected(&title, &exe, "") || self.by_address.get(&w.hwnd) == Some(&title);
            let [l, t, r, b] = w.bounds.map(i64::from);
            out.push(Seen {
                hwnd: w.hwnd,
                pid,
                rect: [l, t, r - l, b - t],
                solid: ex & (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) == 0 && !unseen(w.hwnd),
                ours: pid == std::process::id() && ex & WS_EX_TRANSPARENT.0 == 0,
                shell: winlist::is_shell_window(&w.class),
                browser: BROWSERS.contains(&file.as_str()),
                protected,
            });
        }
        Look(out)
    }

    /// Black out the private areas of `img`, which shows `region` of the
    /// screen at one pixel per point. An error means: do not send it.
    pub fn apply(
        &mut self,
        img: &mut Bgra,
        region: [f64; 4],
        only: Option<TargetBinding>,
        before: &Look,
    ) -> Result<(), String> {
        let origin = [region[0].floor() as i64, region[1].floor() as i64];
        let mut boxes = self.text(img, origin)?;
        let mut now = self.look(only);
        let mut screen = self.fields(&mut now.0, origin, [i64::from(img.width), i64::from(img.height)]);
        // A window that moved or closed during the capture, or just before it,
        // is covered in every place it was.
        for look in [&self.seen, &before.0, &now.0] {
            for (i, w) in look.iter().enumerate().filter(|(_, w)| w.protected) {
                screen.extend(mask::visible(w.rect, &covers(look, i)));
            }
        }
        boxes.extend(
            screen
                .into_iter()
                .map(|b| [b[0] - origin[0], b[1] - origin[1], b[2], b[3]]),
        );
        let boxes: Vec<Box4> = boxes.into_iter().map(mask::pad).collect();
        mask::paint(img.width, img.height, &mut img.data, &boxes);
        self.seen = now.0;
        Ok(())
    }

    pub fn protected(&self, place: Place) -> bool {
        match place {
            Place::App(t) => self.seen.iter().any(|w| w.pid == t.pid && w.protected),
            // Read again: the window in front may be newer than the last frame.
            Place::Front => {
                // SAFETY: read-only queries.
                let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) }.0 as isize;
                self.look(None)
                    .0
                    .iter()
                    .any(|w| w.hwnd == front && (w.protected || w.ours))
            }
            Place::Point([x, y]) => {
                for w in self.look(None).0 {
                    let r = w.rect.map(|v| v as f64);
                    if x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3] {
                        // Its own buttons are the user's to press.
                        if w.protected || w.ours {
                            return true;
                        }
                        if w.solid {
                            return false;
                        }
                    }
                }
                false
            }
        }
    }

    /// Fields to cover, in screen pixels, and `protected` for browser windows
    /// that show a protected address.
    fn fields(&mut self, windows: &mut [Seen], origin: [i64; 2], size: [i64; 2]) -> Vec<Box4> {
        let mut out = Vec::new();
        let picture = [origin[0], origin[1], size[0], size[1]];
        for i in 0..windows.len() {
            let covers = covers(windows, i);
            let w = windows[i].clone();
            let shown: Vec<Box4> = mask::visible(w.rect, &covers)
                .into_iter()
                .filter(|b| {
                    b[0] < picture[0] + picture[2]
                        && b[0] + b[2] > picture[0]
                        && b[1] < picture[1] + picture[3]
                        && b[1] + b[3] > picture[1]
                })
                .collect();
            if w.shell || w.protected || shown.is_empty() {
                continue;
            }
            match self.window_fields(w.hwnd) {
                Ok(found) => {
                    let mut address = false;
                    for f in found {
                        address |= w.browser && hide::protected("", "", &f.value);
                        if f.private() {
                            out.extend(mask::visible(f.rect, &covers));
                        }
                    }
                    if address {
                        self.by_address.insert(w.hwnd, probe::title(w.hwnd));
                        windows[i].protected = true;
                    } else {
                        self.by_address.remove(&w.hwnd);
                    }
                }
                // SAFETY: a read-only query on a handle.
                Err(_) if !unsafe { IsWindow(Some(probe::hwnd(w.hwnd))) }.as_bool() => {} // closed meanwhile
                Err(_) => out.extend(shown), // did not answer: nothing of it is sent
            }
        }
        out
    }

    fn window_fields(&self, hwnd: isize) -> windows::core::Result<Vec<Field>> {
        let mut out = Vec::new();
        // SAFETY: UIA client calls on this thread; every result is checked.
        unsafe {
            let root = self.uia.ElementFromHandle(probe::hwnd(hwnd))?;
            // No match is a null array, which reads as an error with code 0.
            let found = match root.FindAllBuildCache(TreeScope_Descendants, &self.fields, &self.cache) {
                Ok(f) => f,
                Err(e) if e.code().is_ok() => return Ok(out),
                Err(e) => return Err(e),
            };
            for i in 0..found.Length()? {
                let e = found.GetElement(i)?;
                let r = e.CachedBoundingRectangle()?;
                let password = e.CachedIsPassword().map_or(true, |b| b.as_bool());
                let value = if password {
                    String::new() // never read
                } else {
                    e.GetCachedPropertyValue(UIA_ValueValuePropertyId)
                        .ok()
                        .and_then(|v| BSTR::try_from(&v).ok())
                        .map(|s| s.to_string().chars().take(4000).collect())
                        .unwrap_or_default()
                };
                let name = format!(
                    "{} {}",
                    e.CachedName().unwrap_or_default(),
                    e.CachedAutomationId().unwrap_or_default()
                );
                out.push(Field {
                    rect: [r.left, r.top, r.right - r.left, r.bottom - r.top].map(i64::from),
                    password,
                    name,
                    value,
                });
            }
        }
        Ok(out)
    }

    /// Boxes over private text in the picture, in its own pixels.
    fn text(&mut self, img: &Bgra, origin: [i64; 2]) -> Result<Vec<Box4>, String> {
        let last = self
            .last
            .take()
            .filter(|l| (l.width, l.height, l.origin) == (img.width, img.height, origin));
        let (mut bands, words) = match last {
            Some(l) => (
                mask::changed_bands(&l.data, &img.data, img.width, img.height, MARGIN),
                l.words,
            ),
            None => (vec![(0, img.height)], Vec::new()),
        };
        let mut words = mask::keep_outside(&mut bands, words, img.height);
        for (top, bottom) in bands {
            words.extend(self.read(img, top, bottom)?);
        }
        let boxes = mask::text_boxes(&words);
        // Kept only once every band was read: after an error the next frame starts over.
        self.last = Some(Last {
            width: img.width,
            height: img.height,
            origin,
            data: img.data.clone(),
            words,
        });
        Ok(boxes)
    }

    /// The words between two rows, tile by tile when the picture is larger
    /// than recognition takes.
    fn read(&self, img: &Bgra, top: u32, bottom: u32) -> Result<Vec<Word>, String> {
        let mut out: Vec<Word> = Vec::new();
        for (y0, y1) in tiles(top, bottom, self.max_side) {
            for (x0, x1) in tiles(0, img.width, self.max_side) {
                for w in self.recognize(img, [x0, y0, x1 - x0, y1 - y0])? {
                    if !out.contains(&w) {
                        out.push(w);
                    }
                }
            }
        }
        Ok(out)
    }

    fn recognize(&self, img: &Bgra, [x, y, w, h]: [u32; 4]) -> Result<Vec<Word>, String> {
        // Grayscale, with a white border when the piece is smaller than the minimum.
        let (tw, th) = (w.max(MIN_SIDE), h.max(MIN_SIDE));
        let mut gray = vec![255u8; tw as usize * th as usize];
        for row in 0..h as usize {
            let from = ((y as usize + row) * img.width as usize + x as usize) * 4;
            let src = &img.data[from..from + w as usize * 4];
            let dst = &mut gray[row * tw as usize..row * tw as usize + w as usize];
            for (d, p) in dst.iter_mut().zip(src.chunks_exact(4)) {
                *d = ((u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8) as u8;
            }
        }
        let writer = DataWriter::new().map_err(held("buffer"))?;
        writer.WriteBytes(&gray).map_err(held("buffer"))?;
        let buffer = writer.DetachBuffer().map_err(held("buffer"))?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Gray8, tw as i32, th as i32)
            .map_err(held("bitmap"))?;
        let result = self
            .ocr
            .RecognizeAsync(&bitmap)
            .and_then(|op| op.join())
            .map_err(held("text recognition"))?;
        let mut out = Vec::new();
        for line in result.Lines().map_err(held("lines"))? {
            for word in line.Words().map_err(held("words"))? {
                let r = word.BoundingRect().map_err(held("word"))?;
                out.push(Word {
                    text: word.Text().map_err(held("word"))?.to_string(),
                    rect: [
                        i64::from(x) + r.X.floor() as i64,
                        i64::from(y) + r.Y.floor() as i64,
                        r.Width.ceil() as i64,
                        r.Height.ceil() as i64,
                    ],
                });
            }
        }
        Ok(out)
    }
}

struct Field {
    rect: Box4,
    password: bool,
    name: String,
    value: String,
}

impl Field {
    fn private(&self) -> bool {
        self.password
            || !self.value.is_empty() && (hide::secret_field(&self.name) || !hide::spans(&self.value).is_empty())
    }
}

/// The user's own languages may have no recognizer; any installed one still
/// reads digits and Latin letters.
fn first_language() -> windows::core::Result<OcrEngine> {
    OcrEngine::TryCreateFromLanguage(&OcrEngine::AvailableRecognizerLanguages()?.GetAt(0)?)
}

/// The solid windows above window `i`.
fn covers(windows: &[Seen], i: usize) -> Vec<Box4> {
    windows[..i].iter().filter(|w| w.solid).map(|w| w.rect).collect()
}

fn tiles(from: u32, to: u32, max: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut a = from;
    loop {
        let b = (a + max).min(to);
        out.push((a, b));
        if b >= to {
            return out;
        }
        a = b - OVERLAP;
    }
}
