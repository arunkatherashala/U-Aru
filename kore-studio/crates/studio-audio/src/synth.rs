//! Generated sounds: tones and noise with an envelope.

use crate::mix::{decibels, seconds_to_samples};
use killer_core::audio::{Layer, Noise, Sound, Source, Wave};
use std::f64::consts::TAU;

/// All layers of a sound added up, mono.
pub fn generate(sound: &Sound, rate: u32) -> Vec<f32> {
    let length = seconds_to_samples(sound.seconds as f64, rate) as usize;
    let mut out = vec![0.0f64; length];
    for l in &sound.layers {
        let begin = (seconds_to_samples(l.at as f64, rate) as usize).min(length);
        let seconds = l.seconds.unwrap_or(sound.seconds - l.at).max(0.0) as f64;
        let count = (seconds_to_samples(seconds, rate) as usize).min(length - begin);
        add_layer(l, seconds, rate, &mut out[begin..begin + count]);
    }
    out.iter().map(|v| *v as f32).collect()
}

fn add_layer(l: &Layer, seconds: f64, rate: u32, out: &mut [f64]) {
    let gain = decibels(l.gain);
    let time = |k: usize| k as f64 / rate as f64;
    match l.source {
        Source::Tone { wave, from, to } => {
            let (from, to) = (from as f64, to as f64);
            for (k, o) in out.iter_mut().enumerate() {
                let t = time(k);
                // The pitch moves evenly, so the phase is its integral. Dividing
                // last keeps the edges of square waves on their samples.
                let mut turns = from * k as f64 / rate as f64;
                if to != from {
                    turns += (to - from) * t * t / (2.0 * seconds);
                }
                *o += shape(wave, turns - libm::floor(turns)) * envelope(l, t, seconds) * gain;
            }
        }
        Source::Noise { color, seed, above, below, below_to } => {
            let mut color = Color::new(color);
            let mut high = [Pole::default(); 2];
            let mut low = [Pole::default(); 2];
            let keep = |hz: f64| 1.0 - libm::exp(-TAU * hz / rate as f64);
            let above = above.map(|hz| keep(hz as f64));
            for (k, o) in out.iter_mut().enumerate() {
                let t = time(k);
                let mut v = color.next(white(seed, k as u64));
                if let Some(a) = above {
                    high.iter_mut().for_each(|p| v -= p.step(v, a));
                }
                if let Some(from) = below {
                    let to = below_to.unwrap_or(from);
                    let hz = from as f64 + (to - from) as f64 * (t / seconds).min(1.0);
                    let a = keep(hz);
                    low.iter_mut().for_each(|p| v = p.step(v, a));
                }
                *o += v * envelope(l, t, seconds) * gain;
            }
        }
    }
}

/// One period of a wave; `u` runs from 0 to 1.
fn shape(wave: Wave, u: f64) -> f64 {
    match wave {
        Wave::Sine => libm::sin(u * TAU),
        Wave::Square => {
            if u < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Saw => 2.0 * u - 1.0,
        Wave::Triangle => 1.0 - 4.0 * libm::fabs(libm::fmod(u + 0.25, 1.0) - 0.5),
    }
}

/// Up in `attack`, down to `sustain` in `decay`; the last `release` seconds
/// take whatever is there to silence.
fn envelope(l: &Layer, t: f64, seconds: f64) -> f64 {
    let (attack, decay, sustain, release) = (l.attack as f64, l.decay as f64, l.sustain as f64, l.release as f64);
    let level = if t < attack {
        t / attack
    } else if t < attack + decay {
        1.0 - (1.0 - sustain) * (t - attack) / decay
    } else if decay > 0.0 || sustain < 1.0 {
        sustain
    } else {
        1.0
    };
    let left = seconds - t;
    if left < release {
        level * (left / release).max(0.0)
    } else {
        level
    }
}

/// A random number from -1 to 1 that depends only on seed and position.
fn white(seed: u32, k: u64) -> f64 {
    let mut z = (u64::from(seed) << 40 ^ k).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

#[derive(Clone, Copy, Default)]
struct Pole(f64);

impl Pole {
    fn step(&mut self, v: f64, keep: f64) -> f64 {
        self.0 += keep * (v - self.0);
        self.0
    }
}

/// Makes white noise pink (-3 dB per octave) or brown (-6 dB per octave).
struct Color {
    kind: Noise,
    state: [f64; 6],
}

impl Color {
    fn new(kind: Noise) -> Self {
        Color { kind, state: [0.0; 6] }
    }
    fn next(&mut self, w: f64) -> f64 {
        let s = &mut self.state;
        match self.kind {
            Noise::White => w,
            Noise::Brown => {
                s[0] = (s[0] + 0.02 * w) / 1.02;
                s[0] * 3.5
            }
            Noise::Pink => {
                // A sum of slow and fast poles close to 1/f.
                const POLES: [(f64, f64); 6] = [
                    (0.99886, 0.0555179),
                    (0.99332, 0.0750759),
                    (0.96900, 0.1538520),
                    (0.86650, 0.3104856),
                    (0.55000, 0.5329522),
                    (-0.7616, -0.0168980),
                ];
                let mut sum = w * 0.5362;
                for (state, (keep, add)) in s.iter_mut().zip(POLES) {
                    *state = keep * *state + add * w;
                    sum += *state;
                }
                sum * 0.11
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(source: Source) -> Layer {
        Layer { source, at: 0.0, seconds: None, gain: 0.0, attack: 0.0, decay: 0.0, sustain: 1.0, release: 0.0 }
    }

    fn sound(seconds: f32, l: Layer) -> Vec<f32> {
        generate(&Sound { seconds, layers: vec![l] }, 48_000)
    }

    fn near(got: &[f32], want: impl Fn(f64) -> f64) {
        for (k, v) in got.iter().enumerate() {
            let w = want(k as f64 / 48_000.0);
            assert!((*v as f64 - w).abs() <= 1e-5, "sample {k}: {v} {w}");
        }
    }

    #[test]
    fn d2_waves_sweeps_and_envelopes_follow_their_formulas() {
        let tone = |wave, from, to| Source::Tone { wave, from, to };
        let sine = sound(0.5, layer(tone(Wave::Sine, 1000.0, 1000.0)));
        assert_eq!(sine.len(), 24_000);
        near(&sine, |t| (TAU * 1000.0 * t).sin());
        // 750 Hz has 64 samples per period, so the jumps fall on samples.
        let phase = |t: f64| (t * 750.0 + 1e-12).fract();
        near(&sound(0.1, layer(tone(Wave::Square, 750.0, 750.0))), |t| if phase(t) < 0.5 { 1.0 } else { -1.0 });
        near(&sound(0.1, layer(tone(Wave::Saw, 750.0, 750.0))), |t| 2.0 * phase(t) - 1.0);
        near(&sound(0.1, layer(tone(Wave::Triangle, 750.0, 750.0))), |t| {
            (2.0 / std::f64::consts::PI) * (TAU * 750.0 * t).sin().asin()
        });
        near(&sound(0.5, layer(tone(Wave::Sine, 200.0, 2000.0))), |t| (TAU * (200.0 * t + 1800.0 * t * t)).sin());

        let l = Layer {
            attack: 0.1,
            decay: 0.2,
            sustain: 0.5,
            release: 0.25,
            gain: -6.0,
            ..layer(tone(Wave::Square, 1.0, 1.0))
        };
        near(&sound(1.0, l)[..24_000], |t| {
            let gain = 10f64.powf(-6.0 / 20.0);
            gain * if t < 0.1 { t * 10.0 } else { 1.0 - 2.5 * (t.min(0.3) - 0.1) }
        });
        let v = sound(1.0, l);
        assert!((v[42_000].abs() as f64 - 0.25 * 10f64.powf(-0.3)).abs() < 1e-5, "half way through the release");

        // A layer inside a sound: silence, tone, silence.
        let inside = Layer { at: 0.25, seconds: Some(0.25), ..layer(tone(Wave::Square, 1.0, 1.0)) };
        let v = sound(1.0, inside);
        assert_eq!((v[11_999], v[12_000], v[23_999], v[24_000]), (0.0, 1.0, 1.0, 0.0));
    }

    #[test]
    fn d2_noise_depends_only_on_its_seed() {
        let noise = |color, seed, below: Option<f32>, above| {
            sound(1.0, layer(Source::Noise { color, seed, above, below, below_to: None }))
        };
        assert_eq!(noise(Noise::White, 1, None, None), noise(Noise::White, 1, None, None));
        assert_ne!(noise(Noise::White, 1, None, None), noise(Noise::White, 2, None, None));
        // Loudness of the difference of neighbours says how bright it is.
        let bright = |v: &[f32]| {
            let power: f64 = v.iter().map(|x| (*x as f64).powi(2)).sum();
            v.windows(2).map(|w| ((w[1] - w[0]) as f64).powi(2)).sum::<f64>() / power
        };
        let [white, pink, brown] = [Noise::White, Noise::Pink, Noise::Brown].map(|c| bright(&noise(c, 3, None, None)));
        assert!((white - 2.0).abs() < 0.05 && pink < 0.6 * white && brown < 0.2 * pink, "{white} {pink} {brown}");
        assert!(bright(&noise(Noise::White, 3, Some(500.0), None)) < 0.05);
        assert!(bright(&noise(Noise::White, 3, None, Some(8000.0))) > 2.3);
        for c in [Noise::White, Noise::Pink, Noise::Brown] {
            let v = noise(c, 9, None, None);
            let peak = v.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!((0.2..=1.3).contains(&peak), "{c:?} {peak}");
        }
    }
}
