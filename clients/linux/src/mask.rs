//! What is blacked out in a Linux frame, and when a frame is held instead.
//!
//! - Password fields (AT-SPI password text) of every app the frame may show.
//!   Only roles, states and rectangles are read, and the name of a password
//!   field that has the focus; never a text or a value.
//! - On X11, whole windows of bank, payment, wallet and password apps and of
//!   system password prompts (`protect`).
//!
//! An app's screen coordinates are believed only when the window around the
//! field is where the X server says one of the app's windows is. Otherwise, and
//! when an app does not answer, all its windows are covered. What cannot be
//! covered holds the frame. On Wayland no app knows where its window is, so
//! any password field that shows holds the frame.
//!
//! Pure over [`Source`] and the window list, so it is tested on any OS.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use airborne_client_core::backend::NOT_MASKED;
use airborne_client_core::mask::{self, Box4};
use airborne_client_core::privacy::{ProcessProbe, TargetBinding};

use crate::atspi::{ObjRef, ROLE_PASSWORD_TEXT, Source, has_state, state};
use crate::pixels::Canvas;
use crate::protect;
use crate::windows::X11Window;

/// AT-SPI's "no object".
const NULL_PATH: &str = "/org/a11y/atspi/null";

/// Bounds of one look, so a huge or stuck app cannot stall the session. An
/// app that goes over them counts as not read.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub nodes: usize,
    pub app: Duration,
    pub total: Duration,
}

pub const LIMITS: Limits = Limits {
    nodes: 20_000,
    app: Duration::from_millis(1500),
    total: Duration::from_secs(4),
};

/// A password field that shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Field {
    /// The app whose window it is in.
    pub pid: u32,
    /// Its extents and those of the window around it, as the app gives them.
    pub rect: Option<[i32; 4]>,
    pub window: Option<[i32; 4]>,
    pub focused: bool,
    /// Its name, read only when it has the focus.
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scan {
    pub fields: Vec<Field>,
    /// Apps that did not answer or were too large: they may hold a field.
    pub unread: Vec<u32>,
    /// Whether the element with the focus is a password field. None: no
    /// element that was read says it has the focus.
    pub focus: Option<bool>,
}

/// One object still to read.
struct Step {
    obj: ObjRef,
    /// None: the application itself.
    parent: Option<ObjRef>,
    /// The top-level window it is in.
    window: Option<ObjRef>,
}

/// It closed between the listing and the read, so it is not in the picture.
fn gone(src: &mut dyn Source, s: &Step) -> bool {
    match &s.parent {
        None => src.pid(&s.obj.bus).is_none(),
        Some(p) => src.children(p).is_ok_and(|kids| !kids.contains(&s.obj)),
    }
}

/// Read one app; false when part of it could not be read. Children on another
/// connection (web content in a process of its own) are read too: they show
/// in this app's window.
fn read_app(src: &mut dyn Source, app: &ObjRef, pid: u32, limits: Limits, out: &mut Scan) -> bool {
    let began = Instant::now();
    let mut seen: HashSet<ObjRef> = HashSet::new();
    let mut stack = vec![Step {
        obj: app.clone(),
        parent: None,
        window: None,
    }];
    while let Some(s) = stack.pop() {
        if s.obj.path == NULL_PATH || !seen.insert(s.obj.clone()) {
            continue;
        }
        if seen.len() > limits.nodes || began.elapsed() >= limits.app {
            return false;
        }
        let (role, states) = match src.peek(&s.obj) {
            Ok(v) => v,
            Err(_) if gone(src, &s) => continue,
            Err(_) => return false,
        };
        // As in the element walk: the application has no SHOWING state, and
        // below it a hidden subtree is not in the picture.
        if s.parent.is_some() && !has_state(&states, state::SHOWING) {
            continue;
        }
        let focused = has_state(&states, state::FOCUSED);
        if role == ROLE_PASSWORD_TEXT {
            out.fields.push(Field {
                pid,
                rect: src.extents(&s.obj),
                window: s.window.as_ref().and_then(|w| src.extents(w)),
                focused,
                name: if focused {
                    src.app_name(&s.obj).unwrap_or_default()
                } else {
                    String::new()
                },
            });
            if focused {
                out.focus = Some(true);
            }
            continue; // nothing under it
        }
        if focused {
            // A page around the field may say it has the focus too.
            out.focus.get_or_insert(false);
        }
        let kids = match src.children(&s.obj) {
            Ok(k) => k,
            Err(_) if gone(src, &s) => continue,
            Err(_) => return false,
        };
        for obj in kids {
            let window = s.window.clone().or_else(|| s.parent.is_none().then(|| obj.clone()));
            stack.push(Step {
                obj,
                parent: Some(s.obj.clone()),
                window,
            });
        }
    }
    true
}

/// The password fields that show in the apps `wanted` picks by pid.
pub fn scan(src: &mut dyn Source, wanted: &dyn Fn(u32) -> bool, limits: Limits) -> Result<Scan, String> {
    let began = Instant::now();
    let mut out = Scan::default();
    for app in src.apps()? {
        let Some(pid) = src.pid(&app.bus) else {
            continue; // it left the bus
        };
        if wanted(pid) && (began.elapsed() >= limits.total || !read_app(src, &app, pid, limits, &mut out)) {
            out.unread.push(pid);
        }
    }
    Ok(out)
}

/// How far the window an app reports may be from the X server's rectangle:
/// title bars and client-side shadows.
const SLACK: i32 = 64;

fn near(a: [i32; 4], b: [i32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= SLACK as u32)
}

fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
    a[2] > 0
        && a[3] > 0
        && a[0] < b[0].saturating_add(b[2])
        && b[0] < a[0].saturating_add(a[2])
        && a[1] < b[1].saturating_add(b[3])
        && b[1] < a[1].saturating_add(a[3])
}

/// Boxes over the password fields, in root coordinates. An error holds the frame.
pub fn field_boxes(scan: &Scan, windows: &[X11Window]) -> Result<Vec<Box4>, String> {
    let mut out = Vec::new();
    let mut whole: Vec<u32> = scan.unread.clone();
    for f in &scan.fields {
        let listed = windows.iter().any(|w| w.pid == Some(f.pid));
        // A sandboxed app's pid may differ from the one its window names:
        // then any window in that very place will do.
        let placed = windows
            .iter()
            .filter(|w| w.shows() && (!listed || w.pid == Some(f.pid)))
            .any(|w| {
                let (Some(rect), Some(around)) = (f.rect, f.window) else {
                    return false;
                };
                (near(around, w.outer) || near(around, w.rect)) && overlaps(rect, w.outer)
            });
        match f.rect {
            Some(rect) if placed => out.push(rect.map(i64::from)),
            _ => whole.push(f.pid),
        }
    }
    for pid in whole {
        let mut mine = windows.iter().filter(|w| w.pid == Some(pid)).peekable();
        if mine.peek().is_none() {
            return Err(format!(
                "{NOT_MASKED}an app may show a password field, and its window could not be found"
            ));
        }
        out.extend(mine.filter(|w| w.shows()).map(|w| w.outer.map(i64::from)));
    }
    Ok(out)
}

/// Finds the private areas of each frame, and answers where typing would go.
pub struct Masker {
    src: Box<dyn Source>,
    probe: Box<dyn ProcessProbe>,
    /// Private mode: the only app in the frame.
    target: Option<TargetBinding>,
    limits: Limits,
    last: Scan,
    /// The boxes of the last frame: a field or window that closed or moved
    /// during the capture is covered where it was, too.
    before: Vec<Box4>,
}

/// One accessibility connection for the capture and the focus questions.
pub type SharedMasker = Rc<RefCell<Masker>>;

impl Masker {
    pub fn new(src: Box<dyn Source>, probe: Box<dyn ProcessProbe>, target: Option<TargetBinding>) -> Masker {
        Masker {
            src,
            probe,
            target,
            limits: LIMITS,
            last: Scan::default(),
            before: Vec::new(),
        }
    }

    pub fn shared(self) -> SharedMasker {
        Rc::new(RefCell::new(self))
    }

    fn look(&mut self) -> Result<(), String> {
        let (target, probe) = (self.target, self.probe.as_ref());
        let wanted = |pid: u32| target.is_none_or(|t| t.pid == pid && probe.start_time(pid) == Some(t.start_time));
        self.last = scan(self.src.as_mut(), &wanted, self.limits)
            .map_err(|e| format!("{NOT_MASKED}password fields could not be looked for: {e}"))?;
        Ok(())
    }

    /// X11: what to cover in a picture taken between the two window listings
    /// (bottom to top), in root coordinates. An error holds the frame.
    pub fn boxes(&mut self, before: &[X11Window], now: &[X11Window]) -> Result<Vec<Box4>, String> {
        self.look()?;
        // A Private frame holds only the target's windows, whatever is above them.
        let mine = |list: &[X11Window]| -> Vec<X11Window> {
            list.iter()
                .filter(|w| self.target.is_none_or(|t| w.pid == Some(t.pid)))
                .cloned()
                .collect()
        };
        let (before, now) = (mine(before), mine(now));
        let mut fresh = field_boxes(&self.last, &now)?;
        fresh.extend(protect::boxes(&now));
        let mut out = fresh.clone();
        out.extend(protect::boxes(&before));
        out.append(&mut self.before);
        self.before = fresh;
        Ok(out)
    }

    /// Wayland: an error (the frame is held) while a password field shows,
    /// showed at the last look, or cannot be ruled out.
    pub fn nothing_to_hide(&mut self) -> Result<(), String> {
        let showed = !self.last.fields.is_empty();
        self.look()?;
        if showed || !self.last.fields.is_empty() {
            return Err(format!(
                "{NOT_MASKED}a password field is open, and Wayland does not say where it is on the screen. \
                 Close it to go on"
            ));
        }
        if !self.last.unread.is_empty() {
            return Err(format!(
                "{NOT_MASKED}an app did not answer, so a password field in it could not be ruled out"
            ));
        }
        Ok(())
    }

    /// The password field that had the focus at the last look.
    pub fn focused(&self) -> Option<&Field> {
        self.last.fields.iter().find(|f| f.focused)
    }

    /// Whether the element with the focus now is a password field; None when
    /// that cannot be told. `front`: the pid of the app in front, when known.
    pub fn typing_secure(&mut self, front: Option<u32>) -> Option<bool> {
        let limits = self.limits;
        let mut ask = |wanted: &dyn Fn(u32) -> bool| scan(self.src.as_mut(), wanted, limits).ok()?.focus;
        front
            .and_then(|front| ask(&|pid| pid == front))
            .or_else(|| ask(&|_| true))
    }
}

/// Black out `boxes` (root coordinates) in a canvas that shows `region` at
/// one pixel per point.
pub fn cover(canvas: &mut Canvas, region: [f64; 4], boxes: &[Box4]) {
    let origin = [region[0].round() as i64, region[1].round() as i64];
    let boxes: Vec<Box4> = boxes
        .iter()
        .map(|b| mask::pad([b[0] - origin[0], b[1] - origin[1], b[2], b[3]]))
        .collect();
    mask::paint_rgb(canvas.width, canvas.height, &mut canvas.rgb, &boxes);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::atspi::tests::{Alive, FakeBus, obj, showing};
    use crate::windows::tests::win;
    use std::collections::HashMap;

    /// The fixture's password field, and its window as X lists it.
    const PW: [i32; 4] = [110, 140, 200, 24];
    const WINDOW: [i32; 4] = [100, 100, 400, 300];

    fn all(_: u32) -> bool {
        true
    }

    fn focus(bus: &mut FakeBus, path: &str) {
        let node = bus.nodes.get_mut(&obj(":1.5", path)).unwrap();
        node.0.states[0] |= 1 << state::FOCUSED;
    }

    fn masker(bus: FakeBus, target: Option<TargetBinding>) -> Masker {
        let alive = Alive(HashMap::from([(10, 7), (20, 9)]));
        Masker::new(Box::new(bus), Box::new(alive), target)
    }

    #[test]
    fn finds_showing_password_fields_and_reads_no_text() {
        let mut bus = FakeBus::fixture();
        let s = scan(&mut bus, &all, LIMITS).unwrap();
        assert_eq!(s.fields.len(), 1);
        assert_eq!((s.fields[0].pid, s.fields[0].rect), (10, Some(PW)));
        assert_eq!(s.fields[0].window, Some(WINDOW));
        assert_eq!(s.fields[0].name, "", "not focused: not even its name");
        assert!(s.unread.is_empty() && s.focus.is_none());
        assert!(bus.text_reads.is_empty());
        // Hidden: not in the picture.
        bus.nodes.get_mut(&obj(":1.5", "/pw")).unwrap().0.states = vec![0, 0];
        assert!(scan(&mut bus, &all, LIMITS).unwrap().fields.is_empty());
    }

    #[test]
    fn a_field_in_a_web_process_belongs_to_the_window_it_shows_in() {
        let mut bus = FakeBus::fixture();
        bus.add(
            obj(":1.9", "/b"),
            "password text",
            ROLE_PASSWORD_TEXT,
            "",
            [120, 300, 90, 20],
            vec![],
            None,
        );
        let s = scan(&mut bus, &|pid| pid == 10, LIMITS).unwrap();
        assert!(
            s.fields
                .iter()
                .any(|f| f.pid == 10 && f.rect == Some([120, 300, 90, 20]))
        );
    }

    #[test]
    fn an_app_that_does_not_answer_or_is_too_large_is_not_read() {
        let mut bus = FakeBus::fixture();
        bus.nodes.remove(&obj(":1.5", "/name")); // still listed by its window
        assert_eq!(scan(&mut bus, &all, LIMITS).unwrap().unread, [10]);
        // No longer listed: it closed meanwhile, and the rest is read.
        bus.nodes
            .get_mut(&obj(":1.5", "/w"))
            .unwrap()
            .1
            .retain(|o| o.path != "/name");
        assert!(scan(&mut bus, &all, LIMITS).unwrap().unread.is_empty());
        let few = Limits { nodes: 2, ..LIMITS };
        assert_eq!(scan(&mut bus, &|pid| pid == 10, few).unwrap().unread, [10]);
        let late = Limits {
            total: Duration::ZERO,
            ..LIMITS
        };
        assert_eq!(scan(&mut bus, &all, late).unwrap().unread, [10, 20]);
    }

    #[test]
    fn covers_the_field_only_where_the_window_really_is() {
        let s = scan(&mut FakeBus::fixture(), &all, LIMITS).unwrap();
        let pw = PW.map(i64::from);
        let at = |rect| win(1, Some(10), rect);
        assert_eq!(field_boxes(&s, &[at(WINDOW)]).unwrap(), [pw]);
        // Under a title bar.
        assert_eq!(field_boxes(&s, &[at([102, 130, 396, 268])]).unwrap(), [pw]);
        // The app reports a scaled or window-relative place: all its windows.
        let moved = [900, 400, 400, 300];
        assert_eq!(field_boxes(&s, &[at(moved)]).unwrap(), [moved.map(i64::from)]);
        let scaled = [200, 200, 800, 600];
        assert_eq!(field_boxes(&s, &[at(scaled)]).unwrap(), [scaled.map(i64::from)]);
        // Minimized: nothing of it shows.
        let mut hidden = at(WINDOW);
        hidden.hidden = true;
        assert!(field_boxes(&s, &[hidden]).unwrap().is_empty());
        // Another pid (a sandbox), the same place; then no window at all.
        assert_eq!(field_boxes(&s, &[win(1, Some(77), WINDOW)]).unwrap(), [pw]);
        for windows in [vec![], vec![win(1, Some(77), moved)]] {
            assert!(field_boxes(&s, &windows).unwrap_err().starts_with(NOT_MASKED));
        }
    }

    #[test]
    fn an_unread_app_is_covered_whole_or_holds_the_frame() {
        let s = Scan {
            unread: vec![10],
            ..Default::default()
        };
        let windows = [win(1, Some(10), WINDOW), win(2, Some(20), [0, 0, 50, 50])];
        assert_eq!(field_boxes(&s, &windows).unwrap(), [WINDOW.map(i64::from)]);
        assert!(field_boxes(&s, &windows[1..]).unwrap_err().starts_with(NOT_MASKED));
    }

    #[test]
    fn the_picture_is_black_over_the_field_and_where_it_just_was() {
        let mut m = masker(FakeBus::fixture(), None);
        let windows = [win(1, Some(10), WINDOW)];
        let region = [50.0, 50.0, 500.0, 400.0];
        let paint = |m: &mut Masker, windows: &[X11Window]| {
            let mut c = Canvas::black(500, 400);
            c.rgb.fill(200);
            cover(&mut c, region, &m.boxes(windows, windows).unwrap());
            c
        };
        let px = |c: &Canvas, x: usize, y: usize| c.rgb[(y * 500 + x) * 3];
        let c = paint(&mut m, &windows);
        assert_eq!([px(&c, 60, 90), px(&c, 259, 113)], [0, 0]);
        assert_eq!([px(&c, 50, 90), px(&c, 60, 80), px(&c, 60, 125)], [200, 200, 200]);
        // The window closed: covered once more, then not.
        m.src = Box::new(FakeBus::default());
        assert_eq!(px(&paint(&mut m, &[]), 60, 90), 0);
        assert_eq!(px(&paint(&mut m, &[]), 60, 90), 200);
    }

    #[test]
    fn private_mode_looks_at_the_target_only() {
        let target = |start_time| TargetBinding { pid: 10, start_time };
        let mut other = win(2, Some(20), WINDOW);
        other.title = "My Bank".into();
        let windows = [win(1, Some(10), WINDOW), other];
        let mut m = masker(FakeBus::fixture(), Some(target(7)));
        assert_eq!(m.boxes(&windows, &windows).unwrap(), [PW.map(i64::from)]);
        // A reused pid is another app: nothing of it is read.
        let mut m = masker(FakeBus::fixture(), Some(target(8)));
        assert!(m.boxes(&windows, &windows).unwrap().is_empty());
    }

    #[test]
    fn wayland_holds_the_frame_while_a_password_field_shows() {
        let mut m = masker(FakeBus::fixture(), None);
        for _ in 0..2 {
            assert!(m.nothing_to_hide().unwrap_err().starts_with(NOT_MASKED));
        }
        m.src = Box::new(FakeBus::default());
        assert!(m.nothing_to_hide().is_err(), "the last picture may still show it");
        assert_eq!(m.nothing_to_hide(), Ok(()));
        let mut stuck = FakeBus::fixture();
        stuck.nodes.get_mut(&obj(":1.5", "/pw")).unwrap().0.role = 61;
        stuck.nodes.remove(&obj(":1.5", "/go"));
        m.src = Box::new(stuck);
        assert!(m.nothing_to_hide().unwrap_err().contains("did not answer"));
    }

    #[test]
    fn tells_whether_typing_goes_to_a_password_field() {
        assert_eq!(
            masker(FakeBus::fixture(), None).typing_secure(None),
            None,
            "nothing says"
        );
        let mut bus = FakeBus::fixture();
        focus(&mut bus, "/name");
        assert_eq!(masker(bus, None).typing_secure(Some(10)), Some(false));
        let mut bus = FakeBus::fixture();
        focus(&mut bus, "/w"); // the page around it says so too
        focus(&mut bus, "/pw");
        let mut m = masker(bus, None);
        assert_eq!(m.typing_secure(Some(10)), Some(true));
        assert_eq!(
            m.typing_secure(Some(999)),
            Some(true),
            "an app the bus knows by another pid"
        );
        assert_eq!(m.focused(), None, "no look yet");
        m.look().unwrap();
        assert_eq!(m.focused().unwrap().name, "Password");
        assert!(has_state(&showing(), state::SHOWING));
    }
}
