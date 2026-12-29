//! One client session with the brain: send frames and element tables, run the
//! brain's commands through the mode gate, answer confirmations and queries.
//!
//! Defaults are the safe ones: dry-run mode (plan, post nothing), full-screen
//! capture unless the user picks Private mode, confirmations denied by a
//! client without UI, Esc twice stops everything.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};

use crate::backend::{AxAction, Backends, NOT_MASKED, OpenKind, Opened, Place};
use crate::lines::{self, Line};
use crate::media::{self, MediaKind};
use crate::owner;
use crate::plan::{self, Mapping, PlannedEvent};
use crate::privacy::{self, CaptureScope, FrameGuard, TargetBinding};
use crate::protocol::*;
use crate::safety::{self, ConfirmPolicy, Decision, InputArbiter, Tolerance, UserEvent, UserEventKind};
use crate::transport::{Incoming, Transport};

#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// `client` in session.create, e.g. "airborne-windows/0.2".
    pub client_name: String,
    pub mode: Mode,
    pub scope: CaptureScope,
    pub drive_consent: bool,
    /// Background without Private mode: `open "Name"` moves the session to
    /// that app. One app at a time is seen and acted in, as before.
    pub follow: bool,
    /// Extra capabilities the app itself has (other agents, Live).
    pub extra: Vec<&'static str>,
    /// Pointer motion that counts as a takeover (Drive and dry-run).
    pub tolerance: Tolerance,
    pub confirm: ConfirmPolicy,
    /// `platform` in session.create (macos, windows, linux): the brain plans
    /// ctrl shortcuts on Windows and Linux. From the client name by default.
    pub platform: Option<String>,
    /// The token the launcher started the brain with. Set: `start` sends
    /// the owner proof and fails unless the brain proves the same token, so
    /// nothing is captured for a program that only holds the port.
    pub owner_token: Option<String>,
}

impl ClientConfig {
    pub fn new(client_name: &str) -> Self {
        ClientConfig {
            client_name: client_name.to_string(),
            mode: Mode::DryRun,
            scope: CaptureScope::FullScreen { display: 1 },
            drive_consent: false,
            follow: false,
            extra: Vec::new(),
            tolerance: Tolerance::default(),
            confirm: ConfirmPolicy::Deny,
            platform: platform_of(client_name).map(str::to_string),
            owner_token: None,
        }
    }
}

/// `start` with an owner token, when the brain did not prove it holds it.
pub const NOT_OURS: &str = "brain not verified: the program at the brain's address did not prove it is the brain \
     this launch started, so nothing was sent. Another program may hold the port; close Airborne and start it again";

/// The brain's close reason when it serves only the app that started it
/// (in the brain's server/__init__.py).
const OWNER_ONLY_REASON: &str = "serves only the app that started it";

/// Said instead of a bare close when another Airborne's brain holds the port.
pub const ANOTHER_AIRBORNE: &str = "another Airborne is running, and its brain serves only the Airborne that started it, \
     so this run sent nothing. Close that Airborne first (on Windows, the \"Airborne brain\" window on the taskbar), \
     then start Airborne again";

fn closed(reason: Option<String>) -> String {
    match reason {
        Some(r) => format!("brain closed the session: {r}"),
        None => "brain closed the session".into(),
    }
}

/// A session refused because another Airborne started the brain gets the
/// plain words; any other error stays as it is.
fn another_airborne(error: String) -> String {
    if error.contains(OWNER_ONLY_REASON) {
        ANOTHER_AIRBORNE.into()
    } else {
        error
    }
}

/// Drains the user's input since the last call (the OS monitor).
pub type UserMonitor = Box<dyn FnMut() -> Vec<UserEvent>>;

const KEEP_FRAMES: usize = 16;
/// Captures in a row that may be held back before the run ends.
const MAX_HELD: u32 = 5;
pub const PROTECTED: &str = "bad_command: this is a protected window (bank, payment, tax, wallet or password app). Ask the user to do this part";
/// A `type` line that would reach a password field, and does not carry the
/// user's confirmation of that line.
pub const SECURE_UNCONFIRMED: &str = "secure_field_unconfirmed";
/// How long the focus may take to follow a click or a Tab: before asking
/// where typing would go, wait until this long after the last input...
const FOCUS_SETTLE: Duration = Duration::from_millis(80);
/// ...but never longer than this for one line.
const FOCUS_SETTLE_MAX: Duration = Duration::from_millis(800);
const KEEP_TABLES: usize = 8;

const POINTER_REFUSAL_HINT: &str =
    "Background pointer input refused. Check that the requested point is inside the target window and unobstructed.";
const KEYBOARD_REFUSAL_HINT: &str = "Background keyboard/text input refused. Check that the target window is still open and the intended field is selected.";

struct InputRefusal {
    cmd_id: String,
    hint: &'static str,
}

/// Only attribute refusals when the plan identifies exactly one input family.
fn refusal_hint(events: &[plan::PlannedEvent]) -> Option<&'static str> {
    let (mut pointer, mut keys) = (false, false);
    for e in events {
        match e {
            plan::PlannedEvent::MouseMove { .. }
            | plan::PlannedEvent::MouseDown { .. }
            | plan::PlannedEvent::MouseUp { .. }
            | plan::PlannedEvent::Scroll { .. } => pointer = true,
            plan::PlannedEvent::KeyDown { .. }
            | plan::PlannedEvent::KeyUp { .. }
            | plan::PlannedEvent::Unicode { .. } => keys = true,
            plan::PlannedEvent::Sleep { .. } => {}
        }
    }
    match (pointer, keys) {
        (true, false) => Some(POINTER_REFUSAL_HINT),
        (false, true) => Some(KEYBOARD_REFUSAL_HINT),
        _ => None,
    }
}

/// Text cut after each run of tabs and line ends: what follows may reach
/// another field.
fn typed_parts(text: &str) -> Vec<&str> {
    let moves = |c: char| matches!(c, '\t' | '\n' | '\r');
    let mut parts = Vec::new();
    let (mut start, mut after_move) = (0, false);
    for (i, c) in text.char_indices() {
        if after_move && !moves(c) {
            parts.push(&text[start..i]);
            start = i;
        }
        after_move = moves(c);
    }
    parts.push(&text[start..]);
    parts
}

pub struct Client<T: Transport> {
    pub cfg: ClientConfig,
    t: T,
    b: Backends,
    started: Instant,
    ids: u64,
    pub session: Option<String>,
    seq: u32,
    frames: VecDeque<(u32, Mapping)>,
    guard: FrameGuard,
    /// Captures held back in a row (backend::NOT_MASKED).
    held: u32,
    tables: VecDeque<(String, Vec<AxElement>)>,
    last_table: Option<(Vec<AxElement>, [u32; 2])>,
    table_serial: u32,
    arbiter: InputArbiter,
    /// Commands not finished yet, the running one first.
    queue: VecDeque<WireCommand>,
    /// When the `wait` at the front of the queue is over.
    wake: Option<Instant>,
    /// The `open` at the front of the queue, while its window has not shown.
    opening: Option<String>,
    /// `open` moved the session and no picture of the new app went out yet.
    moved: bool,
    /// Results not sent yet.
    finished: Vec<CommandResult>,
    /// When the last input went out: the focus may still be moving.
    acted: Option<Instant>,
    stopped: bool,
    /// The OS user-input monitor (low-level hooks on Windows), polled between
    /// brain messages and before every command, so takeover and Esc twice
    /// fire while a batch runs.
    monitor: Option<UserMonitor>,
    /// Local-only notes (never sent to the brain or a model).
    pub log: Vec<String>,
    pub said: Vec<String>,
    pub labels: Vec<String>,
    pub results: Vec<CommandResult>,
    /// Local Windows diagnostics, kept separate from the session log and wire results.
    refusals: Vec<InputRefusal>,
    /// The confirmation the app is showing (ConfirmPolicy::Window).
    asking: Option<String>,
    /// Sees every event the brain sends, after the session acted on it (the
    /// app's window follows the task with it).
    pub tap: Option<Tap>,
    /// The agent's voice, PCM16 24 kHz mono (Live). Kept only while `tap` is set.
    pub voice: Vec<Vec<u8>>,
    audio_seq: u32,
}

pub type Tap = Box<dyn FnMut(&str)>;

impl<T: Transport> Client<T> {
    pub fn new(cfg: ClientConfig, t: T, b: Backends) -> Self {
        let guard = FrameGuard::new(&cfg.scope);
        Client {
            cfg,
            t,
            b,
            started: Instant::now(),
            ids: 0,
            session: None,
            seq: 0,
            frames: VecDeque::new(),
            guard,
            held: 0,
            tables: VecDeque::new(),
            last_table: None,
            table_serial: 0,
            arbiter: InputArbiter::new(),
            queue: VecDeque::new(),
            wake: None,
            opening: None,
            moved: false,
            finished: Vec::new(),
            acted: None,
            stopped: false,
            monitor: None,
            log: Vec::new(),
            said: Vec::new(),
            labels: Vec::new(),
            results: Vec::new(),
            refusals: Vec::new(),
            asking: None,
            tap: None,
            voice: Vec::new(),
            audio_seq: 0,
        }
    }

    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }

    fn send(&mut self, kind: &str, data: &impl Serialize) -> Result<(), String> {
        self.ids += 1;
        let text = encode(kind, self.session.as_deref(), self.now(), self.ids, data);
        self.t.send_text(text)
    }

    fn binding(&self) -> Option<TargetBinding> {
        self.cfg.scope.binding()
    }

    /// Send `session.create` and wait for `session.created`.
    pub fn start(&mut self, timeout: Duration) -> Result<SessionCreated, String> {
        let bound = self.binding().is_some();
        safety::check_drive_target(self.cfg.mode, bound, self.b.input.confines_drive())?;
        let mut modes = vec![Mode::DryRun];
        if self.cfg.mode != Mode::DryRun {
            modes.push(self.cfg.mode);
        }
        let target_app = match &self.cfg.scope {
            CaptureScope::Private { name, .. } => Some(name.clone()),
            CaptureScope::FullScreen { .. } => None,
        };
        let mut capabilities = vec![CAPABILITIES[0].to_string()];
        let can_open = self.b.input.can_open();
        self.cfg.follow &= can_open && self.cfg.mode == Mode::Background;
        if target_app.is_some() || self.cfg.follow {
            capabilities.push(CAPABILITIES[1].to_string()); // element tables need a bound target
        }
        if can_open {
            capabilities.push(CAN_OPEN.to_string());
        }
        capabilities.extend(self.cfg.extra.iter().map(|c| c.to_string()));
        self.arbiter.tolerance = self.cfg.tolerance;
        if self.cfg.follow {
            capabilities.push(FOLLOW.to_string());
        }
        // The brain uses the first display until the frame metadata arrives.
        let mut displays = self.b.capture.displays();
        if self.cfg.platform.as_deref() == Some("windows")
            && let CaptureScope::Private { display, .. } = self.cfg.scope
            && let Some(index) = displays.iter().position(|d| d.id == display)
        {
            displays[..=index].rotate_right(1);
        }
        let mut create = SessionCreate {
            client: self.cfg.client_name.clone(),
            displays,
            modes,
            mode: self.cfg.mode,
            input_backend: if self.cfg.mode.posts_nothing() {
                "dry-run".into()
            } else {
                self.b.input.name().into()
            },
            target_app,
            capabilities,
            drive_consent: (self.cfg.mode == Mode::Drive).then_some(self.cfg.drive_consent),
            platform: self.cfg.platform.clone(),
            owner_nonce: None,
            owner_proof: None,
        };
        let mut expected = None;
        if let Some(token) = &self.cfg.owner_token {
            let nonce = owner::random_hex()?;
            create.owner_proof = Some(owner::proof(token, owner::Role::App, &nonce));
            expected = Some(owner::proof(token, owner::Role::Brain, &nonce));
            create.owner_nonce = Some(nonce);
        }
        self.send(ev::SESSION_CREATE, &create)?;
        let deadline = Instant::now() + timeout;
        // The reason alone, or with a token: the brain is not ours, and why.
        let refused = |why: String| match expected {
            Some(_) => format!("{NOT_OURS} ({why})"),
            None => why,
        };
        // Until the brain proves the token, nothing it sends is acted on:
        // only session.created is read and every other event is dropped (no
        // command runs, no element table or confirmation reply goes out), as
        // in the Mac app. The same without a token: the user has not said yes
        // to that brain yet. A brain started with a token closes a session
        // that does not prove it; one that does not answer is no more ours.
        while Instant::now() < deadline {
            let text = match self.t.recv(deadline - Instant::now()) {
                Ok(None) | Ok(Some(Incoming::Binary(_))) => continue,
                Ok(Some(Incoming::Text(t))) => t,
                Ok(Some(Incoming::Closed)) => {
                    let why = closed(self.t.close_reason());
                    return Err(another_airborne(refused(why)));
                }
                Err(e) => return Err(another_airborne(refused(e))),
            };
            let Ok(BrainEvent::SessionCreated(c)) = BrainEvent::parse(&text) else {
                continue;
            };
            if let Some(expected) = &expected
                && !c.owner_proof.as_deref().is_some_and(|p| owner::matches(p, expected))
            {
                return Err(NOT_OURS.into());
            }
            self.handle(&BrainEvent::SessionCreated(c.clone()))?;
            return Ok(c);
        }
        Err(refused("no session.created from the brain".into()))
    }

    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.send(ev::INPUT_TEXT_APPEND, &json!({ "text": text }))
    }

    /// Any other client event of the protocol (`ev`).
    pub fn send_event(&mut self, kind: &str, data: &Value) -> Result<(), String> {
        self.send(kind, data)
    }

    /// Microphone audio: PCM16 24 kHz mono.
    pub fn send_audio(&mut self, pcm: &[u8]) -> Result<(), String> {
        self.audio_seq += 1;
        let frame = media::encode(MediaKind::AudioIn, self.now(), self.audio_seq, pcm);
        self.t.send_binary(frame)
    }

    /// The user's answer to a `ConfirmPolicy::Window` question. Counts once,
    /// for the question that is open, and never after a stop.
    pub fn answer(&mut self, confirm_id: &str, approved: bool) -> Result<bool, String> {
        if self.asking.as_deref() != Some(confirm_id) {
            return Ok(false);
        }
        self.asking = None;
        let approved = approved && !self.stopped;
        self.log.push(format!("confirm {approved}: answered in the app"));
        self.send(
            ev::CONFIRM_REPLY,
            &ConfirmReply {
                confirm_id: confirm_id.into(),
                approved,
            },
        )?;
        Ok(true)
    }

    /// Between tasks the app gives the screen and input back but keeps the
    /// conversation: real backends are swapped for idle ones, and new ones
    /// come with the next task. Old frames never map a new click.
    pub fn set_backends(&mut self, b: Backends) {
        self.release_input();
        self.b = b;
        self.frames.clear();
        self.queue.clear();
        self.wake = None;
        self.opening = None;
        self.held = 0;
        self.guard = FrameGuard::new(&self.cfg.scope);
    }

    /// The app's Stop button: the same as Esc twice.
    pub fn stop(&mut self) -> Result<(), String> {
        for t in [0.0, 0.1] {
            self.on_user_event(UserEvent {
                kind: UserEventKind::KeyDown { escape: true },
                tag: 0,
                t: f64::MAX / 4.0 + t,
                at: None,
            })?;
        }
        if !self.stopped {
            self.stopped = true;
            self.queue.clear();
            self.release_input();
        }
        Ok(())
    }

    /// Where a point of frame `seq` (or of the newest) is on the screen.
    pub fn on_screen(&self, seq: Option<u32>, x: i64, y: i64) -> Option<(f64, f64)> {
        let (_, m) = match seq {
            Some(n) => self.frames.iter().find(|(s, _)| *s == n)?,
            None => self.frames.back()?,
        };
        m.to_global(x, y).ok()
    }

    /// Capture and send one frame if the scope allows it, then the target's
    /// element table (Private mode). Returns whether a frame was sent.
    pub fn capture_once(&mut self) -> Result<bool, String> {
        if self.stopped || self.guard.tripped().is_some() {
            return Ok(false);
        }
        // Live layout first (#748): bounds, windows and input must agree
        // with the OS right now, not with startup coordinates.
        self.b.capture.refresh();
        let display = self.cfg.scope.display();
        let bounds = self.b.capture.display_bounds(display).ok_or("unknown display")?;
        let windows = self.b.capture.windows();
        let plan = match privacy::plan_capture(&self.cfg.scope, bounds, &windows) {
            Ok(p) => p,
            Err(why) => {
                self.log.push(format!("no frame: {why:?}"));
                return Ok(false);
            }
        };
        // Commands run in this same loop, so every input acknowledged so far
        // was posted before this instant and none during the grab.
        let captured = self.now();
        let frame = match self.b.capture.grab(display, &plan) {
            Ok(f) => {
                self.held = 0;
                f
            }
            // Never an unmasked frame. A passing failure skips this capture;
            // one that stays ends the run with its reason.
            Err(why) if why.starts_with(NOT_MASKED) && self.held < MAX_HELD => {
                self.held += 1;
                self.log.push(why);
                return Ok(false);
            }
            Err(why) => return Err(why),
        };
        if !self.guard.allow(frame.owner, self.b.probe.as_ref()) {
            self.log
                .push(format!("capture stopped: {}", self.guard.tripped().unwrap_or("guard")));
            return Ok(false);
        }
        self.seq += 1;
        let seq = self.seq;
        let size = [frame.width, frame.height];
        self.t
            .send_binary(media::encode(MediaKind::ScreenFrame, self.now(), seq, &frame.jpeg))?;
        let private = plan.keep.is_some();
        let meta = FrameMeta {
            seq,
            width: frame.width,
            height: frame.height,
            display,
            scale: frame.width as f64 / plan.region[2],
            changed_rect: None,
            region: private.then_some(plan.region),
            windows: plan.windows,
            captured: Some(captured),
        };
        self.send(ev::FRAME_META, &meta)?;
        self.frames.push_back((
            seq,
            Mapping {
                region: plan.region,
                frame: size,
            },
        ));
        while self.frames.len() > KEEP_FRAMES {
            self.frames.pop_front();
        }
        if let Some(target) = self.binding() {
            self.send_table(target, seq, plan.region, size)?;
        }
        self.report_state()?;
        Ok(true)
    }

    fn send_table(&mut self, target: TargetBinding, seq: u32, region: [f64; 4], size: [u32; 2]) -> Result<(), String> {
        let tree = if self.b.capture.protected(Place::App(target)) {
            Vec::new() // nothing in it is listed
        } else {
            self.b.ax.tree(target, region, size)?
        };
        let (elements, truncated) = privacy::element_table(&tree, target, size);
        if self.last_table.as_ref() == Some(&(elements.clone(), size))
            && let Some((table, _)) = self.tables.back()
        {
            let table = table.clone();
            return self.send(
                ev::AX_ELEMENTS,
                &AxElements {
                    table,
                    frame_seq: seq,
                    frame: size,
                    elements: None,
                    truncated: None,
                    unchanged: Some(true),
                },
            );
        }
        self.table_serial += 1;
        let table = format!("t{}", self.table_serial);
        self.tables.push_back((table.clone(), elements.clone()));
        while self.tables.len() > KEEP_TABLES {
            self.tables.pop_front();
        }
        self.last_table = Some((elements.clone(), size));
        self.send(
            ev::AX_ELEMENTS,
            &AxElements {
                table,
                frame_seq: seq,
                frame: size,
                elements: Some(elements),
                truncated: truncated.then_some(true),
                unchanged: None,
            },
        )
    }

    /// Receive and handle at most one message, and carry on after a `wait`
    /// that is over. Returns early when a `wait` ends before `timeout`.
    pub fn pump(&mut self, timeout: Duration) -> Result<Option<BrainEvent>, String> {
        let left = |t: Instant| t.saturating_duration_since(Instant::now());
        let timeout = self.wake.map_or(timeout, |t| timeout.min(left(t)));
        let text = match self.t.recv(timeout)? {
            // Only when nothing has arrived: a stop already sent comes first.
            None => return self.run_queue().map(|_| None),
            Some(Incoming::Binary(b)) => {
                if self.tap.is_some()
                    && let Ok((MediaKind::VoiceOut, _, _, pcm)) = media::decode(&b)
                {
                    self.voice.push(pcm.to_vec());
                }
                return Ok(None);
            }
            Some(Incoming::Closed) => return Err(closed(self.t.close_reason())),
            Some(Incoming::Text(t)) => t,
        };
        let event = BrainEvent::parse(&text)?;
        let done = self.handle(&event);
        if let Some(tap) = &mut self.tap {
            tap(&text);
        }
        done?;
        Ok(Some(event))
    }

    fn handle(&mut self, event: &BrainEvent) -> Result<(), String> {
        match event {
            BrainEvent::SessionCreated(c) => self.session = Some(c.session.clone()),
            BrainEvent::Label(l) => {
                if matches!(l.label.as_str(), "Paused" | "Listening") {
                    // The task ended. As on macOS, what is left never runs and
                    // nothing stays held; the brain forgets its holds here too.
                    self.queue.clear();
                    self.wake = None;
                    self.opening = None;
                    self.release_input();
                }
                self.labels.push(l.label.clone());
            }
            BrainEvent::Say(s) => self.said.push(s.text.clone()),
            BrainEvent::Error(e) => self.log.push(format!("brain error {}: {}", e.code, e.message)),
            BrainEvent::Commands(c) => {
                self.queue.extend(c.cmds.iter().cloned());
                self.run_queue()?;
            }
            BrainEvent::ConfirmRequest(r) => {
                if self.cfg.confirm == ConfirmPolicy::Window && !self.stopped {
                    self.asking = Some(r.confirm_id.clone());
                    return Ok(());
                }
                let approved = !self.stopped
                    && match self.cfg.confirm {
                        ConfirmPolicy::Window => false,
                        ConfirmPolicy::Approve => true,
                        ConfirmPolicy::Deny => false,
                        ConfirmPolicy::Ask => ask_confirm(&r.summary),
                    };
                self.log.push(format!("confirm {:?}: {}", approved, r.summary));
                self.send(
                    ev::CONFIRM_REPLY,
                    &ConfirmReply {
                        confirm_id: r.confirm_id.clone(),
                        approved,
                    },
                )?;
            }
            BrainEvent::AxQuery(q) => {
                // Only the bound target's elements; without one, nothing (no other app is read).
                let (elements, frame) = match (self.binding(), self.frames.back().map(|(_, m)| *m)) {
                    (Some(target), Some(m)) if !self.b.capture.protected(Place::App(target)) => {
                        let tree = self.b.ax.tree(target, m.region, m.frame)?;
                        (privacy::element_table(&tree, target, m.frame).0, Some(m.frame))
                    }
                    _ => (Vec::new(), None),
                };
                let app = match &self.cfg.scope {
                    CaptureScope::Private { name, .. } => Some(name.clone()),
                    CaptureScope::FullScreen { .. } => None,
                };
                self.send(
                    ev::AX_RESULT,
                    &AxResult {
                        query_id: q.query_id.clone(),
                        app,
                        elements,
                        frame,
                    },
                )?;
            }
            BrainEvent::TaskUpdated(_) | BrainEvent::Other(_) => {}
        }
        Ok(())
    }

    /// Run queued commands up to a `wait` that is not over, and send their
    /// results. It never sleeps: frames, queries and stop go on meanwhile.
    fn run_queue(&mut self) -> Result<(), String> {
        while let Some(c) = self.queue.front().cloned() {
            // The user moves first: a takeover or Esc twice since the last
            // command NACKs the rest, which then never run.
            if self.poll_user()? != Decision::Ignore {
                break;
            }
            if let Ok(Line::Wait { ms }) = lines::parse(&c.line)
                && !self.stopped
            {
                let now = Instant::now();
                if now < *self.wake.get_or_insert(now + Duration::from_millis(ms)) {
                    break;
                }
                self.wake = None;
            }
            let outcome = match lines::parse(&c.line) {
                Ok(Line::Open { target }) => match self.run_open(&c, &target) {
                    Ok(None) => {
                        self.opening = Some(c.cmd_id.clone());
                        break;
                    }
                    Ok(Some(done)) => Ok(done),
                    Err(e) => Err(e),
                },
                _ => self.run(&c),
            };
            self.opening = None;
            // The user took over while it ran: it was answered with the rest.
            if self.queue.front().is_none_or(|q| q.cmd_id != c.cmd_id) {
                break;
            }
            let result = self.result(&c, outcome);
            self.finished.push(result);
            self.queue.pop_front();
        }
        self.send_results()?;
        if std::mem::take(&mut self.moved) {
            // The brain plans on in the new app: show it without delay.
            self.capture_once()?;
        }
        Ok(())
    }

    fn send_results(&mut self) -> Result<(), String> {
        if self.finished.is_empty() {
            return Ok(());
        }
        let results = std::mem::take(&mut self.finished);
        self.results.extend(results.iter().cloned());
        self.send(ev::COMMAND_RESULTS, &CommandResults { results })
    }

    fn result(&self, c: &WireCommand, outcome: Result<Value, String>) -> CommandResult {
        let at = self.now();
        match outcome {
            Ok(observed) => CommandResult {
                cmd_id: c.cmd_id.clone(),
                ok: true,
                at,
                error: None,
                observed: Some(observed),
            },
            Err(error) => CommandResult {
                cmd_id: c.cmd_id.clone(),
                ok: false,
                at,
                error: Some(error),
                observed: None,
            },
        }
    }

    fn check_mode(&self, cmd_mode: Option<Mode>, bound: bool) -> Result<(), String> {
        let confined = self.b.input.confines_drive();
        safety::check_mode(self.cfg.mode, cmd_mode, self.cfg.drive_consent, bound, confined)
    }

    fn run(&mut self, c: &WireCommand) -> Result<Value, String> {
        if self.stopped {
            return Err("bad_command: stopped by the user".into());
        }
        let line = lines::parse(&c.line).map_err(|e| format!("bad_command: {e}"))?;
        if !line.posts_input() {
            return Ok(json!({ "via": "noop" }));
        }
        let target = self.binding();
        self.check_mode(c.mode, target.is_some())?;
        if line.is_element() {
            return self.run_element(c, &line);
        }
        if matches!(&line, Line::Release { key } if key == "all") {
            if self.cfg.mode == Mode::DryRun {
                return Ok(json!({ "via": "dry-run", "planned": ["release all"] }));
            }
            // The brain's own `release all` ends a drag where the pointer is.
            let released = self.release(false);
            return Ok(json!({ "via": "hid-events", "released": released }));
        }
        let seq = c.frame_seq.or(c.seq).ok_or("no_frame_mapping")?;
        let planned = self.frames.iter().find(|(s, _)| *s == seq).map(|(_, m)| *m);
        // Keys go to the app, not to a place in a picture: after `open` moved
        // the session they need none of the new app.
        let nowhere = Mapping {
            region: [0.0, 0.0, 1.0, 1.0],
            frame: [1, 1],
        };
        let keys = self.cfg.follow && matches!(line, Line::Type { .. } | Line::Press { .. });
        let mapping = planned.or(keys.then_some(nowhere)).ok_or("no_frame_mapping")?;
        let events = plan::plan(&line, &mapping)?;
        if self.cfg.mode == Mode::DryRun {
            let planned: Vec<String> = events.iter().map(ToString::to_string).collect();
            return Ok(json!({ "via": "dry-run", "planned": planned }));
        }
        if self.goes_to_protected(&events, target) {
            return Err(PROTECTED.into());
        }
        match self.post(c, &line, &events, target) {
            Ok(via) => Ok(json!({ "via": via })),
            Err(e) => {
                // Part of the events may have gone out: let go of anything
                // the agent still holds before reporting the failure.
                let released = self.release_input();
                if !released.is_empty() {
                    self.log.push(format!("released after a failed post: {released:?}"));
                }
                if self.cfg.platform.as_deref() == Some("windows")
                    && self.cfg.mode == Mode::Background
                    && e == "off_target_window"
                    && let Some(hint) = refusal_hint(&events)
                {
                    self.refusals.push(InputRefusal {
                        cmd_id: c.cmd_id.clone(),
                        hint,
                    });
                }
                Err(e)
            }
        }
    }

    /// Post one line. Text the user did not confirm goes out only while the
    /// element that takes it is not known to be a password field, whatever
    /// the brain decided; asked again after a Tab or a line end in it.
    fn post(
        &mut self,
        c: &WireCommand,
        line: &Line,
        events: &[PlannedEvent],
        target: Option<TargetBinding>,
    ) -> Result<&'static str, String> {
        let text = match line {
            Line::Type { text } if c.confirmed != Some(true) => text,
            _ => {
                self.acted = Some(Instant::now());
                return self.b.input.post(events, self.cfg.mode, target);
            }
        };
        let mut via = "";
        let mut patience = FOCUS_SETTLE_MAX;
        for (i, part) in typed_parts(text).into_iter().enumerate() {
            if let Some(t) = self.acted {
                let wait = FOCUS_SETTLE.saturating_sub(t.elapsed()).min(patience);
                std::thread::sleep(wait);
                patience -= wait;
            }
            if i > 0 && self.poll_user()? != Decision::Ignore {
                return Err("interrupted: user input while typing".into());
            }
            if self.b.ax.typing_secure(target) == Some(true) {
                return Err(SECURE_UNCONFIRMED.into());
            }
            self.acted = Some(Instant::now());
            let typed = [PlannedEvent::Unicode { text: part.into() }];
            via = self.b.input.post(&typed, self.cfg.mode, target)?;
        }
        Ok(via)
    }

    /// Pointer events count where they land, keys and text in the window that
    /// gets them. Letting go is always allowed.
    fn goes_to_protected(&self, events: &[PlannedEvent], target: Option<TargetBinding>) -> bool {
        let c = &self.b.capture;
        if target.is_some_and(|t| c.protected(Place::App(t))) {
            return events
                .iter()
                .any(|e| !matches!(e, PlannedEvent::KeyUp { .. } | PlannedEvent::MouseUp { .. }));
        }
        events.iter().any(|e| match e {
            PlannedEvent::MouseMove { x, y } => c.protected(Place::Point([*x, *y])),
            PlannedEvent::KeyDown { .. } | PlannedEvent::Unicode { .. } | PlannedEvent::MouseDown { .. } => {
                target.is_none() && c.protected(Place::Front)
            }
            _ => false,
        })
    }

    /// Let go of every key and button the agent holds (drive mode), as a stop
    /// does: a held mouse button goes back to where it went down first.
    /// Returns the names released; a failure is logged, never fatal.
    pub fn release_input(&mut self) -> Vec<String> {
        self.release(true)
    }

    fn release(&mut self, back: bool) -> Vec<String> {
        if self.cfg.mode.posts_nothing() {
            return Vec::new();
        }
        let res = if back {
            self.b.input.let_go()
        } else {
            self.b.input.release_all()
        };
        match res {
            Ok(names) => names,
            Err(e) => {
                self.log.push(format!("release failed: {e}"));
                Vec::new()
            }
        }
    }

    /// The OS user-input monitor, polled between brain messages and before
    /// every command.
    pub fn set_user_monitor(&mut self, monitor: UserMonitor) {
        self.monitor = Some(monitor);
    }

    /// Feed everything the user did since the last poll to the session.
    /// Returns the strongest decision (KillAll over Interrupt over Ignore).
    pub fn poll_user(&mut self) -> Result<Decision, String> {
        let events = match self.monitor.as_mut() {
            Some(m) => m(),
            None => return Ok(Decision::Ignore),
        };
        let mut strongest = Decision::Ignore;
        for e in events {
            match self.on_user_event(e)? {
                Decision::KillAll => strongest = Decision::KillAll,
                Decision::Interrupt if strongest == Decision::Ignore => strongest = Decision::Interrupt,
                _ => {}
            }
        }
        Ok(strongest)
    }

    /// `open "name"`: no input events. None: started, its window has not
    /// shown yet; asked again on the next turn of the queue. Dry-run only
    /// finds it. In Private mode only the shared app opens.
    fn run_open(&mut self, c: &WireCommand, name: &str) -> Result<Option<Value>, String> {
        if self.stopped {
            return Err("bad_command: stopped by the user".into());
        }
        let bound = self.binding().is_some() || self.cfg.follow;
        self.check_mode(c.mode, bound)?;
        let app = |s: &str| s.trim().to_lowercase().trim_end_matches(".exe").to_string();
        if let CaptureScope::Private { name: target, .. } = &self.cfg.scope
            && !self.cfg.follow
            && app(name) != app(target)
        {
            return Err("off_target_app".into());
        }
        let opened = if self.opening.as_ref() == Some(&c.cmd_id) {
            self.b.input.opened().transpose()?
        } else if self.cfg.mode == Mode::DryRun && !self.b.input.can_open() {
            return Ok(Some(json!({ "via": "dry-run", "planned": ["open"] })));
        } else {
            self.b.input.open(name, self.cfg.mode)?
        };
        let Some(o) = opened else { return Ok(None) };
        self.arrive(&o).map(Some)
    }

    /// The opened app has a window: work there from now on.
    fn arrive(&mut self, o: &Opened) -> Result<Value, String> {
        let kind = o.kind.as_str();
        let Some(app) = o.app else {
            return Ok(json!({ "via": "dry-run", "planned": ["open"], "open": kind }));
        };
        if self.b.capture.protected(Place::App(app)) {
            return Err(PROTECTED.into());
        }
        if !self.cfg.follow {
            if self.binding().is_some_and(|b| b != app) {
                return Err("off_target_app".into());
            }
            if self.binding().is_none() {
                // Its window may be on another display than the one shown.
                let display = self.display_of(app).unwrap_or(self.cfg.scope.display());
                if display != self.cfg.scope.display() {
                    self.look_at(CaptureScope::FullScreen { display });
                }
            }
            let mut done = json!({ "via": "open", "open": kind });
            if o.kind == OpenKind::App {
                done["opened_app"] = json!(o.name);
            }
            return Ok(done);
        }
        if self.binding() != Some(app) {
            let display = self
                .display_of(app)
                .ok_or("open_failed: its window is hidden or minimized")?;
            self.release_input();
            self.b.capture.retarget(app);
            self.look_at(CaptureScope::Private {
                display,
                binding: app,
                name: o.name.clone(),
            });
            self.moved = true;
        }
        let CaptureScope::Private { name, .. } = &self.cfg.scope else {
            return Err("open_failed: no window".into());
        };
        Ok(json!({ "via": "open", "open": kind, "target_app": name }))
    }

    fn display_of(&mut self, app: TargetBinding) -> Option<u32> {
        self.b.capture.refresh();
        privacy::private_display(app, &self.b.capture.displays(), &self.b.capture.windows())
    }

    /// Nothing seen before maps a click or an element any more.
    fn look_at(&mut self, scope: CaptureScope) {
        self.guard = FrameGuard::new(&scope);
        self.cfg.scope = scope;
        self.frames.clear();
        self.tables.clear();
        self.last_table = None;
        self.held = 0;
    }

    fn run_element(&mut self, c: &WireCommand, line: &Line) -> Result<Value, String> {
        let target = self.binding().ok_or("no_target_app")?;
        if self.b.capture.protected(Place::App(target)) {
            return Err(PROTECTED.into());
        }
        let r = c.element.as_ref().ok_or("bad_command: element line without a table")?;
        let n = match line {
            Line::PressElement { n } | Line::TypeElement { n, .. } | Line::FocusElement { n } => *n,
            _ => unreachable!(),
        };
        if n != r.n {
            return Err("bad_command: element id differs from the table reference".into());
        }
        let (_, table) = self.tables.iter().find(|(t, _)| *t == r.table).ok_or("stale_target")?;
        let el = table.iter().find(|e| e.n == Some(n)).cloned().ok_or("stale_target")?;
        // Re-read: the element must still be there with the same role, name and frame.
        let m = self.frames.back().map(|(_, m)| *m).ok_or("no_frame_mapping")?;
        let tree = self.b.ax.tree(target, m.region, m.frame)?;
        let (now, _) = privacy::element_table(&tree, target, m.frame);
        let same = |e: &AxElement| {
            e.role == el.role
                && (
                    e.title.as_ref(),
                    e.label.as_ref(),
                    e.placeholder.as_ref(),
                    e.id.as_ref(),
                ) == (
                    el.title.as_ref(),
                    el.label.as_ref(),
                    el.placeholder.as_ref(),
                    el.id.as_ref(),
                )
                && (e.x - el.x).abs() <= 1
                && (e.y - el.y).abs() <= 1
                && (e.w - el.w).abs() <= 1
                && (e.h - el.h).abs() <= 1
        };
        // A password field is never listed, so this one became one since.
        if matches!(line, Line::TypeElement { .. })
            && c.confirmed != Some(true)
            && !self.cfg.mode.posts_nothing()
            && privacy::secure_at(&tree, target, [el.x, el.y, el.w, el.h])
        {
            return Err(SECURE_UNCONFIRMED.into());
        }
        let current = now.into_iter().find(same).ok_or("stale_target")?;
        let action = match line {
            Line::PressElement { .. } => AxAction::Press,
            Line::FocusElement { .. } => AxAction::Focus,
            Line::TypeElement { text, .. } => AxAction::Insert(text.clone()),
            _ => unreachable!(),
        };
        if current.enabled == Some(false) && action != AxAction::Focus {
            return Err("element_disabled".into());
        }
        // Background mode must not steal foreground focus (#747): a Focus
        // action (or Press on a text field, which focuses) is refused
        // recoverably so the planner can use coordinates or ask for Drive.
        // Dry-run above already planned it without posting anything.
        if self.cfg.mode == Mode::Background
            && (matches!(action, AxAction::Focus)
                || (matches!(action, AxAction::Press)
                    && matches!(current.role.as_str(), "field" | "combobox" | "document")))
        {
            return Err(
                "background_focus: focusing would steal the foreground in Background mode; use coordinates or Drive mode"
                    .into(),
            );
        }
        let read_back = json!({ "role": current.role, "title": current.title, "label": current.label });
        if self.cfg.mode == Mode::DryRun {
            let verb = match action {
                AxAction::Press => "press",
                AxAction::Focus => "focus",
                AxAction::Insert(_) => "insert",
            };
            return Ok(json!({ "via": "dry-run", "planned": [format!("ax {verb} #{n}")], "element": read_back }));
        }
        self.acted = Some(Instant::now());
        let via = self.b.ax.act(target, &current, &action)?;
        Ok(json!({ "via": via, "element": read_back }))
    }

    /// Feed one user input event from the OS monitor. Esc twice stops the
    /// session for good; other user input NACKs what is in flight.
    ///
    /// Takeover follows the macOS client: it applies while commands are in
    /// flight or the agent holds a key or button, and not in background or
    /// guide mode (the user keeps working elsewhere there). Esc twice applies
    /// in every mode. Both let go of whatever the agent holds.
    pub fn on_user_event(&mut self, e: UserEvent) -> Result<Decision, String> {
        let interrupts = !matches!(self.cfg.mode, Mode::Background | Mode::Guide);
        let busy = interrupts && (!self.queue.is_empty() || !self.b.input.held().is_empty());
        let d = self.arbiter.observe(e, busy);
        let scope = match d {
            Decision::Ignore => return Ok(d),
            Decision::Interrupt => NackScope::UserInput,
            Decision::KillAll => {
                self.stopped = true;
                NackScope::Escape
            }
        };
        let released = self.release_input();
        self.wake = None;
        let cmd_ids: Vec<String> = self.queue.drain(..).map(|c| c.cmd_id).collect();
        let at = self.now();
        self.finished.extend(cmd_ids.iter().map(|id| CommandResult {
            cmd_id: id.clone(),
            ok: false,
            at,
            error: Some("bad_command: interrupted by the user".into()),
            observed: None,
        }));
        let nack = InputNack {
            scope,
            cmd_ids,
            released,
        };
        self.send(ev::INPUT_NACK, &nack)?;
        self.send_results()?;
        Ok(d)
    }

    /// After every picture: where typing would go now. The brain counts a
    /// report only when it names the last command, so it is sent each time,
    /// and between pictures when those take long.
    pub fn report_state(&mut self) -> Result<(), String> {
        let target = self.binding();
        if self.cfg.mode.posts_nothing() || target.is_some_and(|t| self.b.capture.protected(Place::App(t))) {
            return Ok(());
        }
        let Some(now) = self.b.ax.state(target) else {
            return Ok(());
        };
        let focus = now.field.map(|title| brain::AxFocus {
            role: "field".into(),
            title,
            context: None,
            secure: now.secure.then_some(true),
            after_cmd: self.results.last().map(|r| r.cmd_id.clone()),
        });
        let [x, y] = now.pointer;
        // The whole screen is shared: the front app's name says nothing more.
        // The brain picks the user's own notes for that app with it.
        let front = match &self.cfg.scope {
            CaptureScope::FullScreen { .. } => now.front_name,
            scope => privacy::frontmost_for_wire(now.front, scope),
        };
        self.send_focus(self.b.input.held(), Point { x, y }, front, focus)
    }

    /// `client.state` with the pointer and held keys. `frontmost` is the
    /// frontmost app instance; only the target's name is ever sent.
    pub fn send_state(
        &mut self,
        held: Vec<String>,
        pointer: Point,
        frontmost: Option<TargetBinding>,
    ) -> Result<(), String> {
        self.send_focus(
            held,
            pointer,
            privacy::frontmost_for_wire(frontmost, &self.cfg.scope),
            None,
        )
    }

    fn send_focus(
        &mut self,
        held: Vec<String>,
        pointer: Point,
        frontmost_app: Option<String>,
        ax_focus: Option<brain::AxFocus>,
    ) -> Result<(), String> {
        let state = ClientState {
            held,
            frontmost_app,
            pointer,
            drive_consent: (self.cfg.mode == Mode::Drive).then_some(self.cfg.drive_consent),
            ax_focus,
        };
        self.send(ev::CLIENT_STATE, &state)
    }

    /// The CLI prints these once at exit, after releasing input.
    pub fn refusal_hints(&self) -> impl Iterator<Item = String> + '_ {
        self.refusals.iter().map(|r| format!("{}: {}", r.cmd_id, r.hint))
    }
}

/// Exit, an error or a panic: never leave a key or button down.
impl<T: Transport> Drop for Client<T> {
    fn drop(&mut self) {
        let _ = self.release_input();
    }
}

/// Ask once in the terminal. A closed stdin or any answer other than yes denies.
fn ask_confirm(summary: &str) -> bool {
    use std::io::{self, Write};
    let mut out = io::stdout();
    let _ = writeln!(out, "Airborne wants to: {summary}");
    let _ = write!(out, "Allow this once? [y/N] ");
    let _ = out.flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_hint_needs_one_unambiguous_input_family() {
        use crate::lines::parse;
        use crate::plan::plan;
        let m = Mapping {
            region: [0.0, 0.0, 10.0, 10.0],
            frame: [10, 10],
        };
        let planned = |l: &str| plan(&parse(l).unwrap(), &m).unwrap();
        assert_eq!(refusal_hint(&planned("click 1 1")), Some(POINTER_REFUSAL_HINT));
        assert_eq!(refusal_hint(&planned(r#"type "x""#)), Some(KEYBOARD_REFUSAL_HINT));
        assert_eq!(refusal_hint(&planned("press a")), Some(KEYBOARD_REFUSAL_HINT));
        assert_eq!(refusal_hint(&planned("wait 10")), None, "sleeps only");
        assert_eq!(refusal_hint(&[]), None, "nothing to post");
        let mixed = [planned("click 1 1"), planned("press a")].concat();
        assert_eq!(refusal_hint(&mixed), None, "both families: no guess");
    }
}
