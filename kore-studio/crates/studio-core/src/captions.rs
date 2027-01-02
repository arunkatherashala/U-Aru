//! Which captions are seen at a moment of the film, and how far they have come.

use killer_core::timeline::{Caption, Ease, Moment, Motion, Shot, Timeline};

/// A caption at one moment. How it is drawn does not depend on anything else.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub caption: Caption,
    /// 0 to 1.
    pub opacity: f32,
    /// Downwards, as a part of the picture's height.
    pub shift: f32,
    /// Factor of the letter size.
    pub zoom: f32,
    /// Part of the letters that is seen.
    pub letters: f32,
}

/// Captions of the shots at a moment, lowest first. In a dissolve they fade
/// with their pictures.
pub fn at(t: &Timeline, m: &Moment) -> Vec<Shown> {
    let mut out = Vec::new();
    let mut add = |cut: usize, local: f32, amount: f32| {
        let shot = t.cuts.get(cut).and_then(|c| t.shots.get(&c.shot));
        if let Some(s) = shot {
            out.extend(s.captions.iter().filter_map(|c| shown(c, s, local, amount * s.light(local))));
        }
    };
    match m.next {
        None => add(m.cut, m.local, 1.0),
        Some((next, local, amount)) => {
            add(m.cut, m.local, 1.0 - amount);
            add(next, local, amount);
        }
    }
    out
}

/// The caption at `local` seconds of its shot; `None` when it is not seen.
pub fn shown(c: &Caption, shot: &Shot, local: f32, amount: f32) -> Option<Shown> {
    let (t, length) = (local - c.at, c.length(shot.seconds));
    // The end does not count, so that captions in a row do not meet.
    if t < 0.0 || t >= length || c.text.trim().is_empty() {
        return None;
    }
    let mut s = Shown { caption: c.clone(), opacity: amount, shift: 0.0, zoom: 1.0, letters: 1.0 };
    for (e, past, way) in [(c.enter, t, 1.0), (c.leave, length - t, -1.0)] {
        if e.seconds <= 0.0 || past >= e.seconds {
            continue;
        }
        // How much of it is there: 0 outside, 1 when it stands.
        let here = past / e.seconds;
        let soft = Ease::InOut.at(here);
        let far = (1.0 - soft) * way;
        match e.motion {
            Motion::Cut => {}
            Motion::Fade => s.opacity *= soft,
            Motion::Rise => (s.opacity, s.shift) = (s.opacity * soft, s.shift + far * c.size * 0.8),
            Motion::Drop => (s.opacity, s.shift) = (s.opacity * soft, s.shift - far * c.size * 0.8),
            Motion::Grow => (s.opacity, s.zoom) = (s.opacity * soft, s.zoom * (1.0 - 0.3 * far)),
            Motion::Type => s.letters = s.letters.min(here),
        }
    }
    (s.opacity > 0.0).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use killer_core::timeline::{Cut, Entrance};

    fn caption(motion: Motion) -> Caption {
        let e = Entrance { motion, seconds: 1.0 };
        Caption { text: "Hi".into(), at: 1.0, seconds: Some(4.0), enter: e, leave: e, ..Caption::default() }
    }

    #[test]
    fn captions_come_and_go() {
        let shot = Shot::new(10.0);
        let at = |m: Motion, t: f32| shown(&caption(m), &shot, t, 1.0);
        for m in [Motion::Cut, Motion::Fade, Motion::Rise, Motion::Drop, Motion::Grow, Motion::Type] {
            assert_eq!(at(m, 0.99), None);
            assert_eq!(at(m, 5.0), None);
            let middle = at(m, 3.0).unwrap();
            assert_eq!((middle.opacity, middle.shift, middle.zoom, middle.letters), (1.0, 0.0, 1.0, 1.0));
        }
        assert_eq!(at(Motion::Cut, 1.0).unwrap().opacity, 1.0);
        assert_eq!(at(Motion::Fade, 1.5).unwrap().opacity, 0.5);
        assert_eq!(at(Motion::Fade, 4.5).unwrap().opacity, 0.5);
        // Rising: comes from below, leaves upwards.
        assert!(at(Motion::Rise, 1.5).unwrap().shift > 0.0 && at(Motion::Rise, 4.5).unwrap().shift < 0.0);
        assert!(at(Motion::Drop, 1.5).unwrap().shift < 0.0 && at(Motion::Drop, 4.5).unwrap().shift > 0.0);
        assert!(at(Motion::Grow, 1.5).unwrap().zoom < 1.0 && at(Motion::Grow, 4.5).unwrap().zoom > 1.0);
        assert_eq!(at(Motion::Type, 1.25).unwrap().letters, 0.25);
    }

    #[test]
    fn d7_a_dissolve_mixes_captions_like_pictures() {
        let mut t = Timeline::default();
        for name in ["a", "b"] {
            let c = Caption { text: name.into(), ..Caption::default() };
            t.shots.insert(name.into(), Shot { captions: vec![c], ..Shot::new(4.0) });
        }
        let cut = |s: &str, dissolve: f32| Cut { shot: s.into(), dissolve };
        t.cuts = vec![cut("a", 0.0), cut("b", 1.0)];
        let seen = |time: f32| -> Vec<(String, f32)> {
            at(&t, &t.locate(time).unwrap()).into_iter().map(|s| (s.caption.text, s.opacity)).collect()
        };
        assert_eq!(seen(1.0), [("a".to_string(), 1.0)]);
        assert_eq!(seen(3.25), [("a".to_string(), 0.75), ("b".to_string(), 0.25)]);
        assert_eq!(seen(5.0), [("b".to_string(), 1.0)]);
    }
}
