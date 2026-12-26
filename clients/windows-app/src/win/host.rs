//! The worker's view of Windows: the brain process, the user's app and the
//! real capture and input backends.

use std::net::SocketAddr;
use std::os::windows::process::CommandExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, Ordering};

use airborne_client_core::backend::Backends;
use airborne_client_core::owner::{self, Place};
use airborne_client_core::privacy::TargetBinding;
use airborne_client_core::protocol::DEFAULT_BRAIN_URL;
use airborne_client_core::protocol::DisplayInfo;
use airborne_client_core::session::UserMonitor;
use airborne_client_core::transport::loopback_addr;
use airborne_windows::brain::{self, StartedBrain};
use airborne_windows::win::probe::app_name;
use airborne_windows::win::{self as real, probe};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

use super::{pointer, sys};
use crate::data::Settings;
use crate::text;
use crate::worker::{Brain, Host};

pub struct WinHost {
    /// The window the user worked in last, that is not ours.
    pub front: Arc<AtomicIsize>,
    ready: bool,
}

impl WinHost {
    pub fn new(front: Arc<AtomicIsize>) -> WinHost {
        WinHost { front, ready: false }
    }
}

const NO_PYTHON: &str = "The brain's Python is missing. In the Airborne folder run scripts\\windows-start.ps1 once; it installs what is needed.";

/// The Python that runs the brain: the installed one, else a checkout's.
pub fn python() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    brain::bundled_python(&exe).or_else(|| brain::checkout_python(&exe))
}

/// `airborne notes --json ARGS`: what it answered (its last line of JSON).
pub fn notes(args: &[String]) -> Option<serde_json::Value> {
    let out = std::process::Command::new(python()?)
        .args(["-I", "-B", "-m", "airborne.cli", "notes", "--json"])
        .args(args)
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let last = text.lines().rev().find(|l| l.starts_with('{'))?;
    serde_json::from_str(last).ok()
}

/// The entry an MCP client's settings file needs to reach this app.
pub fn mcp_entry() -> String {
    let python = python().map(|p| p.display().to_string()).unwrap_or("python".into());
    let entry = serde_json::json!({ "mcpServers": { "airborne": {
        "command": python,
        "args": ["-I", "-B", "-m", "airborne.cli", "mcp"],
        "env": { "AIRBORNE_MCP_APP_ONLY": "1" },
    }}});
    serde_json::to_string_pretty(&entry).unwrap_or_default()
}

impl Host for WinHost {
    fn start_brain(&mut self, s: &Settings) -> Result<Brain, String> {
        let python = python().ok_or(NO_PYTHON)?;
        let asked = loopback_addr(DEFAULT_BRAIN_URL)?;
        // Always our own brain, on the next port when one is taken.
        let mut addr = None;
        for i in 0..20u16 {
            let a = SocketAddr::new(asked.ip(), asked.port() + i);
            if !brain::listening(a)
                && let Ok(Place::Start { addr: free, .. }) =
                    owner::place(a, &|x| owner::listener(x, std::time::Duration::from_secs(1)))
            {
                addr = Some(free);
                break;
            }
        }
        let addr = addr.ok_or("No free port for the brain. Restart the PC and try again.")?;
        let token = owner::random_hex()?;
        let mut cmd = brain::command(&python, addr, &token);
        cmd.creation_flags(CREATE_NO_WINDOW.0)
            .env("AIRBORNE_PROVIDER", s.spec())
            .env("AIRBORNE_DECIDER", "local")
            .env(
                "AIRBORNE_STT",
                if s.speech == "gemini" {
                    "gemini:gemini-3.5-flash-lite"
                } else {
                    "off"
                },
            )
            .env("AIRBORNE_STT_LANGUAGE", &s.language)
            .env_remove("AIRBORNE_LIVE_PROVIDER");
        if let Some(model) = s.live_model() {
            cmd.env("AIRBORNE_LIVE_PROVIDER", model);
        }
        // Only the keys this choice needs, only in that process.
        for p in &text::PROVIDERS {
            let Some(name) = p.key else { continue };
            let used = p.name == s.provider().name || (p.name == "Gemini" && (s.speech == "gemini" || s.live));
            match sys::read_key(name).filter(|_| used) {
                Some(key) => cmd.env(name, key),
                None => cmd.env_remove(name),
            };
        }
        let started = StartedBrain::start(cmd, addr, brain::START_WAIT)?;
        Ok(Brain {
            url: owner::url(addr),
            token: Some(token),
            keep: Box::new(started),
        })
    }

    fn front_app(&mut self) -> Option<(TargetBinding, String)> {
        let h = probe::hwnd(self.front.load(Ordering::SeqCst));
        let (pid, _) = probe::owner_of(h);
        let start_time = probe::start_time(pid)?;
        Some((TargetBinding { pid, start_time }, app_name(pid)?))
    }

    fn find_app(&mut self, name: &str) -> Result<TargetBinding, String> {
        let t = real::find_target(name).map_err(|_| format!("{name} is not open. Open it, then ask again."))?;
        if t.pid == std::process::id() {
            return Err("Airborne cannot work in its own windows. Pick another app.".into());
        }
        Ok(t)
    }

    fn display(&mut self, displays: &[DisplayInfo]) -> u32 {
        let p = pointer();
        displays
            .iter()
            .find(|d| {
                let [x, y] = d.origin;
                p.0 >= x && p.1 >= y && p.0 < x + d.width_pt && p.1 < y + d.height_pt
            })
            .or(displays.first())
            .map_or(1, |d| d.id)
    }

    fn backends(&mut self, target: Option<TargetBinding>, background: bool) -> Result<Backends, String> {
        if !self.ready {
            real::init()?;
            self.ready = true;
        }
        real::backends(target, background)
    }

    fn monitor(&mut self) -> Result<UserMonitor, String> {
        let m = real::monitor::Monitor::start()?;
        Ok(Box::new(move || m.drain()))
    }
}
