//! What the session does when a frame cannot be masked or input would reach a
//! protected window. Fake OS backends, no real screen or input.

use std::time::Duration;

use airborne_client_core::backend::{NOT_MASKED, Place};
use airborne_client_core::fakes::{self, FakeHandles};
use airborne_client_core::privacy::{AxNode, CaptureScope, TargetBinding};
use airborne_client_core::protocol::*;
use airborne_client_core::transport::{Incoming, MemTransport, Transport, mem_pair};
use airborne_client_core::{Client, ClientConfig};
use serde_json::{Value, json};

const APP: TargetBinding = TargetBinding { pid: 7, start_time: 1 };
const T: Duration = Duration::from_millis(200);

fn session(mode: Mode, private: bool) -> (Client<MemTransport>, MemTransport, FakeHandles) {
    let (ours, mut brain) = mem_pair();
    let (backends, handles) = fakes::backends(private.then_some(APP));
    let mut cfg = ClientConfig::new("airborne-test/0.1");
    cfg.mode = mode;
    cfg.drive_consent = true;
    if private {
        cfg.scope = CaptureScope::Private {
            display: 1,
            binding: APP,
            name: "Vault".into(),
        };
    }
    let created = json!({"type": "session.created", "id": "e", "session": "s", "ts": 1.0, "data": {"session": "s", "brain": "airborne/0.2"}});
    brain.send_text(created.to_string()).unwrap();
    let mut c = Client::new(cfg, ours, backends);
    c.start(Duration::from_secs(1)).unwrap();
    (c, brain, handles)
}

/// Everything the client sent: (event type, data); pictures as "media".
fn sent(brain: &mut MemTransport) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    while let Some(m) = brain.recv(Duration::from_millis(20)).unwrap() {
        out.push(match m {
            Incoming::Text(t) => {
                let v: Value = serde_json::from_str(&t).unwrap();
                (v["type"].as_str().unwrap().into(), v["data"].clone())
            }
            Incoming::Binary(_) => ("media".into(), Value::Null),
            Incoming::Closed => break,
        });
    }
    out
}

fn run(c: &mut Client<MemTransport>, brain: &mut MemTransport, line: &str, mode: &str) -> Value {
    sent(brain);
    let cmds = json!({"type": "computer.commands", "id": "e", "session": "s", "ts": 1.0,
        "data": {"cmds": [{"cmd_id": "c1", "line": line, "frame_seq": 1, "mode": mode}]}});
    brain.send_text(cmds.to_string()).unwrap();
    c.pump(T).unwrap();
    let results = sent(brain);
    let (_, data) = results.iter().find(|(k, _)| k == "computer.command.results").unwrap();
    data["results"][0].clone()
}

#[test]
fn a_frame_that_cannot_be_masked_is_never_sent() {
    let (mut c, mut brain, h) = session(Mode::DryRun, false);
    sent(&mut brain);
    *h.fail.borrow_mut() = Some(format!("{NOT_MASKED}text recognition: busy"));
    for _ in 0..5 {
        assert!(!c.capture_once().unwrap());
    }
    assert!(sent(&mut brain).is_empty(), "no picture and no frame data");
    let why = c.capture_once().unwrap_err();
    assert!(why.contains("text recognition"), "{why}");
}

#[test]
fn one_failure_only_skips_that_capture() {
    let (mut c, _brain, h) = session(Mode::DryRun, false);
    for _ in 0..20 {
        *h.fail.borrow_mut() = Some(format!("{NOT_MASKED}busy"));
        assert!(!c.capture_once().unwrap());
        *h.fail.borrow_mut() = None;
        assert!(c.capture_once().unwrap());
    }
}

#[test]
fn drive_never_types_or_clicks_in_a_protected_window() {
    let (mut c, mut brain, h) = session(Mode::Drive, false);
    assert!(c.capture_once().unwrap());
    h.protected.borrow_mut().push(Place::Front);
    for line in ["type \"hello\"", "press enter"] {
        let r = run(&mut c, &mut brain, line, "drive");
        assert_eq!(r["ok"], false, "{line}");
        assert!(r["error"].as_str().unwrap().contains("protected window"), "{r}");
    }
    h.protected.borrow_mut().clear();
    assert_eq!(run(&mut c, &mut brain, "press enter", "drive")["ok"], true);
    h.protected.borrow_mut().push(Place::Point([10.5, 20.5]));
    assert_eq!(run(&mut c, &mut brain, "click 10 20", "drive")["ok"], false);
    assert_eq!(run(&mut c, &mut brain, "click 30 40", "drive")["ok"], true);
}

#[test]
fn a_protected_app_lists_no_elements() {
    let (mut c, mut brain, h) = session(Mode::Background, true);
    h.tree.borrow_mut().push(AxNode {
        role: "button".into(),
        title: Some("Balance 1,204.10".into()),
        enabled: true,
        owner: Some(APP),
        rect: [10, 10, 50, 20],
        ..Default::default()
    });
    h.protected.borrow_mut().push(Place::App(APP));
    sent(&mut brain);
    assert!(c.capture_once().unwrap());
    let all = sent(&mut brain);
    assert!(!format!("{all:?}").contains("Balance"), "{all:?}");
    assert!(h.ax_reads.borrow().is_empty(), "not even read");
}
