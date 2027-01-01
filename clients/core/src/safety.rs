//! Client-side safety: Esc twice stops everything, user input interrupts the
//! agent, the session mode gates every command, and confirmations default to
//! deny. Mirrors `KillSwitch` and `InputArbiter` in the Swift client.

use crate::protocol::Mode;

/// Tag put on every input event the agent posts, so the monitor can tell agent
/// input from the user's. Same value as the Python core and the Swift client.
pub const EVENT_TAG: i64 = 0x05C7_D1FE;

#[derive(Debug, Clone, Default)]
pub struct KillSwitch {
    window_s: f64,
    last_escape: Option<f64>,
    reason: Option<String>,
}

impl KillSwitch {
    pub fn new() -> Self {
        KillSwitch {
            window_s: 1.0,
            last_escape: None,
            reason: None,
        }
    }
    pub fn stopped(&self) -> bool {
        self.reason.is_some()
    }
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
    /// Returns true when this Esc is the second within the window.
    pub fn on_escape(&mut self, t: f64) -> bool {
        if let Some(last) = self.last_escape
            && t - last >= 0.0
            && t - last <= self.window_s
        {
            self.trigger("Esc pressed twice");
            self.last_escape = None;
            return true;
        }
        self.last_escape = Some(t);
        false
    }
    pub fn trigger(&mut self, why: &str) {
        if self.reason.is_none() {
            self.reason = Some(why.to_string());
        }
    }
    pub fn reset(&mut self) {
        self.reason = None;
        self.last_escape = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserEventKind {
    KeyDown { escape: bool },
    KeyUp,
    MouseDown,
    MouseUp,
    MouseMove,
    Scroll,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UserEvent {
    pub kind: UserEventKind,
    /// The tag the OS reports for the event (`EVENT_TAG` for agent input).
    pub tag: i64,
    pub t: f64,
    /// Where the pointer went, when the OS says.
    pub at: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Ignore,
    /// The user took over: NACK pending commands, release held input.
    Interrupt,
    /// Esc twice: stop everything, end Live, release everything.
    KillAll,
}

/// How much pointer motion counts as "you took control", as on the Mac.
/// Head pointers, joysticks and eye trackers drift by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tolerance {
    Sensitive,
    #[default]
    Standard,
    Assistive,
}

impl Tolerance {
    /// (moves, within seconds, distance)
    fn rule(self) -> (usize, f64, f64) {
        match self {
            Tolerance::Sensitive => (2, 0.25, 0.0),
            Tolerance::Standard => (3, 0.25, 0.0),
            Tolerance::Assistive => (3, 0.5, 48.0),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct InputArbiter {
    pub kill: KillSwitch,
    pub tolerance: Tolerance,
    moves: Vec<(f64, Option<[f64; 2]>)>,
}

impl InputArbiter {
    pub fn new() -> Self {
        InputArbiter {
            kill: KillSwitch::new(),
            tolerance: Tolerance::default(),
            moves: Vec::new(),
        }
    }
    pub fn observe(&mut self, e: UserEvent, agent_busy: bool) -> Decision {
        if e.tag == EVENT_TAG {
            return Decision::Ignore;
        }
        if let UserEventKind::KeyDown { escape: true } = e.kind {
            if self.kill.on_escape(e.t) {
                return Decision::KillAll;
            }
            return if agent_busy {
                Decision::Interrupt
            } else {
                Decision::Ignore
            };
        }
        if !agent_busy {
            return Decision::Ignore;
        }
        match e.kind {
            UserEventKind::KeyDown { .. } | UserEventKind::MouseDown | UserEventKind::Scroll => Decision::Interrupt,
            UserEventKind::MouseMove => {
                let (count, within, travel) = self.tolerance.rule();
                self.moves.retain(|(t, _)| e.t - t <= within);
                self.moves.push((e.t, e.at));
                let far = match (self.moves[0].1, e.at) {
                    (Some(a), Some(b)) => (b[0] - a[0]).hypot(b[1] - a[1]) >= travel,
                    _ => true, // no places: every move counts
                };
                if self.moves.len() >= count && far {
                    Decision::Interrupt
                } else {
                    Decision::Ignore
                }
            }
            UserEventKind::KeyUp | UserEventKind::MouseUp => Decision::Ignore,
        }
    }
}

/// What a client without UI answers to `confirm.request`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConfirmPolicy {
    #[default]
    Deny,
    Approve,
    /// Ask in the terminal. Anything other than yes denies.
    Ask,
    /// The app shows it and answers later with `Client::answer`. The brain
    /// takes no answer within its countdown as a no.
    Window,
}

/// Drive in a session bound to one app, on a backend that cannot keep real
/// input inside that app (`Input::confines_drive`).
pub const DRIVE_NOT_CONFINED: &str = "drive mode cannot be used with --private here: real clicks go to whatever \
     window is under the pointer and real keys to whatever has focus, so they cannot be kept inside that app. Use \
     --mode background with --private to act only in that app, or --mode drive without --private, which shares \
     your full screen";

/// Refuse Drive bound to one app when the backend cannot keep input in it.
pub fn check_drive_target(mode: Mode, bound: bool, confined: bool) -> Result<(), &'static str> {
    if mode == Mode::Drive && bound && !confined {
        return Err(DRIVE_NOT_CONFINED);
    }
    Ok(())
}

/// May a command with `cmd_mode` run in a session in `session_mode`?
/// `bound`: the session has a target app. `confined`: the input backend keeps
/// Drive input inside it. Err is the `bad_command` reason sent back.
pub fn check_mode(
    session_mode: Mode,
    cmd_mode: Option<Mode>,
    drive_consent: bool,
    bound: bool,
    confined: bool,
) -> Result<(), String> {
    if let Some(m) = cmd_mode
        && m != session_mode
    {
        return Err(format!(
            "bad_command: mode {} in a {} session",
            m.as_str(),
            session_mode.as_str()
        ));
    }
    match session_mode {
        Mode::DryRun => Ok(()),
        // Defense in depth: the brain never sends acting lines in guide, and
        // the client refuses them anyway (like the Swift Executor).
        Mode::Guide => Err("bad_command: guide mode never acts".into()),
        Mode::Background if !bound => Err("no_target_app".into()),
        Mode::Background => Ok(()),
        Mode::Drive if !drive_consent => Err("bad_command: drive needs consent".into()),
        Mode::Drive => check_drive_target(session_mode, bound, confined).map_err(|e| format!("bad_command: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(escape: bool, t: f64) -> UserEvent {
        UserEvent {
            kind: UserEventKind::KeyDown { escape },
            tag: 0,
            t,
            at: None,
        }
    }

    #[test]
    fn escape_twice_within_a_second_kills() {
        let mut a = InputArbiter::new();
        assert_eq!(a.observe(key(true, 0.0), false), Decision::Ignore);
        assert_eq!(a.observe(key(true, 1.5), false), Decision::Ignore); // too slow: starts again
        assert_eq!(a.observe(key(true, 2.2), true), Decision::KillAll);
        assert!(a.kill.stopped());
    }

    #[test]
    fn agent_input_is_ignored_and_user_input_interrupts() {
        let mut a = InputArbiter::new();
        let ours = UserEvent {
            kind: UserEventKind::MouseDown,
            tag: EVENT_TAG,
            t: 0.0,
            at: None,
        };
        assert_eq!(a.observe(ours, true), Decision::Ignore);
        assert_eq!(
            a.observe(
                UserEvent {
                    kind: UserEventKind::MouseDown,
                    tag: 0,
                    t: 0.1,
                    at: None
                },
                true
            ),
            Decision::Interrupt
        );
        assert_eq!(a.observe(key(false, 0.2), false), Decision::Ignore);
        let mv = |t| UserEvent {
            kind: UserEventKind::MouseMove,
            tag: 0,
            t,
            at: None,
        };
        assert_eq!(a.observe(mv(1.0), true), Decision::Ignore);
        assert_eq!(a.observe(mv(1.1), true), Decision::Ignore);
        assert_eq!(a.observe(mv(1.2), true), Decision::Interrupt);
    }

    #[test]
    fn modes_gate_commands() {
        let check_mode = |s, c, consent, bound| super::check_mode(s, c, consent, bound, true);
        assert!(check_mode(Mode::DryRun, Some(Mode::DryRun), false, false).is_ok());
        assert!(check_mode(Mode::DryRun, Some(Mode::Drive), true, true).is_err());
        assert_eq!(
            check_mode(Mode::Background, None, false, false),
            Err("no_target_app".into())
        );
        assert!(check_mode(Mode::Drive, None, false, true).is_err());
        assert!(check_mode(Mode::Drive, None, true, false).is_ok());
        assert!(check_mode(Mode::Drive, None, true, true).is_ok());
        assert!(
            check_mode(Mode::Guide, None, true, true).is_err(),
            "guide never acts, even bound and consented"
        );
        assert!(check_mode(Mode::Guide, Some(Mode::Guide), true, true).is_err());
        assert_eq!(ConfirmPolicy::default(), ConfirmPolicy::Deny);
    }

    #[test]
    fn drive_bound_to_an_app_needs_a_backend_that_keeps_input_in_it() {
        let err = check_mode(Mode::Drive, None, true, true, false).unwrap_err();
        assert!(
            err.starts_with("bad_command: drive mode cannot be used with --private here"),
            "{err}"
        );
        // Full screen binds nothing, and the other modes post no system input.
        assert!(check_mode(Mode::Drive, None, true, false, false).is_ok());
        assert!(check_mode(Mode::Background, None, false, true, false).is_ok());
        assert!(check_mode(Mode::DryRun, None, false, true, false).is_ok());
    }

    #[test]
    fn an_assistive_pointer_may_drift_but_a_deliberate_move_still_stops() {
        let run = |tolerance, step: f64| {
            let mut a = InputArbiter {
                tolerance,
                ..InputArbiter::new()
            };
            (0..6)
                .map(|i| {
                    a.observe(
                        UserEvent {
                            kind: UserEventKind::MouseMove,
                            tag: 0,
                            t: 1.0 + f64::from(i) * 0.05,
                            at: Some([100.0 + f64::from(i) * step, 100.0]),
                        },
                        true,
                    )
                })
                .position(|d| d == Decision::Interrupt)
        };
        assert_eq!(run(Tolerance::Sensitive, 1.0), Some(1));
        assert_eq!(run(Tolerance::Standard, 1.0), Some(2));
        assert_eq!(run(Tolerance::Assistive, 1.0), None);
        assert_eq!(run(Tolerance::Assistive, 20.0), Some(3));
    }
}
