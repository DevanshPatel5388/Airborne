//! The thread that talks to the brain. It starts the brain, runs one task at
//! a time and reports to the window with [`Out`]. The screen is captured and
//! the user's input watched only while a task runs; between tasks the
//! connection stays (so "now open it" still knows what "it" is) with idle
//! backends that can see and do nothing.

use std::any::Any;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use airborne_client_core::backend::{Backends, Capture, Frame, NOT_MASKED, Place};
use airborne_client_core::disclosure;
use airborne_client_core::fakes;
use airborne_client_core::lines::{self, Line};
use airborne_client_core::privacy::{CapturePlan, CaptureScope, TargetBinding, WindowInfo, private_display};
use airborne_client_core::protocol::{AGENTS, AGENTS_OFF, DisplayInfo, Mode, ev};
use airborne_client_core::safety::{ConfirmPolicy, Tolerance};
use airborne_client_core::session::UserMonitor;
use airborne_client_core::transport::WsTransport;
use airborne_client_core::{Client, ClientConfig};
use serde_json::{Value, json};

use crate::buddy::{Pt, Shape};
use crate::data::Settings;

/// A request of another agent (`agent.request`).
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub id: String,
    /// It asked for a plan only.
    pub dry_run: bool,
}

pub enum Cmd {
    /// The settings a brain or task started from now on uses.
    Settings(Box<Settings>),
    /// Start (or restart) the brain now, so the first task does not wait.
    Connect,
    Run {
        text: String,
        memory: String,
        /// Asked by another agent, not typed here.
        agent: Option<Asked>,
    },
    /// Another agent's request that does not start, and why.
    Refuse(String, String),
    /// Live: the microphone stays open and the agent answers as you talk.
    Live(bool, String),
    TalkStart {
        memory: String,
    },
    /// PCM16 24 kHz mono.
    Audio(Vec<u8>),
    TalkEnd,
    Insert(String),
    Answer(String, bool),
    Stop,
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// "off", "starting", "ready" or "failed", with the reason.
    Brain(&'static str, String),
    /// For this model, the hosts of the user's own model servers that are
    /// not on this PC, as the brain reported them. None: it did not say.
    RemoteHosts(String, Option<Vec<String>>),
    /// A task (or a recording) began: the screen is being shared from now.
    Began {
        app: String,
    },
    /// A brain event as it came, for the window's model.
    Event(String),
    /// He flies there while the gate decides.
    Preview(Pt),
    /// The previewed line was withdrawn.
    Withdrawn,
    /// This line was refused or failed here: its step is no success.
    Failed(String),
    /// A line ran at this point.
    Acted(Pt),
    /// Guide mode shows something there.
    Point(Pt, String),
    Draw(Shape, f64),
    /// The live model speaks: PCM16 24 kHz mono.
    Voice(Vec<u8>),
    /// The task is over: nothing is shared any more. The reason when it
    /// ended because of a problem.
    Ended(Option<String>),
    /// The user pressed Esc twice or Stop.
    Stopped,
}

/// The brain this app started; dropping `keep` stops it.
pub struct Brain {
    pub url: String,
    pub token: Option<String>,
    pub keep: Box<dyn Any>,
}

/// The operating system, so all of this is tested on any OS. Lives on the
/// worker's thread.
pub trait Host {
    fn start_brain(&mut self, s: &Settings) -> Result<Brain, String>;
    /// The app the user worked in before opening Airborne.
    fn front_app(&mut self) -> Option<(TargetBinding, String)>;
    fn find_app(&mut self, name: &str) -> Result<TargetBinding, String>;
    /// The display the pointer is on.
    fn display(&mut self, displays: &[DisplayInfo]) -> u32;
    fn backends(&mut self, target: Option<TargetBinding>, background: bool) -> Result<Backends, String>;
    fn monitor(&mut self) -> Result<UserMonitor, String>;
}

const FRAME_EVERY: Duration = Duration::from_millis(400);
/// Where typing would go, between two pictures.
const STATE_EVERY: Duration = Duration::from_millis(250);
/// Between two tries to be reachable for other agents.
const DOOR_EVERY: Duration = Duration::from_secs(3);
/// A recording nothing came of, or a request the brain never took up.
const QUIET: Duration = Duration::from_secs(40);
/// The brain has its own step and time limits; this only ends a lost one.
const LONGEST: Duration = Duration::from_secs(20 * 60);

/// Sees nothing, does nothing: what a parked session holds.
struct NoCapture(Vec<DisplayInfo>);

impl Capture for NoCapture {
    fn displays(&self) -> Vec<DisplayInfo> {
        self.0.clone()
    }
    fn display_bounds(&self, _: u32) -> Option<[f64; 4]> {
        None
    }
    fn windows(&self) -> Vec<WindowInfo> {
        Vec::new()
    }
    fn grab(&mut self, _: u32, _: &CapturePlan) -> Result<Frame, String> {
        Err("no task is running".into())
    }
    fn protected(&self, _: Place) -> bool {
        true
    }
}

fn idle_backends() -> Backends {
    Backends {
        capture: Box::new(NoCapture(vec![DisplayInfo {
            id: 1,
            width_pt: 1920.0,
            height_pt: 1080.0,
            scale: 1.0,
            origin: [0.0, 0.0],
        }])),
        ..fakes::backends(None).0
    }
}

struct Conn {
    c: Client<WsTransport>,
    /// The mode, and whether `open` may move the task to another app.
    key: (Mode, bool),
    /// Only there so other agents can ask; it never saw a screen.
    door: bool,
    events: Rc<RefCell<VecDeque<String>>>,
    memory: String,
    /// Results already looked at.
    judged: usize,
}

#[derive(Default)]
struct Task {
    started: Option<Instant>,
    /// The brain took it up, so its end is a real end.
    seen: bool,
    talking: bool,
    live: bool,
    /// Live ended by itself, with the reason.
    live_over: Option<Option<String>>,
    open: Vec<String>,
    frame_at: Option<Instant>,
    frame_cost: Duration,
    state_at: Option<Instant>,
    /// Points of commands on their way: cmd_id and where.
    points: Vec<(String, Pt)>,
}

pub struct Worker<H: Host> {
    pub host: H,
    out: Box<dyn Fn(Out)>,
    /// Counts Stop presses, so one that lands while a task is still being
    /// set up stops it before anything is captured.
    stops: Arc<AtomicU64>,
    settings: Settings,
    brain: Option<(Brain, (String, String, String))>,
    conn: Option<Conn>,
    task: Option<Task>,
    /// The agent waiting to hear which task its request became.
    asked: Option<String>,
    /// Answers to other agents, sent on the next connection there is.
    replies: Vec<Value>,
    door_at: Option<Instant>,
}

impl<H: Host> Worker<H> {
    pub fn new(host: H, settings: Settings, stops: Arc<AtomicU64>, out: Box<dyn Fn(Out)>) -> Self {
        Worker {
            host,
            out,
            stops,
            settings,
            brain: None,
            conn: None,
            task: None,
            asked: None,
            replies: Vec::new(),
            door_at: None,
        }
    }

    /// Until `Quit` or the window is gone.
    pub fn run(mut self, rx: Receiver<Cmd>) {
        loop {
            let wait = match (&self.conn, &self.task) {
                (Some(_), _) => Duration::ZERO, // `pump` waits instead
                _ => Duration::from_millis(250),
            };
            let mut next = match rx.recv_timeout(wait) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            while let Some(cmd) = next {
                if matches!(cmd, Cmd::Quit) {
                    self.end(None);
                    return;
                }
                self.take(cmd);
                next = rx.try_recv().ok();
            }
            self.step();
            self.agents();
        }
    }

    fn tell(&self, o: Out) {
        (self.out)(o);
    }

    fn take(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Settings(s) => {
                let restart = s.brain_key() != self.settings.brain_key();
                if s.agents != self.settings.agents && self.task.is_none() {
                    self.conn = None; // it says anew whether agents may ask
                }
                self.settings = *s;
                // A running brain follows the new model at once; a brain that
                // was never started waits for the first request.
                if restart && self.task.is_none() && self.brain.is_some() {
                    let _ = self.ensure_brain();
                }
            }
            Cmd::Connect => {
                self.conn = None;
                self.brain = None;
                let _ = self.ensure_brain();
            }
            Cmd::Refuse(id, why) => self.replies.push(json!({ "request_id": id, "error": why })),
            Cmd::Live(true, memory) => {
                if self.task.is_none() {
                    self.begin(&memory, false);
                }
                if let Some(t) = &mut self.task {
                    t.live = true;
                    t.talking = false;
                }
                let speak = self.settings.speak_replies;
                self.send(ev::LIVE_START, json!({ "speak": speak }));
            }
            Cmd::Live(false, _) => {
                if self.task.as_ref().is_some_and(|t| t.live) {
                    self.send(ev::LIVE_STOP, json!({}));
                    self.end(None);
                }
            }
            Cmd::Run { text, memory, agent } => {
                if let Some(a) = agent {
                    if self.task.is_some() {
                        let busy = "Airborne is busy with another task. Try again when it is done.";
                        return self.take(Cmd::Refuse(a.id, busy.into()));
                    }
                    self.asked = Some(a.id);
                    self.begin(&memory, a.dry_run);
                    // Not the user's own words: never remembered as theirs.
                    return self.send(ev::INPUT_TEXT_APPEND, json!({ "text": text, "replay": true }));
                }
                if self.task.is_none() {
                    self.begin(&memory, false);
                }
                // While a task runs, more text goes to the same task, as on the Mac.
                self.send(ev::INPUT_TEXT_APPEND, json!({ "text": text }));
            }
            Cmd::TalkStart { memory } => {
                if self.task.is_none() {
                    self.begin(&memory, false);
                }
                if let Some(t) = &mut self.task {
                    t.talking = true;
                }
            }
            Cmd::Audio(pcm) => {
                if self.task.as_ref().is_some_and(|t| t.talking || t.live)
                    && let Some(Err(e)) = self.conn.as_mut().map(|c| c.c.send_audio(&pcm))
                {
                    self.lost(e);
                }
            }
            Cmd::TalkEnd => {
                if let Some(t) = &mut self.task
                    && std::mem::take(&mut t.talking)
                {
                    self.send(ev::INPUT_AUDIO_END, json!({}));
                }
            }
            Cmd::Insert(text) => {
                if self.task.is_none() {
                    self.begin("", false);
                }
                self.send(ev::ANSWER_INSERT, json!({ "text": text }));
            }
            Cmd::Answer(id, yes) => {
                if let Some(Err(e)) = self.conn.as_mut().map(|c| c.c.answer(&id, yes)) {
                    self.lost(e);
                }
            }
            Cmd::Stop => {
                if self.task.is_some() {
                    if let Some(c) = &mut self.conn {
                        let _ = c.c.stop();
                    }
                    self.tell(Out::Stopped);
                    self.drop_conn();
                    self.task = None;
                    self.over(Some("The user stopped it."));
                    self.tell(Out::Ended(None));
                }
            }
            Cmd::Quit => {}
        }
    }

    fn send(&mut self, kind: &str, data: Value) {
        if self.task.is_none() {
            return; // it did not start; the reason was told
        }
        if let Some(Err(e)) = self.conn.as_mut().map(|c| c.c.send_event(kind, &data)) {
            self.lost(e);
        }
    }

    fn ensure_brain(&mut self) -> Result<(), String> {
        let key = self.settings.brain_key();
        if self.brain.as_ref().is_some_and(|(_, k)| *k == key) {
            return Ok(());
        }
        self.conn = None;
        self.brain = None;
        self.tell(Out::Brain("starting", String::new()));
        match self.host.start_brain(&self.settings) {
            Ok(b) => {
                self.brain = Some((b, key));
                self.tell(Out::Brain("ready", String::new()));
                Ok(())
            }
            Err(e) => {
                self.tell(Out::Brain("failed", e.clone()));
                Err(e)
            }
        }
    }

    /// The agent that asked hears why its request became no task.
    fn over(&mut self, why: Option<&str>) {
        if let Some(id) = self.asked.take() {
            let why = why
                .filter(|w| !w.is_empty())
                .unwrap_or("Airborne did not take the request.");
            let why: String = why.chars().take(400).collect();
            self.replies.push(json!({ "request_id": id, "error": why }));
        }
    }

    /// Between tasks: be reachable for other agents when the user allows it,
    /// and send them their answers.
    fn agents(&mut self) {
        let wanted = self.settings.agents || !self.replies.is_empty();
        if self.conn.is_none()
            && self.task.is_none()
            && wanted
            && self.brain.is_some()
            && self.settings.consented()
            && self.door_at.is_none_or(|t| t.elapsed() > DOOR_EVERY)
        {
            self.door_at = Some(Instant::now());
            let scope = CaptureScope::FullScreen { display: 1 };
            if let Ok(c) = self.connect((Mode::DryRun, false), scope, idle_backends()) {
                self.conn = Some(Conn { door: true, ..c });
                self.door_at = None;
            }
        }
        if let Some(c) = &mut self.conn {
            for r in std::mem::take(&mut self.replies) {
                let _ = c.c.send_event(ev::AGENT_REPLY, &r);
            }
        }
    }

    fn begin(&mut self, memory: &str, dry_run: bool) {
        if let Err(e) = self.try_begin(memory, dry_run) {
            self.drop_conn();
            self.task = None;
            self.over(Some(if e.is_empty() { "The user stopped it." } else { &e }));
            if e.is_empty() {
                self.tell(Out::Stopped);
            }
            self.tell(Out::Ended((!e.is_empty()).then_some(e)));
        }
    }

    fn try_begin(&mut self, memory: &str, dry_run: bool) -> Result<(), String> {
        let stops = self.stops.load(Ordering::SeqCst);
        if !self.settings.consented() {
            return Err("Nothing was sent: first accept who gets your screen.".into());
        }
        self.ensure_brain()?;
        let s = self.settings.clone();
        let mode = match s.mode.as_str() {
            _ if dry_run => Mode::DryRun,
            "background" => Mode::Background,
            "drive" if s.drive_consent => Mode::Drive,
            "guide" => Mode::Guide,
            _ => Mode::DryRun,
        };
        let target = if s.private {
            if s.private_app.is_empty() {
                return Err("Private mode is on. Pick the app to share in Settings > Privacy.".into());
            }
            Some((self.host.find_app(&s.private_app)?, s.private_app.clone()))
        } else if mode == Mode::Background {
            // None: nothing is open yet. The first thing it can do is open an app.
            self.host.front_app()
        } else {
            None
        };
        let binding = target.as_ref().map(|t| t.0);
        let backends = self.host.backends(binding, mode == Mode::Background)?;
        let displays = backends.capture.displays();
        let scope = match &target {
            Some((b, name)) => CaptureScope::Private {
                display: private_display(*b, &displays, &backends.capture.windows())
                    .ok_or_else(|| format!("{name} has no visible window. Open it, then ask again."))?,
                binding: *b,
                name: name.clone(),
            },
            None => CaptureScope::FullScreen {
                display: self.host.display(&displays),
            },
        };
        let monitor = self.host.monitor()?;
        let key = (mode, mode == Mode::Background && !s.private);
        match &mut self.conn {
            Some(c) if !c.door && c.key == key && c.c.cfg.scope == scope => c.c.set_backends(backends),
            _ => {
                self.conn = None;
                self.conn = Some(self.connect(key, scope, backends)?);
            }
        }
        let c = self.conn.as_mut().ok_or("not connected")?;
        c.c.set_user_monitor(monitor);
        let _ = c.c.poll_user(); // what was pressed before the task does not count
        if self.stops.load(Ordering::SeqCst) != stops {
            return Err(String::new()); // Stop came first
        }
        if c.memory != memory {
            c.c.send_event(ev::MEMORY_SET, &json!({ "text": memory }))?;
            c.memory = memory.to_string();
        }
        self.tell(Out::Began {
            app: target.map(|t| t.1).unwrap_or_default(),
        });
        self.task = Some(Task {
            started: Some(Instant::now()),
            ..Task::default()
        });
        // The brain needs a picture before it can plan.
        let c = self.conn.as_mut().ok_or("not connected")?;
        let mut why = String::new();
        for _ in 0..12 {
            if self.stops.load(Ordering::SeqCst) != stops {
                return Err(String::new());
            }
            c.c.log.clear();
            if c.c.capture_once()? {
                return Ok(());
            }
            why = c.c.log.last().cloned().unwrap_or_default();
            std::thread::sleep(Duration::from_millis(150));
        }
        Err(match why.strip_prefix(NOT_MASKED) {
            Some(why) => format!("I could not check the screen for private data, so I sent nothing ({why})."),
            None => "That window is hidden or minimized, so there was nothing to look at.".into(),
        })
    }

    fn connect(&self, key: (Mode, bool), scope: CaptureScope, backends: Backends) -> Result<Conn, String> {
        let (brain, _) = self.brain.as_ref().ok_or("the brain is not running")?;
        let mut cfg = ClientConfig::new(airborne_windows::CLIENT_NAME);
        cfg.owner_token = brain.token.clone();
        cfg.mode = key.0;
        cfg.drive_consent = key.0 == Mode::Drive && self.settings.drive_consent;
        cfg.confirm = ConfirmPolicy::Window;
        cfg.follow = key.1;
        cfg.extra = vec![
            "live",
            "voice.out",
            if self.settings.agents { AGENTS } else { AGENTS_OFF },
        ];
        cfg.tolerance = match self.settings.pointer_tolerance.as_str() {
            "sensitive" => Tolerance::Sensitive,
            "assistive" => Tolerance::Assistive,
            _ => Tolerance::Standard,
        };
        cfg.scope = scope;
        let t = WsTransport::connect(&brain.url, Duration::from_secs(5))?;
        let mut c = Client::new(cfg, t, backends);
        let created = c.start(Duration::from_secs(10))?;
        // The brain itself says who it sends to; that is what must be accepted.
        // The window hears it first, so it can name a new one and ask.
        self.tell(Out::RemoteHosts(self.settings.spec(), created.remote_hosts.clone()));
        let mut to = disclosure::recipients(&created, &disclosure::env_base_url);
        to.extend(disclosure::brain_recipient(&brain.url));
        let ok = self.settings.accepted.clone().unwrap_or_default();
        if let Some(new) = to.iter().find(|r| !ok.contains(r)) {
            return Err(format!(
                "Nothing was sent: the brain would also send to {new}, which you have not accepted."
            ));
        }
        let events = Rc::new(RefCell::new(VecDeque::new()));
        let sink = events.clone();
        c.tap = Some(Box::new(move |t: &str| sink.borrow_mut().push_back(t.to_string())));
        Ok(Conn {
            c,
            key,
            door: false,
            events,
            memory: String::new(),
            judged: 0,
        })
    }

    /// One turn of the loop: messages, then a frame when it is time.
    fn step(&mut self) {
        let Some(conn) = &mut self.conn else { return };
        let active = self.task.is_some();
        let wait = Duration::from_millis(if active { 20 } else { 60 });
        let got = conn.c.pump(wait);
        if active && !conn.c.stopped() {
            if let Err(e) = conn.c.poll_user() {
                return self.lost(e);
            }
        }
        if conn.c.stopped() {
            // Esc twice.
            self.drop_conn();
            self.task = None;
            self.over(Some("The user stopped it."));
            self.tell(Out::Stopped);
            return self.tell(Out::Ended(None));
        }
        let events: Vec<String> = self
            .conn
            .as_ref()
            .map(|c| c.events.borrow_mut().drain(..).collect())
            .unwrap_or_default();
        for e in &events {
            self.follow(e);
            self.tell(Out::Event(e.clone()));
        }
        let voice = self
            .conn
            .as_mut()
            .map(|c| std::mem::take(&mut c.c.voice))
            .unwrap_or_default();
        for pcm in voice {
            self.tell(Out::Voice(pcm));
        }
        let mut failed = Vec::new();
        if let Some(c) = &mut self.conn {
            let new = c.c.results.get(c.judged..).unwrap_or_default();
            failed.extend(new.iter().filter(|r| !r.ok).map(|r| r.cmd_id.clone()));
            c.judged = c.c.results.len();
        }
        for id in failed {
            self.tell(Out::Failed(id));
        }
        if let Err(e) = got {
            return self.lost(e);
        }
        let Some(t) = &mut self.task else { return };
        if let Some(why) = t.live_over.take() {
            return self.end(why);
        }
        let age = t.started.map_or(Duration::ZERO, |s| s.elapsed());
        if t.live && age > LONGEST {
            return self.end(Some(
                "Live ran for 20 minutes, so I turned it off. Turn it on again to go on.".into(),
            ));
        }
        if !t.live && t.seen && t.open.is_empty() && !t.talking {
            return self.end(None);
        }
        if !t.live && !t.seen && !t.talking && age > QUIET || age > LONGEST {
            return self.end(Some("That took too long, so I stopped.".into()));
        }
        let every = FRAME_EVERY.max(t.frame_cost * 3);
        if t.frame_at.is_none_or(|at| at.elapsed() >= every) {
            let start = Instant::now();
            let done = self.conn.as_mut().map(|c| c.c.capture_once());
            if let Some(t) = &mut self.task {
                t.frame_cost = start.elapsed();
                t.frame_at = Some(Instant::now());
                t.state_at = t.frame_at;
            }
            if let Some(Err(e)) = done {
                self.lost(e);
            }
        } else if t.state_at.is_none_or(|at| at.elapsed() >= STATE_EVERY) {
            t.state_at = Some(Instant::now());
            if let Some(Err(e)) = self.conn.as_mut().map(|c| c.c.report_state()) {
                self.lost(e);
            }
        }
    }

    /// What the task state and the companion need from an event.
    fn follow(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let (Some(conn), Some(task)) = (&self.conn, &mut self.task) else {
            return;
        };
        let d = &v["data"];
        let num = |k: &str| d["params"][k].as_f64();
        let seq = |v: &Value| v.as_u64().map(|n| n as u32);
        let mut say = Vec::new();
        match v["type"].as_str().unwrap_or("") {
            "task.updated" => {
                let id = d["task_id"].to_string();
                task.open.retain(|o| *o != id);
                match d["state"].as_str() {
                    Some("active" | "queued") => {
                        task.seen = true;
                        if let Some(asked) = self.asked.take() {
                            self.replies
                                .push(json!({ "request_id": asked, "task_id": d["task_id"] }));
                        }
                        task.open.push(id);
                    }
                    _ => task.seen = true,
                }
            }
            "live.state" if task.live && d["on"] != true => {
                task.live_over = Some(d["error"].as_str().map(str::to_string));
            }
            "error" => {
                // Refused before a task existed.
                let code = d["code"].as_str().unwrap_or("");
                if !task.seen && !task.talking && code != "audio_busy" {
                    task.seen = true;
                    if let Some(asked) = self.asked.take() {
                        let why: String = d["message"].as_str().unwrap_or("refused").chars().take(400).collect();
                        self.replies.push(json!({ "request_id": asked, "error": why }));
                    }
                }
            }
            "computer.safety.started" => {
                if let (Some(x), Some(y)) = (d["target"]["x"].as_f64(), d["target"]["y"].as_f64())
                    && let Some(p) = conn.c.on_screen(seq(&d["frame_seq"]), x as i64, y as i64)
                {
                    task.points.push((d["cmd_id"].as_str().unwrap_or("").into(), p));
                    say.push(Out::Preview(p));
                }
            }
            "computer.safety.finished" if d["withdrawn"] == true || d["outcome"] == "block" => say.push(Out::Withdrawn),
            "computer.commands" => {
                for c in d["cmds"].as_array().into_iter().flatten() {
                    let line = c["line"].as_str().unwrap_or("");
                    if let Some((x, y, label)) = guide_point(line) {
                        if let Some(p) = conn.c.on_screen(seq(&c["frame_seq"]), x, y) {
                            say.push(Out::Point(p, label));
                        }
                        continue;
                    }
                    let id = c["cmd_id"].as_str().unwrap_or("");
                    let known = task.points.iter().find(|(i, _)| i == id).map(|(_, p)| *p);
                    let parsed = lines::parse(line).ok();
                    let here = parsed.as_ref().and_then(Line::point);
                    let at = known.or_else(|| here.and_then(|(x, y)| conn.c.on_screen(seq(&c["frame_seq"]), x, y)));
                    let ran = conn
                        .c
                        .results
                        .iter()
                        .rev()
                        .find(|r| r.cmd_id == id)
                        .is_none_or(|r| r.ok);
                    match at {
                        Some(p) if ran => say.push(Out::Acted(p)),
                        Some(_) => say.push(Out::Withdrawn),
                        None => {}
                    }
                }
                task.points.clear();
            }
            "ink.draw" => {
                let ttl = d["ttl_ms"].as_f64().unwrap_or(1200.0) / 1000.0;
                let at = |x: Option<f64>, y: Option<f64>| conn.c.on_screen(None, x? as i64, y? as i64);
                let shape = match d["shape"].as_str().unwrap_or("") {
                    kind @ ("rect" | "circle") => {
                        let w = num("w").or(num("r").map(|r| r * 2.0)).unwrap_or(40.0);
                        let h = num("h").unwrap_or(w);
                        let (x, y) = (num("x"), num("y"));
                        let b = at(x.map(|x| x + w), y.map(|y| y + h));
                        at(x, y).zip(b).map(|(a, b)| {
                            let r = [a.0, a.1, b.0 - a.0, b.1 - a.1];
                            if kind == "rect" {
                                Shape::Rect(r)
                            } else {
                                Shape::Circle(r)
                            }
                        })
                    }
                    kind @ ("arrow" | "line") => {
                        at(num("x1"), num("y1")).zip(at(num("x2"), num("y2"))).map(|(a, b)| {
                            if kind == "arrow" {
                                Shape::Arrow(a, b)
                            } else {
                                Shape::Line(a, b)
                            }
                        })
                    }
                    "text" => at(num("x"), num("y"))
                        .map(|p| Shape::Text(p, d["params"]["text"].as_str().unwrap_or("").into())),
                    _ => None,
                };
                say.extend(shape.map(|s| Out::Draw(s, ttl)));
            }
            _ => {}
        }
        for o in say {
            self.tell(o);
        }
    }

    /// The connection broke or the capture failed for good.
    fn lost(&mut self, why: String) {
        self.drop_conn();
        // Whatever is wrong with this brain, the next task gets a fresh one.
        if self.task.take().is_some() {
            self.over(Some(&why));
            if !airborne_windows::brain::listening_url(self.brain.as_ref().map_or("", |b| &b.0.url)) {
                self.brain = None;
                self.tell(Out::Brain("failed", why.clone()));
            }
            self.tell(Out::Ended(Some(why)));
        }
    }

    fn drop_conn(&mut self) {
        if let Some(mut c) = self.conn.take() {
            c.c.release_input();
        }
    }

    /// The task is over: give the screen and the input hooks back, keep the
    /// conversation.
    fn end(&mut self, why: Option<String>) {
        let Some(task) = self.task.take() else { return };
        self.over(why.as_deref());
        if why.is_some() || !task.open.is_empty() {
            if let Some(c) = &mut self.conn {
                let _ = c.c.stop();
            }
            self.drop_conn();
        } else if let Some(c) = &mut self.conn {
            c.c.set_backends(idle_backends());
            c.c.set_user_monitor(Box::new(Vec::new));
            c.c.results.clear();
            c.c.log.clear();
            c.c.voice.clear();
        }
        self.tell(Out::Ended(why));
    }
}

/// `point X Y "label"`: Guide mode's pointer.
fn guide_point(line: &str) -> Option<(i64, i64, String)> {
    let rest = line.strip_prefix("point ")?.trim();
    let mut it = rest.splitn(3, ' ');
    let (x, y) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    Some((x, y, it.next().unwrap_or("").trim().trim_matches('"').to_string()))
}
