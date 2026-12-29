//! What the app remembers: settings, task history and the short memory, as
//! JSON files in the user's own data folder. No key is ever in them (keys
//! are in Windows Credential Manager), and private values in task titles are
//! hidden by the same rules as everywhere else.

use std::path::{Path, PathBuf};

use airborne_client_core::disclosure::{env_base_url, on_this_computer, recipient, remote_servers, self_hosted_label};
use airborne_client_core::hide::hide;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::text::{self, Provider};

/// A global shortcut: Win32 virtual key plus modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shortcut {
    pub vk: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
}

impl Shortcut {
    pub const fn new(vk: u32, ctrl: bool, alt: bool, shift: bool) -> Shortcut {
        Shortcut {
            vk,
            ctrl,
            alt,
            shift,
            win: false,
        }
    }
    pub fn display(&self) -> String {
        let mut out = Vec::new();
        for (on, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.win, "Win"),
        ] {
            if on {
                out.push(name.to_string());
            }
        }
        out.push(key_name(self.vk));
        out.join("+")
    }
    /// Typing must stay possible: a shortcut needs Ctrl, Alt or Win, or to be
    /// a function key; and Windows' own ones are refused.
    pub fn problem(&self) -> Option<&'static str> {
        let f_key = (0x70..=0x87).contains(&self.vk);
        if self.vk == 0 || matches!(self.vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
            return Some("Press a key together with Ctrl or Alt.");
        }
        if !(self.ctrl || self.alt || self.win || f_key) {
            return Some("Add Ctrl or Alt, so the key still types.");
        }
        if self.vk == 0x1B {
            return Some("Esc is for stopping.");
        }
        let taken = [
            Shortcut::new(0x09, false, true, false),
            Shortcut::new(0x73, false, true, false),
            Shortcut::new(0x20, false, true, false),
            Shortcut::new(0x2E, true, true, false),
            Shortcut::new(0x43, true, false, false),
            Shortcut::new(0x56, true, false, false),
            Shortcut::new(0x58, true, false, false),
            Shortcut::new(0x5A, true, false, false),
            Shortcut::new(0x41, true, false, false),
            Shortcut::new(0x53, true, false, false),
        ];
        if self.win || taken.contains(self) {
            return Some("Windows and your apps use that one. Pick another.");
        }
        None
    }
}

fn key_name(vk: u32) -> String {
    match vk {
        0x20 => "Space".into(),
        0x0D => "Enter".into(),
        0x09 => "Tab".into(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        _ => format!("Key {vk}"),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: String,
    pub model: String,
    /// dry-run | background | drive | guide
    pub mode: String,
    pub drive_consent: bool,
    /// Private mode: share only `private_app`.
    pub private: bool,
    pub private_app: String,
    pub show_buddy: bool,
    pub follow_cursor: bool,
    /// slow | normal | fast
    pub pointer_speed: String,
    pub let_model_see: bool,
    /// The desktop shows softly through the windows (Windows 11).
    pub glass: bool,
    /// Speech to text: "off", "windows" (on this PC) or "gemini".
    pub speech: String,
    pub language: String,
    pub microphone: String,
    pub speak_replies: bool,
    /// 0 to 1.
    pub speak_rate: f64,
    /// Live mode may be turned on from the panel: it streams the microphone
    /// and the screen to Google while it is on.
    pub live: bool,
    /// Live keeps listening while it talks, and stops when the user does.
    pub talk_over: bool,
    /// Programs on this PC may give Airborne tasks (MCP).
    pub agents: bool,
    /// Show what Guide draws on the screen.
    pub drawings: bool,
    /// sensitive | standard | assistive
    pub pointer_tolerance: String,
    pub memory: bool,
    pub start_at_login: bool,
    pub talk: Shortcut,
    pub open: Option<Shortcut>,
    pub pause: Option<Shortcut>,
    pub stop: Option<Shortcut>,
    pub onboarded: bool,
    pub onboarding_step: String,
    /// Companies the user agreed to send to; None: never asked.
    pub accepted: Option<Vec<String>>,
    /// The model the brain last reported its servers for, and the ones that
    /// are not on this PC (`remote_hosts`). None: it never said.
    pub remote_hosts: Option<(String, Vec<String>)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            provider: "Demo".into(),
            model: "demo".into(),
            mode: "dry-run".into(),
            drive_consent: false,
            private: false,
            private_app: String::new(),
            show_buddy: true,
            follow_cursor: true,
            pointer_speed: "normal".into(),
            let_model_see: false,
            glass: true,
            speech: "off".into(),
            language: String::new(),
            microphone: String::new(),
            speak_replies: false,
            speak_rate: 0.5,
            live: false,
            talk_over: true,
            agents: false,
            drawings: true,
            pointer_tolerance: "standard".into(),
            memory: false,
            start_at_login: false,
            talk: Shortcut::new(0x20, true, false, false),
            open: Some(Shortcut::new(0x20, true, false, true)),
            pause: Some(Shortcut::new(0x50, true, true, false)),
            stop: None,
            onboarded: false,
            onboarding_step: String::new(),
            accepted: None,
            remote_hosts: None,
        }
    }
}

impl Settings {
    pub fn provider(&self) -> &'static Provider {
        text::provider(&self.provider)
    }
    pub fn spec(&self) -> String {
        format!("{}:{}", self.provider().vendor, self.model.trim())
    }
    /// The live model: one that listens while it speaks, or one that takes turns.
    pub fn live_model(&self) -> Option<&'static str> {
        self.live.then_some(if self.talk_over {
            "gemini-duplex:gemini-live-duplex-1"
        } else {
            "gemini-live:gemini-live-1"
        })
    }
    /// Everything that reaches the brain only when it starts.
    pub fn brain_key(&self) -> (String, String, String) {
        let speech = format!("{} live={:?}", self.speech, self.live_model());
        (self.spec(), speech, self.language.clone())
    }
    /// Change one setting from a window. Unknown names and wrong types change
    /// nothing; `accepted`, `onboarded` and `remote_hosts` are never set this
    /// way.
    pub fn set(&mut self, name: &str, value: &Value) -> bool {
        if matches!(name, "accepted" | "onboarded" | "provider" | "remote_hosts") {
            return false;
        }
        let Ok(Value::Object(mut all)) = serde_json::to_value(&*self) else {
            return false;
        };
        if !all.contains_key(name) {
            return false;
        }
        all.insert(name.into(), value.clone());
        let Ok(mut next) = serde_json::from_value::<Settings>(Value::Object(all)) else {
            return false;
        };
        if next.mode == "drive" && !next.drive_consent {
            next.mode = if self.mode == "drive" {
                "dry-run".into()
            } else {
                self.mode.clone()
            };
        }
        let shortcuts = [Some(next.talk), next.open, next.pause, next.stop];
        let used: Vec<Shortcut> = shortcuts.into_iter().flatten().collect();
        if used
            .iter()
            .enumerate()
            .any(|(i, s)| s.problem().is_some() || used[..i].contains(s))
        {
            return false;
        }
        *self = next;
        true
    }
    pub fn pick_provider(&mut self, name: &str) {
        let p = text::provider(name);
        if self.provider != p.name {
            self.provider = p.name.into();
            self.model = p.model.into();
        }
    }
    /// Who gets the screen, voice or text with these settings.
    pub fn recipients(&self) -> Vec<String> {
        // What the brain said about this model, else this app's own guess.
        let mut out: Vec<String> = match self.known_hosts() {
            Some(hosts) => recipient(&self.spec(), &on_this_computer)
                .into_iter()
                .chain(remote_servers(hosts))
                .collect(),
            None => recipient(&self.spec(), &env_base_url).into_iter().collect(),
        };
        if (self.speech == "gemini" || self.live) && !out.iter().any(|r| r == "Google") {
            out.push("Google".into());
        }
        out
    }
    fn known_hosts(&self) -> Option<&[String]> {
        let (spec, hosts) = self.remote_hosts.as_ref()?;
        (*spec == self.spec()).then_some(hosts.as_slice())
    }
    /// The user's own model server ("Ollama") when only this app's guess says
    /// that it runs on this PC: the brain has not told where it is.
    pub fn guessed_server(&self) -> Option<&'static str> {
        let guess = self.known_hosts().is_none() && recipient(&self.spec(), &env_base_url).is_none();
        self_hosted_label(&self.spec()).filter(|_| guess)
    }
    pub fn new_recipients(&self) -> Vec<String> {
        let ok = self.accepted.clone().unwrap_or_default();
        self.recipients().into_iter().filter(|r| !ok.contains(r)).collect()
    }
    pub fn consented(&self) -> bool {
        self.accepted.is_some() && self.new_recipients().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Step {
    pub id: String,
    pub line: String,
    pub text: String,
    /// done | active | waiting | todo | failed
    pub status: String,
    pub see: f64,
    pub send: f64,
    pub think: f64,
    pub act: f64,
    pub app: f64,
    pub check: f64,
    pub waited: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// active | queued | done | stopped
    pub state: String,
    /// Milliseconds since 1970.
    pub started: u64,
    pub ended: Option<u64>,
    pub mode: String,
    pub notes: Vec<String>,
    pub steps: Vec<Step>,
}

pub const KEEP_TASKS: usize = 200;

/// The files. `dir` None: nothing is read or written (tests, a check run).
#[derive(Debug, Clone, Default)]
pub struct Store {
    pub dir: Option<PathBuf>,
}

impl Store {
    pub fn load<T: serde::de::DeserializeOwned + Default>(&self, name: &str) -> T {
        let read = |p: &Path| std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok());
        self.dir.as_ref().and_then(|d| read(&d.join(name))).unwrap_or_default()
    }
    /// Through a temporary file, so a crash never leaves half a file.
    pub fn save(&self, name: &str, value: &impl Serialize) {
        let Some(dir) = &self.dir else { return };
        let tmp = dir.join(format!("{name}.tmp"));
        let ok = std::fs::create_dir_all(dir).is_ok()
            && serde_json::to_vec_pretty(value).is_ok_and(|b| std::fs::write(&tmp, b).is_ok());
        if ok {
            let _ = std::fs::rename(&tmp, dir.join(name));
        }
    }
    pub fn remove(&self, name: &str) {
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_file(d.join(name));
        }
    }
}

/// Recent tasks and stated preferences, sent with requests when on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Memory {
    pub preferences: Vec<String>,
    pub tasks: Vec<String>,
}

impl Memory {
    pub fn record(&mut self, task: &str) {
        let one: String = hide(&task.split_whitespace().collect::<Vec<_>>().join(" "))
            .chars()
            .take(160)
            .collect();
        let lower = one.to_lowercase();
        let secret = ["password", "passcode", "api key", "secret", "token", "[hidden"];
        if one.is_empty() || secret.iter().any(|w| lower.contains(w)) {
            return;
        }
        let stated = [
            "remember ",
            "i prefer ",
            "i always ",
            "i never ",
            "i like ",
            "i use ",
            "call me ",
            "always ",
            "never ",
        ];
        let list = if stated.iter().any(|p| lower.starts_with(p)) {
            &mut self.preferences
        } else {
            &mut self.tasks
        };
        list.retain(|t| *t != one);
        list.insert(0, one);
        list.truncate(10);
    }
    pub fn context(&self) -> String {
        let mut lines = Vec::new();
        if !self.preferences.is_empty() {
            lines.push(format!("Stated preferences: {}", self.preferences.join(" | ")));
        }
        if !self.tasks.is_empty() {
            lines.push(format!("Recent tasks (newest first): {}", self.tasks.join(" | ")));
        }
        lines.join("\n").chars().take(1500).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_window_cannot_give_consent_or_turn_drive_on_by_itself() {
        let mut s = Settings::default();
        assert!(!s.set("accepted", &json!(["Google"])) && !s.set("onboarded", &json!(true)));
        assert!(!s.set("remote_hosts", &json!(["ollama:x", []])));
        assert!(!s.set("nonsense", &json!(1)) && !s.set("private", &json!("yes")));
        s.set("mode", &json!("drive"));
        assert_eq!(s.mode, "dry-run");
        assert!(s.set("drive_consent", &json!(true)) && s.set("mode", &json!("drive")));
        s.set("drive_consent", &json!(false));
        assert_eq!(s.mode, "dry-run", "taking the consent back leaves Drive");
    }

    #[test]
    fn shortcuts_keep_typing_possible_and_never_clash() {
        let mut s = Settings::default();
        assert_eq!(s.talk.display(), "Ctrl+Space");
        assert!(!s.set("open", &json!({"vk": 0x41})));
        assert!(!s.set("open", &json!({"vk": 0x20, "ctrl": true})), "the talk shortcut");
        assert!(!s.set("open", &json!({"vk": 0x43, "ctrl": true})), "copy");
        assert!(s.set("open", &json!({"vk": 0x4B, "ctrl": true, "alt": true})));
        assert!(s.set("open", &json!(null)));
    }

    #[test]
    fn consent_is_per_company() {
        let mut s = Settings::default();
        assert!(!s.consented(), "never asked");
        s.accepted = Some(vec![]);
        assert!(s.consented(), "the Demo model sends nothing");
        s.pick_provider("Gemini");
        assert_eq!(s.new_recipients(), ["Google"]);
        s.accepted = Some(vec!["Google".into()]);
        assert!(s.consented());
        s.pick_provider("OpenRouter");
        assert!(!s.consented());
    }

    #[test]
    fn a_model_server_on_another_computer_needs_its_own_yes() {
        let mut s = Settings {
            accepted: Some(vec![]),
            ..Settings::default()
        };
        s.pick_provider("Local");
        assert_eq!(s.guessed_server(), Some("Ollama"), "the brain has not said");
        assert!(s.consented());
        s.remote_hosts = Some((s.spec(), vec![]));
        assert!(s.consented() && s.guessed_server().is_none(), "it checked: on this PC");
        s.remote_hosts = Some((s.spec(), vec!["gateway.example".into()]));
        assert_eq!(s.new_recipients(), ["your own server at gateway.example"]);
        s.accepted = Some(s.recipients());
        assert!(s.consented());
        s.remote_hosts = Some((s.spec(), vec!["other.example".into()]));
        assert!(!s.consented(), "a new host asks again");
        s.model = "another".into();
        assert_eq!(s.guessed_server(), Some("Ollama"), "said for another model only");
    }

    #[test]
    fn files_survive_a_round_trip_and_damage() {
        let dir = std::env::temp_dir().join(format!("airborne-app-{}", std::process::id()));
        let store = Store { dir: Some(dir.clone()) };
        let s = Settings {
            mode: "guide".into(),
            ..Settings::default()
        };
        store.save("settings.json", &s);
        assert_eq!(store.load::<Settings>("settings.json"), s);
        std::fs::write(dir.join("settings.json"), "{ not json").unwrap();
        assert_eq!(store.load::<Settings>("settings.json"), Settings::default());
        std::fs::write(dir.join("settings.json"), r#"{"mode":"guide","gone":1}"#).unwrap();
        assert_eq!(store.load::<Settings>("settings.json").mode, "guide");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn memory_never_keeps_a_secret() {
        let mut m = Memory::default();
        m.record("open notes");
        m.record("log in with password Winter2031");
        m.record("pay with 4111 1111 1111 1111");
        m.record("I prefer dark mode");
        assert_eq!((m.tasks.len(), m.preferences.len()), (1, 1));
        assert!(!m.context().contains("4111"));
    }
}
