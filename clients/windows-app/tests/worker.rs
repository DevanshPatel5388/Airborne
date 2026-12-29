//! The app's worker against the real brain with a scripted model, on any OS.
//! Skipped when AIRBORNE_PYTHON (a Python with the brain installed) is unset.

use std::cell::RefCell;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use airborne_app::data::Settings;
use airborne_app::worker::{Asked, Brain, Cmd, Host, Out, Worker};
use airborne_client_core::backend::{Backends, OpenKind, Opened};
use airborne_client_core::fakes;
use airborne_client_core::privacy::TargetBinding;
use airborne_client_core::protocol::DisplayInfo;
use airborne_client_core::safety::{UserEvent, UserEventKind};
use airborne_client_core::session::UserMonitor;

const APP: TargetBinding = TargetBinding { pid: 7, start_time: 1 };
const PAINT: TargetBinding = TargetBinding { pid: 8, start_time: 1 };

struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Fake {
    python: String,
    provider: &'static str,
    /// Where the brain says how MCP clients reach it.
    control: std::path::PathBuf,
    /// What the scripted model writes, one reply per turn.
    script: Option<std::path::PathBuf>,
    /// Backends handed out, and grabs made through them.
    made: Arc<AtomicU64>,
    grabs: Arc<AtomicU64>,
    esc: Arc<AtomicU64>,
    seen: Rc<RefCell<Vec<Rc<RefCell<u32>>>>>,
}

impl Host for Fake {
    fn start_brain(&mut self, _: &Settings) -> Result<Brain, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let token = "7".repeat(64);
        let mut child = Command::new(&self.python)
            .arg(root.join("clients/scripts/fake_brain.py"))
            .args(["--provider", self.provider, "--data-dir"])
            .arg(std::env::temp_dir().join(format!("airborne-worker-{}", std::process::id())))
            .arg("--control")
            .arg(&self.control)
            .env("AIRBORNE_OWNER_TOKEN", &token)
            .env("PYTHONPATH", root.join("src"))
            .envs(self.script.iter().map(|p| ("AIRBORNE_FAKE_SCRIPT_FILE", p)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let port = line.trim().strip_prefix("PORT ").ok_or("no port")?;
        Ok(Brain {
            url: format!("ws://127.0.0.1:{port}/v1/session"),
            token: Some(token),
            keep: Box::new(Kill(child)),
        })
    }
    fn front_app(&mut self) -> Option<(TargetBinding, String)> {
        Some((APP, "Notepad".into()))
    }
    fn find_app(&mut self, name: &str) -> Result<TargetBinding, String> {
        if name == "Notepad" {
            Ok(APP)
        } else {
            Err(format!("{name} is not open"))
        }
    }
    fn display(&mut self, d: &[DisplayInfo]) -> u32 {
        d.first().map_or(1, |d| d.id)
    }
    fn backends(&mut self, target: Option<TargetBinding>, _: bool) -> Result<Backends, String> {
        self.made.fetch_add(1, Ordering::SeqCst);
        let (mut b, h) = fakes::backends(target);
        if self.script.is_some() {
            // Two apps to open, each with a window.
            let mut capture = fakes::FakeCapture::new();
            capture.owner = target;
            capture.grabs = h.grabs.clone();
            let mut apps = std::collections::HashMap::new();
            for (name, app) in [("Notepad", APP), ("Paint", PAINT)] {
                capture.windows.push(airborne_client_core::privacy::WindowInfo {
                    owner: app,
                    rect: [100.0, 100.0, 800.0, 500.0],
                    on_screen: true,
                });
                h.alive.borrow_mut().insert(app.pid, app.start_time);
                let kind = OpenKind::App;
                apps.insert(
                    name.into(),
                    Opened {
                        kind,
                        name: name.into(),
                        app: Some(app),
                    },
                );
            }
            b.capture = Box::new(capture);
            *h.apps.borrow_mut() = Some(apps);
            *h.state.borrow_mut() = Some(airborne_client_core::backend::AppState {
                front: None,
                front_name: None,
                pointer: [1.0, 1.0],
                field: Some("Text editor".into()),
                secure: false,
            });
        }
        self.seen.borrow_mut().push(h.grabs);
        Ok(b)
    }
    fn monitor(&mut self) -> Result<UserMonitor, String> {
        let (esc, seen, grabs) = (self.esc.clone(), self.seen.clone(), self.grabs.clone());
        Ok(Box::new(move || {
            grabs.store(
                seen.borrow().iter().map(|g| u64::from(*g.borrow())).sum(),
                Ordering::SeqCst,
            );
            (0..esc.swap(0, Ordering::SeqCst))
                .map(|i| UserEvent {
                    kind: UserEventKind::KeyDown { escape: true },
                    tag: 0,
                    t: 100.0 + i as f64 * 0.1,
                    at: None,
                })
                .collect()
        }))
    }
}

/// One acting task at a time on a computer: the brain refuses a second.
static ACTING: Mutex<()> = Mutex::new(());

struct Rig {
    tx: Sender<Cmd>,
    rx: Receiver<Out>,
    grabs: Arc<AtomicU64>,
    esc: Arc<AtomicU64>,
    stops: Arc<AtomicU64>,
    control: std::path::PathBuf,
}

fn rig(provider: &'static str, change: impl FnOnce(&mut Settings)) -> Option<Rig> {
    scripted(provider, None, change)
}

fn scripted(provider: &'static str, script: Option<&str>, change: impl FnOnce(&mut Settings)) -> Option<Rig> {
    let python = std::env::var("AIRBORNE_PYTHON").ok()?;
    let mut s = Settings {
        accepted: Some(vec![]),
        ..Settings::default()
    };
    change(&mut s);
    let (tx, cmds) = channel();
    let (out, rx) = channel();
    let (grabs, esc, stops) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
    );
    let script = script.map(|text| {
        let p = std::env::temp_dir().join(format!("airborne-script-{}.txt", std::process::id()));
        std::fs::write(&p, text).unwrap();
        p
    });
    static RIGS: AtomicU64 = AtomicU64::new(0);
    let n = RIGS.fetch_add(1, Ordering::SeqCst);
    let control = std::env::temp_dir().join(format!("airborne-control-{}-{n}.json", std::process::id()));
    let door = control.clone();
    let (g, e, st) = (grabs.clone(), esc.clone(), stops.clone());
    std::thread::spawn(move || {
        let host = Fake {
            python,
            provider,
            control: door,
            script,
            made: Arc::default(),
            grabs: g,
            esc: e,
            seen: Rc::default(),
        };
        Worker::new(host, s, st, Box::new(move |o| drop(out.send(o)))).run(cmds);
    });
    Some(Rig {
        tx,
        rx,
        grabs,
        esc,
        stops,
        control,
    })
}

/// What `airborne mcp` sends for a tool call, and the answer.
fn mcp(control: &Path, mut req: serde_json::Value) -> serde_json::Value {
    let end: serde_json::Value = serde_json::from_slice(&std::fs::read(control).unwrap()).unwrap();
    req["token"] = end["token"].clone();
    let mut s = std::net::TcpStream::connect(("127.0.0.1", end["port"].as_u64().unwrap() as u16)).unwrap();
    std::io::Write::write_all(&mut s, format!("{req}\n").as_bytes()).unwrap();
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

impl Rig {
    fn mcp(&self, req: serde_json::Value) -> serde_json::Value {
        mcp(&self.control, req)
    }
    fn next(&self, what: impl Fn(&Out) -> bool) -> Out {
        loop {
            let o = self.rx.recv_timeout(Duration::from_secs(40)).expect("it never came");
            if what(&o) {
                return o;
            }
        }
    }
    fn run(&self, text: &str) {
        let _ = self.tx.send(Cmd::Run {
            agent: None,
            text: text.into(),
            memory: String::new(),
        });
    }
    /// Everything until the task ended, answering questions with `yes`.
    fn until_end(&self, yes: Option<bool>) -> Vec<Out> {
        let mut all = Vec::new();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(60) {
            let Ok(o) = self.rx.recv_timeout(Duration::from_secs(60)) else {
                break;
            };
            if let (Some(yes), Out::Event(e)) = (yes, &o) {
                let v: serde_json::Value = serde_json::from_str(e).unwrap();
                if v["type"] == "confirm.request" {
                    let id = v["data"]["confirm_id"].as_str().unwrap();
                    let _ = self.tx.send(Cmd::Answer(id.into(), yes));
                }
            }
            let end = matches!(o, Out::Ended(_));
            all.push(o);
            if end {
                return all;
            }
        }
        panic!("the task never ended: {all:?}");
    }
}

fn kinds(all: &[Out]) -> Vec<String> {
    all.iter()
        .filter_map(|o| match o {
            Out::Event(e) => Some(
                serde_json::from_str::<serde_json::Value>(e).ok()?["type"]
                    .as_str()?
                    .to_string(),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn a_task_runs_ends_and_shares_nothing_afterwards() {
    let Some(r) = rig("fake:demo", |_| {}) else { return };
    r.run("search for Jev");
    let all = r.until_end(Some(true));
    assert_eq!(all.last(), Some(&Out::Ended(None)), "{all:?}");
    assert!(all.contains(&Out::Brain("ready", String::new())));
    assert!(
        kinds(&all).iter().any(|k| k == "computer.commands"),
        "{:?}",
        kinds(&all)
    );
    assert!(
        all.iter().any(|o| matches!(o, Out::Preview(_))) && all.iter().any(|o| matches!(o, Out::Acted(_))),
        "{all:?}"
    );
    let grabs = r.grabs.load(Ordering::SeqCst);
    assert!(grabs > 0);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(r.grabs.load(Ordering::SeqCst), grabs, "no capture between tasks");
    // The conversation goes on over the same connection.
    r.run("search for Jev");
    let again = r.until_end(Some(true));
    assert_eq!(again.last(), Some(&Out::Ended(None)), "{again:?}");
    assert!(
        !again.iter().any(|o| matches!(o, Out::Brain(..))),
        "the brain was not restarted"
    );
    assert!(
        !kinds(&again).iter().any(|k| k == "session.created"),
        "the same session"
    );
}

#[test]
fn nothing_starts_before_the_user_accepts() {
    let Some(r) = rig("fake:demo", |s| s.accepted = None) else {
        return;
    };
    r.run("search for Jev");
    let all = r.until_end(None);
    assert!(
        matches!(&all[..], [Out::Ended(Some(why))] if why.contains("accept")),
        "{all:?}"
    );
}

#[test]
fn esc_twice_and_stop_end_the_task() {
    let Some(r) = rig("fake:demo", |_| {}) else { return };
    r.run("search for Jev");
    while !matches!(r.rx.recv_timeout(Duration::from_secs(30)), Ok(Out::Began { .. })) {}
    r.esc.store(2, Ordering::SeqCst);
    let all = r.until_end(None);
    assert!(all.contains(&Out::Stopped), "{all:?}");
    // And it can start again.
    r.run("search for Jev");
    while !matches!(r.rx.recv_timeout(Duration::from_secs(30)), Ok(Out::Began { .. })) {}
    r.stops.fetch_add(1, Ordering::SeqCst);
    r.tx.send(Cmd::Stop).unwrap();
    let all = r.until_end(None);
    assert!(all.contains(&Out::Stopped), "{all:?}");
}

#[test]
fn private_mode_names_what_is_missing() {
    let Some(r) = rig("fake:demo", |s| {
        s.private = true;
        s.private_app = "Paint".into();
    }) else {
        return;
    };
    r.run("search for Jev");
    let all = r.until_end(None);
    assert_eq!(all.last(), Some(&Out::Ended(Some("Paint is not open".into()))));
    assert_eq!(r.grabs.load(Ordering::SeqCst), 0);
}

#[test]
fn talking_sends_the_recording_and_the_transcript_runs() {
    let Some(r) = rig("fake:demo", |_| {}) else { return };
    let send = |c| r.tx.send(c).unwrap();
    send(Cmd::TalkStart { memory: String::new() });
    let tone: Vec<u8> = (0..24000)
        .map(|i| ((f64::from(i) * 0.1).sin() * 9000.0) as i16)
        .collect::<Vec<i16>>()
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    for chunk in tone.chunks(4800) {
        send(Cmd::Audio(chunk.to_vec()));
    }
    send(Cmd::TalkEnd);
    let all = r.until_end(Some(true));
    assert!(kinds(&all).iter().any(|k| k == "task.updated"), "{all:?}");
}

#[test]
fn one_background_task_works_in_two_apps() {
    let _one = ACTING.lock().unwrap_or_else(|e| e.into_inner());
    let script = "open \"Paint\"\n---\nnote \"seen\"\nopen \"Notepad\"\n---\nwait 600\n---\ntype \"hello there you\"\n---\ndone \"both\"\n";
    let Some(r) = scripted("fake:two", Some(script), |s| s.mode = "background".into()) else {
        return;
    };
    r.run("copy what is in one app to the other");
    let all = r.until_end(Some(true));
    assert_eq!(all.last(), Some(&Out::Ended(None)), "{all:?}");
    assert!(
        !kinds(&all).iter().any(|k| k == "confirm.request"),
        "typing into a known text field does not ask: {all:?}"
    );
    let lines: Vec<String> = all
        .iter()
        .filter_map(|o| match o {
            Out::Event(e) => serde_json::from_str::<serde_json::Value>(e).ok(),
            _ => None,
        })
        .filter(|v| v["type"] == "computer.commands")
        .flat_map(|v| v["data"]["cmds"].as_array().cloned().unwrap_or_default())
        .filter_map(|c| c["line"].as_str().map(str::to_string))
        .filter(|l| !l.starts_with("note") && !l.starts_with("wait") && !l.starts_with("done"))
        .collect();
    assert_eq!(
        lines,
        ["open \"Paint\"", "open \"Notepad\"", "type \"hello there you\""],
        "{all:?}"
    );
    let states = all.iter().filter(
        |o| matches!(o, Out::Event(e) if e.contains("\"state\":\"done\"") || e.contains("\"state\": \"done\"")),
    );
    assert!(states.count() > 0, "{all:?}");
}

#[test]
fn an_app_that_is_not_there_is_said_to_be_missing() {
    let _one = ACTING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = scripted("fake:demo", Some("done \"x\"\n"), |s| {
        s.mode = "drive".into();
        s.drive_consent = true;
    }) else {
        return;
    };
    r.run("open zzqqx");
    let all = r.until_end(Some(true));
    assert!(
        all.iter()
            .any(|o| matches!(o, Out::Event(e) if e.contains("no app or folder by that name"))),
        "{all:#?}"
    );
    assert!(
        all.iter().any(|o| matches!(o, Out::Failed(_))),
        "its step is not shown as done"
    );
}

fn is(o: &Out, kind: &str) -> bool {
    matches!(o, Out::Event(e) if serde_json::from_str::<serde_json::Value>(e).unwrap()["type"] == kind)
}

#[test]
fn live_listens_until_it_is_ended_and_acts_on_what_it_hears() {
    let _one = ACTING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = rig("fake:demo", |s| {
        s.live = true;
        s.accepted = Some(vec!["Google".into()]);
    }) else {
        return;
    };
    let _ = r.tx.send(Cmd::Live(true, String::new()));
    let Out::Event(on) = r.next(|o| is(o, "live.state")) else {
        unreachable!()
    };
    assert!(on.contains("true"), "{on}");
    // Half a second of sound, then quiet: one thing said.
    let tone: Vec<u8> = (0..960i32)
        .flat_map(|i| (((i % 60) - 30) as i16 * 400).to_le_bytes())
        .collect();
    for i in 0..40 {
        let _ = r.tx.send(Cmd::Audio(if i < 13 { tone.clone() } else { vec![0; 1920] }));
        std::thread::sleep(Duration::from_millis(20));
    }
    let Out::Event(heard) = r.next(|o| is(o, "live.transcript")) else {
        unreachable!()
    };
    assert!(heard.contains("utterance 1"), "{heard}");
    r.next(|o| is(o, "computer.commands") || is(o, "computer.safety.started") || is(o, "say") || is(o, "ax.query"));
    let _ = r.tx.send(Cmd::Live(false, String::new()));
    r.next(|o| matches!(o, Out::Ended(None)));
    let grabs = r.grabs.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(r.grabs.load(Ordering::SeqCst), grabs, "nothing is captured after Live");
}

#[test]
fn another_agent_starts_and_follows_a_task_but_never_gets_the_screen() {
    let _one = ACTING.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = rig("fake:demo", |s| s.agents = true) else {
        return;
    };
    let _ = r.tx.send(Cmd::Connect);
    r.next(|o| matches!(o, Out::Brain("ready", _)));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(r.grabs.load(Ordering::SeqCst), 0, "being reachable shares nothing");
    let text = |v: &serde_json::Value| v["error"].as_str().unwrap_or("").to_string();
    for op in ["observe", "act", "decide"] {
        let no = r.mcp(serde_json::json!({ "op": op, "lines": [], "questions": [] }));
        assert!(text(&no).contains("does not hand out the screen"), "{no}");
    }
    let no = r.mcp(serde_json::json!({ "op": "run_task", "text": "x", "mode": "drive" }));
    assert!(text(&no).contains("the user picks the mode"), "{no}");
    let no = r.mcp(serde_json::json!({ "op": "run_task", "text": "x", "provider": "openai:gpt" }));
    assert!(text(&no).contains("the user picks the model"), "{no}");

    // The app's own window says yes, as model.rs does.
    let go = |yes: bool| {
        std::thread::scope(|s| {
            let door = r.control.clone();
            let asked = s.spawn(move || mcp(&door, serde_json::json!({ "op": "run_task", "text": "search for Jev" })));
            let Out::Event(e) = r.next(|o| is(o, "agent.request")) else {
                unreachable!()
            };
            let d = serde_json::from_str::<serde_json::Value>(&e).unwrap()["data"].clone();
            let id = d["request_id"].as_str().unwrap().to_string();
            let _ = r.tx.send(if yes {
                Cmd::Run {
                    text: d["text"].as_str().unwrap().into(),
                    memory: String::new(),
                    agent: Some(Asked { id, dry_run: true }),
                }
            } else {
                Cmd::Refuse(id, "Airborne is paused.".into())
            });
            asked.join().unwrap()
        })
    };
    assert_eq!(text(&go(false)), "Airborne is paused.");
    let started = go(true);
    let id = started["value"]["task_id"].as_i64().expect("a task id");
    r.until_end(Some(true));
    std::thread::sleep(Duration::from_millis(500));
    let done = r.mcp(serde_json::json!({ "op": "task_status", "id": id }));
    assert_eq!(done["value"]["state"], "done", "{done}");
    let all = r.mcp(serde_json::json!({ "op": "tasks" }));
    assert_eq!(all["value"].as_array().unwrap().len(), 1, "{all}");
}

#[test]
fn other_agents_are_refused_until_the_user_allows_them() {
    let Some(r) = rig("fake:demo", |_| {}) else { return };
    r.run("search for Jev");
    r.next(|o| is(o, "computer.commands"));
    let no = r.mcp(serde_json::json!({ "op": "observe" }));
    assert!(no["error"].as_str().unwrap_or("").contains("Settings > Agents"), "{no}");
    r.until_end(Some(true));
}
