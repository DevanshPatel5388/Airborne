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

pub fn app_name(pid: u32) -> Option<String> {
    let path = probe::image_path(pid)?;
    let file = path.rsplit('\\').next()?;
    Some(
        file.strip_suffix(".exe")
            .or(file.strip_suffix(".EXE"))
            .unwrap_or(file)
            .to_string(),
    )
}

impl Host for WinHost {
    fn start_brain(&mut self, s: &Settings) -> Result<Brain, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let python = brain::bundled_python(&exe)
            .or_else(|| brain::checkout_python(&exe))
            .ok_or(NO_PYTHON)?;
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
            .env("AIRBORNE_STT_LANGUAGE", &s.language);
        // Only the keys this choice needs, only in that process.
        for p in &text::PROVIDERS {
            let Some(name) = p.key else { continue };
            let used = p.name == s.provider().name || (p.name == "Gemini" && s.speech == "gemini");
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
