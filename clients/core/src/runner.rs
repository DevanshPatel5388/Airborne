//! The command line both client binaries share.
//!
//! ```text
//! airborne-windows --fake [--brain ws://127.0.0.1:8765/v1/session] [--text "..."]
//!                  [--mode dry-run|background|drive] [--private NAME] [--seconds N]
//!                  [--use-running-brain]
//! ```
//!
//! Dry-run is the default. `--fake` uses the fake backends (fixture frame,
//! scripted accessibility tree, input recorder): nothing on this machine is
//! captured or touched. Without `--fake` the OS backends are used once they
//! exist. A headless client denies every confirmation.

use std::time::{Duration, Instant};

use crate::backend::Backends;
use crate::consent;
use crate::disclosure;
use crate::fakes;
use crate::owner;
use crate::pairing;
use crate::privacy::{CaptureScope, TargetBinding, private_display};
use crate::protocol::{BrainEvent, DEFAULT_BRAIN_URL, Mode};
use crate::session::{ANOTHER_AIRBORNE, Client, ClientConfig, UserMonitor};
use crate::transport::{Transport, WsTransport};

#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    pub brain: String,
    pub text: Option<String>,
    pub mode: Mode,
    pub private: Option<String>,
    pub fake: bool,
    pub seconds: u64,
    /// Accept the recipients the run names without being asked (real runs
    /// ask in the terminal before the first frame).
    pub yes: bool,
    /// Use a brain this launch did not start and that cannot prove what it
    /// is. Without it such a brain is refused; with it a run asks every time.
    pub use_running_brain: bool,
    /// Required with `--mode drive`. Drive moves the real mouse and keyboard.
    pub allow_drive: bool,
    /// `deny` (default), `ask`, or `approve`.
    pub confirm: String,
}

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        brain: DEFAULT_BRAIN_URL.into(),
        text: None,
        mode: Mode::DryRun,
        private: None,
        fake: false,
        seconds: 30,
        yes: false,
        use_running_brain: false,
        allow_drive: false,
        confirm: "deny".into(),
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = || it.next().cloned().ok_or(format!("{flag} needs a value"));
        match flag.as_str() {
            "--brain" => a.brain = value()?,
            "--text" => a.text = Some(value()?),
            "--mode" => a.mode = Mode::parse(&value()?).ok_or("mode is dry-run, background, guide or drive")?,
            "--private" => a.private = Some(value()?),
            "--seconds" => a.seconds = value()?.parse().map_err(|_| "seconds must be a number")?,
            "--fake" => a.fake = true,
            "--yes" => a.yes = true,
            "--use-running-brain" => a.use_running_brain = true,
            "--allow-drive" => a.allow_drive = true,
            "--confirm" => a.confirm = value()?,
            "--help" | "-h" => return Err(USAGE.into()),
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }
    // TODO(drive): drive stays refused until (1) a consent flow exists and
    // (2) the drive fixes from the #55 review have run on a real Windows
    // desktop: held keys left out of the modifier guard and released on Esc
    // twice, takeover, a cut-short SendInput and exit (plan::Held,
    // Input::release_all, Client's Drop); takeover firing while a batch runs
    // (Client::poll_user before every command); drive points and keys
    // refused outside the target in Private mode (keys::require_on_target).
    // All are built and tested with fakes; none has run on Windows yet.
    if a.mode == Mode::Drive && !a.allow_drive {
        return Err("drive mode moves the real mouse and keyboard: add --allow-drive".into());
    }
    if !matches!(a.confirm.as_str(), "deny" | "ask" | "approve") {
        return Err("--confirm is deny, ask, or approve".into());
    }
    // Background acts only on a bound app, and only --private binds one: a full
    // screen session would answer every acting line with no_target_app (#1155).
    if a.mode == Mode::Background && a.private.is_none() {
        return Err("background mode acts on one app: add --private APP, for example --private notepad".into());
    }
    if a.text.as_ref().is_some_and(|text| text.trim().is_empty()) {
        return Err("--text needs a non-empty request".into());
    }
    Ok(a)
}

pub const USAGE: &str = "usage: --fake [--brain URL] [--text TEXT] [--mode dry-run|background|guide|drive] [--private NAME] [--seconds N] [--yes] [--use-running-brain] [--allow-drive] [--confirm deny|ask|approve]";

/// The fake app instance `--private` binds to in fake runs.
pub const FAKE_TARGET: TargetBinding = TargetBinding {
    pid: 4242,
    start_time: 1,
};
const TASK_TIMEOUT: &str = "timed out before the task ended";
/// Brain errors that refuse the request itself: the model has no key, or a
/// scripted demo model was asked to act outside dry-run.
const REFUSED_REQUEST: [&str; 2] = ["missing_key", "dry_run_only"];
/// What a run without `--text` prints: it captured nothing.
pub const NO_SCREEN_SENT: &str = "connected, no screen sent (no --text: connection check only)";
/// Printed for a brain this launch did not start: it holds no token we
/// gave it, so it cannot prove what it is.
pub const NOT_VERIFIED: &str = "brain not verified: this launch did not start the brain";

/// Printed for a brain that was started by hand and proved the pairing token
/// it left for this user (`pairing.rs`).
pub const PAIRED: &str = "brain verified: it was started by hand and proved the pairing token in your home folder";

/// Why a run stops at a brain it cannot verify, without `--use-running-brain`.
fn refuse_unverified(brain: &str) -> String {
    format!(
        "{NOT_VERIFIED} at {brain}, and another program may be answering there, so no screen and no request was \
         sent. If you started this brain yourself, add --use-running-brain. If not, close the program that uses \
         that port and start Airborne again"
    )
}

/// The binaries' exit code for a run: 0 when the task finished (or there was
/// no task, only a connection check), 3 when another Airborne's brain refused
/// the run, 4 when the brain is not verified, 1 with the reason on stderr otherwise.
/// Lines already went to stdout, so a failed task still shows its results.
pub fn exit_code(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            if e.starts_with(ANOTHER_AIRBORNE) {
                ANOTHER_AIRBORNE_EXIT
            } else if e.starts_with(NOT_VERIFIED) {
                NOT_VERIFIED_EXIT
            } else {
                1
            }
        }
    }
}

/// The exit code when another Airborne's brain refused this run: the Start
/// menu entry tells the user to close that Airborne instead of starting a
/// second brain that cannot get the port.
pub const ANOTHER_AIRBORNE_EXIT: i32 = 3;

/// The exit code when something answers that this launch did not start: the
/// Start menu entry says so instead of starting a brain on a port in use.
pub const NOT_VERIFIED_EXIT: i32 = 4;

pub fn main(client_name: &str, real: fn() -> Result<Backends, String>) -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = match parse_args(&args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let backends = if a.fake {
        fakes::backends(a.private.as_ref().map(|_| FAKE_TARGET)).0
    } else {
        match real() {
            Ok(b) => b,
            Err(e) => {
                eprintln!("{e}");
                return 2;
            }
        }
    };
    let hooks = RunHooks::fake_in_terminal(&a);
    exit_code(run_with_output(client_name, &a, backends, hooks, |line| {
        println!("{line}")
    }))
}

/// What an OS binary adds to [`run`]: the real Private-mode target and the
/// user-input monitor (low-level hooks on Windows).
pub struct RunHooks {
    /// The app instance `--private NAME` binds to.
    pub target: TargetBinding,
    /// User input from the OS monitor. The session owns it and polls it
    /// between brain messages and before every command (Esc twice stops
    /// everything, other input takes over).
    pub user_events: UserMonitor,
    /// The consent step before the first frame. `--fake` runs send the
    /// fixture frame, never this computer's screen, and use it only for a
    /// brain that is not verified. None only in tests: nobody is asked.
    pub consent: Option<consent::Gate>,
    /// The owner token of the brain this run started itself (Windows starts
    /// the bundled brain). None: the token a launcher put in the environment
    /// for this brain URL, if any (`owner::from_env`).
    pub owner_token: Option<String>,
}

impl RunHooks {
    /// The fake hooks with the consent step in the terminal.
    pub fn fake_in_terminal(a: &Args) -> Self {
        RunHooks {
            consent: Some(consent::Gate::terminal(a.yes)),
            ..RunHooks::fake()
        }
    }

    /// The hooks of a `--fake` run in tests: the fake target, no user input,
    /// no consent step.
    pub fn fake() -> Self {
        RunHooks {
            target: FAKE_TARGET,
            user_events: Box::new(Vec::new),
            consent: None,
            owner_token: None,
        }
    }
}

/// Connect, send one request, answer the brain until the task ends or time is up.
/// A timeout or a task the brain stopped is an error; its lines are dropped
/// (the binaries use [`run_with_output`], which prints them first).
pub fn run(client_name: &str, a: &Args, backends: Backends) -> Result<Vec<String>, String> {
    run_with(client_name, a, backends, RunHooks::fake())
}

/// [`run`] with a real target and a user-input monitor.
pub fn run_with(client_name: &str, a: &Args, backends: Backends, hooks: RunHooks) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    run_with_output(client_name, a, backends, hooks, |line| lines.push(line))?;
    Ok(lines)
}

/// [`run_with`] that hands each line to `output` as it comes, so command
/// results and replies stay visible even when the task fails.
pub fn run_with_output(
    client_name: &str,
    a: &Args,
    backends: Backends,
    hooks: RunHooks,
    output: impl FnMut(String),
) -> Result<(), String> {
    run_paired(client_name, a, backends, hooks, output, &pairing::token)
}

/// [`run_with_output`] with the lookup of a pairing token for a brain URL.
fn run_paired(
    client_name: &str,
    a: &Args,
    backends: Backends,
    mut hooks: RunHooks,
    mut output: impl FnMut(String),
    pairing: &dyn Fn(&str) -> Option<String>,
) -> Result<(), String> {
    // Don't submit a task the client would abandon at once.
    if a.text.is_some() && a.seconds == 0 {
        return Err(TASK_TIMEOUT.into());
    }
    let mut cfg = ClientConfig::new(client_name);
    // A brain this launch started proves its token before anything is sent
    // (Client::start fails otherwise), and so does one the user started by
    // hand that left a pairing token; any other brain is refused below, or
    // named unverified and asked about with --use-running-brain.
    cfg.owner_token = hooks.owner_token.clone().or_else(|| owner::from_env(&a.brain));
    let started_here = cfg.owner_token.is_some();
    cfg.owner_token = cfg.owner_token.or_else(|| pairing(&a.brain));
    let verified = cfg.owner_token.is_some();
    cfg.mode = a.mode;
    cfg.drive_consent = a.mode == Mode::Drive && a.allow_drive;
    cfg.confirm = match a.confirm.as_str() {
        "ask" => crate::safety::ConfirmPolicy::Ask,
        "approve" => crate::safety::ConfirmPolicy::Approve,
        _ => crate::safety::ConfirmPolicy::Deny,
    };
    // A brain that is refused below does not hear the app's name either.
    if let Some(name) = a.private.as_ref().filter(|_| verified || a.use_running_brain) {
        // Select once. Capture still checks the bound instance on every frame.
        let display = if cfg.platform.as_deref() == Some("windows") {
            match backends.capture.displays().as_slice() {
                [] => return Err("no display".into()),
                [only] => only.id,
                displays => private_display(hooks.target, displays, &backends.capture.windows())
                    .ok_or_else(|| format!("no visible window of {name:?} on any display"))?,
            }
        } else {
            1
        };
        cfg.scope = CaptureScope::Private {
            display,
            binding: hooks.target,
            name: name.clone(),
        };
    }
    let t = WsTransport::connect(&a.brain, Duration::from_secs(5))?;
    let mut c = Client::new(cfg, t, backends);
    c.set_user_monitor(hooks.user_events);
    let created = c.start(Duration::from_secs(5))?;
    if !verified && !a.use_running_brain {
        return Err(refuse_unverified(&a.brain));
    }
    output(format!(
        "session {} with {}",
        disclosure::shown(&created.session),
        disclosure::shown(&created.brain)
    ));
    if started_here {
        output("brain verified: it is the brain this launch started".into());
    } else if verified {
        output(PAIRED.into());
    } else {
        output(format!("{NOT_VERIFIED} at {}", a.brain));
    }
    output(disclosure::line(&created, &disclosure::env_base_url));
    // No request, no frame: a bare launch (the Linux menu entry, the Windows
    // Start menu check) only checks the connection and sends no frame. The
    // binaries give such a run the fake backends, so no screen backend (on
    // Wayland, the screen-share dialog) is even opened.
    let Some(text) = &a.text else {
        output(NO_SCREEN_SENT.into());
        return Ok(());
    };
    // Real runs: the user accepts the recipients before the first frame. A
    // brain that is not verified is asked about on every run, fake ones too:
    // the request itself goes to it.
    if let Some(gate) = hooks.consent.as_mut().filter(|_| !a.fake || !verified) {
        // A brain on another machine receives the screen itself.
        let mut recipients = disclosure::recipients(&created, &disclosure::env_base_url);
        recipients.extend(disclosure::brain_recipient(&a.brain));
        gate.set_note(disclosure::unconfirmed(&created, &disclosure::env_base_url));
        if verified {
            gate.check(&recipients, &mut output)?;
        } else {
            gate.check_unverified(&a.brain, &recipients, &mut output)?;
        }
    }
    let sent = c.capture_once()?;
    for line in log_lines("capture", c.log.drain(..)) {
        output(line);
    }
    if !sent {
        // A refused first capture (Private-mode plan or guard) used to leave
        // no trace: the run exited 0 with nothing on screen (#793).
        output("first capture sent no frame".into());
    }
    c.send_text(text)?;
    let start = Instant::now();
    let outcome = wait_for_task(&mut c, Duration::from_secs(a.seconds), || start.elapsed());
    // Exit: let go of anything the agent still holds (the Drop does it too,
    // for error paths; this one reports what was released).
    let released = c.release_input();
    for r in &c.results {
        output(format!(
            "{} ok={} {}",
            r.cmd_id,
            r.ok,
            r.error.as_deref().unwrap_or_default()
        ));
    }
    for s in &c.said {
        output(format!("say: {s}"));
    }
    if c.stopped() {
        output("stopped: Esc pressed twice".into());
    }
    if !released.is_empty() {
        output(format!("released: {}", released.join(", ")));
    }
    // Windows Background input refusals, one hint per command (public #900).
    for hint in c.refusal_hints() {
        output(hint);
    }
    // The rest of the session log: capture refusals, brain errors,
    // confirmations and release failures (public #907, #806).
    for line in log_lines("log", c.log.drain(..)) {
        output(line);
    }
    outcome
}

/// Session log lines for the terminal, each with `prefix`. A run whose
/// target stays hidden logs the same refusal on every capture, so repeats
/// in a row print once with a count.
pub fn log_lines(prefix: &str, log: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut runs: Vec<(String, usize)> = Vec::new();
    for line in log {
        match runs.last_mut() {
            Some((last, n)) if *last == line => *n += 1,
            _ => runs.push((line, 1)),
        }
    }
    runs.into_iter()
        .map(|(line, n)| match n {
            1 => format!("{prefix}: {line}"),
            n => format!("{prefix}: {line} (x{n})"),
        })
        .collect()
}

/// Answer the brain until the task ends. `Ok` when it is done or the user
/// pressed Esc twice (their own stop, reported as a line); an error when the
/// brain stopped it or `budget` ran out. Polls take the remaining budget, so a
/// huge `--seconds` never overflows an `Instant`.
fn wait_for_task<T: Transport>(
    c: &mut Client<T>,
    budget: Duration,
    mut elapsed: impl FnMut() -> Duration,
) -> Result<(), String> {
    let mut last_frame = Duration::ZERO;
    loop {
        let remaining = budget.saturating_sub(elapsed());
        if remaining.is_zero() {
            break;
        }
        c.poll_user()?;
        if c.stopped() {
            return Ok(());
        }
        let event = c.pump(remaining.min(Duration::from_millis(100)))?;
        if c.stopped() {
            return Ok(()); // Esc twice while a batch ran
        }
        match event {
            Some(BrainEvent::TaskUpdated(t)) => match t.state.as_str() {
                "done" => return Ok(()),
                "stopped" => return Err("task stopped".into()),
                _ => {}
            },
            // The brain refused the request before any task existed: no task
            // will ever end, so stop now with its words instead of waiting
            // out --seconds and saying "timed out".
            Some(BrainEvent::Error(e)) if REFUSED_REQUEST.contains(&e.code.as_str()) => return Err(e.message),
            _ => {}
        }
        // A read can cross both the refresh interval and the task timeout.
        let now = elapsed();
        if now >= budget {
            break;
        }
        if now.saturating_sub(last_frame) >= Duration::from_secs(1) {
            c.capture_once()?;
            last_frame = elapsed();
        }
    }
    Err(TASK_TIMEOUT.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_lines_prefix_each_line_and_count_repeats() {
        // public #907: a hidden Private-mode target logs one refusal per
        // capture; the exit print says it once with a count.
        let log = [
            "no frame: NoTargetWindow",
            "no frame: NoTargetWindow",
            "brain error x: y",
            "no frame: NoTargetWindow",
        ];
        assert_eq!(
            log_lines("log", log.map(String::from)),
            [
                "log: no frame: NoTargetWindow (x2)",
                "log: brain error x: y",
                "log: no frame: NoTargetWindow",
            ]
        );
        assert!(log_lines("capture", Vec::new()).is_empty());
    }

    #[test]
    fn a_session_with_an_owner_token_needs_the_brains_matching_proof() {
        use crate::protocol::{encode, ev};
        use crate::transport::{Incoming, mem_pair};
        use serde_json::{Value, json};

        let token = "k".repeat(64);
        // `answer`: what the brain puts in owner_proof for the nonce it got.
        let start = |answer: fn(&str, &str) -> Option<String>| {
            let (transport, mut brain) = mem_pair();
            let brain_token = token.clone();
            let brain_side = std::thread::spawn(move || {
                let Ok(Some(Incoming::Text(create))) = brain.recv(Duration::from_secs(5)) else {
                    panic!("no session.create");
                };
                let create: Value = serde_json::from_str(&create).unwrap();
                let data = &create["data"];
                let nonce = data["owner_nonce"].as_str().unwrap().to_string();
                assert_eq!(nonce.len(), 64);
                assert_eq!(
                    data["owner_proof"].as_str().unwrap(),
                    owner::proof(&brain_token, owner::Role::App, &nonce),
                    "the client proves the token, never sends it"
                );
                assert!(!create.to_string().contains(&brain_token));
                let mut created = json!({"session": "s_1", "brain": "test"});
                if let Some(p) = answer(&brain_token, &nonce) {
                    created["owner_proof"] = p.into();
                }
                brain
                    .send_text(encode(ev::SESSION_CREATED, Some("s_1"), 0.0, 1, &created))
                    .unwrap();
            });
            let mut cfg = ClientConfig::new("test");
            cfg.owner_token = Some(token.clone());
            let mut c = Client::new(cfg, transport, fakes::backends(None).0);
            let result = c.start(Duration::from_secs(5)).map(|_| ());
            brain_side.join().unwrap();
            result
        };
        assert_eq!(start(|t, n| Some(owner::proof(t, owner::Role::Brain, n))), Ok(()));
        let not_ours = Err(crate::session::NOT_OURS.to_string());
        assert_eq!(start(|_, _| None), not_ours, "a brain without the token");
        // The app's proof sent back (a replay) is not the brain's.
        assert_eq!(start(|t, n| Some(owner::proof(t, owner::Role::App, n))), not_ours);
    }

    #[test]
    fn nothing_the_brain_sends_before_its_proof_is_acted_on() {
        use crate::protocol::{encode, ev};
        use crate::transport::{Incoming, mem_pair};
        use serde_json::{Value, json};

        for token in [Some("k".repeat(64)), None] {
            let (transport, mut brain) = mem_pair();
            let brain_token = token.clone();
            let brain_side = std::thread::spawn(move || {
                let Ok(Some(Incoming::Text(create))) = brain.recv(Duration::from_secs(5)) else {
                    panic!("no session.create");
                };
                let create: Value = serde_json::from_str(&create).unwrap();
                let nonce = create["data"]["owner_nonce"].as_str().unwrap_or_default().to_string();
                // Before session.created: a click, an element query and a
                // confirmation. A brain that is not ours must not get any of them run.
                let click = json!({"cmds": [{"cmd_id": "c_1", "line": "click 10 10", "mode": "background"}]});
                brain
                    .send_text(encode(ev::COMMANDS, Some("s_1"), 0.0, 1, &click))
                    .unwrap();
                let query = json!({"query_id": "q_1"});
                brain
                    .send_text(encode(ev::AX_QUERY, Some("s_1"), 0.0, 2, &query))
                    .unwrap();
                let confirm = json!({"confirm_id": "k_1", "summary": "send it", "countdown_s": 5.0});
                brain
                    .send_text(encode(ev::CONFIRM_REQUEST, Some("s_1"), 0.0, 3, &confirm))
                    .unwrap();
                let proof = brain_token.map(|t| owner::proof(&t, owner::Role::Brain, &nonce));
                let created = json!({"session": "s_1", "brain": "test", "owner_proof": proof});
                brain
                    .send_text(encode(ev::SESSION_CREATED, Some("s_1"), 0.0, 4, &created))
                    .unwrap();
                // Everything the client sent after its session.create.
                let mut sent = Vec::new();
                while let Ok(Some(Incoming::Text(t))) = brain.recv(Duration::from_millis(300)) {
                    sent.push(t);
                }
                sent
            });
            let (backends, h) = fakes::backends(Some(FAKE_TARGET));
            let mut cfg = ClientConfig::new("test");
            cfg.owner_token = token;
            cfg.mode = Mode::Background;
            cfg.confirm = crate::safety::ConfirmPolicy::Approve;
            let mut c = Client::new(cfg, transport, backends);
            let created = c.start(Duration::from_secs(5)).unwrap();
            assert_eq!(created.session, "s_1");
            drop(c);
            let sent = brain_side.join().unwrap();
            assert!(sent.is_empty(), "nothing went back to the brain: {sent:?}");
            assert!(h.posted.borrow().is_empty(), "no input was posted");
            assert!(h.ax_reads.borrow().is_empty(), "no element table was read");
        }
    }

    #[test]
    fn a_brain_that_serves_another_airborne_is_named_plainly() {
        use crate::session::ANOTHER_AIRBORNE;
        assert_eq!(exit_code(Err(ANOTHER_AIRBORNE.into())), ANOTHER_AIRBORNE_EXIT);
        assert_eq!(exit_code(Err("cannot reach the brain: refused".into())), 1);
        assert_eq!(exit_code(Err(refuse_unverified("ws://x"))), NOT_VERIFIED_EXIT);
        assert_eq!(exit_code(Err(crate::session::NOT_OURS.into())), 1);
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// What a stub brain received: frames, and the kinds of text messages.
    struct Received {
        frames: usize,
        kinds: Vec<String>,
        /// The app name in session.create.
        target_app: Option<String>,
    }

    const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// A WebSocket brain on a free loopback port that answers
    /// `session.created` with `created` and ends any task at once. It proves
    /// [`TOKEN`] to a client that asks for the proof.
    fn stub_brain(created: serde_json::Value) -> (String, std::thread::JoinHandle<Received>) {
        use crate::protocol::{encode, ev};
        use tungstenite::Message;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}/v1/session", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let mut got = Received {
                frames: 0,
                kinds: Vec::new(),
                target_app: None,
            };
            while let Ok(msg) = ws.read() {
                match msg {
                    Message::Binary(_) => got.frames += 1,
                    Message::Text(text) => {
                        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
                        let kind = v["type"].as_str().unwrap_or_default().to_string();
                        let reply = match kind.as_str() {
                            ev::SESSION_CREATE => {
                                let mut created = created.clone();
                                if let Some(nonce) = v["data"]["owner_nonce"].as_str() {
                                    created["owner_proof"] = owner::proof(TOKEN, owner::Role::Brain, nonce).into();
                                }
                                got.target_app = v["data"]["target_app"].as_str().map(String::from);
                                Some(encode(ev::SESSION_CREATED, Some("s_1"), 0.0, 1, &created))
                            }
                            ev::INPUT_TEXT_APPEND => {
                                let task = serde_json::json!({"task_id": 1, "state": "done", "title": "t"});
                                Some(encode(ev::TASK_UPDATED, Some("s_1"), 1.0, 2, &task))
                            }
                            _ => None,
                        };
                        got.kinds.push(kind);
                        if let Some(reply) = reply {
                            ws.send(Message::text(reply)).unwrap();
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            got
        });
        (url, handle)
    }

    fn anthropic_brain() -> serde_json::Value {
        serde_json::json!({
            "session": "s_1", "brain": "airborne/0.2",
            "provider": "anthropic:claude-sonnet-5", "decider": "local", "stt": "off", "voice_local": false
        })
    }

    /// The hooks of a real run with a brain it started, and a consent gate
    /// that answers `answers` in order and records each question.
    fn real_hooks(
        path: &std::path::Path,
        answers: &[Option<&str>],
    ) -> (RunHooks, std::rc::Rc<std::cell::RefCell<Vec<String>>>) {
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = asked.clone();
        let mut answers: Vec<Option<String>> = answers.iter().rev().map(|a| a.map(String::from)).collect();
        let gate = consent::Gate::new(
            Some(path.to_path_buf()),
            false,
            Box::new(move |q: &str| {
                log.borrow_mut().push(q.to_string());
                answers.pop().flatten()
            }),
        );
        let hooks = RunHooks {
            consent: Some(gate),
            owner_token: Some(TOKEN.into()),
            ..RunHooks::fake()
        };
        (hooks, asked)
    }

    fn consent_file(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("airborne-runner-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join(consent::FILE)
    }

    #[test]
    fn a_bare_launch_connects_and_sends_no_frame() {
        // The Linux menu entry runs `airborne` with no arguments: it used to
        // send one full-screen frame before looking at --text.
        let (url, brain) = stub_brain(anthropic_brain());
        let a = parse_args(&s(&["--brain", &url])).unwrap();
        let path = consent_file("bare");
        let (hooks, asked) = real_hooks(&path, &[]);
        let mut out = Vec::new();
        run_with_output("test", &a, fakes::backends(None).0, hooks, |l| out.push(l)).unwrap();
        let got = brain.join().unwrap();
        assert_eq!(got.frames, 0, "{out:?}");
        assert_eq!(got.kinds, [crate::protocol::ev::SESSION_CREATE]);
        assert!(
            out.iter().any(|l| l.starts_with("connected, no screen sent")),
            "{out:?}"
        );
        assert!(asked.borrow().is_empty(), "nothing to consent to");
    }

    #[test]
    fn a_real_run_names_the_recipients_and_waits_for_a_yes_before_the_first_frame() {
        let path = consent_file("ask");
        let args = |url: &str| parse_args(&s(&["--brain", url, "--text", "hi", "--seconds", "5"])).unwrap();

        // No one answers (no terminal): no frame, no request.
        let (url, brain) = stub_brain(anthropic_brain());
        let (hooks, asked) = real_hooks(&path, &[None]);
        let err = run_with_output("test", &args(&url), fakes::backends(None).0, hooks, |_| {}).unwrap_err();
        let got = brain.join().unwrap();
        assert!(err.starts_with("no screen sent"), "{err}");
        assert_eq!(got.frames, 0);
        assert_eq!(got.kinds, [crate::protocol::ev::SESSION_CREATE]);
        assert!(asked.borrow()[0].contains("to Anthropic"), "{:?}", asked.borrow());
        assert!(!path.exists());

        // Enter: the frame and the request go out, and the yes is kept.
        let (url, brain) = stub_brain(anthropic_brain());
        let (hooks, _) = real_hooks(&path, &[Some("\n")]);
        let mut out = Vec::new();
        run_with_output("test", &args(&url), fakes::backends(None).0, hooks, |l| out.push(l)).unwrap();
        let got = brain.join().unwrap();
        assert!(got.frames >= 1, "{out:?}");
        assert!(out.contains(&"consent: accepted for Anthropic".to_string()), "{out:?}");

        // The same recipients on the next run: no question.
        let (url, brain) = stub_brain(anthropic_brain());
        let (hooks, asked) = real_hooks(&path, &[]);
        run_with_output("test", &args(&url), fakes::backends(None).0, hooks, |_| {}).unwrap();
        assert!(brain.join().unwrap().frames >= 1);
        assert!(asked.borrow().is_empty());

        // A hosted safety check adds OpenAI: ask again before any frame.
        let mut more = anthropic_brain();
        more["decider"] = "openai:gpt-6-luna".into();
        let (url, brain) = stub_brain(more);
        let (hooks, asked) = real_hooks(&path, &[Some("n\n")]);
        let err = run_with_output("test", &args(&url), fakes::backends(None).0, hooks, |_| {}).unwrap_err();
        assert_eq!(err, "no screen sent: you did not accept");
        assert_eq!(brain.join().unwrap().frames, 0);
        assert!(asked.borrow()[0].contains("OpenAI is new"), "{:?}", asked.borrow());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_brain_that_proves_nothing_is_refused_before_anything_is_sent() {
        // A program that took the port first, and consent saved earlier for
        // the very company it names.
        let path = consent_file("refused");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"accepted": ["Anthropic"]}"#).unwrap();
        for extra in [&["--text", "hi", "--yes"][..], &["--text", "hi", "--fake"], &[]] {
            let (url, brain) = stub_brain(anthropic_brain());
            let mut args = s(&["--brain", &url, "--private", "Notes"]);
            args.extend(s(extra));
            let (mut hooks, asked) = real_hooks(&path, &[Some("yes")]);
            hooks.owner_token = None;
            let (backends, h) = fakes::backends(Some(FAKE_TARGET));
            let err = run_with_output("test", &parse_args(&args).unwrap(), backends, hooks, |_| {}).unwrap_err();
            let got = brain.join().unwrap();
            assert!(
                err.starts_with(NOT_VERIFIED) && err.contains("--use-running-brain"),
                "{err}"
            );
            assert_eq!(got.frames, 0);
            assert_eq!(got.kinds, [crate::protocol::ev::SESSION_CREATE], "no task text");
            assert_eq!(got.target_app, None, "not even the app's name");
            assert!(asked.borrow().is_empty() && *h.grabs.borrow() == 0 && h.ax_reads.borrow().is_empty());
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_brain_started_by_hand_is_verified_by_its_pairing_token() {
        let path = consent_file("paired");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let accepted = r#"{"accepted": ["Anthropic"]}"#;
        std::fs::write(&path, accepted).unwrap();
        let home = path.parent().unwrap();
        let folder = home.join(".airborne");
        std::fs::create_dir_all(&folder).unwrap();
        // What the brain wrote for its port, and the token it really holds.
        let run = |written: Option<&str>| {
            let (url, brain) = stub_brain(anthropic_brain());
            let port = url.rsplit(':').next().unwrap().split('/').next().unwrap().to_string();
            let file = folder.join(format!("pair-{port}.token"));
            if let Some(token) = written {
                std::fs::write(&file, format!("{token}\n")).unwrap();
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
                if written.is_some() {
                    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
                }
            }
            let (mut hooks, asked) = real_hooks(&path, &[]);
            hooks.owner_token = None;
            let a = parse_args(&s(&["--brain", &url, "--text", "hi", "--seconds", "5"])).unwrap();
            let mut out = Vec::new();
            let result = run_paired("test", &a, fakes::backends(None).0, hooks, |l| out.push(l), &|url| {
                pairing::token_in(home, url)
            });
            assert!(asked.borrow().is_empty(), "accepted before, so nothing is asked");
            assert!(!format!("{out:?} {result:?}").contains(written.unwrap_or("none")));
            (result, brain.join().unwrap(), out)
        };
        // The normal consent rules, and no --use-running-brain.
        let (result, got, out) = run(Some(TOKEN));
        result.unwrap();
        assert!(got.frames >= 1 && out.contains(&PAIRED.to_string()), "{out:?}");
        // Another program on the port cannot answer: as a wrong owner token.
        let (result, got, _) = run(Some(&"0".repeat(64)));
        assert_eq!(result.unwrap_err(), crate::session::NOT_OURS);
        assert_eq!((got.frames, got.kinds.len()), (0, 1), "only session.create");
        // No file, or one that is no token: unverified, as before.
        for written in [None, Some("not a token")] {
            let (result, got, _) = run(written);
            assert!(result.unwrap_err().starts_with(NOT_VERIFIED));
            assert_eq!((got.frames, got.kinds.len()), (0, 1));
        }
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn a_running_brain_the_user_allows_is_asked_about_on_every_run() {
        let path = consent_file("running");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let saved = r#"{"accepted": ["Anthropic"]}"#;
        std::fs::write(&path, saved).unwrap();
        let run = |extra: &[&str], answer: Option<&str>| {
            let (url, brain) = stub_brain(anthropic_brain());
            let mut args = s(&["--use-running-brain", "--brain", &url, "--text", "hi", "--seconds", "5"]);
            args.extend(s(extra));
            let (mut hooks, asked) = real_hooks(&path, &[answer]);
            hooks.owner_token = None;
            let a = parse_args(&args).unwrap();
            let result = run_with_output("test", &a, fakes::backends(None).0, hooks, |_| {});
            let asked = asked.borrow().clone();
            (result, brain.join().unwrap(), asked)
        };
        // No terminal, Enter alone, a no: refused, with nothing sent.
        for (extra, answer) in [
            (&["--yes"][..], None),
            (&["--fake"], None),
            (&[], Some("\n")),
            (&[], Some("n")),
        ] {
            let (result, got, asked) = run(extra, answer);
            assert!(result.unwrap_err().starts_with("no screen sent"));
            assert_eq!(got.frames, 0);
            assert_eq!(got.kinds, [crate::protocol::ev::SESSION_CREATE]);
            assert_eq!(asked.len(), 1, "asked although Anthropic was accepted before");
            assert!(
                asked[0].contains("was not started by Airborne and could not be verified"),
                "{asked:?}"
            );
        }
        for _ in 0..2 {
            let (result, got, asked) = run(&[], Some("yes\n"));
            result.unwrap();
            assert!(got.frames >= 1);
            assert_eq!(asked.len(), 1, "every run asks");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), saved, "the yes is not kept");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_remote_model_server_is_named_and_asked_about_before_the_first_frame() {
        let path = consent_file("gateway");
        let mut created = anthropic_brain();
        created["provider"] = "ollama:qwen3-vl:4b".into();
        created["remote_hosts"] = serde_json::json!([]);
        let args = |url: &str| parse_args(&s(&["--brain", url, "--text", "hi", "--seconds", "5"])).unwrap();
        let (url, brain) = stub_brain(created.clone());
        let (hooks, _) = real_hooks(&path, &[Some("")]);
        run_with_output("test", &args(&url), fakes::backends(None).0, hooks, |_| {}).unwrap();
        assert!(brain.join().unwrap().frames >= 1);

        created["remote_hosts"] = serde_json::json!(["gateway.example"]);
        let (url, brain) = stub_brain(created);
        let (hooks, asked) = real_hooks(&path, &[None]);
        let mut out = Vec::new();
        run_with_output("test", &args(&url), fakes::backends(None).0, hooks, |l| out.push(l)).unwrap_err();
        assert_eq!(brain.join().unwrap().frames, 0);
        assert!(asked.borrow()[0].contains("your own server at gateway.example is new"));
        assert!(!out.iter().any(|l| l.contains("this computer")), "{out:?}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn yes_and_use_running_brain_are_flags() {
        let a = parse_args(&s(&["--yes", "--use-running-brain"])).unwrap();
        assert!(a.yes && a.use_running_brain);
        let a = parse_args(&s(&[])).unwrap();
        assert!(!a.yes && !a.use_running_brain);
    }

    #[test]
    fn a_refused_request_ends_at_once_with_the_brains_words() {
        use crate::protocol::{encode, ev};
        use crate::transport::mem_pair;
        use serde_json::json;

        let cases = [
            (
                "airborne-windows/0.2",
                "missing_key",
                "No key for OpenRouter. Run setx OPENROUTER_API_KEY <your key> in a terminal, then start Airborne again.",
            ),
            (
                "airborne-linux/0.2",
                "missing_key",
                "No key for OpenRouter. Run export OPENROUTER_API_KEY=<your key>, then start Airborne from that terminal.",
            ),
            (
                "airborne-linux/0.2",
                "dry_run_only",
                "The demo model only runs in dry run.",
            ),
        ];
        for (client, code, message) in cases {
            let (transport, mut brain) = mem_pair();
            let mut c = Client::new(ClientConfig::new(client), transport, fakes::backends(None).0);
            let created = json!({"session": "s_1", "brain": "test"});
            brain
                .send_text(encode(ev::SESSION_CREATED, Some("s_1"), 0.0, 1, &created))
                .unwrap();
            c.start(Duration::from_secs(1)).unwrap();
            let error = json!({"code": code, "message": message});
            brain.send_text(encode(ev::ERROR, Some("s_1"), 1.0, 2, &error)).unwrap();
            // The clock stands still for a few reads: without the fix the
            // loop waits out the whole budget and says "timed out".
            let budget = Duration::from_secs(30);
            let mut clock = [0, 0, 0, 0].into_iter().map(Duration::from_secs);
            let outcome = wait_for_task(&mut c, budget, || clock.next().unwrap_or(budget));
            assert_eq!(outcome, Err(message.to_string()), "{client} {code}");
        }
    }

    #[test]
    fn refresh_only_while_the_task_is_pending() {
        use crate::protocol::{encode, ev};
        use crate::transport::mem_pair;
        use serde_json::json;

        let check = |states: &[&str], seconds, expected, frames| {
            let (transport, mut brain) = mem_pair();
            let (backends, h) = fakes::backends(Some(FAKE_TARGET));
            let mut cfg = ClientConfig::new("test");
            cfg.scope = CaptureScope::Private {
                display: 1,
                binding: FAKE_TARGET,
                name: "Fixture".into(),
            };
            let mut c = Client::new(cfg, transport, backends);
            let created = json!({"session": "s_1", "brain": "test"});
            brain
                .send_text(encode(ev::SESSION_CREATED, Some("s_1"), 0.0, 1, &created))
                .unwrap();
            c.start(Duration::from_secs(1)).unwrap();
            c.capture_once().unwrap();
            for (i, state) in states.iter().enumerate() {
                let task = json!({"task_id": 1, "state": state, "title": "test"});
                brain
                    .send_text(encode(ev::TASK_UPDATED, Some("s_1"), 1.0, i as u64 + 2, &task))
                    .unwrap();
            }
            // The first read reaches the one-second refresh boundary.
            let budget = Duration::from_secs(seconds);
            let mut clock = [0, 1, 1, 1].into_iter().map(Duration::from_secs);
            let outcome = wait_for_task(&mut c, budget, || clock.next().unwrap_or(budget));
            assert_eq!(outcome, expected);
            assert_eq!(*h.grabs.borrow(), frames);
            assert_eq!(h.ax_reads.borrow().len(), frames as usize);
        };
        check(&["done"], u64::MAX, Ok(()), 1);
        check(&["stopped"], 2, Err("task stopped".into()), 1);
        check(&["active"], 1, Err(TASK_TIMEOUT.into()), 1);
        check(&["active", "done"], 2, Ok(()), 2);
    }

    #[test]
    fn dry_run_is_the_default_and_drive_needs_consent() {
        let a = parse_args(&s(&["--fake", "--text", "hi"])).unwrap();
        assert_eq!(
            (a.mode, a.fake, a.brain.as_str()),
            (Mode::DryRun, true, DEFAULT_BRAIN_URL)
        );
        assert!(parse_args(&s(&["--text", "  "])).is_err());
        assert!(parse_args(&s(&["--mode", "drive"])).is_err());
        assert!(parse_args(&s(&["--mode", "drive", "--allow-drive"])).is_ok());
        assert!(parse_args(&s(&["--confirm", "ask"])).is_ok());
        assert!(parse_args(&s(&["--confirm", "maybe"])).is_err());
        assert!(
            parse_args(&s(&["--mode", "background"]))
                .unwrap_err()
                .contains("--private"),
            "full screen binds no app, so background could never act"
        );
        for mode in ["dry-run", "guide"] {
            assert!(parse_args(&s(&["--mode", mode])).is_ok(), "{mode} needs no --private");
        }
        assert!(parse_args(&s(&["--mode"])).is_err());
        assert!(parse_args(&s(&["--bogus"])).is_err());
        assert_eq!(
            parse_args(&s(&["--mode", "background", "--private", "FixtureApp"]))
                .unwrap()
                .private
                .as_deref(),
            Some("FixtureApp")
        );
    }
}
