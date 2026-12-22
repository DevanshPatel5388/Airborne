//! Keshav, the companion, without any drawing or OS call: where he is, what
//! he shows and for how long. A port of the Mac app's BuddyModel.swift and
//! Flight.swift with the same constants. Positions are screen pixels at
//! `scale` 1; the shell multiplies by the monitor's scale.

use std::f64::consts::PI;

pub type Pt = (f64, f64);

pub const REST: Pt = (24.0, 20.0);
const BREATH_PERIOD: f64 = 3.6;
const MAX_TILT: f64 = 40.0;
const TRAIL: usize = 12;
const TRAIL_STEP: f64 = 0.022;
/// How long a Guide point stays.
pub const HOLD: f64 = 6.0;
/// A yes in the first moments of a question does not count: an input already
/// on its way cannot press it.
pub const APPROVE_SETTLE: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Idle,
    Listening,
    Thinking,
    Working,
    Waiting,
    Paused,
    Error,
    Done,
}

impl State {
    pub fn from_label(label: &str) -> State {
        match label {
            "Listening" => State::Listening,
            "Thinking" => State::Thinking,
            "Working" => State::Working,
            "Paused" => State::Paused,
            "Waiting for you" => State::Waiting,
            _ => State::Idle,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            State::Idle => "",
            State::Listening => "Listening",
            State::Thinking => "Thinking",
            State::Working => "Working",
            State::Waiting => "Waiting for you",
            State::Paused => "Paused",
            State::Error => "Error",
            State::Done => "Done",
        }
    }
}

/// From S to T on a curve that always arcs up the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    start: Pt,
    control: Pt,
    pub end: Pt,
    pub duration: f64,
    pub started: f64,
}

fn ease(u: f64) -> f64 {
    if u < 0.5 {
        4.0 * u * u * u
    } else {
        1.0 - (-2.0 * u + 2.0).powi(3) / 2.0
    }
}

impl Flight {
    pub fn plan(s: Pt, t: Pt, now: f64, speed: f64) -> Flight {
        let (dx, dy) = (t.0 - s.0, t.1 - s.1);
        let d = dx.hypot(dy).max(0.001);
        let mut n = (-dy / d, dx / d);
        if n.1 > 0.0 || (n.1 == 0.0 && n.0 > 0.0) {
            n = (-n.0, -n.1);
        }
        let lift = (d * 0.22).min(110.0);
        Flight {
            start: s,
            control: ((s.0 + t.0) / 2.0 + n.0 * lift, (s.1 + t.1) / 2.0 + n.1 * lift),
            end: t,
            duration: (d / 900.0).clamp(0.55, 1.2) / speed,
            started: now,
        }
    }
    fn progress(&self, now: f64) -> f64 {
        ((now - self.started) / self.duration).clamp(0.0, 1.0)
    }
    pub fn finished(&self, now: f64) -> bool {
        now >= self.started + self.duration
    }
    fn point(&self, e: f64) -> Pt {
        let (a, b, c) = ((1.0 - e) * (1.0 - e), 2.0 * (1.0 - e) * e, e * e);
        (
            a * self.start.0 + b * self.control.0 + c * self.end.0,
            a * self.start.1 + b * self.control.1 + c * self.end.1,
        )
    }
    /// Position, tilt in degrees, scale.
    pub fn pose(&self, now: f64) -> (Pt, f64, f64) {
        let u = self.progress(now);
        let e = ease(u);
        let tan = (
            2.0 * (1.0 - e) * (self.control.0 - self.start.0) + 2.0 * e * (self.end.0 - self.control.0),
            2.0 * (1.0 - e) * (self.control.1 - self.start.1) + 2.0 * e * (self.end.1 - self.control.1),
        );
        let mut angle = tan.1.atan2(tan.0).to_degrees() + 135.0;
        while angle > 180.0 {
            angle -= 360.0;
        }
        while angle < -180.0 {
            angle += 360.0;
        }
        let w = (PI * u).sin();
        (self.point(e), (angle * w).clamp(-MAX_TILT, MAX_TILT), 1.0 + 0.12 * w)
    }
    /// (point, diameter, opacity), newest first.
    pub fn trail(&self, now: f64) -> Vec<(Pt, f64, f64)> {
        if self.finished(now) {
            return Vec::new();
        }
        (1..=TRAIL)
            .map(|i| (i, now - i as f64 * TRAIL_STEP))
            .take_while(|(_, t)| *t > self.started)
            .map(|(i, t)| {
                let k = (i - 1) as f64 / (TRAIL - 1) as f64;
                (self.point(ease(self.progress(t))), 7.0 - 6.0 * k, 0.45 * (1.0 - k))
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Confirm {
    pub id: String,
    pub summary: String,
    pub total: f64,
    start: f64,
    paused: f64,
    hover: Option<f64>,
}

impl Confirm {
    pub fn remaining(&self, now: f64) -> f64 {
        let paused = self.paused + self.hover.map_or(0.0, |h| now - h);
        (self.total - (now - self.start - paused)).max(0.0)
    }
    pub fn hovering(&self) -> bool {
        self.hover.is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bubble {
    pub text: String,
    pub transcript: bool,
    start: f64,
}

impl Bubble {
    fn typed(&self) -> f64 {
        (0.022 * self.text.chars().count() as f64).min(0.9)
    }
    fn fade_at(&self) -> f64 {
        self.start + self.typed() + 3.0 + 0.04 * self.text.split_whitespace().count() as f64
    }
    /// Characters shown so far (types on).
    pub fn visible(&self, now: f64) -> usize {
        let n = self.text.chars().count();
        if self.transcript {
            return n;
        }
        let per = (0.9 / n.max(1) as f64).min(0.022);
        n.min(((now - self.start) / per).max(0.0) as usize)
    }
    pub fn opacity(&self, now: f64) -> f64 {
        if self.transcript {
            return 1.0;
        }
        (1.0 - (now - self.fade_at()) / 0.4).clamp(0.0, 1.0)
    }
    fn expired(&self, now: f64) -> bool {
        !self.transcript && now > self.fade_at() + 0.4
    }
}

/// A drawing the agent asked for (Guide mode), in screen pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Ink {
    pub shape: Shape,
    pub until: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Circle([f64; 4]),
    Rect([f64; 4]),
    Arrow(Pt, Pt),
    Line(Pt, Pt),
    Text(Pt, String),
}

impl Ink {
    pub fn opacity(&self, now: f64) -> f64 {
        ((self.until - now) / 0.8).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pose {
    pub tip: Pt,
    pub tilt: f64,
    pub scale: f64,
    pub breath: f64,
    pub trail: Vec<(Pt, f64, f64)>,
    pub shake: f64,
}

/// What `advance` and the buttons report to the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Stop,
    Answer(String, bool),
}

#[derive(Debug, Clone, Default)]
pub struct Buddy {
    pub state: State,
    pub label: String,
    pub pose: Pose,
    pub bubble: Option<Bubble>,
    pub confirm: Option<Confirm>,
    pub mic: f64,
    pub ink: Vec<Ink>,
    pub follow: bool,
    pub speed: f64,
    pub reduce_motion: bool,
    pub burst: Option<f64>,
    pub ripple: Option<(Pt, f64)>,
    flight: Option<Flight>,
    flight_ripples: bool,
    before_preview: Option<Pt>,
    hold_until: Option<f64>,
    velocity: Pt,
    last: f64,
    changed: f64,
    error_at: Option<f64>,
    reset_at: Option<f64>,
    raw_mic: f64,
}

impl Buddy {
    pub fn new(pointer: Pt, now: f64) -> Buddy {
        Buddy {
            pose: Pose {
                tip: (pointer.0 + REST.0, pointer.1 + REST.1),
                scale: 1.0,
                ..Pose::default()
            },
            follow: true,
            speed: 1.0,
            changed: now,
            ..Buddy::default()
        }
    }

    pub fn set(&mut self, state: State, label: &str, now: f64) -> Option<Act> {
        if state != self.state {
            self.changed = now;
        }
        self.state = state;
        self.label = label.to_string();
        self.error_at = (state == State::Error).then_some(now);
        if state == State::Done {
            self.burst = Some(now);
        }
        self.reset_at = matches!(state, State::Error | State::Done).then_some(now + 4.0);
        // The brain waits for an answer: leaving the question answers no.
        if state != State::Waiting
            && let Some(c) = self.confirm.take()
        {
            self.cancel_preview(now);
            return Some(Act::Answer(c.id, false));
        }
        None
    }

    pub fn set_label(&mut self, label: &str, detail: Option<&str>, now: f64) -> Option<Act> {
        let s = State::from_label(label);
        if s == State::Idle && matches!(self.state, State::Done | State::Error) {
            return None; // they clear by themselves after 4 s
        }
        let text: String = match s {
            State::Working => detail.unwrap_or(label).chars().take(28).collect(),
            State::Idle => String::new(),
            _ => label.into(),
        };
        self.set(s, &text, now)
    }

    pub fn say(&mut self, text: &str, transcript: bool, now: f64) {
        self.bubble = (!text.is_empty()).then(|| Bubble {
            text: text.into(),
            transcript,
            start: now,
        });
    }

    pub fn ask(&mut self, id: &str, summary: &str, seconds: f64, now: f64) {
        self.set(State::Waiting, "Waiting for you", now);
        self.confirm = Some(Confirm {
            id: id.into(),
            summary: summary.into(),
            total: seconds.max(1.0),
            start: now,
            paused: 0.0,
            hover: None,
        });
    }

    /// A no always counts; a yes only after `APPROVE_SETTLE`.
    pub fn answer(&mut self, yes: bool, now: f64) -> Option<Act> {
        let c = self.confirm.as_ref()?;
        if yes && now - c.start < APPROVE_SETTLE {
            return None;
        }
        let c = self.confirm.take()?;
        if !yes {
            self.cancel_preview(now);
        }
        let (s, word) = if yes {
            (State::Working, "Working")
        } else {
            (State::Idle, "")
        };
        self.set(s, word, now);
        Some(Act::Answer(c.id, yes))
    }

    pub fn hover(&mut self, inside: bool, now: f64) {
        if let Some(c) = &mut self.confirm {
            match (inside, c.hover) {
                (true, None) => c.hover = Some(now),
                (false, Some(h)) => {
                    c.paused += now - h;
                    c.hover = None;
                }
                _ => {}
            }
        }
    }

    pub fn set_mic(&mut self, level: f64) {
        self.raw_mic = level.clamp(0.0, 1.0);
    }

    pub fn fly(&mut self, to: Pt, ripple: bool, now: f64) {
        self.flight_ripples = ripple;
        if self.reduce_motion {
            self.pose.tip = to;
            return;
        }
        self.flight = Some(Flight::plan(self.pose.tip, to, now, self.speed));
    }

    /// The gate is deciding a line that acts here: go there, click nothing.
    pub fn preview(&mut self, to: Pt, now: f64) {
        self.before_preview.get_or_insert(self.pose.tip);
        self.fly(to, false, now);
        self.hold_until = Some(now + 30.0);
    }

    pub fn cancel_preview(&mut self, now: f64) {
        self.hold_until = None;
        if let Some(back) = self.before_preview.take() {
            self.fly(back, false, now);
        }
    }

    /// The previewed line ran: a click ripple where he stands.
    pub fn acted(&mut self, at: Pt, now: f64) {
        self.before_preview = None;
        self.hold_until = None;
        let near = (self.pose.tip.0 - at.0).hypot(self.pose.tip.1 - at.1) < 4.0;
        if near {
            self.ripple = Some((at, now));
        } else {
            self.fly(at, true, now);
        }
    }

    pub fn point(&mut self, to: Pt, now: f64) {
        self.fly(to, false, now);
        self.hold_until = Some(now + HOLD + self.flight.map_or(0.0, |f| f.duration));
    }

    pub fn draw(&mut self, shape: Shape, until: f64) {
        self.ink.push(Ink { shape, until });
        let extra = self.ink.len().saturating_sub(24);
        self.ink.drain(..extra);
    }

    pub fn clear_ink(&mut self) {
        self.ink.clear();
        self.hold_until = None;
    }

    pub fn show_error(&mut self, text: &str, now: f64) -> Option<Act> {
        self.set(State::Error, &fit(text, 40), now)
    }

    /// The label pill shows while something goes on.
    pub fn has_pill(&self) -> bool {
        self.confirm.is_some() || self.state != State::Idle && !self.label.is_empty()
    }

    /// Something besides the position changes from frame to frame.
    pub fn animating(&self) -> bool {
        self.flight.is_some()
            || self.confirm.is_some()
            || self.bubble.is_some()
            || !self.ink.is_empty()
            || self.ripple.is_some()
            || self.burst.is_some()
            || self.error_at.is_some()
            || matches!(self.state, State::Listening | State::Thinking)
    }

    pub fn advance(&mut self, pointer: Pt, now: f64) -> Option<Act> {
        let dt = if self.last == 0.0 {
            1.0 / 60.0
        } else {
            (now - self.last).clamp(0.0, 0.05)
        };
        self.last = now;
        let tau = if self.raw_mic > self.mic { 0.04 } else { 0.18 };
        self.mic += (self.raw_mic - self.mic) * (1.0 - (-dt / tau).exp());
        let holding = self.hold_until.is_some_and(|h| now < h);
        if let Some(f) = self.flight {
            let (tip, tilt, scale) = f.pose(now);
            self.pose.trail = f.trail(now);
            (self.pose.tip, self.pose.tilt, self.pose.scale) = (tip, tilt, scale);
            if f.finished(now) {
                self.flight = None;
                self.pose.trail.clear();
                (self.pose.tilt, self.pose.scale) = (0.0, 1.0);
                self.velocity = (0.0, 0.0);
                if self.flight_ripples {
                    self.ripple = Some((f.end, now));
                }
            }
        } else if self.follow && !matches!(self.state, State::Working | State::Waiting) && !holding {
            let to = (pointer.0 + REST.0, pointer.1 + REST.1);
            let (k, damp) = (120.0, 2.0 * 120f64.sqrt() * 0.72);
            let tip = &mut self.pose.tip;
            let v = &mut self.velocity;
            v.0 += (k * (to.0 - tip.0) - damp * v.0) * dt;
            v.1 += (k * (to.1 - tip.1) - damp * v.1) * dt;
            tip.0 += v.0 * dt;
            tip.1 += v.1 * dt;
            if (to.0 - tip.0).abs() < 0.3 && (to.1 - tip.1).abs() < 0.3 && v.0.hypot(v.1) < 2.0 {
                (*tip, *v) = (to, (0.0, 0.0)); // settled: nothing to redraw
            }
        }
        let still = now - self.changed;
        self.pose.breath = if !self.reduce_motion && self.flight.is_none() && still > 2.0 {
            (1.0 - (2.0 * PI * (still - 2.0) / BREATH_PERIOD).cos()) / 2.0
        } else {
            0.0
        };
        self.pose.shake = match self.error_at {
            Some(e) if now - e < 0.4 && !self.reduce_motion => {
                let u = (now - e) / 0.4;
                6.0 * (u * 6.0 * PI).sin() * (1.0 - u)
            }
            _ => {
                self.error_at = None;
                0.0
            }
        };
        if self.hold_until.is_some_and(|h| now >= h) {
            self.hold_until = None;
        }
        self.bubble.take_if(|b| b.expired(now));
        self.ink.retain(|i| i.until > now);
        self.ripple.take_if(|r| now - r.1 > 0.6);
        self.burst.take_if(|b| now - *b > 0.7);
        if self.reset_at.is_some_and(|r| now > r) {
            self.reset_at = None;
            self.set(State::Idle, "", now);
        }
        if self.confirm.as_ref().is_some_and(|c| c.remaining(now) <= 0.0) {
            return self.answer(false, now); // no answer means no
        }
        None
    }
}

/// `text` in at most `limit` characters, never cut inside a word.
pub fn fit(text: &str, limit: usize) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= limit {
        return one;
    }
    let mut out = String::new();
    for w in one.split(' ') {
        if out.chars().count() + w.chars().count() + 2 > limit {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    if out.is_empty() {
        out = one.chars().take(limit - 1).collect();
    }
    out + "…"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flight_arcs_up_and_lands_on_the_target() {
        let f = Flight::plan((100.0, 500.0), (900.0, 500.0), 10.0, 1.0);
        let (mid, tilt, scale) = f.pose(10.0 + f.duration / 2.0);
        assert!(mid.1 < 450.0, "over the straight line: {mid:?}");
        assert!(tilt.abs() <= MAX_TILT && scale > 1.1);
        assert_eq!(f.pose(10.0 + f.duration).0, (900.0, 500.0));
        assert!(f.trail(10.3).len() > 5 && f.trail(99.0).is_empty());
    }

    #[test]
    fn he_settles_beside_the_pointer_and_then_rests() {
        let mut b = Buddy::new((0.0, 0.0), 0.0);
        let mut t = 0.0;
        for _ in 0..240 {
            t += 1.0 / 60.0;
            b.advance((400.0, 300.0), t);
        }
        assert_eq!(b.pose.tip, (424.0, 320.0));
        assert!(!b.animating());
    }

    #[test]
    fn a_question_times_out_as_no_and_an_early_yes_does_not_count() {
        let mut b = Buddy::new((0.0, 0.0), 0.0);
        b.ask("q1", "Press Send", 3.0, 1.0);
        assert_eq!(b.answer(true, 1.2), None);
        assert_eq!(b.answer(true, 1.6), Some(Act::Answer("q1".into(), true)));
        b.ask("q2", "Press Send", 3.0, 2.0);
        b.hover(true, 3.0);
        assert_eq!(
            b.advance((0.0, 0.0), 9.0),
            None,
            "the clock stands still under the pointer"
        );
        b.hover(false, 9.0);
        assert_eq!(b.advance((0.0, 0.0), 11.5), Some(Act::Answer("q2".into(), false)));
        b.ask("q3", "Press Send", 9.0, 12.0);
        assert_eq!(
            b.set_label("Listening", None, 12.1),
            Some(Act::Answer("q3".into(), false))
        );
    }

    #[test]
    fn a_blocked_preview_flies_back_without_a_ripple() {
        let mut b = Buddy::new((0.0, 0.0), 0.0);
        let home = b.pose.tip;
        b.set(State::Working, "Working", 0.1);
        b.preview((500.0, 500.0), 0.1);
        let mut t = 0.1;
        while t < 2.0 {
            t += 0.016;
            b.advance((0.0, 0.0), t);
        }
        assert_eq!((b.pose.tip, b.ripple), ((500.0, 500.0), None));
        b.cancel_preview(t);
        while t < 4.0 {
            t += 0.016;
            b.advance((0.0, 0.0), t);
        }
        assert_eq!((b.pose.tip, b.ripple), (home, None));
    }

    #[test]
    fn long_words_are_never_cut() {
        assert_eq!(
            fit("The model is busy or out of quota today, sorry", 30),
            "The model is busy or out of…"
        );
        assert_eq!(fit("short", 40), "short");
    }
}
