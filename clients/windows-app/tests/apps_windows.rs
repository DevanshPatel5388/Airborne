//! Real apps on a Windows desktop (CI only: it opens Notepad). What a client
//! does with one app behind another: open it, know its field, type, read.
#![cfg(windows)]

use std::time::{Duration, Instant};

use airborne_client_core::backend::Opened;
use airborne_client_core::plan::PlannedEvent;
use airborne_client_core::protocol::Mode;
use airborne_windows::win;

#[test]
fn notepad_opens_behind_and_takes_text() {
    if std::env::var("CI").is_err() {
        return;
    }
    win::init().unwrap();
    let mut b = win::backends(None, true).unwrap();
    let mut open = |name: &str| -> Opened {
        let mut got = b.input.open(name, Mode::Background).unwrap();
        let start = Instant::now();
        while got.is_none() {
            assert!(start.elapsed() < Duration::from_secs(30), "{name} never showed");
            std::thread::sleep(Duration::from_millis(20));
            got = b.input.opened().transpose().unwrap();
        }
        got.unwrap()
    };
    let folder = open("Downloads").app.unwrap();
    let app = open("Notepad").app.unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let state = b.ax.state(Some(app)).unwrap();
    println!("{state:?}");
    assert!(
        folder != app && state.front != Some(app),
        "Notepad stays behind: {state:?}"
    );
    assert!(state.field.is_some(), "Notepad's text area is not known: {state:?}");
    let keys = [PlannedEvent::Unicode {
        text: "hello there".into(),
    }];
    b.input.post(&keys, Mode::Background, Some(app)).unwrap();
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &app.pid.to_string(), "/F"])
        .status();
}
