//! Draws the companion like the Mac app's BuddyViews.swift, in Airborne's
//! blue: the Drop with its glow and state effects, the trail, the click
//! ripple, the label or question pill, the speech bubble and Guide drawings.
//! Software drawing into premultiplied pixels for a layered window.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point,
    Rect, SpreadMode, Stroke, StrokeDash, Transform,
};

use crate::buddy::{Buddy, Pt, Shape, State};

type Rgb = (u8, u8, u8);

/// Theme.swift's palette with the canopy orange turned blue. Hold (amber),
/// cutaway (red) and landed (green) keep their meaning and colour.
#[derive(Clone, Copy)]
pub struct Palette {
    pub canopy: Rgb,
    pub canopy_hi: Rgb,
    pub canopy_deep: Rgb,
    pub shine: Rgb,
    pub hold: Rgb,
    pub hold_deep: Rgb,
    pub cutaway: Rgb,
    pub landed: Rgb,
    pub ink: Rgb,
    pub ink2: Rgb,
    pub surface: Rgb,
}

pub const LIGHT: Palette = Palette {
    canopy: (0x2F, 0x6B, 0xFF),
    canopy_hi: (0x7F, 0xE3, 0xFF),
    canopy_deep: (0x1A, 0x3C, 0xC0),
    shine: (0x22, 0xB8, 0xE6),
    hold: (0xF2, 0xA6, 0x00),
    hold_deep: (0xD4, 0x8A, 0x00),
    cutaway: (0xE3, 0x36, 0x5A),
    landed: (0x1F, 0xA9, 0x71),
    ink: (0x15, 0x17, 0x1C),
    ink2: (0x5A, 0x60, 0x6C),
    surface: (0xFB, 0xFC, 0xFE),
};
pub const DARK: Palette = Palette {
    canopy: (0x4C, 0x82, 0xFF),
    canopy_hi: (0x8C, 0xE8, 0xFF),
    canopy_deep: (0x24, 0x4C, 0xDC),
    shine: (0x5F, 0xD0, 0xF5),
    hold: (0xFF, 0xBB, 0x2E),
    hold_deep: (0xE8, 0xA0, 0x10),
    cutaway: (0xFF, 0x55, 0x77),
    landed: (0x38, 0xC9, 0x8B),
    ink: (0xF3, 0xF4, 0xF7),
    ink2: (0xA4, 0xA9, 0xB5),
    surface: (0x14, 0x1C, 0x32),
};

/// Regular and semibold text faces.
pub struct Fonts {
    pub text: FontVec,
    pub strong: FontVec,
}

impl Fonts {
    pub fn load(text: &str, strong: &str) -> Result<Fonts, String> {
        let one = |p: &str| {
            let data = std::fs::read(p).map_err(|e| format!("font {p}: {e}"))?;
            FontVec::try_from_vec(data).map_err(|e| format!("font {p}: {e}"))
        };
        Ok(Fonts {
            text: one(text)?,
            strong: one(strong)?,
        })
    }
}

fn color(c: Rgb, a: f64) -> Color {
    Color::from_rgba8(c.0, c.1, c.2, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn solid(c: Rgb, a: f64) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(color(c, a));
    p.anti_alias = true;
    p
}

/// A picture of a part of the screen: `origin` is its top-left there, at
/// `scale` pixels per point.
pub struct Canvas<'a> {
    pub px: Pixmap,
    pub origin: Pt,
    pub scale: f64,
    pub fonts: &'a Fonts,
    pub p: Palette,
}

/// How solid his label and bubble are. An overlay cannot blur what is behind
/// it, so it stays solid enough to read over any text.
const GLASS: f64 = 0.9;

fn mix(a: Rgb, b: Rgb, k: f64) -> Rgb {
    let m = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * k.clamp(0.0, 1.0)).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// An even gradient between two points.
fn across(from: (f32, f32), to: (f32, f32), stops: &[(Rgb, f64)]) -> Option<Paint<'static>> {
    let last = (stops.len() - 1).max(1) as f32;
    let shader = LinearGradient::new(
        Point::from_xy(from.0, from.1),
        Point::from_xy(to.0, to.1),
        stops
            .iter()
            .enumerate()
            .map(|(i, (c, a))| GradientStop::new(i as f32 / last, color(*c, *a)))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    Some(Paint {
        shader,
        ..Paint::default()
    })
}

const DROP: f32 = 28.0;

/// A circle (r 9 at 16,16) with a tangent point at (3, 3), the hotspot.
fn drop_path() -> Path {
    let mut b = PathBuilder::new();
    b.move_to(3.0, 3.0);
    b.line_to(18.43, 7.34);
    let (a0, a1) = (
        (7.34f32 - 16.0).atan2(18.43 - 16.0),
        (18.43f32 - 16.0).atan2(7.34 - 16.0),
    );
    let n = 48;
    for i in 1..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        b.line_to(16.0 + 9.0 * a.cos(), 16.0 + 9.0 * a.sin());
    }
    b.close();
    b.finish().expect("a closed drop")
}

fn round_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.5523;
    let mut b = PathBuilder::new();
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
    b.finish()
}

/// Three box blurs: close to a Gaussian, and cheap at these sizes.
fn blur(px: &mut Pixmap, radius: f64) {
    let r = (radius * 0.6).round() as usize;
    if r == 0 {
        return;
    }
    let (w, h) = (px.width() as usize, px.height() as usize);
    let d = px.data_mut();
    let mut line = vec![[0u32; 4]; w.max(h)];
    let mut pass = |start: usize, step: usize, n: usize| {
        for (i, v) in line[..n].iter_mut().enumerate() {
            let p = start + i * step;
            *v = [d[p], d[p + 1], d[p + 2], d[p + 3]].map(u32::from);
        }
        let mut sum = [0u32; 4];
        for v in &line[..r.min(n)] {
            (0..4).for_each(|c| sum[c] += v[c]);
        }
        let len = (2 * r + 1) as u32;
        for i in 0..n {
            if i + r < n {
                (0..4).for_each(|c| sum[c] += line[i + r][c]);
            }
            let p = start + i * step;
            (0..4).for_each(|c| d[p + c] = (sum[c] / len) as u8);
            if i >= r {
                (0..4).for_each(|c| sum[c] -= line[i - r][c]);
            }
        }
    };
    for _ in 0..3 {
        for y in 0..h {
            pass(y * w * 4, 4, w);
        }
        for x in 0..w {
            pass(x * 4, w * 4, h);
        }
    }
}

impl Canvas<'_> {
    /// Points on the screen to pixels of this picture.
    fn at(&self) -> Transform {
        let s = self.scale as f32;
        Transform::from_scale(s, s).pre_translate(-self.origin.0 as f32, -self.origin.1 as f32)
    }

    pub fn text_width(&self, strong: bool, size: f64, text: &str) -> f64 {
        let f = if strong { &self.fonts.strong } else { &self.fonts.text };
        let sf = f.as_scaled(px_scale(f, size));
        let mut w = 0.0;
        let mut last = None;
        for c in text.chars() {
            let g = sf.glyph_id(c);
            if let Some(l) = last {
                w += sf.kern(l, g);
            }
            w += sf.h_advance(g);
            last = Some(g);
        }
        f64::from(w)
    }

    /// Text with its vertical middle at `y`, in screen points.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, strong: bool, size: f64, text: &str, x: f64, y: f64, c: Rgb, a: f64) {
        let s = self.scale;
        let f = if strong { &self.fonts.strong } else { &self.fonts.text };
        let sf = f.as_scaled(px_scale(f, size * s));
        // Centre on the capitals, as SwiftUI's single-line text looks.
        let base = (y - self.origin.1) * s + f64::from(sf.ascent() + sf.descent()) / 2.0 - size * s * 0.02;
        let mut pen = ((x - self.origin.0) * s) as f32;
        let (w, h) = (self.px.width() as i32, self.px.height() as i32);
        let mut last = None;
        let data = self.px.data_mut();
        for ch in text.chars() {
            let id = sf.glyph_id(ch);
            if let Some(l) = last {
                pen += sf.kern(l, id);
            }
            let g = id.with_scale_and_position(sf.scale(), ab_glyph::point(pen, base as f32));
            if let Some(o) = f.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| {
                    let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if px < 0 || py < 0 || px >= w || py >= h {
                        return;
                    }
                    let i = ((py * w + px) * 4) as usize;
                    let k = (f64::from(cov) * a).clamp(0.0, 1.0);
                    for (j, v) in [c.0, c.1, c.2, 255].into_iter().enumerate() {
                        data[i + j] = (f64::from(v) * k + f64::from(data[i + j]) * (1.0 - k)).round() as u8;
                    }
                });
            }
            pen += sf.h_advance(id);
            last = Some(id);
        }
    }

    fn fill(&mut self, path: &Path, paint: &Paint, t: Transform) {
        self.px.fill_path(path, paint, FillRule::Winding, t, None);
    }

    fn circle(&mut self, c: Pt, r: f64, paint: &Paint, stroke: Option<f32>, t: Transform) {
        if let Some(p) = PathBuilder::from_circle(c.0 as f32, c.1 as f32, r as f32) {
            match stroke {
                Some(w) => self.px.stroke_path(&p, paint, &stroke_of(w), t, None),
                None => self.fill(&p, paint, t),
            }
        }
    }

    /// A blurred copy of `path` under it.
    fn shadow(&mut self, path: &Path, c: Rgb, a: f64, radius: f64, dy: f64, t: Transform) {
        let Some(bounds) = path.clone().transform(t).map(|p| p.bounds()) else {
            return;
        };
        let r = (radius * self.scale * 2.0).ceil() as f32 + 2.0;
        let (x, y) = ((bounds.left() - r).floor(), (bounds.top() - r).floor());
        let (w, h) = (
            (bounds.width() + 2.0 * r).ceil() as u32 + 1,
            (bounds.height() + 2.0 * r).ceil() as u32 + 1,
        );
        let Some(mut layer) = Pixmap::new(w, h) else { return };
        layer.fill_path(path, &solid(c, a), FillRule::Winding, t.post_translate(-x, -y), None);
        blur(&mut layer, radius * self.scale);
        let dy = (dy * self.scale).round() as i32;
        self.px.draw_pixmap(
            x as i32,
            y as i32 + dy,
            layer.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }

    pub fn buddy(&mut self, b: &Buddy, now: f64) {
        let p = self.p;
        for (at, size, alpha) in &b.pose.trail {
            // Cyan where he is, blue where he was.
            let paint = solid(mix(p.canopy, p.shine, alpha / 0.45), *alpha);
            self.circle(*at, size / 2.0, &paint, None, self.at());
        }
        if let Some((at, t0)) = b.ripple {
            let k = ((now - t0) / 0.6).clamp(0.0, 1.0);
            let paint = solid(p.canopy, 0.7 * (1.0 - k));
            self.circle(at, 13.0 * (0.4 + 1.2 * k), &paint, Some(2.0), self.at());
        }
        // The Drop's own 28 x 28 box, turned and scaled about the body's centre.
        let pose = &b.pose;
        let tip = (pose.tip.0 - 3.0 + pose.shake, pose.tip.1 - 3.0 - 1.5 * pose.breath);
        let k = (pose.scale * (1.0 + 0.035 * pose.breath)) as f32;
        let t = self
            .at()
            .pre_translate(tip.0 as f32 + 16.0, tip.1 as f32 + 16.0)
            .pre_concat(Transform::from_rotate(pose.tilt as f32))
            .pre_scale(k, k)
            .pre_translate(-16.0, -16.0);
        let middle = (16.0, 16.0);
        if b.state == State::Listening {
            let lv = b.mic;
            let paint = solid(p.shine, 0.7);
            self.circle(middle, 11.0 * (1.0 + lv * 0.9), &paint, Some(1.6), t);
            let paint = solid(p.canopy, 0.22);
            self.circle(middle, 11.0 * (1.3 + lv * 1.3), &paint, Some(1.2), t);
        }
        if let Some(b0) = b.burst {
            let u = ((now - b0) / 0.6).clamp(0.0, 1.0);
            let paint = solid(p.landed, 0.5 * (1.0 - u));
            self.circle(middle, 11.0 * (0.6 + 1.6 * u), &paint, Some(2.0), t);
        }
        let drop = drop_path();
        let (stops, glow) = match b.state {
            State::Waiting | State::Paused => ([p.hold, p.hold, p.hold_deep], (p.hold, 0.45, 7.0, 4.0)),
            State::Error => ([p.cutaway, p.cutaway, p.cutaway], (p.cutaway, 0.40, 6.0, 4.0)),
            State::Working => ([p.canopy_hi, p.canopy, p.canopy_deep], (p.canopy, 0.55, 10.0, 6.0)),
            _ => ([p.canopy_hi, p.canopy, p.canopy_deep], (p.canopy, 0.40, 6.0, 4.0)),
        };
        self.shadow(&drop, glow.0, glow.1, glow.2, glow.3, t);
        let mut paint = Paint::default();
        if let Some(g) = LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(DROP, DROP),
            vec![
                GradientStop::new(0.0, color(stops[0], 1.0)),
                GradientStop::new(0.5, color(stops[1], 1.0)),
                GradientStop::new(1.0, color(stops[2], 1.0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = g;
        }
        self.fill(&drop, &paint, t);
        if b.state == State::Thinking {
            self.shimmer(&drop, now, t);
        }
        // The highlight.
        if let Some(r) = Rect::from_xywh(-4.5, -3.0, 9.0, 6.0)
            && let Some(o) = PathBuilder::from_oval(r)
        {
            let t = t.pre_translate(12.5, 12.5).pre_concat(Transform::from_rotate(-45.0));
            self.fill(&o, &solid((255, 255, 255), 0.35), t);
        }
        self.px
            .stroke_path(&drop, &solid((255, 255, 255), 0.95), &stroke_of(1.6), t, None);
        self.glyph(b.state, t);
    }

    fn shimmer(&mut self, drop: &Path, now: f64, t: Transform) {
        let Some(mut mask) = Mask::new(self.px.width(), self.px.height()) else {
            return;
        };
        mask.fill_path(drop, FillRule::Winding, true, t);
        let x = (-24.0 + 48.0 * ((now % 1.1) / 1.1)) as f32;
        let mut paint = Paint::default();
        if let Some(g) = LinearGradient::new(
            Point::from_xy(-7.0, 0.0),
            Point::from_xy(7.0, 0.0),
            vec![
                GradientStop::new(0.0, color((255, 255, 255), 0.0)),
                GradientStop::new(0.35, color((255, 255, 255), 0.8)),
                GradientStop::new(0.65, color(self.p.shine, 0.5)),
                GradientStop::new(1.0, color(self.p.shine, 0.0)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            paint.shader = g;
        }
        if let Some(r) = Rect::from_xywh(-7.0, -24.0, 14.0, 48.0) {
            let t = t.pre_translate(14.0 + x, 14.0).pre_concat(Transform::from_rotate(25.0));
            self.px.fill_rect(r, &paint, t, Some(&mask));
        }
    }

    fn glyph(&mut self, s: State, t: Transform) {
        let white = solid((255, 255, 255), 1.0);
        match s {
            State::Paused | State::Waiting => {
                for x in [12.7, 17.1] {
                    if let Some(p) = round_rect(x, 12.5, 2.2, 7.0, 0.8) {
                        self.fill(&p, &white, t);
                    }
                }
            }
            State::Error => {
                if let Some(p) = round_rect(14.9, 11.6, 2.2, 5.6, 1.1) {
                    self.fill(&p, &white, t);
                }
                self.circle((16.0, 19.4), 1.25, &white, None, t);
            }
            State::Done => {
                let mut b = PathBuilder::new();
                b.move_to(12.7, 16.4);
                b.line_to(15.1, 18.8);
                b.line_to(19.3, 13.4);
                if let Some(p) = b.finish() {
                    self.px.stroke_path(&p, &white, &stroke_of(1.9), t, None);
                }
            }
            _ => {}
        }
    }

    fn surface(&mut self, path: &Path) {
        let t = self.at();
        self.shadow(path, (0, 0, 0), 0.18, 9.0, 5.0, t);
        self.fill(path, &solid(self.p.surface, GLASS), t);
        self.rim(path, 1.0, t);
    }

    /// The glass edge: the horizon's gradient, thin.
    fn rim(&mut self, path: &Path, a: f64, t: Transform) {
        let b = path.bounds();
        let edge = across(
            (b.left(), b.top()),
            (b.right(), b.bottom()),
            &[
                (self.p.canopy_hi, 0.75 * a),
                (self.p.canopy, 0.45 * a),
                (self.p.shine, 0.65 * a),
            ],
        );
        if let Some(edge) = edge {
            self.px.stroke_path(path, &edge, &stroke_of(1.0), t, None);
        }
    }

    /// The pill under him, and where its buttons are (screen points).
    pub fn pill(&mut self, b: &Buddy, now: f64) -> Option<Pill> {
        if !b.has_pill() {
            return None;
        }
        let p = self.p;
        let centre = (b.pose.tip.0 + 13.0, b.pose.tip.1 + 13.0 + 22.0 + 15.0);
        let t = self.at();
        if let Some(c) = &b.confirm {
            let left = c.remaining(now);
            let secs = format!("{}", left.ceil() as i64);
            let wait = format!("in {secs} s");
            let summary = crate::buddy::fit(&c.summary, 48);
            let (sw, ww) = (
                self.text_width(true, 12.0, &summary),
                self.text_width(false, 12.0, &wait),
            );
            let (cw, nw) = (
                self.text_width(true, 12.0, "Cancel") + 18.0,
                self.text_width(true, 12.0, "Now") + 18.0,
            );
            let w = 6.0 + 22.0 + 8.0 + sw + 8.0 + ww + 8.0 + 0.5 + 8.0 + cw + 8.0 + nw + 6.0;
            let (x, y, h) = (centre.0 - w / 2.0, centre.1 - 17.0, 34.0);
            self.surface(&round_rect(x as f32, y as f32, w as f32, h as f32, 17.0)?);
            let ring = (x + 17.0, centre.1);
            let faint = if c.hovering() {
                solid(p.hold, 0.2)
            } else {
                solid(p.ink, 0.12)
            };
            self.circle(ring, 11.0, &faint, Some(2.2), t);
            self.arc(ring, 11.0, left / c.total, p.hold, t);
            let nx = ring.0 - self.text_width(true, 11.0, &secs) / 2.0;
            self.text(true, 11.0, &secs, nx, ring.1, p.ink, 1.0);
            let mut at = x + 36.0;
            self.text(true, 12.0, &summary, at, centre.1, p.ink, 1.0);
            at += sw + 8.0;
            self.text(false, 12.0, &wait, at, centre.1, p.ink2, 1.0);
            at += ww + 8.0;
            if let Some(r) = Rect::from_xywh(at as f32, centre.1 as f32 - 9.0, 0.7, 18.0) {
                self.px.fill_rect(r, &solid(p.ink, 0.16), t, None);
            }
            at += 8.5;
            let cancel = [at, centre.1 - 11.0, cw, 22.0];
            if let Some(r) = round_rect(at as f32, centre.1 as f32 - 11.0, cw as f32, 22.0, 11.0) {
                self.fill(&r, &solid(p.ink, 0.07), t);
            }
            self.text(true, 12.0, "Cancel", at + 9.0, centre.1, p.ink, 1.0);
            at += cw + 8.0;
            self.text(true, 12.0, "Now", at + 9.0, centre.1, p.canopy, 1.0);
            return Some(Pill {
                rect: [x, y, w, h],
                stop: None,
                cancel: Some(cancel),
                now: Some([at, centre.1 - 11.0, nw, 22.0]),
            });
        }
        let tw = self.text_width(true, 12.0, &b.label);
        let w = 10.0 + 6.0 + 7.0 + tw + 7.0 + 18.0 + 4.0;
        let (x, y, h) = (centre.0 - w / 2.0, centre.1 - 13.0, 26.0);
        self.surface(&round_rect(x as f32, y as f32, w as f32, h as f32, 13.0)?);
        let dot = match b.state {
            State::Waiting | State::Paused => p.hold,
            State::Error => p.cutaway,
            State::Done => p.landed,
            _ => p.canopy,
        };
        let a = if b.state == State::Listening {
            0.55 + 0.45 * (2.0 * std::f64::consts::PI * now / 1.2).cos()
        } else {
            1.0
        };
        self.circle((x + 13.0, centre.1), 3.0, &solid(dot, a), None, t);
        self.text(true, 12.0, &b.label, x + 23.0, centre.1, p.ink, 1.0);
        if b.state == State::Thinking && !b.reduce_motion {
            // A band of light runs through the word.
            let head = x + 23.0 + tw * ((now % 1.1) / 1.1);
            let mut at = x + 23.0;
            for ch in b.label.chars() {
                let s = ch.to_string();
                let cw = self.text_width(true, 12.0, &s);
                let near = 1.0 - ((at + cw / 2.0 - head).abs() / (tw * 0.25).max(1.0));
                if near > 0.0 {
                    self.text(true, 12.0, &s, at, centre.1, p.shine, near);
                }
                at += cw;
            }
        }
        let stop = (x + w - 13.0, centre.1);
        self.circle(stop, 9.0, &solid(p.ink, 0.10), None, t);
        if let Some(r) = round_rect(stop.0 as f32 - 3.5, stop.1 as f32 - 3.5, 7.0, 7.0, 1.5) {
            self.fill(&r, &solid(p.ink, 1.0), t);
        }
        Some(Pill {
            rect: [x, y, w, h],
            stop: Some([stop.0 - 10.0, stop.1 - 10.0, 20.0, 20.0]),
            cancel: None,
            now: None,
        })
    }

    fn arc(&mut self, c: Pt, r: f64, part: f64, rgb: Rgb, t: Transform) {
        let n = (64.0 * part.clamp(0.0, 1.0)).ceil() as usize;
        let mut b = PathBuilder::new();
        for i in 0..=n {
            let a = -std::f64::consts::FRAC_PI_2 + 2.0 * std::f64::consts::PI * part * i as f64 / n.max(1) as f64;
            let (x, y) = ((c.0 + r * a.cos()) as f32, (c.1 + r * a.sin()) as f32);
            if i == 0 { b.move_to(x, y) } else { b.line_to(x, y) }
        }
        if let Some(p) = b.finish() {
            self.px.stroke_path(&p, &solid(rgb, 1.0), &stroke_of(2.2), t, None);
        }
    }

    /// The speech bubble beside him; `flip` puts it on his left.
    pub fn bubble(&mut self, b: &Buddy, now: f64, flip: bool) {
        let Some(bubble) = &b.bubble else { return };
        let shown: String = bubble.text.chars().take(bubble.visible(now)).collect();
        let a = bubble.opacity(now);
        if a <= 0.0 {
            return;
        }
        let all = self.wrap(&bubble.text, 13.5, 216.0, 4);
        let w = all
            .iter()
            .map(|l| self.text_width(false, 13.5, l))
            .fold(0.0, f64::max)
            .max(12.0)
            + 24.0;
        let h = all.len() as f64 * 17.0 + 18.0;
        let c = (b.pose.tip.0 + 13.0, b.pose.tip.1 + 13.0 - 4.0 * (1.0 - a));
        let x = if flip { c.0 - 24.0 - w } else { c.0 + 24.0 };
        let y = c.1 - h / 2.0;
        let (edge, tip, inner) = if flip {
            (x + w, c.0 - 16.0, x + w + 2.0)
        } else {
            (x, c.0 + 16.0, x - 2.0)
        };
        let mut pb = PathBuilder::new();
        let body = round_rect(x as f32, y as f32, w as f32, h as f32, 14.0);
        pb.move_to(edge as f32, c.1 as f32 - 5.0);
        pb.quad_to(inner as f32, c.1 as f32 - 1.0, tip as f32, c.1 as f32);
        pb.quad_to(inner as f32, c.1 as f32 + 1.0, edge as f32, c.1 as f32 + 5.0);
        pb.close();
        if let (Some(tail), Some(body)) = (pb.finish(), body) {
            let t = self.at();
            self.shadow(&body, (0, 0, 0), 0.18 * a, 9.0, 5.0, t);
            self.fill(&body, &solid(self.p.surface, GLASS * a), t);
            self.fill(&tail, &solid(self.p.surface, GLASS * a), t);
            self.rim(&body, a, t);
        }
        let ink = if bubble.transcript { self.p.ink2 } else { self.p.ink };
        let mut left = shown.chars().count();
        for (i, line) in all.iter().enumerate() {
            let n = line.chars().count();
            let part: String = line.chars().take(left).collect();
            left = left.saturating_sub(n + 1);
            self.text(false, 13.5, &part, x + 12.0, y + 17.5 + i as f64 * 17.0, ink, a);
        }
    }

    fn wrap(&self, text: &str, size: f64, width: f64, max: usize) -> Vec<String> {
        let mut out = vec![String::new()];
        for word in text.split_whitespace() {
            let line = out.last().cloned().unwrap_or_default();
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if self.text_width(false, size, &next) <= width || line.is_empty() {
                *out.last_mut().expect("one line") = next;
            } else if out.len() == max {
                out.last_mut().expect("one line").push('…');
                break;
            } else {
                out.push(word.to_string());
            }
        }
        out
    }

    pub fn ink(&mut self, b: &Buddy, now: f64) {
        let t = self.at();
        for i in &b.ink {
            let a = i.opacity(now);
            let paint = solid(self.p.canopy, a);
            match &i.shape {
                Shape::Circle([x, y, w, h]) => {
                    if let Some(p) =
                        Rect::from_xywh(*x as f32, *y as f32, *w as f32, *h as f32).and_then(PathBuilder::from_oval)
                    {
                        self.px.stroke_path(&p, &paint, &stroke_of(3.0), t, None);
                    }
                }
                Shape::Rect([x, y, w, h]) => {
                    if let Some(p) = round_rect(*x as f32, *y as f32, *w as f32, *h as f32, 6.0) {
                        let mut s = stroke_of(2.0);
                        s.dash = StrokeDash::new(vec![6.0, 4.0], 0.0);
                        self.px.stroke_path(&p, &paint, &s, t, None);
                    }
                }
                Shape::Line(from, to) | Shape::Arrow(from, to) => {
                    let head = matches!(i.shape, Shape::Arrow(..));
                    let angle = (to.1 - from.1).atan2(to.0 - from.0);
                    let back = if head { 8.4 } else { 0.0 };
                    let mut pb = PathBuilder::new();
                    pb.move_to(from.0 as f32, from.1 as f32);
                    pb.line_to((to.0 - angle.cos() * back) as f32, (to.1 - angle.sin() * back) as f32);
                    if let Some(p) = pb.finish() {
                        self.px.stroke_path(&p, &paint, &stroke_of(3.0), t, None);
                    }
                    if head {
                        let side = |d: f64| {
                            (
                                (to.0 - (angle + d).cos() * 14.0) as f32,
                                (to.1 - (angle + d).sin() * 14.0) as f32,
                            )
                        };
                        let (l, r) = (side(-std::f64::consts::PI / 7.0), side(std::f64::consts::PI / 7.0));
                        let mut pb = PathBuilder::new();
                        pb.move_to(to.0 as f32, to.1 as f32);
                        pb.line_to(l.0, l.1);
                        pb.line_to(r.0, r.1);
                        pb.close();
                        if let Some(p) = pb.finish() {
                            self.fill(&p, &paint, t);
                        }
                    }
                }
                Shape::Text(at, text) => {
                    let w = self.text_width(true, 13.0, text) + 20.0;
                    if let Some(p) = round_rect((at.0 - w / 2.0) as f32, at.1 as f32, w as f32, 27.0, 13.5) {
                        self.fill(&p, &paint, t);
                    }
                    self.text(true, 13.0, text, at.0 - w / 2.0 + 10.0, at.1 + 13.5, (255, 255, 255), a);
                }
            }
        }
    }
}

/// The Drop alone, filling `size` pixels: tray, window and shortcut icon.
pub fn mark(size: u32) -> Option<Pixmap> {
    let mut px = Pixmap::new(size, size)?;
    let t = Transform::from_scale(size as f32 / 25.0, size as f32 / 25.0).pre_translate(-1.0, -1.0);
    let drop = drop_path();
    let shader = LinearGradient::new(
        Point::from_xy(3.0, 3.0),
        Point::from_xy(25.0, 25.0),
        vec![
            GradientStop::new(0.0, color(LIGHT.canopy_hi, 1.0)),
            GradientStop::new(0.5, color(LIGHT.canopy, 1.0)),
            GradientStop::new(1.0, color(LIGHT.canopy_deep, 1.0)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    let paint = Paint {
        shader,
        ..Paint::default()
    };
    px.fill_path(&drop, &paint, FillRule::Winding, t, None);
    px.stroke_path(&drop, &solid((255, 255, 255), 1.0), &stroke_of(1.6), t, None);
    Some(px)
}

/// An .ico file with the usual sizes, each as PNG.
pub fn ico() -> Vec<u8> {
    let pictures: Vec<(u32, Vec<u8>)> = [16, 24, 32, 48, 64, 256]
        .into_iter()
        .filter_map(|n| Some((n, mark(n)?.encode_png().ok()?)))
        .collect();
    let mut out = vec![0, 0, 1, 0, pictures.len() as u8, 0];
    let mut at = 6 + 16 * pictures.len();
    for (n, png) in &pictures {
        let side = if *n == 256 { 0 } else { *n as u8 };
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    for (_, png) in pictures {
        out.extend(png);
    }
    out
}

/// The screen area the Guide drawings need, as `[x, y, w, h]`.
pub fn ink_bounds(b: &Buddy) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    let mut add = |x: f64, y: f64, rx: f64| {
        x0 = x0.min(x - rx);
        y0 = y0.min(y - 16.0);
        x1 = x1.max(x + rx);
        y1 = y1.max(y + 40.0);
    };
    for i in &b.ink {
        match &i.shape {
            Shape::Circle(r) | Shape::Rect(r) => {
                add(r[0], r[1], 6.0);
                add(r[0] + r[2], r[1] + r[3], 6.0);
            }
            Shape::Arrow(a, z) | Shape::Line(a, z) => {
                add(a.0, a.1, 16.0);
                add(z.0, z.1, 16.0);
            }
            Shape::Text(p, t) => add(p.0, p.1, 20.0 + t.chars().count() as f64 * 6.0),
        }
    }
    [x0.floor(), y0.floor(), (x1 - x0).ceil(), (y1 - y0).ceil()]
}

/// Where the pill and its buttons are on the screen, `[x, y, w, h]`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pill {
    pub rect: [f64; 4],
    pub stop: Option<[f64; 4]>,
    pub cancel: Option<[f64; 4]>,
    pub now: Option<[f64; 4]>,
}

pub fn inside(r: [f64; 4], p: Pt) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

fn stroke_of(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: tiny_skia::LineJoin::Round,
        ..Stroke::default()
    }
}

/// ab_glyph sizes a font by ascent minus descent; type sizes are per em.
fn px_scale(f: &FontVec, size: f64) -> PxScale {
    let em = f.units_per_em().unwrap_or(1000.0);
    PxScale::from(size as f32 * f.height_unscaled() / em)
}

/// The screen area he, his pill and his bubble need, as `[x, y, w, h]`.
pub fn bounds(b: &Buddy, flip: bool) -> [f64; 4] {
    let tip = b.pose.tip;
    let (mut x0, mut y0, mut x1, mut y1) = (tip.0 - 34.0, tip.1 - 34.0, tip.0 + 60.0, tip.1 + 64.0);
    let mut add = |x: f64, y: f64, r: f64| {
        x0 = x0.min(x - r);
        y0 = y0.min(y - r);
        x1 = x1.max(x + r);
        y1 = y1.max(y + r);
    };
    for (p, d, _) in &b.pose.trail {
        add(p.0, p.1, *d);
    }
    if let Some((p, _)) = b.ripple {
        add(p.0, p.1, 26.0);
    }
    if b.has_pill() {
        let half = if b.confirm.is_some() {
            300.0
        } else {
            40.0 + b.label.chars().count() as f64 * 5.0
        };
        add(tip.0 + 13.0 - half, tip.1 + 50.0, 40.0);
        add(tip.0 + 13.0 + half, tip.1 + 50.0, 40.0);
    }
    if b.bubble.is_some() {
        let x = if flip { tip.0 - 260.0 } else { tip.0 + 290.0 };
        add(x, tip.1 - 40.0, 30.0);
        add(x, tip.1 + 70.0, 30.0);
    }
    [x0.floor(), y0.floor(), (x1 - x0).ceil(), (y1 - y0).ceil()]
}
