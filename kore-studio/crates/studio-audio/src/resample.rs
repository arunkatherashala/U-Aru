//! Change of the sample rate with a windowed sinc filter.
//!
//! Output sample `k` is the sound at input time `k * from / to`, computed from
//! whole numbers: there is no delay and no drift, however long the sound is.

use crate::{Pcm, Samples};
use std::borrow::Cow;
use std::f64::consts::PI;

/// Input samples on each side when the rate goes up.
const REACH: usize = 48;
/// Kaiser window: about 100 dB of stop band.
const BETA: f64 = 10.0;
/// The filter ends a little below half of the lower rate.
const EDGE: f64 = 0.94;

/// Zeroth modified Bessel function.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..60 {
        term *= (x / 2.0 / k as f64) * (x / 2.0 / k as f64);
        sum += term;
    }
    sum
}

struct Filter {
    /// Samples on each side.
    reach: usize,
    cut: f64,
    top: f64,
}

impl Filter {
    fn new(from: u32, to: u32) -> Self {
        let scale = (to as f64 / from as f64).min(1.0);
        Filter { reach: libm::ceil(REACH as f64 / scale) as usize, cut: scale * EDGE, top: bessel(BETA) }
    }

    /// Weights of the inputs `-reach + 1 ..= reach` around a place `u` (0 to 1)
    /// after an input sample. Their sum is 1.
    fn weights(&self, u: f64) -> Vec<f64> {
        let mut w: Vec<f64> = (0..2 * self.reach)
            .map(|i| {
                let x = i as f64 - (self.reach as f64 - 1.0) - u;
                let edge = x / self.reach as f64;
                if edge.abs() >= 1.0 {
                    return 0.0;
                }
                let sinc = if x == 0.0 { 1.0 } else { libm::sin(PI * x * self.cut) / (PI * x * self.cut) };
                sinc * bessel(BETA * libm::sqrt(1.0 - edge * edge)) / self.top
            })
            .collect();
        let sum: f64 = w.iter().sum();
        w.iter_mut().for_each(|v| *v /= sum);
        w
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The sound at another rate; its length is rounded to the nearest sample.
pub fn resample(p: &Pcm, to: u32) -> Cow<'_, Pcm> {
    if p.rate == to || p.is_empty() {
        return Cow::Borrowed(p);
    }
    let g = gcd(p.rate, to);
    let (step, phases) = ((p.rate / g) as u64, (to / g) as u64);
    let filter = Filter::new(p.rate, to);
    let length = p.len() as u64;
    let count = (length * phases + step / 2) / step;
    // Usual pairs of rates have few phases, and each is used many times.
    let mut known: Vec<Vec<f64>> = vec![Vec::new(); if phases <= 2000 { phases as usize } else { 0 }];
    let mut once = Vec::new();
    let mut out = Vec::with_capacity(count as usize);
    for k in 0..count {
        let place = k * step;
        let (at, phase) = ((place / phases) as i64, (place % phases) as usize);
        let weights = match known.get_mut(phase) {
            Some(w) => {
                if w.is_empty() {
                    *w = filter.weights(phase as f64 / phases as f64);
                }
                &*w
            }
            None => {
                once = filter.weights(phase as f64 / phases as f64);
                &once
            }
        };
        let first = at - (filter.reach as i64 - 1);
        let mut sum = [0.0f64; 2];
        for (i, w) in weights.iter().enumerate() {
            let from = first + i as i64;
            if (0..length as i64).contains(&from) {
                let v = p.at(from as usize);
                sum[0] += v[0] * w;
                sum[1] += v[1] * w;
            }
        }
        out.push(sum.map(|v| v as f32));
    }
    drop(once);
    Cow::Owned(Pcm { rate: to, samples: Samples::Float(out) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn d4_a_tone_keeps_its_place_and_shape() {
        for (from, to, hz) in [
            (44_100, 48_000, 1000.0),
            (48_000, 44_100, 1000.0),
            (96_000, 48_000, 5000.0),
            (22_050, 48_000, 700.0),
            (44_101, 48_000, 1000.0),
        ] {
            let n = from as usize;
            let tone: Vec<[f32; 2]> =
                (0..n).map(|k| [(TAU * hz * k as f64 / from as f64).sin() as f32, 0.25]).collect();
            let p = Pcm { rate: from, samples: Samples::Float(tone) };
            let r = resample(&p, to);
            assert_eq!(r.len(), to as usize, "one second stays one second");
            // Compared with the tone at the new rate, away from both ends.
            let inside = 2000..r.len() - 2000;
            let mut error = 0.0f64;
            let mut power = 0.0f64;
            for k in inside {
                let want = (TAU * hz * k as f64 / to as f64).sin();
                error += (r.at(k)[0] - want).powi(2);
                power += want * want;
                assert!((r.at(k)[1] - 0.25).abs() < 1e-5);
            }
            let db = 10.0 * (error / power).log10();
            assert!(db <= -80.0, "{from} -> {to}: {db:.1} dB");
        }
    }

    #[test]
    fn d4_tones_above_the_new_rate_vanish() {
        let tone = (0..96_000).map(|k| [(TAU * 30_000.0 * k as f64 / 96_000.0).sin() as f32; 2]).collect();
        let r = resample(&Pcm { rate: 96_000, samples: Samples::Float(tone) }, 48_000).into_owned();
        let peak = (2000..r.len() - 2000).map(|k| r.at(k)[0].abs()).fold(0.0, f64::max);
        assert!(peak < 1e-4, "{peak}");
    }
}
