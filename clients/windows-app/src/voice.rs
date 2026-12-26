//! What happens to the microphone's sound before it is used, with no OS call:
//! the gate that lets the user talk over the live model, and resampling.
//! Sound is PCM16 mono; the app's own rate is 24 kHz.

use std::collections::VecDeque;

/// Sound kept from before the gate opens, so the first word is whole.
const LEAD: usize = 24_000 * 2 * 3 / 10;
/// How far above what is left of the echo a voice must be, in dB.
const ABOVE: f64 = 10.0;
/// Nothing quieter than this is taken for a voice.
const QUIETEST: f64 = -45.0;
/// The echo canceller settles during the first moments of a reply.
const LEARN_MS: f64 = 400.0;
/// A cough or a click is shorter than this.
const OPEN_MS: f64 = 120.0;
/// Between two words the gate stays open.
const CLOSE_MS: f64 = 700.0;

/// While the model's voice plays, only the user's voice may pass: what the
/// echo canceller leaves of the speakers would make the model answer itself.
#[derive(Default)]
pub struct Gate {
    lead: VecDeque<u8>,
    /// Loudness of what is left of the echo.
    floor: Option<f64>,
    learned: f64,
    loud: f64,
    quiet: f64,
    open: bool,
}

impl Gate {
    /// The sound to send for this piece. `speaking`: the model can be heard
    /// now. `cancelled`: its echo was taken out of `pcm`; without that nothing
    /// passes while it speaks.
    pub fn pass(&mut self, pcm: Vec<u8>, speaking: bool, cancelled: bool) -> Vec<u8> {
        if !speaking {
            *self = Gate {
                floor: self.floor,
                ..Gate::default()
            };
            return pcm;
        }
        let silence = vec![0; pcm.len()];
        if !cancelled {
            return silence;
        }
        let ms = pcm.len() as f64 / 48.0;
        let level = decibels(&pcm);
        self.lead.extend(&pcm);
        let extra = self.lead.len().saturating_sub(LEAD) & !1;
        self.lead.drain(..extra);
        let floor = self.floor.unwrap_or(level);
        if self.learned < LEARN_MS {
            self.learned += ms;
            self.floor = Some(floor.max(level.min(-30.0)));
            return silence;
        }
        if level > (floor + ABOVE).max(QUIETEST) {
            self.loud += ms;
            self.quiet = 0.0;
        } else {
            self.loud = 0.0;
            self.quiet += ms;
            self.floor = Some(floor + (level - floor) * 0.05);
        }
        if self.open {
            self.open = self.quiet < CLOSE_MS;
            return pcm;
        }
        if self.loud < OPEN_MS {
            return silence;
        }
        self.open = true;
        self.lead.drain(..).collect()
    }
}

/// Loudness against full scale: 0 is the loudest, speech is around -50 to -15.
pub fn decibels(pcm: &[u8]) -> f64 {
    let n = (pcm.len() / 2).max(1) as f64;
    let sum: f64 = samples(pcm).map(|s| s.powi(2)).sum();
    20.0 * ((sum / n).sqrt() / 32768.0).max(1e-6).log10()
}

fn samples(pcm: &[u8]) -> impl Iterator<Item = f64> + '_ {
    pcm.chunks_exact(2).map(|s| f64::from(i16::from_le_bytes([s[0], s[1]])))
}

/// The same sound at another rate. Going down, each new sample is the mean of
/// the ones it stands for; going up, it lies on the line between two.
pub fn resample(pcm: &[u8], from: u32, to: u32) -> Vec<u8> {
    let x: Vec<f64> = samples(pcm).collect();
    let step = f64::from(from) / f64::from(to);
    let n = x.len() * to as usize / from.max(1) as usize;
    let at = |i: usize| x[i.min(x.len() - 1)];
    (0..n)
        .flat_map(|i| {
            let p = i as f64 * step;
            let v = if step > 1.0 {
                let (mut t, end, mut sum) = (p, p + step, 0.0);
                while t < end - 1e-9 {
                    let next = (t.floor() + 1.0).min(end);
                    sum += at(t as usize) * (next - t);
                    t = next;
                }
                sum / step
            } else {
                let k = p.fract();
                at(p as usize) * (1.0 - k) + at(p as usize + 1) * k
            };
            (v.round().clamp(-32768.0, 32767.0) as i16).to_le_bytes()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 40 ms of a 200 Hz tone at this loudness.
    fn tone(db: f64) -> Vec<u8> {
        let a = 32768.0 * 10f64.powf(db / 20.0) * std::f64::consts::SQRT_2;
        (0..960)
            .flat_map(|i| {
                let v = a * (f64::from(i) * 200.0 * std::f64::consts::TAU / 24_000.0).sin();
                (v as i16).to_le_bytes()
            })
            .collect()
    }
    fn silent(pcm: &[u8]) -> bool {
        pcm.iter().all(|b| *b == 0)
    }

    #[test]
    fn everything_passes_while_the_model_is_quiet() {
        let mut g = Gate::default();
        for cancelled in [false, true] {
            assert_eq!(g.pass(tone(-60.0), false, cancelled), tone(-60.0));
        }
    }

    #[test]
    fn without_echo_cancelling_nothing_passes_while_it_speaks() {
        let mut g = Gate::default();
        for _ in 0..50 {
            let out = g.pass(tone(-10.0), true, false);
            assert!(silent(&out) && out.len() == 1920);
        }
    }

    #[test]
    fn its_own_echo_stays_out_and_the_users_voice_gets_through_whole() {
        let mut g = Gate::default();
        for i in 0..100 {
            let wobble = f64::from(i % 5);
            assert!(silent(&g.pass(tone(-50.0 + wobble), true, true)), "echo at {i}");
        }
        // One loud click is not a voice.
        assert!(silent(&g.pass(tone(-20.0), true, true)));
        for _ in 0..10 {
            assert!(silent(&g.pass(tone(-50.0), true, true)));
        }
        let voice: Vec<Vec<u8>> = (0..5).map(|_| g.pass(tone(-25.0), true, true)).collect();
        let first = voice.iter().position(|p| !silent(p)).expect("the voice passes");
        assert!(first <= 3, "within 160 ms");
        assert!(voice[first].len() > 1920 * (first + 1), "with what came before it");
        // A pause between words, then the end.
        for _ in 0..10 {
            assert!(!silent(&g.pass(tone(-50.0), true, true)));
        }
        for _ in 0..10 {
            g.pass(tone(-50.0), true, true);
        }
        assert!(silent(&g.pass(tone(-50.0), true, true)), "closed again");
    }

    #[test]
    fn a_loud_room_does_not_open_it() {
        let mut g = Gate::default();
        for _ in 0..200 {
            assert!(silent(&g.pass(tone(-32.0), true, true)));
        }
    }

    #[test]
    fn resampling_keeps_length_and_loudness() {
        for (from, to) in [(24_000, 16_000), (16_000, 24_000)] {
            let out = resample(&tone(-20.0), from, to);
            assert_eq!(out.len(), 1920 * to as usize / from as usize);
            assert!((decibels(&out) + 20.0).abs() < 0.5);
        }
        assert!(resample(&[], 24_000, 16_000).is_empty());
    }
}
