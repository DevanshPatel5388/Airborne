//! The OS seams. Each client implements these for its platform; `fakes`
//! implements them for tests on any OS.

use crate::plan::PlannedEvent;
use crate::privacy::{AxNode, CapturePlan, ProcessProbe, TargetBinding, WindowInfo};
use crate::protocol::{AxElement, DisplayInfo, Mode};

/// One encoded frame.
#[derive(Debug, Clone)]
pub struct Frame {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The process the pixels came from: Some(binding) for a Private-mode
    /// frame built only from that process's windows, None for full screen.
    pub owner: Option<TargetBinding>,
}

pub trait Capture {
    /// Re-read the display layout before bounds are used for a frame
    /// (#748). Default: no-op for backends that already read live
    /// coordinates (X11) or cannot change (portal snapshots). The session
    /// calls this at the top of every capture cycle.
    fn refresh(&mut self) {}
    /// Private mode moves to another app (`open` in Background).
    fn retarget(&mut self, _target: TargetBinding) {}
    fn displays(&self) -> Vec<DisplayInfo>;
    /// `[x, y, w, h]` of a display in global points.
    fn display_bounds(&self, display: u32) -> Option<[f64; 4]>;
    /// Top-level windows with their owning process (for Private mode).
    fn windows(&self) -> Vec<WindowInfo>;
    /// Capture what `plan` allows: its region, masked to `plan.keep` when set.
    /// Windows: Windows.Graphics.Capture (per window in Private mode).
    /// Linux: X11 per-window capture, or the ScreenCast portal on Wayland.
    fn grab(&mut self, display: u32, plan: &CapturePlan) -> Result<Frame, String>;
    /// Whether that place belongs to a bank, payment, tax, wallet or password
    /// manager window (`hide::protected`), as of the last frame.
    fn protected(&self, _place: Place) -> bool {
        false
    }
}

/// Where input would go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    /// The window in front: keys and typing.
    Front,
    /// The topmost window at a global point: the pointer.
    Point([f64; 2]),
    /// Any window of this app instance (Private mode).
    App(TargetBinding),
}

/// A `grab` error that starts with this means private areas could not be
/// found: no frame is sent and the next capture tries again.
pub const NOT_MASKED: &str = "frame held: ";

#[derive(Debug, Clone, PartialEq)]
pub enum AxAction {
    Press,
    Focus,
    Insert(String),
}

/// What an `open` opened (`observed.open`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenKind {
    App,
    Folder,
    Url,
}

impl OpenKind {
    pub fn as_str(self) -> &'static str {
        match self {
            OpenKind::App => "app",
            OpenKind::Folder => "folder",
            OpenKind::Url => "url",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    pub kind: OpenKind,
    /// The app's name, for the user and the brain.
    pub name: String,
    /// The app whose window shows it. None in dry-run.
    pub app: Option<TargetBinding>,
}

/// What the gate needs to know before a key goes out.
#[derive(Debug, Clone, PartialEq)]
pub struct AppState {
    /// The front app instance.
    pub front: Option<TargetBinding>,
    /// Its name; None for a bank or password app.
    pub front_name: Option<String>,
    pub pointer: [f64; 2],
    /// Name of the text field typing goes to. None: something else has
    /// focus, or it cannot be read (the gate asks).
    pub field: Option<String>,
    /// That field is a password field.
    pub secure: bool,
}

pub trait Accessibility {
    /// None: this client does not report it.
    fn state(&mut self, _target: Option<TargetBinding>) -> Option<AppState> {
        None
    }
    /// Is the element that typing would reach now a password field? None:
    /// this client cannot tell. No default, so each backend has to answer;
    /// the session refuses an unconfirmed `type` line on `Some(true)`.
    fn typing_secure(&mut self, target: Option<TargetBinding>) -> Option<bool>;
    /// The bound target's accessibility tree, rects in pixels of the frame
    /// that shows `region` at `frame` size. Reads only that process.
    /// Windows: UI Automation. Linux: AT-SPI.
    fn tree(&mut self, target: TargetBinding, region: [f64; 4], frame: [u32; 2]) -> Result<Vec<AxNode>, String>;
    /// Act on an element without the pointer (invoke, focus, set value).
    /// Returns the `observed.via` value: ax-press, ax-focus, ax-insert, ax-value.
    fn act(&mut self, target: TargetBinding, element: &AxElement, action: &AxAction) -> Result<&'static str, String>;
}

pub trait Input {
    /// `input_backend` in session.create.
    fn name(&self) -> &'static str;
    /// Does Drive input stay inside `target` when one is given: every event
    /// that would land in another app is refused? No default, so each backend
    /// has to answer; false refuses Drive in Private mode.
    fn confines_drive(&self) -> bool;
    /// Post events. Background mode delivers to `target` only (no pointer
    /// takeover); drive mode posts system input. Returns `observed.via`.
    fn post(
        &mut self,
        events: &[PlannedEvent],
        mode: Mode,
        target: Option<TargetBinding>,
    ) -> Result<&'static str, String>;
    /// Can `open "name"` start apps here?
    fn can_open(&self) -> bool {
        false
    }
    /// Open or bring forward an app, a folder or a web link. Dry-run only
    /// finds it. None: started, its window has not shown; ask `opened`.
    fn open(&mut self, _name: &str, _mode: Mode) -> Result<Option<Opened>, String> {
        Err("bad_command: this client cannot open apps or folders yet".into())
    }
    /// The window `open` is waiting for, once it shows; Err when it never does.
    fn opened(&mut self) -> Option<Result<Opened, String>> {
        None
    }
    /// Keys and buttons the agent holds down now (`plan::Held::names`). A
    /// backend that posts system input tracks them, leaves them out of its
    /// "user holds a modifier" check, and lets go of them in `release_all`.
    fn held(&self) -> Vec<String> {
        Vec::new()
    }
    /// Let go of everything the agent holds; returns what was released. The
    /// session calls it on Esc twice, user takeover, a failed post, `release
    /// all` and exit. A backend whose post fails part way through also
    /// releases before returning the error.
    fn release_all(&mut self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    /// Let go as a stop does (Esc twice, takeover, a failed post, exit): a
    /// held mouse button first goes back to where it went down
    /// (`Held::let_go_events`), so the control it was dragged onto does not
    /// fire. Backends that hold a button override it.
    fn let_go(&mut self) -> Result<Vec<String>, String> {
        self.release_all()
    }
}

/// Every OS seam a client needs, boxed so the session is OS-neutral.
pub struct Backends {
    pub capture: Box<dyn Capture>,
    pub ax: Box<dyn Accessibility>,
    pub input: Box<dyn Input>,
    pub probe: Box<dyn ProcessProbe>,
}
