//! The app's state and what a click in a window or an event from the brain
//! does to it. No OS call: it answers with [`Act`]s the shell carries out.

use serde_json::{Value, json};

use crate::buddy::{self, Buddy, State};
use crate::data::{KEEP_TASKS, Memory, Settings, Step, Store, Task};
use crate::text;
use crate::worker::{Asked, Cmd, Out};

pub enum Act {
    Worker(Cmd),
    /// Show a window: panel, settings, history, setup.
    Open(&'static str),
    Close(&'static str),
    Url(&'static str),
    Copy(String),
    /// Read text aloud.
    Speak(String),
    Hush,
    /// The live model's voice, and what is left of it dropped.
    Play(Vec<u8>),
    Mute,
    /// The brain's `notes --json` with these arguments.
    Notes(Vec<String>),
    /// Store or delete a key (Credential Manager), then check it.
    SaveKey(&'static str, String),
    DeleteKey(&'static str),
    /// The hotkeys or start at login changed.
    Shortcuts,
    StartAtLogin(bool),
    Talk(bool),
    /// Record for the recognizer on this PC; false: turn it into words
    /// (`App::heard`).
    Hear(bool),
    /// The microphone level bar in Settings and setup.
    TryMic,
    Quit,
}

#[derive(Default)]
pub struct App {
    pub settings: Settings,
    pub store: Store,
    pub tasks: Vec<Task>,
    pub memory: Memory,
    pub buddy: Buddy,
    /// off | starting | ready | failed
    pub brain: &'static str,
    pub problem: String,
    pub active: bool,
    pub listening: bool,
    /// Live is on: the microphone is open.
    pub live: bool,
    /// The microphone gives Live a voice without the speakers in it.
    pub clear: bool,
    /// This PC can turn the chosen language into text by itself.
    pub hears: bool,
    /// The recording is for that, and what was said is being worked out.
    here: bool,
    working_out: bool,
    /// The user's notes per app, as the brain keeps them.
    pub notes: std::collections::BTreeMap<String, Vec<String>>,
    pub notes_error: String,
    /// What another agent's settings need to reach this app.
    pub mcp: String,
    /// "Windows 11 (26100)", for the report.
    pub system: String,
    pub paused: bool,
    pub answer: String,
    pub trouble: String,
    /// Stored keys by provider name.
    pub keys: Vec<&'static str>,
    pub key_note: String,
    /// Shown once under the panel's field.
    pub note: String,
    pub apps: Vec<String>,
    pub mics: Vec<String>,
    /// allowed | denied | none | unknown
    pub mic_access: &'static str,
    pub mic_level: f64,
    pub shortcut_note: String,
    pub dark: bool,
    /// Windows blurs behind our windows right now.
    pub glass: bool,
    sent: String,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

const SETUP: [&str; 5] = ["agent", "share", "permissions", "voice", "practice"];

impl App {
    pub fn load(store: Store, buddy: Buddy) -> App {
        let mut settings: Settings = store.load("settings.json");
        if settings.mode == "drive" && !settings.drive_consent {
            settings.mode = "dry-run".into();
        }
        let mut tasks: Vec<Task> = store.load("history.json");
        for t in &mut tasks {
            if t.state == "active" {
                t.state = "stopped".into(); // the app closed while it ran
            }
        }
        App {
            memory: if settings.memory {
                store.load("memory.json")
            } else {
                Memory::default()
            },
            settings,
            store,
            tasks,
            buddy,
            brain: "off",
            mic_access: "unknown",
            ..App::default()
        }
        .fresh()
    }

    fn fresh(mut self) -> App {
        self.apply_buddy();
        self
    }

    fn apply_buddy(&mut self) {
        self.buddy.follow = self.settings.follow_cursor;
        self.buddy.speed = match self.settings.pointer_speed.as_str() {
            "slow" => 0.7,
            "fast" => 1.5,
            _ => 1.0,
        };
    }

    fn save(&mut self) {
        self.store.save("settings.json", &self.settings);
        self.apply_buddy();
    }

    fn save_history(&mut self) {
        self.tasks.truncate(KEEP_TASKS);
        self.store.save("history.json", &self.tasks);
    }

    fn context(&self) -> String {
        if self.settings.memory {
            self.memory.context()
        } else {
            String::new()
        }
    }

    fn push(&mut self, acts: &mut Vec<Act>) {
        self.save();
        acts.push(Act::Worker(Cmd::Settings(Box::new(self.settings.clone()))));
    }

    /// Start a request, or say why not.
    pub fn ask(&mut self, words: &str, now: f64) -> Vec<Act> {
        let words = words.trim();
        if words.is_empty() {
            return Vec::new();
        }
        if let Some(acts) = self.blocked(now) {
            return acts;
        }
        self.answer.clear();
        self.trouble.clear();
        self.note.clear();
        let memory = self.context();
        if self.settings.memory {
            self.memory.record(words);
            self.store.save("memory.json", &self.memory);
        }
        self.sent = words.to_string();
        self.active = true;
        self.buddy.set(State::Thinking, "Thinking", now);
        vec![
            Act::Hush,
            Act::Worker(Cmd::Run {
                text: words.to_string(),
                memory,
                agent: None,
            }),
        ]
    }

    /// Another agent asks for a task: the same rules as for the user's own.
    fn agent(&mut self, d: &Value, now: f64) -> Vec<Act> {
        if d["op"] == "stop" {
            return if self.active { self.stop() } else { Vec::new() };
        }
        let id = d["request_id"].as_str().unwrap_or("").to_string();
        let text = d["text"].as_str().unwrap_or("").trim().to_string();
        let refuse = |why: &str| vec![Act::Worker(Cmd::Refuse(id.clone(), why.to_string()))];
        if !self.settings.agents {
            return refuse("Other agents are turned off in Airborne's settings.");
        }
        if self.active {
            return refuse("Airborne is busy with another task. Try again when it is done.");
        }
        if text.is_empty() {
            return refuse("The task has no text.");
        }
        if self.blocked(now).is_some() {
            return refuse(&self.note.clone());
        }
        self.answer.clear();
        self.trouble.clear();
        self.note = "Another agent asked for this task.".into();
        self.sent = text.clone();
        self.active = true;
        self.buddy.set(State::Thinking, "Thinking", now);
        vec![
            Act::Hush,
            Act::Worker(Cmd::Run {
                text,
                memory: String::new(),
                agent: Some(Asked {
                    id,
                    dry_run: d["mode"] == "dry-run",
                }),
            }),
        ]
    }

    /// Live on or off.
    pub fn go_live(&mut self, now: f64) -> Vec<Act> {
        if self.live {
            self.live = false;
            return vec![
                Act::Mute,
                Act::Talk(false),
                Act::Worker(Cmd::Live(false, String::new())),
            ];
        }
        if let Some(acts) = self.blocked(now) {
            return acts;
        }
        if !self.settings.live || !self.keys.contains(&"Gemini") {
            self.note = "Live needs a Gemini key and the switch in Settings > Voice.".into();
            return vec![Act::Open("panel")];
        }
        self.answer.clear();
        self.trouble.clear();
        self.note.clear();
        self.live = true;
        self.active = true;
        self.buddy.set(State::Listening, "Live", now);
        let memory = self.context();
        vec![Act::Hush, Act::Worker(Cmd::Live(true, memory)), Act::Talk(true)]
    }

    /// What `notes --json` answered.
    pub fn got_notes(&mut self, v: Option<Value>) {
        let Some(v) = v else {
            self.notes_error = "The notes could not be read. Try again.".into();
            return;
        };
        self.notes_error = v["error"].as_str().unwrap_or("").into();
        self.notes = serde_json::from_value(v["apps"].clone()).unwrap_or_default();
    }

    /// For a bug report: settings and states only. No key, no request text,
    /// nothing seen on the screen.
    pub fn report(&self) -> String {
        let s = &self.settings;
        let on = |b: bool| if b { "on" } else { "off" };
        let mut out = vec![
            "Airborne report (no keys, no request text, no screen content)".to_string(),
            format!("App: {} on {}", env!("CARGO_PKG_VERSION"), self.system),
            format!(
                "Mode: {}, private mode {}, Drive allowed: {}",
                s.mode,
                on(s.private),
                on(s.drive_consent)
            ),
            format!(
                "Model: {} / {}, key saved: {}",
                s.provider,
                s.model,
                on(self.keys.contains(&s.provider().name))
            ),
            format!(
                "Voice: {}, Live {}, microphone {}",
                s.speech,
                on(s.live),
                self.mic_access
            ),
            format!(
                "Other agents {}, memory {}, notes for {} apps",
                on(s.agents),
                on(s.memory),
                self.notes.len()
            ),
            format!("Brain: {}", self.brain),
        ];
        if let Some(t) = self.tasks.first() {
            let secs = t.ended.unwrap_or(t.started).saturating_sub(t.started) as f64 / 1000.0;
            let failed = t.steps.iter().filter(|s| s.status == "failed").count();
            out.push(format!(
                "Last task: {}, {} mode, {} steps ({failed} failed), {secs:.1} s",
                t.state,
                t.mode,
                t.steps.len()
            ));
        }
        let problem = if self.trouble.is_empty() {
            &self.problem
        } else {
            &self.trouble
        };
        if !problem.is_empty() {
            // Quoted words may be the request's or the screen's.
            let mut quoted = false;
            let safe: String = airborne_client_core::hide::hide(problem)
                .chars()
                .filter(|c| {
                    let mark = matches!(c, '"' | '“' | '”');
                    quoted ^= mark;
                    mark || !quoted
                })
                .take(400)
                .collect();
            out.push(format!("Last problem: {safe}"));
        }
        out.join("\n") + "\n"
    }

    /// Why nothing may start right now, and where that is solved.
    fn blocked(&mut self, now: f64) -> Option<Vec<Act>> {
        if self.paused {
            self.note = "Airborne is paused. Resume it first.".into();
            self.buddy.set(State::Paused, "Paused", now);
            return Some(vec![Act::Open("panel")]);
        }
        if !self.settings.consented() {
            self.note = "First accept who gets your screen.".into();
            return Some(vec![Act::Open(if self.settings.onboarded { "panel" } else { "setup" })]);
        }
        let p = self.settings.provider();
        if p.key.is_some() && !self.keys.contains(&p.name) {
            self.note = format!("{} needs a key. Add it in Settings > Models.", p.name);
            return Some(vec![Act::Open("panel")]);
        }
        if self.settings.model.trim().is_empty() {
            self.note = "Pick a model in Settings > Models.".into();
            return Some(vec![Act::Open("panel")]);
        }
        None
    }

    /// The talk keys went down or up (or the mic button toggled).
    pub fn talk(&mut self, down: bool, now: f64) -> Vec<Act> {
        if down == self.listening || self.live {
            return Vec::new();
        }
        if !down {
            self.listening = false;
            self.buddy.set(State::Thinking, "Thinking", now);
            if std::mem::take(&mut self.here) {
                self.working_out = true;
                return vec![Act::Hear(false)];
            }
            return vec![Act::Talk(false), Act::Worker(Cmd::TalkEnd)];
        }
        if let Some(acts) = self.blocked(now) {
            return acts;
        }
        if self.settings.speech == "off" {
            self.note = "Voice is off. Turn it on in Settings > Voice, or type here.".into();
            return vec![Act::Open("panel")];
        }
        if self.settings.speech == "windows" {
            if !self.hears {
                self.note = "Windows has no speech recognition for this language. See Settings > Voice.".into();
                return vec![Act::Open("panel")];
            }
            // Nothing is shared until there are words.
            self.note.clear();
            self.listening = true;
            self.here = true;
            self.working_out = false;
            self.buddy.set(State::Listening, "Listening", now);
            return vec![Act::Hush, Act::Hear(true)];
        }
        self.answer.clear();
        self.trouble.clear();
        self.note.clear();
        self.sent.clear();
        self.listening = true;
        self.active = true;
        self.buddy.set(State::Listening, "Listening", now);
        let memory = self.context();
        vec![Act::Hush, Act::Worker(Cmd::TalkStart { memory }), Act::Talk(true)]
    }

    /// What the recognizer on this PC made of the recording.
    pub fn heard(&mut self, words: Result<String, String>, now: f64) -> Vec<Act> {
        if !std::mem::take(&mut self.working_out) {
            return Vec::new(); // stopped meanwhile
        }
        let why = match words {
            Ok(w) if !w.trim().is_empty() => return self.ask(&w, now),
            Ok(_) => "I did not catch that. Hold the keys, say it, then let go.".into(),
            Err(e) => e,
        };
        self.note = why;
        if !self.active {
            self.buddy.set(State::Idle, "", now);
        }
        vec![Act::Open("panel")]
    }

    pub fn stop(&mut self) -> Vec<Act> {
        let mut acts = vec![Act::Hush, Act::Worker(Cmd::Stop)];
        if (std::mem::take(&mut self.here) | std::mem::take(&mut self.working_out)) && !self.active {
            self.buddy.set(State::Idle, "", 0.0);
        }
        if std::mem::take(&mut self.listening) | std::mem::take(&mut self.live) {
            acts.push(Act::Talk(false));
            acts.push(Act::Mute);
        }
        acts
    }

    pub fn pause(&mut self, now: f64) -> Vec<Act> {
        self.paused = !self.paused;
        self.note.clear();
        if self.paused {
            let acts = self.stop();
            self.buddy.set(State::Paused, "Paused", now);
            return acts;
        }
        self.buddy.set(State::Idle, "", now);
        Vec::new()
    }

    /// He answered a question on the pill, or its time ran out.
    pub fn answered(&mut self, a: buddy::Act) -> Act {
        match a {
            buddy::Act::Stop => Act::Worker(Cmd::Stop),
            buddy::Act::Answer(id, yes) => {
                for s in self.steps().iter_mut().filter(|s| s.status == "waiting") {
                    s.status = "active".into();
                }
                Act::Worker(Cmd::Answer(id, yes))
            }
        }
    }

    fn steps(&mut self) -> &mut Vec<Step> {
        if self.tasks.is_empty() {
            self.tasks.push(Task::default());
        }
        &mut self.tasks[0].steps
    }

    /// What the worker reports.
    pub fn worker(&mut self, o: Out, now: f64) -> Vec<Act> {
        let mut acts = Vec::new();
        match o {
            Out::Brain(state, why) => {
                self.brain = state;
                self.problem = why;
            }
            Out::RemoteHosts(spec, hosts) => {
                let said = hosts.map(|h| (spec, h));
                if said != self.settings.remote_hosts {
                    self.settings.remote_hosts = said;
                    self.push(&mut acts);
                }
            }
            Out::Began { .. } => {}
            Out::Voice(pcm) => acts.push(Act::Play(pcm)),
            Out::Draw(..) if !self.settings.drawings => {}
            Out::Event(text) => {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    self.event(&v, now, &mut acts);
                }
            }
            Out::Preview(p) => self.buddy.preview(p, now),
            Out::Failed(id) => {
                if let Some(s) = self.steps().iter_mut().find(|s| s.id == id) {
                    s.status = "failed".into();
                }
            }
            Out::Withdrawn => self.buddy.cancel_preview(now),
            Out::Acted(p) => self.buddy.acted(p, now),
            Out::Point(p, label) => {
                self.buddy.point(p, now);
                if !label.is_empty() {
                    self.buddy.say(&label, false, now);
                }
            }
            Out::Draw(shape, secs) => self.buddy.draw(
                shape,
                now + secs.max(if self.settings.mode == "guide" {
                    buddy::HOLD
                } else {
                    0.0
                }),
            ),
            Out::Stopped => {
                self.answer.clear();
                self.buddy.clear_ink();
                self.buddy.bubble = None;
                if !self.paused {
                    self.buddy.set(State::Idle, "", now);
                }
            }
            Out::Ended(why) => {
                self.active = false;
                if self.note == "Another agent asked for this task." {
                    self.note.clear();
                }
                if std::mem::take(&mut self.listening) | std::mem::take(&mut self.live) {
                    acts.push(Act::Talk(false));
                }
                let failed = why.is_some() || !self.trouble.is_empty();
                if let Some(t) = self.tasks.first_mut().filter(|t| t.state == "active") {
                    t.state = "stopped".into();
                    t.ended = Some(now_ms());
                }
                for s in self.tasks.first_mut().into_iter().flat_map(|t| &mut t.steps) {
                    if matches!(s.status.as_str(), "active" | "waiting" | "todo") {
                        s.status = if failed { "failed" } else { "done" }.into();
                    }
                }
                if let Some(why) = why {
                    self.fail("", &why, now, &mut acts);
                }
                self.save_history();
                if !failed && !self.paused {
                    let done = self.tasks.first().is_some_and(|t| t.state == "done");
                    if let Some(a) = self.buddy.set(
                        if done { State::Done } else { State::Idle },
                        if done { "Done" } else { "" },
                        now,
                    ) {
                        acts.push(self.answered(a));
                    }
                }
            }
        }
        acts
    }

    fn fail(&mut self, code: &str, message: &str, now: f64, acts: &mut Vec<Act>) {
        let (short, full) = text::notice(code, message);
        self.trouble = full.clone();
        if let Some(a) = self.buddy.show_error(&short, now) {
            acts.push(self.answered(a));
        }
        if let Some(t) = self.tasks.first_mut()
            && !t.notes.contains(&full)
        {
            t.notes.push(full);
        }
    }

    fn event(&mut self, v: &Value, now: f64, acts: &mut Vec<Act>) {
        let d = &v["data"];
        let str_of = |k: &str| d[k].as_str().unwrap_or("").to_string();
        match v["type"].as_str().unwrap_or("") {
            "task.updated" => self.task(d),
            "agent.request" => acts.extend(self.agent(d, now)),
            "live.transcript" => {
                let words = str_of("text");
                let yours = d["role"] == "user";
                self.buddy.say(&words, yours, now);
                if !yours {
                    self.answer = words;
                }
            }
            "live.activity" if d["interrupted"] == true => acts.push(Act::Mute),
            "computer.label.updated" => {
                let label = str_of("label");
                if self.live && label == "Listening" {
                    self.buddy.set(State::Listening, "Live", now);
                    return;
                }
                // "Listening" from the brain means it waits for the next request.
                let label = if label == "Listening" && !self.listening {
                    String::new()
                } else {
                    label
                };
                if self.paused || label.is_empty() {
                    return; // the end of the task sets the last state
                }
                let detail = self
                    .tasks
                    .first()
                    .and_then(|t| t.steps.iter().rev().find(|s| s.status == "active"))
                    .map(|s| s.text.clone());
                if let Some(a) = self.buddy.set_label(&label, detail.as_deref(), now) {
                    acts.push(self.answered(a));
                }
            }
            "say" => {
                let words = str_of("text");
                self.answer = words.clone();
                self.buddy.say(&words, false, now);
                if let Some(t) = self.tasks.first_mut() {
                    t.notes.push(airborne_client_core::hide::hide(&words));
                }
                if self.settings.speak_replies {
                    acts.push(Act::Speak(words));
                }
            }
            "error" => {
                let (code, message) = (str_of("code"), str_of("message"));
                self.fail(&code, &message, now, acts);
            }
            "confirm.request" => {
                let (id, summary) = (
                    str_of("confirm_id"),
                    airborne_client_core::hide::hide(&str_of("summary")),
                );
                let cmd = str_of("cmd_id");
                self.buddy
                    .ask(&id, &summary, d["countdown_s"].as_f64().unwrap_or(5.0), now);
                match self.steps().iter_mut().rev().find(|s| !cmd.is_empty() && s.id == cmd) {
                    Some(s) => s.status = "waiting".into(),
                    None => self.steps().push(Step {
                        id: cmd,
                        text: summary,
                        status: "waiting".into(),
                        ..Step::default()
                    }),
                }
            }
            "computer.commands" => {
                for c in d["cmds"].as_array().into_iter().flatten() {
                    let (id, line) = (c["cmd_id"].as_str().unwrap_or(""), c["line"].as_str().unwrap_or(""));
                    if line.starts_with("say ") || line.starts_with("task ") || line == "release all" {
                        continue;
                    }
                    let words = text::step_words(line);
                    for s in self.steps().iter_mut().filter(|s| s.status == "active") {
                        s.status = "done".into();
                    }
                    let step = Step {
                        id: id.into(),
                        line: airborne_client_core::hide::hide(line),
                        text: words.clone(),
                        status: "active".into(),
                        ..Step::default()
                    };
                    match self.steps().iter_mut().find(|s| s.id == id && !id.is_empty()) {
                        Some(s) => {
                            *s = Step {
                                waited: s.waited,
                                ..step
                            }
                        }
                        None => self.steps().push(step),
                    }
                    if self.buddy.state == State::Working {
                        self.buddy.set(State::Working, &buddy::fit(&words, 28), now);
                    }
                }
            }
            "clock.report" => {
                let id = str_of("cmd_id");
                let ms = |k: &str| d[k].as_f64().unwrap_or(0.0).max(0.0);
                if let Some(s) = self.steps().iter_mut().find(|s| s.id == id) {
                    (s.see, s.send, s.think) = (ms("obs"), ms("net"), ms("inf"));
                    (s.act, s.app, s.check) = (ms("disp"), ms("app"), ms("fb"));
                    if s.status == "active" {
                        s.status = "done".into();
                    }
                }
            }
            _ => {}
        }
    }

    fn task(&mut self, d: &Value) {
        let id = d["task_id"].to_string();
        let title = airborne_client_core::hide::hide(d["title"].as_str().unwrap_or(""));
        let state = d["state"].as_str().unwrap_or("active").to_string();
        let over = matches!(state.as_str(), "done" | "stopped");
        let i = match self.tasks.iter().position(|t| t.id == id) {
            Some(i) => i,
            None => {
                self.tasks.insert(
                    0,
                    Task {
                        id,
                        title,
                        started: now_ms(),
                        mode: self.settings.mode.clone(),
                        ..Task::default()
                    },
                );
                0
            }
        };
        let t = &mut self.tasks[i];
        t.state = state;
        if over && t.ended.is_none() {
            t.ended = Some(now_ms());
        }
        for n in d["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let n = airborne_client_core::hide::hide(n);
            if !t.notes.contains(&n) && !t.notes.iter().any(|o| n.ends_with(o.as_str())) {
                t.notes.push(n);
            }
        }
    }

    /// A message from one of the windows. Unknown ones do nothing.
    pub fn ui(&mut self, m: &Value, now: f64) -> Vec<Act> {
        let arg = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let mut acts = Vec::new();
        match m["do"].as_str().unwrap_or("") {
            "ask" => return self.ask(&arg("text"), now),
            "stop" => return self.stop(),
            "pause" => return self.pause(now),
            "talk" => return self.talk(!self.listening, now),
            "live" => return self.go_live(now),
            "note_add" => acts.push(Act::Notes(vec!["add".into(), "--".into(), arg("app"), arg("text")])),
            "note_remove" => acts.push(Act::Notes(vec!["remove".into(), "--".into(), arg("app")])),
            "report" => acts.push(Act::Copy(self.report())),
            "retry" => acts.push(Act::Worker(Cmd::Connect)),
            "answer" => {
                if let Some(a) = self.buddy.answer(m["yes"] == true, now) {
                    acts.push(self.answered(a));
                }
            }
            "open" => {
                let w = match arg("window").as_str() {
                    "settings" => "settings",
                    "history" => "history",
                    "setup" => "setup",
                    _ => "panel",
                };
                acts.push(Act::Open(w));
                if w == "settings" {
                    acts.push(Act::Notes(vec!["list".into()]));
                }
            }
            "set" => {
                let name = arg("name");
                let before = (self.settings.start_at_login, self.settings.memory);
                if !self.settings.set(&name, &m["value"]) {
                    self.shortcut_note = "That did not work. Pick another.".into();
                    return acts;
                }
                self.shortcut_note.clear();
                self.note.clear();
                if self.settings.start_at_login != before.0 {
                    acts.push(Act::StartAtLogin(self.settings.start_at_login));
                }
                if self.settings.memory != before.1 {
                    self.memory = Memory::default();
                    self.store.remove("memory.json");
                }
                if matches!(name.as_str(), "talk" | "open" | "pause" | "stop") {
                    acts.push(Act::Shortcuts);
                }
                self.push(&mut acts);
            }
            "provider" => {
                self.settings.pick_provider(&arg("value"));
                self.key_note.clear();
                self.note.clear();
                self.push(&mut acts);
            }
            "key" => {
                let p = text::provider(&arg("provider"));
                let value = arg("value").trim().to_string();
                if p.key.is_some() && (8..=400).contains(&value.len()) && value.is_ascii() {
                    self.key_note = "Checking the key…".into();
                    acts.push(Act::SaveKey(p.name, value));
                } else {
                    self.key_note = "That does not look like a key.".into();
                }
            }
            "delete_key" => acts.push(Act::DeleteKey(text::provider(&arg("provider")).name)),
            "accept" => {
                let mut ok = self.settings.accepted.clone().unwrap_or_default();
                ok.extend(self.settings.new_recipients());
                self.settings.accepted = Some(ok);
                self.note.clear();
                self.push(&mut acts);
            }
            "copy" => acts.push(Act::Copy(arg("text"))),
            "dismiss" => {
                self.answer.clear();
                self.trouble.clear();
                acts.push(Act::Hush);
            }
            "insert" if !self.answer.is_empty() && !self.active => {
                acts.push(Act::Worker(Cmd::Insert(self.answer.clone())));
                self.active = true;
            }
            "url" => acts.extend(
                match arg("which").as_str() {
                    "gemini" => Some("https://aistudio.google.com/apikey"),
                    "openrouter" => Some("https://openrouter.ai/keys"),
                    "mic" => Some("ms-settings:privacy-microphone"),
                    "speech" => Some("ms-settings:regionlanguage"),
                    "source" => Some("https://github.com/DevanshPatel5388/Airborne"),
                    _ => None,
                }
                .map(Act::Url),
            ),
            "try_mic" => acts.push(Act::TryMic),
            "replay" => {
                let title = self.tasks.iter().find(|t| t.id == arg("id")).map(|t| t.title.clone());
                if let Some(title) = title.filter(|_| !self.active) {
                    self.settings.mode = "dry-run".into();
                    self.push(&mut acts);
                    acts.push(Act::Open("panel"));
                    acts.extend(self.ask(&title, now));
                }
            }
            "delete_task" => {
                let id = arg("id");
                self.tasks.retain(|t| t.id != id || t.state == "active");
                self.save_history();
            }
            "clear_history" => {
                self.tasks.retain(|t| t.state == "active");
                self.save_history();
            }
            "clear_memory" => {
                self.memory = Memory::default();
                self.store.remove("memory.json");
            }
            "step" => {
                let to = arg("to");
                if SETUP.contains(&to.as_str()) {
                    self.settings.onboarding_step = to;
                    self.save();
                }
            }
            "finish" => {
                // The last page: only with the recipients accepted.
                if self.settings.consented() {
                    self.settings.onboarded = true;
                    self.settings.onboarding_step.clear();
                    self.push(&mut acts);
                    acts.push(Act::Close("setup"));
                    acts.push(Act::Open("panel"));
                }
            }
            "quit" => acts.push(Act::Quit),
            _ => {}
        }
        acts
    }

    fn status(&self) -> (&'static str, &'static str) {
        if self.paused {
            return ("Paused", "hold");
        }
        match self.brain {
            _ if self.active && self.buddy.state != State::Idle => (
                self.buddy.state.word(),
                match self.buddy.state {
                    State::Waiting => "hold",
                    State::Error => "bad",
                    _ => "busy",
                },
            ),
            "starting" => ("Connecting", "busy"),
            "failed" => ("Not reachable", "bad"),
            "ready" => ("Ready", "ok"),
            _ => ("Not connected", "off"),
        }
    }

    /// Everything the windows show.
    pub fn view(&self, now: f64) -> Value {
        let s = &self.settings;
        let (word, tone) = self.status();
        let p = s.provider();
        let shortcut = |k: Option<crate::data::Shortcut>| k.map(|k| k.display()).unwrap_or_default();
        json!({
            "settings": s,
            "status": word, "tone": tone,
            "problem": if self.brain == "failed" { self.problem.as_str() } else { "" },
            "active": self.active, "listening": self.listening, "paused": self.paused, "live": self.live, "clear": self.clear, "hears": self.hears,
            "notes": self.notes, "notes_error": self.notes_error, "mcp": self.mcp,
            "note": self.note, "answer": self.answer, "trouble": self.trouble,
            "sending": text::sending(s, self.active),
            "disclosure": text::disclosure(s),
            "consented": s.consented(), "new_recipients": s.new_recipients(), "recipients": s.recipients(),
            "guessed_server": s.guessed_server(),
            "providers": text::PROVIDERS.iter().map(|p| json!({
                "name": p.name, "hint": p.hint, "key": p.key.is_some(), "saved": self.keys.contains(&p.name),
            })).collect::<Vec<_>>(),
            "needs_key": p.key.is_some() && !self.keys.contains(&p.name),
            "key_note": self.key_note,
            "keys": { "talk": s.talk.display(), "open": shortcut(s.open), "pause": shortcut(s.pause), "stop": shortcut(s.stop) },
            "shortcut_note": self.shortcut_note,
            "confirm": self.buddy.confirm.as_ref().map(|c| json!({
                "id": c.id, "summary": c.summary, "left": c.remaining(now).ceil(),
            })),
            "tasks": self.tasks, "memory": self.memory,
            "apps": self.apps, "mics": self.mics, "mic_access": self.mic_access, "mic_level": self.mic_level,
            "dark": self.dark, "glass": self.glass,
            "version": env!("CARGO_PKG_VERSION"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut a = App {
            brain: "ready",
            buddy: Buddy::new((0.0, 0.0), 0.0),
            ..App::default()
        };
        a.settings.accepted = Some(vec![]);
        a
    }
    fn ev(a: &mut App, kind: &str, data: Value) -> Vec<Act> {
        a.worker(Out::Event(json!({"type": kind, "data": data}).to_string()), 1.0)
    }

    #[test]
    fn a_request_becomes_a_task_with_steps_and_a_result() {
        let mut a = app();
        assert!(matches!(
            &a.ask("search for Jev", 1.0)[..],
            [Act::Hush, Act::Worker(Cmd::Run { .. })]
        ));
        ev(
            &mut a,
            "task.updated",
            json!({"task_id": 5, "title": "search for Jev", "state": "active", "notes": []}),
        );
        ev(&mut a, "computer.label.updated", json!({"label": "Working"}));
        ev(
            &mut a,
            "computer.commands",
            json!({"cmds": [{"cmd_id": "c1", "line": "click 10 20"}]}),
        );
        ev(
            &mut a,
            "confirm.request",
            json!({"confirm_id": "q", "cmd_id": "c2", "summary": "Press Send", "countdown_s": 5.0}),
        );
        let v = a.view(1.0);
        assert_eq!(
            (v["status"].as_str(), v["tasks"][0]["steps"][1]["status"].as_str()),
            (Some("Waiting for you"), Some("waiting"))
        );
        assert!(matches!(
            &a.ui(&json!({"do": "answer", "yes": true}), 2.0)[..],
            [Act::Worker(Cmd::Answer(_, true))]
        ));
        ev(
            &mut a,
            "clock.report",
            json!({"cmd_id": "c1", "obs": 12.0, "inf": 300.0}),
        );
        ev(&mut a, "say", json!({"text": "Found one."}));
        ev(
            &mut a,
            "task.updated",
            json!({"task_id": 5, "title": "search for Jev", "state": "done", "notes": []}),
        );
        a.worker(Out::Ended(None), 3.0);
        let v = a.view(3.0);
        assert_eq!(
            (v["status"].as_str(), v["answer"].as_str(), v["active"].as_bool()),
            (Some("Ready"), Some("Found one."), Some(false))
        );
        assert_eq!(v["tasks"][0]["steps"][0]["think"], 300.0);
        assert!(a.tasks[0].steps.iter().all(|s| s.status == "done"));
        assert_eq!(a.buddy.state, State::Done);
    }

    #[test]
    fn nothing_starts_without_consent_a_key_or_while_paused() {
        let mut a = app();
        a.settings.accepted = None;
        assert!(matches!(&a.ask("hi", 1.0)[..], [Act::Open("setup")]));
        a.settings.accepted = Some(vec!["Google".into()]);
        a.settings.pick_provider("Gemini");
        assert!(matches!(&a.ask("hi", 1.0)[..], [Act::Open("panel")]) && a.note.contains("key"));
        a.keys = vec!["Gemini"];
        assert!(a.ask("hi", 1.0).len() == 2);
        a.pause(1.0);
        assert!(matches!(&a.ask("hi", 1.0)[..], [Act::Open("panel")]) && a.note.contains("paused"));
        assert!(matches!(&a.talk(true, 1.0)[..], [Act::Open("panel")]));
    }

    #[test]
    fn a_model_server_elsewhere_is_named_and_can_be_accepted() {
        let mut a = app();
        a.settings.pick_provider("Local");
        let spec = a.settings.spec();
        assert_eq!(a.ask("hi", 1.0).len(), 2);
        let hosts = |h: &str| Out::RemoteHosts(spec.clone(), Some(vec![h.to_string()]));
        assert!(matches!(
            &a.worker(hosts("gateway.example"), 1.0)[..],
            [Act::Worker(Cmd::Settings(_))]
        ));
        assert!(a.worker(hosts("gateway.example"), 1.0).is_empty(), "nothing new");
        a.worker(Out::Ended(Some("Nothing was sent".into())), 1.0);
        let v = a.view(1.0);
        assert_eq!(v["new_recipients"], json!(["your own server at gateway.example"]));
        assert!(v["disclosure"].as_str().unwrap().contains("gateway.example"));
        assert!(matches!(&a.ask("hi", 2.0)[..], [Act::Open(_)]), "not before a yes");
        a.ui(&json!({"do": "accept"}), 2.0);
        assert_eq!(a.ask("hi", 2.0).len(), 2);
    }

    #[test]
    fn a_window_cannot_finish_setup_or_accept_by_setting_it() {
        let mut a = app();
        a.settings.accepted = None;
        assert!(a.ui(&json!({"do": "finish"}), 1.0).is_empty() && !a.settings.onboarded);
        a.ui(&json!({"do": "set", "name": "accepted", "value": ["Google"]}), 1.0);
        assert_eq!(a.settings.accepted, None);
        a.ui(&json!({"do": "accept"}), 1.0);
        a.ui(&json!({"do": "finish"}), 1.0);
        assert!(a.settings.onboarded);
    }

    #[test]
    fn private_values_never_reach_history() {
        let mut a = app();
        ev(
            &mut a,
            "task.updated",
            json!({"task_id": 1, "title": "pay with 4111 1111 1111 1111", "state": "active", "notes": ["Password: Zebra!plum"]}),
        );
        ev(
            &mut a,
            "computer.commands",
            json!({"cmds": [{"cmd_id": "c1", "line": "type \"4111 1111 1111 1111\""}]}),
        );
        let all = serde_json::to_string(&a.tasks).unwrap();
        assert!(!all.contains("4111") && !all.contains("Zebra"), "{all}");
    }

    #[test]
    fn the_key_never_comes_back_to_a_window() {
        let mut a = app();
        let acts = a.ui(
            &json!({"do": "key", "provider": "Gemini", "value": "AIzaTESTTESTTEST"}),
            1.0,
        );
        assert!(matches!(&acts[..], [Act::SaveKey("Gemini", _)]));
        assert!(!a.view(1.0).to_string().contains("AIzaTEST"));
    }

    #[test]
    fn another_agent_follows_the_users_rules() {
        let ask = json!({"request_id": "a1", "op": "run", "text": "open notepad", "mode": "dry-run"});
        let refused = |acts: &[Act], why: &str| matches!(acts, [Act::Worker(Cmd::Refuse(id, w))] if id == "a1" && w.contains(why));
        let mut a = app();
        assert!(refused(&ev(&mut a, "agent.request", ask.clone()), "turned off"));
        a.settings.agents = true;
        a.paused = true;
        assert!(refused(&ev(&mut a, "agent.request", ask.clone()), "paused"));
        a.paused = false;
        let acts = ev(&mut a, "agent.request", ask.clone());
        assert!(
            matches!(&acts[..], [Act::Hush, Act::Worker(Cmd::Run { agent: Some(x), .. })] if x.dry_run && x.id == "a1")
        );
        assert!(refused(&ev(&mut a, "agent.request", ask), "busy"));
        assert!(!ev(&mut a, "agent.request", json!({"request_id": "a2", "op": "stop"})).is_empty());
    }

    #[test]
    fn live_needs_the_switch_and_closes_the_microphone_however_it_ends() {
        let mut a = app();
        assert!(matches!(&a.go_live(1.0)[..], [Act::Open("panel")]) && !a.live);
        a.settings.live = true;
        a.keys = vec!["Gemini"];
        a.settings.accepted = Some(vec!["Google".into()]);
        let on = a.go_live(1.0);
        assert!(a.live && matches!(&on[..], [_, Act::Worker(Cmd::Live(true, _)), Act::Talk(true)]));
        assert!(a.talk(true, 1.0).is_empty(), "the talk keys do nothing meanwhile");
        let closes = |acts: Vec<Act>| acts.iter().any(|a| matches!(a, Act::Talk(false)));
        assert!(closes(a.worker(Out::Ended(None), 2.0)) && !a.live);
        a.go_live(3.0);
        assert!(closes(a.stop()) && !a.live);
        a.go_live(4.0);
        assert!(closes(a.go_live(5.0)) && !a.live);
    }

    #[test]
    fn speech_on_this_pc_shares_nothing_until_there_are_words() {
        let mut a = app();
        a.settings.speech = "windows".into();
        a.settings.accepted = Some(Vec::new());
        assert!(a.settings.recipients().is_empty(), "nobody gets the recording");
        assert!(matches!(&a.talk(true, 1.0)[..], [Act::Open("panel")]) && !a.listening);
        a.hears = true;
        let press = |a: &mut App| {
            assert!(matches!(&a.talk(true, 1.0)[..], [Act::Hush, Act::Hear(true)]));
            assert!(a.listening && !a.active, "no task, no picture of the screen");
            assert!(matches!(&a.talk(false, 2.0)[..], [Act::Hear(false)]));
        };
        press(&mut a);
        let run = a.heard(Ok("open notepad".into()), 3.0);
        assert!(matches!(&run[..], [_, Act::Worker(Cmd::Run { text, .. })] if text == "open notepad"));
        a.active = false;
        // Nothing said, or no recognizer: a note, no task.
        for words in [Ok("  ".to_string()), Err("no recognizer".to_string())] {
            press(&mut a);
            assert!(matches!(&a.heard(words, 3.0)[..], [Act::Open("panel")]));
            assert!(!a.active && !a.note.is_empty() && a.buddy.state == State::Idle);
        }
        // Stopped while the words were worked out: they start nothing.
        press(&mut a);
        a.stop();
        assert!(a.heard(Ok("delete it".into()), 3.0).is_empty());
        // Stopped while recording: the microphone closes, letting go does nothing.
        a.talk(true, 4.0);
        assert!(a.stop().iter().any(|x| matches!(x, Act::Talk(false))));
        assert!(a.talk(false, 5.0).is_empty());
    }

    #[test]
    fn live_listens_while_it_speaks_unless_the_user_turned_that_off() {
        let mut s = Settings::default();
        assert_eq!(s.live_model(), None);
        s.live = true;
        assert_eq!(s.live_model(), Some("gemini-duplex:gemini-live-duplex-1"));
        let before = s.brain_key();
        assert!(s.set("talk_over", &json!(false)));
        assert_eq!(s.live_model(), Some("gemini-live:gemini-live-1"));
        assert_ne!(s.brain_key(), before, "the brain starts again with it");
        assert_eq!(s.recipients(), ["Google"]);
    }

    #[test]
    fn a_report_holds_no_request_and_no_quoted_text() {
        let mut a = app();
        ev(
            &mut a,
            "task.updated",
            json!({"task_id": 1, "title": "write to Priya", "state": "active", "notes": ["seen: secret plan"]}),
        );
        a.trouble = "\u{201c}write to Priya\u{201d} did not run: no app by that name".into();
        let r = a.report();
        assert!(
            r.contains("did not run") && !r.contains("Priya") && !r.contains("secret"),
            "{r}"
        );
    }
}
