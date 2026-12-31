//! K-Studio Reviewer Engine — automated movie quality review.
//! Measures what can be measured honestly: framing/crop, background
//! richness, resolution, fps/motion smoothness, caption bar, sound
//! presence, luminance/clipping, PSNR/SSIM vs baseline. It does NOT
//! judge artistic quality — that still needs human/AI eyes.

use crate::{frame_metrics, psnr, ssim_approx, Frame};

#[derive(Clone, Debug)]
pub struct Check { pub name: String, pub score: f64, pub detail: String, pub fix: String }
#[derive(Clone, Debug)]
pub struct Review { pub score: f64, pub grade: String, pub checks: Vec<Check> }
impl Review {
    pub fn to_markdown(&self, title: &str) -> String {
        let mut s = format!("# K-Studio Reviewer — {title}\n\n**Score: {:.0}/100 ({})**\n\n| Check | Score | Detail | Fix |\n|---|---|---|---|\n", self.score, self.grade);
        for c in &self.checks {
            s += &format!("| {} | {:.0} | {} | {} |\n", c.name, c.score, c.detail, c.fix);
        }
        s += "\nHonest limit: automated metrics only (crop/background/luma/motion/caption/sound/PSNR/SSIM/reference color/saturation/edge/bg/gloss/local-contrast). Composition checks are proxies (thirds/balance/harmony/focal); face appeal and story need human review.\n";
        s
    }
}

fn bg_color(f: &Frame) -> [i32; 3] {
    // Median-ish top-row color: gradient backdrops vary by x,
    // corner average false-flags the whole top edge as crop.
    let mut rs:Vec<i32>=Vec::new(); let mut gs=Vec::new(); let mut bs=Vec::new();
    let mut x=0; while x<f.width { let p=f.pixel(x,2.min(f.height-1)); rs.push(p[0] as i32); gs.push(p[1] as i32); bs.push(p[2] as i32); x+=8; }
    for v in [&mut rs,&mut gs,&mut bs] { v.sort(); }
    let m=rs.len()/2; [rs[m],gs[m],bs[m]]
}
fn is_fg(p:[u8;3], bg:[i32;3]) -> bool {
    (0..3).map(|i|(p[i] as i32-bg[i]).abs()).max().unwrap_or(0) > 70
}

/// Subject-aware framing (v4). The old check counted ANY non-sky
/// pixel on the top row as a cropped head, so castle roofs, flags
/// and clouds touching the top of a castle_arena shot scored
/// framing ~5 even with every hero fully in frame. Environment is
/// *supposed* to run off the top of the frame; a cropped subject
/// is not. So: label connected components of strongly saturated
/// pixels (fruit heroes are saturated; sky, cream castle walls,
/// sand and clouds are not) on a downsampled grid, and only
/// penalise a component that touches the top edge AND reaches
/// down into the subject zone (a head cut off by the frame edge
/// is attached to a body below; a roof/flag/cloud is not).
/// The check also now measures what the old one missed: subject
/// size (largest subject component height) and empty foreground
/// (gap between subject feet and the caption bar), so a wide
/// finale with tiny heroes over empty sand scores worse than a
/// hero filling the frame instead of passing on crop alone.
#[derive(Clone, Copy, Debug, Default)]
pub struct Framing { pub crop_pct: f64, pub env_top_pct: f64,
    pub subject_h_pct: f64, pub empty_fg_pct: f64, pub score: f64 }
fn ramp(x: f64, pts: &[(f64, f64)]) -> f64 {
    if x <= pts[0].0 { return pts[0].1; }
    for w in pts.windows(2) {
        if x <= w[1].0 { let t = (x - w[0].0) / (w[1].0 - w[0].0).max(1e-9);
            return w[0].1 + t * (w[1].1 - w[0].1); }
    }
    pts[pts.len() - 1].1
}
pub fn framing(f: &Frame) -> Framing {
    let step = (f.width / 180).max(2);
    let (gw, gh) = ((f.width / step).max(1) as usize, (f.height / step).max(1) as usize);
    // Caption bar (bottom ~7%) is not subject or foreground.
    let grid_h = (gh as f64 * 0.93) as usize;
    let mut subj = vec![false; gw * grid_h];
    for gy in 0..grid_h { for gx in 0..gw {
        let p = f.pixel((gx as u32 * step).min(f.width - 1), (gy as u32 * step).min(f.height - 1));
        let (mx, mn) = (*p.iter().max().unwrap() as f64, *p.iter().min().unwrap() as f64);
        // Saturated + bright enough, and not sky-blue: heroes
        // (red/green/yellow/purple, where blue is never the clear
        // max) yes; saturated blue sky, cream, sand, cloud no.
        let sky_blue = p[2] as i32 > p[1] as i32 + 25 && p[2] as i32 > p[0] as i32 + 40;
        subj[gy * gw + gx] = mx > 80.0 && (mx - mn) / mx > 0.52 && !sky_blue;
    } }
    let mut seen = vec![false; gw * grid_h];
    let (mut crop_cells, mut env_top_cells, mut largest_h, mut subject_bottom) = (0usize, 0usize, 0usize, 0usize);
    let min_size = (gw * grid_h / 700).max(6); // ignore confetti/crowd dots
    for start in 0..gw * grid_h {
        if !subj[start] || seen[start] { continue; }
        // Flood fill one component.
        let (mut stack, mut size) = (vec![start], 0usize);
        seen[start] = true;
        let (mut min_x, mut max_x, mut min_y, mut max_y, mut top_cells) =
            (usize::MAX, 0usize, usize::MAX, 0usize, 0usize);
        while let Some(c) = stack.pop() {
            size += 1;
            let (x, y) = (c % gw, c / gw);
            min_x = min_x.min(x); max_x = max_x.max(x);
            min_y = min_y.min(y); max_y = max_y.max(y);
            if y == 0 { top_cells += 1; }
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < gw && ny < grid_h { let n = ny * gw + nx;
                    if subj[n] && !seen[n] { seen[n] = true; stack.push(n); } }
            }
        }
        if size < min_size { continue; }
        let reaches_subject_zone = max_y as f64 > grid_h as f64 * 0.34;
        let full_width_band = (max_x - min_x + 1) as f64 > gw as f64 * 0.88;
        if top_cells > 0 {
            if reaches_subject_zone && !full_width_band { crop_cells += top_cells; }
            else { env_top_cells += top_cells; }
        }
        if reaches_subject_zone && max_y - min_y + 1 >= largest_h {
            // Feet = bottom of the tallest subject component, not
            // any saturated foreground prop (arena ring, scatter)
            // that happens to sit lower in the frame.
            largest_h = max_y - min_y + 1;
            subject_bottom = max_y;
        }
    }
    let crop_pct = crop_cells as f64 / gw as f64 * 100.0;
    let env_top_pct = env_top_cells as f64 / gw as f64 * 100.0;
    let subject_h_pct = largest_h as f64 / gh as f64 * 100.0;
    let empty_fg_pct = if subject_bottom > 0 {
        (grid_h.saturating_sub(subject_bottom + 1)) as f64 / gh as f64 * 100.0
    } else { 93.0 };
    let crop_s = (100.0 - crop_pct * 4.0).clamp(0.0, 100.0);
    let size_s = ramp(subject_h_pct, &[(0.0, 5.0), (14.0, 30.0), (22.0, 55.0), (32.0, 80.0), (44.0, 100.0)]);
    let fg_s = ramp(empty_fg_pct, &[(0.0, 100.0), (16.0, 100.0), (24.0, 72.0), (32.0, 42.0), (45.0, 15.0)]);
    Framing { crop_pct, env_top_pct, subject_h_pct, empty_fg_pct,
        score: 0.5 * crop_s + 0.3 * size_s + 0.2 * fg_s }
}

/// Measured audio quality (not just "a file exists"): a silent or
/// clipped WAV used to score sound=100. Parsed from PCM16 WAV.
#[derive(Clone, Copy, Debug, Default)]
pub struct AudioStats {
    pub duration_seconds: f64,
    pub sample_rate: u32,
    pub channels: u16,
    /// Peak amplitude 0..1.
    pub peak: f64,
    /// RMS level in dBFS (0 = full scale, -inf-ish = silence).
    pub rms_dbfs: f64,
    /// % of 50ms windows below -60 dBFS.
    pub silence_pct: f64,
    /// % of samples at/near full scale (|s| >= 32760).
    pub clipping_pct: f64,
}
pub fn analyze_pcm(samples: &[i16], sample_rate: u32, channels: u16) -> AudioStats {
    let ch = channels.max(1) as usize;
    let frames = samples.len() / ch;
    let peak = samples.iter().map(|s| s.unsigned_abs() as f64)
        .fold(0.0, f64::max) / i16::MAX as f64;
    let rms = if samples.is_empty() { 0.0 } else {
        (samples.iter().map(|s| (*s as f64 / i16::MAX as f64).powi(2))
            .sum::<f64>() / samples.len() as f64).sqrt()
    };
    let win = ((sample_rate as usize / 20).max(1)) * ch;
    let (mut silent, mut wins) = (0usize, 0usize);
    for chunk in samples.chunks(win) {
        wins += 1;
        let w = (chunk.iter().map(|s| (*s as f64 / i16::MAX as f64).powi(2))
            .sum::<f64>() / chunk.len().max(1) as f64).sqrt();
        if w < 0.001 { silent += 1; }
    }
    AudioStats {
        duration_seconds: if sample_rate > 0 {
            frames as f64 / sample_rate as f64 } else { 0.0 },
        sample_rate, channels,
        peak,
        rms_dbfs: if rms > 0.0 { 20.0 * rms.log10() } else { -120.0 },
        silence_pct: silent as f64 / wins.max(1) as f64 * 100.0,
        clipping_pct: samples.iter()
            .filter(|s| s.unsigned_abs() >= 32760).count() as f64
            / samples.len().max(1) as f64 * 100.0,
    }
}
/// Parse a PCM16 WAV (extra chunks tolerated). None = not a WAV
/// we can measure; caller falls back to presence-only scoring.
pub fn analyze_wav(bytes: &[u8]) -> Option<AudioStats> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let (mut rate, mut channels, mut bits, mut fmt) = (0u32, 0u16, 0u16, 0u16);
    let mut data: Option<&[u8]> = None;
    let mut i = 12usize;
    while i + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[i+4..i+8].try_into().ok()?) as usize;
        let body = bytes.get(i+8..(i+8+size).min(bytes.len()))?;
        match &bytes[i..i+4] {
            b"fmt " if body.len() >= 16 => {
                fmt = u16::from_le_bytes(body[0..2].try_into().ok()?);
                channels = u16::from_le_bytes(body[2..4].try_into().ok()?);
                rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
                bits = u16::from_le_bytes(body[14..16].try_into().ok()?);
            }
            b"data" => data = Some(body),
            _ => {}
        }
        i += 8 + size + (size % 2);
    }
    if fmt != 1 || bits != 16 || rate == 0 || channels == 0 { return None; }
    let samples: Vec<i16> = data?.chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    Some(analyze_pcm(&samples, rate, channels))
}
fn audio_score(a: &AudioStats) -> f64 {
    if a.peak < 0.01 || a.rms_dbfs < -55.0 { return 5.0; } // silent file
    let mut s = 100.0;
    if a.peak < 0.25 { s -= 25.0; }              // too quiet overall
    if a.rms_dbfs < -30.0 { s -= 20.0; }
    if a.silence_pct > 35.0 { s -= (a.silence_pct - 35.0).min(35.0); }
    if a.clipping_pct > 0.1 { s -= (a.clipping_pct * 10.0).min(40.0); }
    s.clamp(0.0, 100.0)
}

/// Authored voice lines (start, seconds) vs movie length, for the
/// voice-timing check: overlaps and lines past the end are the
/// mistakes a mixer cannot fix for you.
#[derive(Clone, Debug, Default)]
pub struct VoiceTiming {
    pub lines: Vec<(f32, f32)>,
    pub movie_seconds: f32,
}
/// Parse the CLI's voice_manifest.txt rows:
/// `1.00s BananaNinja  voice/01_banana_ninja.wav (1.23s, ninja) "text"`.
pub fn parse_voice_manifest(text: &str) -> Vec<(f32, f32)> {
    text.lines().filter_map(|line| {
        let at: f32 = line.split_whitespace().next()?
            .trim_end_matches('s').parse().ok()?;
        let open = line.find('(')?;
        let secs: f32 = line[open+1..].split('s').next()?
            .trim().parse().ok()?;
        Some((at, secs))
    }).collect()
}

/// Review sampled frames. fps = authored fps, has_sound, baseline frames optional.
pub fn review_frames(frames: &[Frame], fps: f64, has_sound: bool, baseline: Option<&[Frame]>) -> Review {
    review_frames_ref(frames, fps, has_sound, baseline, None)
}

/// Reference-image stats: what Sai's original art has that a plain
/// gradient render does not. Scale-normalised (sample step ~ short
/// side/360) so a 1672x941 reference compares fairly to 720x1280.
#[derive(Clone, Copy, Debug, Default)]
pub struct ImageStats { pub color_buckets: f64, pub saturation: f64, pub edge_density: f64, pub bg_complexity: f64,
    /// % of centre-region samples that read as glossy specular
    /// highlight (bright, low saturation). Sai's originals are
    /// glossy muscular heroes; flat pastel renders score ~0
    /// here even when saturation matches.
    pub gloss_highlight_pct: f64,
    /// Mean neighbour gradient magnitude (0..100). Muscle
    /// shading / form modelling lives in gradients below the
    /// hard-edge threshold, so edge_density alone cannot see
    /// a flat-shaded hero vs a modelled one.
    pub local_contrast: f64 }
pub fn image_stats(f: &Frame) -> ImageStats {
    let step = (f.width.min(f.height) / 360).max(1);
    let mut seen = std::collections::HashSet::new();
    let mut bg_seen = std::collections::HashSet::new();
    let (mut sat, mut n, mut edges, mut edge_n, mut bg_edges, mut bg_n) = (0f64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let (mut gloss, mut centre_n, mut grad_sum) = (0u64, 0u64, 0f64);
    let mut y = 0; while y < f.height { let mut x = 0; while x < f.width {
        let p = f.pixel(x, y);
        seen.insert((p[0]/24, p[1]/24, p[2]/24));
        let (mx, mn) = (*p.iter().max().unwrap() as f64, *p.iter().min().unwrap() as f64);
        if mx > 0.0 { sat += (mx - mn) / mx; }
        n += 1;
        // Background region: top quarter + side margins (castle/sky/
        // stands live there in the reference; heroes centre-frame).
        let is_bg = y < f.height/4 || x < f.width/8 || x >= f.width*7/8;
        if is_bg { bg_seen.insert((p[0]/24, p[1]/24, p[2]/24)); }
        else {
            centre_n += 1;
            let luma = 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
            let sat_p = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
            if luma >= 210.0 && sat_p <= 0.35 { gloss += 1; }
        }
        if x + step < f.width && y + step < f.height {
            let q = f.pixel(x + step, y); let r = f.pixel(x, y + step);
            let g = (0..3).map(|i| (p[i] as i32 - q[i] as i32).abs().max((p[i] as i32 - r[i] as i32).abs())).max().unwrap_or(0);
            edge_n += 1; if g > 36 { edges += 1; }
            grad_sum += g as f64;
            if is_bg { bg_n += 1; if g > 36 { bg_edges += 1; } }
        }
        x += step; } y += step; }
    ImageStats {
        color_buckets: seen.len() as f64,
        saturation: sat / n.max(1) as f64,
        edge_density: edges as f64 / edge_n.max(1) as f64 * 100.0,
        bg_complexity: bg_seen.len() as f64 + bg_edges as f64 / bg_n.max(1) as f64 * 400.0,
        gloss_highlight_pct: gloss as f64 / centre_n.max(1) as f64 * 100.0,
        local_contrast: grad_sum / edge_n.max(1) as f64 / 255.0 * 100.0,
    }
}
fn ratio_score(ours: f64, reference: f64) -> f64 {
    if reference <= 0.0 { return 100.0; }
    (100.0 * (ours / reference).min(1.0)).clamp(0.0, 100.0)
}


/// Artistic composition proxies (honest: measurable proxies,
/// not taste): rule-of-thirds subject placement, left/right
/// visual balance, hue harmony spread, centre focal contrast.
/// Returns (score, detail).
pub fn artistic_composition(frames: &[Frame]) -> (f64, String) {
    if frames.is_empty() { return (0.0, "no frames".into()); }
    let (mut thirds, mut balance, mut harmony, mut focal) = (0.0, 0.0, 0.0, 0.0);
    // New proxies: subject scale (heroes too small = empty
    // frame, too big = cropped), value contrast (subject
    // luminance vs background — heroes must pop), warm/cool
    // separation (warm subject on cool bg, cinematic standard).
    let (mut scale_s, mut value_s, mut temp_s) = (0.0, 0.0, 0.0);
    let (mut fg_frames, mut harm_frames) = (0.0f64, 0.0f64);
    for f in frames {
        let bg = bg_color(f);
        let (mut sx, mut sy, mut fg_n) = (0f64, 0f64, 0f64);
        let (mut fg_luma, mut fg_warm, mut sampled) = (0f64, 0f64, 0f64);
        let (mut left, mut right) = (0f64, 0f64);
        let mut hues = [0f64; 12];
        let (mut centre_sat, mut centre_n, mut edge_sat, mut edge_n) = (0.0f64,0.0f64,0.0f64,0.0f64);
        let step = 4u32;
        let mut y = 0; while y < f.height { let mut x = 0; while x < f.width {
            let p = f.pixel(x, y);
            let (r, g, b) = (p[0] as f64/255.0, p[1] as f64/255.0, p[2] as f64/255.0);
            let mx = r.max(g).max(b); let mn = r.min(g).min(b);
            let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
            if sat > 0.25 && mx > 0.15 {
                let hue = if mx == mn { 0.0 } else if mx == r {
                    60.0 * ((g - b) / (mx - mn)).rem_euclid(6.0)
                } else if mx == g { 60.0 * ((b - r) / (mx - mn) + 2.0) }
                else { 60.0 * ((r - g) / (mx - mn) + 4.0) };
                hues[((hue / 30.0) as usize).min(11)] += sat;
            }
            let (fx, fy) = (x as f64 / f.width.max(1) as f64,
                            y as f64 / f.height.max(1) as f64);
            if (0.25..0.75).contains(&fx) && (0.2..0.8).contains(&fy) {
                centre_sat += sat; centre_n += 1.0;
            } else { edge_sat += sat; edge_n += 1.0; }
            sampled += 1.0;
            if is_fg(p, bg) {
                sx += fx; sy += fy; fg_n += 1.0;
                fg_luma += 0.2126 * r + 0.7152 * g + 0.0722 * b;
                fg_warm += r - b;
                if fx < 0.5 { left += 1.0; } else { right += 1.0; }
            }
            x += step; } y += step; }
        if fg_n > 10.0 {
            let (cx, cy) = (sx / fg_n, sy / fg_n);
            // Distance to nearest thirds intersection / centre.
            let pts = [(1.0/3.0,1.0/3.0),(2.0/3.0,1.0/3.0),(1.0/3.0,2.0/3.0),
                       (2.0/3.0,2.0/3.0),(0.5,0.45)];
            let d = pts.iter().map(|(px,py)|
                ((cx-px).powi(2)+(cy-py).powi(2)).sqrt())
                .fold(f64::INFINITY, f64::min);
            thirds += (100.0 - d * 260.0).clamp(0.0, 100.0);
            let tot = (left + right).max(1.0);
            balance += (100.0 - ((left-right).abs()/tot) * 130.0).clamp(0.0, 100.0);
            fg_frames += 1.0;
            // Subject scale: 15-60% foreground is the hero
            // sweet spot; tiny heroes and frame-filling crops
            // both lose points.
            let frac = fg_n / sampled.max(1.0);
            scale_s += if (0.15..=0.60).contains(&frac) { 95.0 }
                else if frac < 0.15 { (frac / 0.15 * 95.0).clamp(0.0, 95.0) }
                else { (95.0 - (frac - 0.60) * 160.0).clamp(0.0, 95.0) };
            let bg_luma = (0.2126 * bg[0] as f64 + 0.7152 * bg[1] as f64
                + 0.0722 * bg[2] as f64) / 255.0;
            let dl = (fg_luma / fg_n - bg_luma).abs();
            value_s += (dl * 320.0).clamp(0.0, 100.0);
            let bg_warm = (bg[0] as f64 - bg[2] as f64) / 255.0;
            let dt = (fg_warm / fg_n - bg_warm).abs();
            temp_s += (45.0 + dt * 160.0).clamp(0.0, 100.0);
        }
        // Harmony: reward 2-5 dominant hue families, penalise
        // monochrome (1) and rainbow noise (many equal hues).
        let total_h: f64 = hues.iter().sum();
        if total_h > 0.0 {
            let dominant = hues.iter().filter(|&&h| h / total_h > 0.08).count();
            harm_frames += 1.0;
            harmony += match dominant {
                0|1 => 45.0, 2..=5 => 95.0, 6..=8 => 70.0, _ => 50.0 };
        }
        let cs = centre_sat / centre_n.max(1.0);
        let es = edge_sat / edge_n.max(1.0);
        focal += if cs > es { (70.0 + (cs-es)*150.0).min(100.0) }
                 else { (70.0 - (es-cs)*180.0).clamp(0.0, 100.0) };
    }
    let n = frames.len() as f64;
    // Per-metric denominators: a frame with no foreground must
    // not drag thirds/balance toward 0 as if badly composed.
    let fg_n = fg_frames.max(1.0);
    let (t, b) = (thirds / fg_n, balance / fg_n);
    let h = harmony / harm_frames.max(1.0);
    let fo = focal / n;
    let (sc, va, te) = (scale_s / fg_n, value_s / fg_n, temp_s / fg_n);
    let score = if fg_frames > 0.0 {
        (t + b + h + fo + sc + va + te) / 7.0
    } else { (h + fo) / 4.0 }; // no subject: cannot score well
    (score, format!(
        "thirds {t:.0}, balance {b:.0}, hue harmony {h:.0}, focal {fo:.0}, subject scale {sc:.0}, value contrast {va:.0}, warm/cool {te:.0} (proxies, not taste)"))
}

pub fn review_frames_ref(frames: &[Frame], fps: f64, has_sound: bool, baseline: Option<&[Frame]>, reference: Option<&Frame>) -> Review {
    review_frames_full(frames, fps, None, has_sound, baseline, reference, None)
}

/// Full review: measured `audio` stats and authored `voice`
/// timing when available (presence-only sound scoring otherwise).
pub fn review_frames_full(frames: &[Frame], fps: f64, audio: Option<&AudioStats>,
    has_sound: bool, baseline: Option<&[Frame]>, reference: Option<&Frame>,
    voice: Option<&VoiceTiming>) -> Review {
    let mut checks = Vec::new();
    if frames.is_empty() {
        return Review{score:0.0,grade:"FAIL - no frames".into(),checks:vec![Check{name:"frames".into(),score:0.0,detail:"0 frames".into(),fix:"render movie first".into()}]};
    }
    let (w,h) = (frames[0].width, frames[0].height);
    // Resolution
    let res = if w>=1080&&h>=1920||w>=1920&&h>=1080 {100.0} else if w>=720&&h>=1280||w>=1280&&h>=720 {80.0} else if w>=540 {55.0} else {30.0};
    checks.push(Check{name:"resolution".into(),score:res,detail:format!("{w}x{h}"),fix:if res<100.0{"render 1080x1920".into()}else{"-".into()}});
    // FPS
    let fps_s = if fps>=30.0{100.0}else if fps>=24.0{80.0}else if fps>=15.0{50.0}else{25.0};
    checks.push(Check{name:"fps".into(),score:fps_s,detail:format!("{fps:.0} fps"),fix:if fps_s<100.0{"studio.fps(30)".into()}else{"-".into()}});
    // Per-frame aggregate
    let (mut crop_edge, mut fg_cov, mut colors, mut luma, mut clip, mut dark, mut caption_bar, mut caption_text) = (0f64,0f64,0f64,0f64,0f64,0f64,0f64,0f64);
    let mut frame_agg = Framing::default();
    for f in frames {
        let bg = bg_color(f);
        let step = 4u32;
        let (mut fg, mut tot) = (0u64,0u64);
        let mut seen = std::collections::HashSet::new();
        let mut y=0; while y<f.height { let mut x=0; while x<f.width {
            let p=f.pixel(x,y); tot+=1;
            seen.insert((p[0]/32,p[1]/32,p[2]/32));
            if is_fg(p,bg){fg+=1;}
            x+=step; } y+=step; }
        // Subject-aware framing: castle/sky/clouds at the top are
        // environment, not cropped heads (see framing()).
        let fr = framing(f);
        crop_edge += fr.crop_pct;
        frame_agg.env_top_pct += fr.env_top_pct;
        frame_agg.subject_h_pct += fr.subject_h_pct;
        frame_agg.empty_fg_pct += fr.empty_fg_pct;
        frame_agg.score += fr.score;
        fg_cov += fg as f64/tot.max(1) as f64*100.0;
        colors += seen.len() as f64;
        let m=frame_metrics(f); luma+=m.mean_luma; clip+=m.clipped_white_pct; dark+=m.near_black_pct;
        // caption: bottom 7% strip dark + bright text pixels inside
        let y0=f.height*93/100; let (mut dark_px,mut bright_px,mut n)=(0u64,0u64,0u64);
        let mut yy=y0; while yy<f.height { let mut xx=0; while xx<f.width { let p=f.pixel(xx,yy); let l=(p[0] as u32+p[1] as u32+p[2] as u32)/3; n+=1; if l<40{dark_px+=1;} if l>200{bright_px+=1;} xx+=2; } yy+=2; }
        if dark_px as f64/n.max(1) as f64>0.6 { caption_bar+=1.0; }
        caption_text += bright_px as f64/n.max(1) as f64*100.0;
    }
    let n=frames.len() as f64;
    crop_edge/=n; fg_cov/=n; colors/=n; luma/=n; clip/=n; dark/=n; caption_bar=caption_bar/n*100.0; caption_text/=n;
    frame_agg.env_top_pct/=n; frame_agg.subject_h_pct/=n; frame_agg.empty_fg_pct/=n; frame_agg.score/=n;
    let crop_s = frame_agg.score;
    checks.push(Check{name:"framing/crop".into(),score:crop_s,
        detail:format!("subject crop {crop_edge:.1}% top edge (env/castle top {:.0}% exempt), subject height {:.0}% of frame, empty foreground {:.0}%",
            frame_agg.env_top_pct, frame_agg.subject_h_pct, frame_agg.empty_fg_pct),
        fix:if crop_edge>3.0{"pull camera back / auto-fit margin (subject head cropped)".into()}
            else if crop_s<85.0{"move camera closer / lower: heroes bigger, less empty foreground".into()}
            else{"-".into()}});
    let bg_s = ((colors/220.0)*70.0 + if fg_cov>18.0&&fg_cov<75.0{30.0}else{10.0}).clamp(0.0,100.0);
    checks.push(Check{name:"background richness".into(),score:bg_s,detail:format!("{colors:.0} color buckets, {fg_cov:.0}% foreground coverage"),fix:if bg_s<70.0{"add environment props/gradient/particles".into()}else{"-".into()}});
    let luma_s = if (0.22..=0.62).contains(&luma)&&clip<2.0 {95.0} else if clip>=5.0 {40.0} else {65.0};
    checks.push(Check{name:"luminance/clipping".into(),score:luma_s,detail:format!("luma {luma:.2}, clipped {clip:.2}%, near-black {dark:.1}%"),fix:if luma_s<90.0{"exposure 0.88, bloom threshold 0.78".into()}else{"-".into()}});
    // Burned captions over the scene (no dark bar) used to score
    // 20 even with readable text: bright text-like pixels in the
    // bottom strip without a bar now score 75, bar+text stays 100.
    let cap_s = if caption_bar>50.0&&caption_text>0.3 {100.0}
        else if caption_bar>50.0 {45.0}
        else if caption_text>0.3 && caption_text<9.0 {75.0}
        else {20.0};
    checks.push(Check{name:"caption".into(),score:cap_s,detail:format!("bar in {caption_bar:.0}% frames, text pixels {caption_text:.2}%{}",if cap_s==75.0{" (burned captions, no bar)"}else{""}),fix:if cap_s<75.0{"draw caption TEXT in bar (font engine)".into()}else if cap_s<100.0{"add dark caption bar behind burned text for readability".into()}else{"-".into()}});
    match audio {
        Some(a) => {
            let sc = audio_score(a);
            checks.push(Check{name:"sound".into(),score:sc,
                detail:format!("{:.1}s {}Hz {}ch, peak {:.2}, RMS {:.1} dBFS, silence {:.0}%, clipping {:.2}%",
                    a.duration_seconds, a.sample_rate, a.channels, a.peak,
                    a.rms_dbfs, a.silence_pct, a.clipping_pct),
                fix:if sc>=90.0{"-".into()}
                    else if a.peak<0.01{"soundtrack is silent - check mixer/voice gain".into()}
                    else if a.clipping_pct>0.1{"reduce mix gain (clipping)".into()}
                    else if a.silence_pct>35.0{"long silent gaps - music bed under whole movie".into()}
                    else{"raise soundtrack level (peak/RMS low)".into()}});
        }
        None => checks.push(Check{name:"sound".into(),score:if has_sound{100.0}else{0.0},detail:if has_sound{"audio present (unmeasured)".into()}else{"no audio".into()},fix:if has_sound{"-".into()}else{"add music/voice track + MP4 mux".into()}}),
    }
    if let Some(v) = voice {
        if !v.lines.is_empty() {
            let mut sorted = v.lines.clone();
            sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let overlaps = sorted.windows(2)
                .filter(|w| w[1].0 < w[0].0 + w[0].1 - 0.05).count();
            let past_end = sorted.iter()
                .filter(|(at, secs)| *at >= v.movie_seconds
                    || at + secs > v.movie_seconds + 0.25).count();
            let coverage: f32 = sorted.iter().map(|(_, s)| *s).sum::<f32>()
                / v.movie_seconds.max(0.01) * 100.0;
            let sc = (100.0 - overlaps as f64 * 22.0
                - past_end as f64 * 30.0).clamp(0.0, 100.0);
            checks.push(Check{name:"voice timing".into(),score:sc,
                detail:format!("{} line(s), {coverage:.0}% of movie, {overlaps} overlap(s), {past_end} past end ({:.1}s movie)",
                    sorted.len(), v.movie_seconds),
                fix:if sc>=90.0{"-".into()}
                    else{"space speak() lines apart and inside the movie".into()}});
        }
    }
    // Motion smoothness: duplicate consecutive sampled frames + diff variance
    if frames.len()>1 {
        let mut diffs=Vec::new(); let mut dup=0;
        for pair in frames.windows(2) {
            if pair[0].width==pair[1].width {
                let d: f64 = pair[0].pixels.iter().zip(&pair[1].pixels).map(|(a,b)|(*a as f64-*b as f64).abs()).sum::<f64>()/pair[0].pixels.len() as f64;
                if d<0.05{dup+=1;} diffs.push(d);
            }
        }
        let mean=diffs.iter().sum::<f64>()/diffs.len().max(1) as f64;
        let var=diffs.iter().map(|d|(d-mean).powi(2)).sum::<f64>()/diffs.len().max(1) as f64;
        let smooth=(100.0-(dup as f64/diffs.len().max(1) as f64)*100.0-var.sqrt()*2.0).clamp(0.0,100.0);
        checks.push(Check{name:"motion smoothness".into(),score:smooth,detail:format!("mean frame diff {mean:.2}, duplicates {dup}/{}",diffs.len()),fix:if smooth<80.0{"30fps + easing, no held frames".into()}else{"-".into()}});
    }
    if let Some(base)=baseline {
        let m=frames.len().min(base.len());
        if m>0 && frames[0].width==base[0].width {
            let p: f64=(0..m).map(|i|psnr(&frames[i],&base[i]).min(60.0)).sum::<f64>()/m as f64;
            let s: f64=(0..m).map(|i|ssim_approx(&frames[i],&base[i])).sum::<f64>()/m as f64;
            checks.push(Check{name:"PSNR/SSIM vs baseline".into(),score:(s*100.0).clamp(0.0,100.0),detail:format!("PSNR {p:.1} dB, SSIM {s:.3}"),fix:if s<0.9{"visual regression - inspect diff".into()}else{"-".into()}});
        }
    }
    if let Some(rf) = reference {
        let rs = image_stats(rf);
        let mut ours = ImageStats::default();
        for f in frames { let st = image_stats(f);
            ours.color_buckets += st.color_buckets; ours.saturation += st.saturation;
            ours.edge_density += st.edge_density; ours.bg_complexity += st.bg_complexity;
            ours.gloss_highlight_pct += st.gloss_highlight_pct;
            ours.local_contrast += st.local_contrast; }
        ours.color_buckets /= n; ours.saturation /= n; ours.edge_density /= n; ours.bg_complexity /= n;
        ours.gloss_highlight_pct /= n; ours.local_contrast /= n;
        let sat_s = (100.0 * (1.0 - (1.0 - ours.saturation / rs.saturation.max(0.001)).abs())).clamp(0.0, 100.0);
        let parts = [
            ("ref: color richness", ratio_score(ours.color_buckets, rs.color_buckets),
             format!("{:.0} vs reference {:.0} color buckets", ours.color_buckets, rs.color_buckets),
             "more distinct materials/colors (castle, stands, crowd, props)"),
            ("ref: saturation", sat_s,
             format!("{:.2} vs reference {:.2} mean saturation", ours.saturation, rs.saturation),
             "richer hero/environment colors, saturation grade"),
            ("ref: detail/edge density", ratio_score(ours.edge_density, rs.edge_density),
             format!("{:.1}% vs reference {:.1}% edge pixels", ours.edge_density, rs.edge_density),
             "texture, crowd, architecture detail, foreground props"),
            ("ref: background complexity", ratio_score(ours.bg_complexity, rs.bg_complexity),
             format!("{:.0} vs reference {:.0} bg buckets+edges", ours.bg_complexity, rs.bg_complexity),
             "castle/arena environment instead of plain backdrop"),
            ("ref: gloss highlight", ratio_score(ours.gloss_highlight_pct, rs.gloss_highlight_pct),
             format!("{:.2}% vs reference {:.2}% centre specular-highlight pixels", ours.gloss_highlight_pct, rs.gloss_highlight_pct),
             "clearcoat/specular on hero skin (rich gloss), not flat pastel"),
            ("ref: local contrast", ratio_score(ours.local_contrast, rs.local_contrast),
             format!("{:.1} vs reference {:.1} mean gradient (muscle/form shading)", ours.local_contrast, rs.local_contrast),
             "modelled form shading, AO/contact darkening, texture detail"),
        ];
        let gap = parts.iter().map(|(_, sc, _, _)| *sc).sum::<f64>() / parts.len() as f64;
        for (name, score, detail, fix) in parts {
            checks.push(Check{name:name.into(), score, detail, fix:if score<85.0{fix.into()}else{"-".into()}});
        }
        checks.push(Check{name:"reference gap".into(), score:gap,
            detail:format!("mean of 6 reference metrics; 100 = matches Sai original on these measures only"),
            fix:if gap<85.0{"close gap: environment + detail + color (see ref checks)".into()}else{"-".into()}});
    }
    let (art_s, art_detail) = artistic_composition(frames);
    checks.push(Check{name:"artistic composition".into(),score:art_s,
        detail:art_detail,
        fix:if art_s<70.0{"place heroes on thirds, balance frame, limit hue families, subject 15-60% of frame, luminance + warm/cool separation from background".into()}else{"-".into()}});
    let weights=[("artistic composition",1.5),("resolution",1.0),("fps",1.0),("framing/crop",2.0),("background richness",1.5),("luminance/clipping",1.0),("caption",1.0),("sound",1.5),("motion smoothness",1.5),("voice timing",1.5),("PSNR/SSIM vs baseline",1.0),("reference gap",3.0)];
    let (mut tot,mut wsum)=(0.0,0.0);
    for c in &checks { let w=weights.iter().find(|(n,_)|*n==c.name).map(|(_,w)|*w).unwrap_or(1.0); tot+=c.score*w; wsum+=w; }
    let score=tot/wsum.max(1.0);
    let grade=if score>=90.0{"WORLD-CLASS (metrics)"}else if score>=75.0{"GOOD"}else if score>=55.0{"NEEDS FIXES"}else{"BAD"}.to_string();
    Review{score,grade,checks}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reviewer_flags_empty_silent_lowres() {
        let f=Frame::new(360,640);
        let r=review_frames(&[f.clone(),f],12.0,false,None);
        assert!(r.score<55.0,"{}",r.score);
        assert!(r.checks.iter().any(|c|c.name=="sound"&&c.score==0.0));
    }
    #[test] fn reference_gap_flags_plain_frame() {
        let plain = Frame::new(720,1280);
        let mut rich = Frame::new(720,1280);
        for y in 0..1280 { for x in 0..720 { let i=((y*720+x)*3) as usize;
            rich.pixels[i]=((x*7+y*13)%256) as u8; rich.pixels[i+1]=((x*3+y*11)%256) as u8; rich.pixels[i+2]=((x+y*5)%256) as u8; } }
        let r = review_frames_ref(&[plain],30.0,true,None,Some(&rich));
        let gap = r.checks.iter().find(|c|c.name=="reference gap").unwrap();
        assert!(gap.score < 60.0, "{}", gap.score);
        let r2 = review_frames_ref(&[rich.clone()],30.0,true,None,Some(&rich));
        let gap2 = r2.checks.iter().find(|c|c.name=="reference gap").unwrap();
        assert!(gap2.score > 95.0, "{}", gap2.score);
    }
    fn paint(f: &mut Frame, x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 3]) {
        for y in y0..y1 { for x in x0..x1 { let i = ((y * f.width + x) * 3) as usize;
            f.pixels[i] = c[0]; f.pixels[i + 1] = c[1]; f.pixels[i + 2] = c[2]; } }
    }
    #[test] fn reference_gloss_and_contrast_flag_flat_pastel_hero() {
        // Glossy modelled hero: red body with shading gradient
        // + bright specular blob centre-frame.
        let mut glossy = Frame::new(720, 1280);
        paint(&mut glossy, 0, 0, 720, 1280, [70, 150, 240]);
        for y in 380..1010u32 { for x in 250..470u32 {
            let shade = 120 + ((x - 250) * 120 / 220) as u8;
            let i = ((y * 720 + x) * 3) as usize;
            glossy.pixels[i] = shade; glossy.pixels[i + 1] = 30;
            glossy.pixels[i + 2] = 40;
        } }
        paint(&mut glossy, 300, 480, 380, 620, [245, 240, 235]);
        // Flat pastel hero: same silhouette, one flat color.
        let mut flat = Frame::new(720, 1280);
        paint(&mut flat, 0, 0, 720, 1280, [70, 150, 240]);
        paint(&mut flat, 250, 380, 470, 1010, [230, 120, 130]);
        let (g, f) = (image_stats(&glossy), image_stats(&flat));
        assert!(g.gloss_highlight_pct > 1.0, "{g:?}");
        assert_eq!(f.gloss_highlight_pct, 0.0, "{f:?}");
        assert!(g.local_contrast > f.local_contrast * 1.5,
            "{g:?} vs {f:?}");
        let r = review_frames_ref(&[flat], 30.0, true, None, Some(&glossy));
        for name in ["ref: gloss highlight", "ref: local contrast"] {
            let c = r.checks.iter().find(|c| c.name == name)
                .unwrap_or_else(|| panic!("missing {name}"));
            assert!(c.score < 70.0, "{name} {} {}", c.score, c.detail);
        }
        let r2 = review_frames_ref(&[glossy.clone()], 30.0, true, None, Some(&glossy));
        let c = r2.checks.iter().find(|c| c.name == "ref: gloss highlight").unwrap();
        assert!(c.score > 95.0, "{}", c.detail);
    }
    #[test] fn framing_exempts_castle_roof_but_flags_cropped_hero() {
        // Sky + pink castle roof cropped by the top edge, hero
        // fully in frame below: old check scored this ~5.
        let mut f = Frame::new(720, 1280);
        paint(&mut f, 0, 0, 720, 1280, [70, 150, 240]);       // sky
        paint(&mut f, 260, 0, 460, 170, [240, 90, 120]);      // roof at top
        paint(&mut f, 250, 380, 470, 1010, [230, 30, 40]);    // hero
        let fr = framing(&f);
        assert!(fr.crop_pct < 1.0, "castle roof false-flagged: {fr:?}");
        assert!(fr.env_top_pct > 10.0, "{fr:?}");
        assert!(fr.score > 85.0, "{fr:?}");
        // Same hero pushed up so its head is cut by the top edge.
        let mut g = Frame::new(720, 1280);
        paint(&mut g, 0, 0, 720, 1280, [70, 150, 240]);
        paint(&mut g, 250, 0, 470, 760, [230, 30, 40]);
        let fg = framing(&g);
        assert!(fg.crop_pct > 20.0, "cropped hero missed: {fg:?}");
        assert!(fg.score < fr.score - 25.0, "{fg:?} vs {fr:?}");
    }
    #[test] fn framing_penalises_tiny_hero_empty_foreground() {
        let mut big = Frame::new(720, 1280);
        paint(&mut big, 0, 0, 720, 1280, [70, 150, 240]);
        paint(&mut big, 250, 380, 470, 1010, [230, 30, 40]);
        let mut small = Frame::new(720, 1280);
        paint(&mut small, 0, 0, 720, 1280, [70, 150, 240]);
        paint(&mut small, 320, 560, 400, 790, [230, 30, 40]); // finale-wide
        let (b, s) = (framing(&big), framing(&small));
        assert!(s.subject_h_pct < b.subject_h_pct / 2.0, "{s:?} vs {b:?}");
        assert!(s.empty_fg_pct > b.empty_fg_pct + 10.0, "{s:?} vs {b:?}");
        assert!(s.score < b.score - 20.0, "{s:?} vs {b:?}");
    }
    #[test] fn reviewer_scores_rich_frame_higher() {
        let mut f=Frame::new(720,1280);
        for y in 0..1280 { for x in 0..720 { let i=((y*720+x)*3) as usize; f.pixels[i]=(x%256) as u8; f.pixels[i+1]=(y%256) as u8; f.pixels[i+2]=((x+y)%256) as u8; } }
        let r=review_frames(&[f],30.0,true,None);
        assert!(r.score>55.0,"{}",r.score);
    }
    #[test] fn reviewer_measures_audio_not_just_presence() {
        use crate::audio::{synthesize_soundtrack, synthesize_soundtrack_with_voices,
                           wav_bytes, VoiceClip, SAMPLE_RATE, CHANNELS};
        let good = analyze_wav(&wav_bytes(
            &synthesize_soundtrack(3.0, &[]), SAMPLE_RATE, CHANNELS)).unwrap();
        assert!(audio_score(&good) >= 85.0, "{good:?}");
        assert!((good.duration_seconds - 3.0).abs() < 0.05);
        // Silent WAV: presence-only scoring gave this 100.
        let silent = analyze_wav(&wav_bytes(
            &vec![0i16; 44100 * 2], SAMPLE_RATE, CHANNELS)).unwrap();
        assert!(audio_score(&silent) <= 10.0, "{silent:?}");
        // Clipped square wave is penalised.
        let clipped = analyze_pcm(&vec![32767i16; 44100], 44100, 1);
        assert!(clipped.clipping_pct > 90.0 && audio_score(&clipped) < 70.0);
        assert!(analyze_wav(b"not a wav").is_none());
        // Voice-mixed soundtrack still measures healthy.
        let voice = VoiceClip::new(0.5, vec![9000; 22050], 44100);
        let mixed = analyze_wav(&wav_bytes(
            &synthesize_soundtrack_with_voices(3.0, &[], &[voice]),
            SAMPLE_RATE, CHANNELS)).unwrap();
        assert!(audio_score(&mixed) >= 80.0, "{mixed:?}");
    }
    #[test] fn voice_timing_flags_overlap_and_past_end() {
        let lines = parse_voice_manifest(
            "1.00s BananaNinja  voice/01_banana_ninja.wav (1.20s, ninja) \"hi\"\n\
             2.50s StrawberryHero  voice/02.wav (0.90s, bright) \"yo\"\n\
             command \"render\" -> render\n");
        assert_eq!(lines, vec![(1.0, 1.2), (2.5, 0.9)]);
        let f = Frame::new(720, 1280);
        let ok = VoiceTiming { lines: lines.clone(), movie_seconds: 6.0 };
        let r = review_frames_full(&[f.clone()], 30.0, None, true, None, None, Some(&ok));
        let c = r.checks.iter().find(|c| c.name == "voice timing").unwrap();
        assert_eq!(c.score, 100.0, "{}", c.detail);
        let bad = VoiceTiming { lines: vec![(1.0, 2.0), (2.0, 1.0), (9.0, 1.0)],
                                movie_seconds: 6.0 };
        let r = review_frames_full(&[f], 30.0, None, true, None, None, Some(&bad));
        let c = r.checks.iter().find(|c| c.name == "voice timing").unwrap();
        assert!(c.score <= 50.0, "{} {}", c.score, c.detail);
    }
    #[test] fn burned_captions_without_bar_not_scored_as_missing() {
        let mut f = Frame::new(720, 1280);
        paint(&mut f, 0, 0, 720, 1280, [70, 150, 240]);
        paint(&mut f, 250, 380, 470, 1010, [230, 30, 40]);
        // White burned text strokes in bottom strip, no dark bar.
        for i in 0..18 { paint(&mut f, 80 + i * 30, 1218, 88 + i * 30, 1236, [255, 255, 255]); }
        let r = review_frames(&[f], 30.0, true, None);
        let c = r.checks.iter().find(|c| c.name == "caption").unwrap();
        assert_eq!(c.score, 75.0, "{}", c.detail);
    }

    #[test] fn artistic_composition_rewards_balanced_colour() {
        // Plain frame: low harmony/focal.
        let plain = Frame::new(360, 640);
        let (plain_s, _) = artistic_composition(&[plain]);
        // Colourful balanced frame: saturated blocks both sides.
        let mut f = Frame::new(360, 640);
        for y in 0..640u32 { for x in 0..360u32 {
            let p = if (100..260).contains(&y) && (40..160).contains(&x) {
                [230, 40, 40]
            } else if (300..460).contains(&y) && (200..320).contains(&x) {
                [40, 200, 80]
            } else if (180..340).contains(&y) && (140..240).contains(&x) {
                [240, 200, 40]
            } else { [180, 200, 220] };
            let i=((y*360+x)*3) as usize; f.pixels[i]=p[0]; f.pixels[i+1]=p[1]; f.pixels[i+2]=p[2];
        } }
        let (colour_s, detail) = artistic_composition(&[f]);
        assert!(colour_s > plain_s + 10.0, "{colour_s} vs {plain_s}: {detail}");
        let r = review_frames(&[Frame::new(720,1280)], 30.0, true, None);
        assert!(r.checks.iter().any(|c| c.name == "artistic composition"));
    }
}

#[cfg(test)]
mod artistic_v2_tests {
    use super::*;
    fn frame_with_subject(bg: [u8;3], subj: [u8;3],
                          x0: u32, x1: u32, y0: u32, y1: u32) -> Frame {
        let mut f = Frame::new(360, 640);
        for y in 0..640u32 { for x in 0..360u32 {
            let p = if (x0..x1).contains(&x) && (y0..y1).contains(&y)
                { subj } else { bg };
            let i = ((y * 360 + x) * 3) as usize;
            f.pixels[i] = p[0]; f.pixels[i+1] = p[1]; f.pixels[i+2] = p[2];
        } }
        f
    }
    #[test]
    fn hero_scale_and_warm_cool_beat_tiny_flat_subject() {
        // Tiny pale subject on pale bg: scale+value+temp all weak.
        let tiny = frame_with_subject([200,205,215],[215,200,190],
                                      170,190,300,330);
        let (tiny_s, tiny_d) = artistic_composition(&[tiny]);
        // Hero-sized warm subject on cool bg.
        let hero = frame_with_subject([60,90,170],[235,90,30],
                                      90,270,180,500);
        let (hero_s, hero_d) = artistic_composition(&[hero]);
        assert!(hero_s > tiny_s + 8.0,
            "hero {hero_s:.0} ({hero_d}) vs tiny {tiny_s:.0} ({tiny_d})");
        assert!(hero_d.contains("subject scale"));
        // No subject at all cannot score well.
        let (empty_s, _) = artistic_composition(&[Frame::new(360,640)]);
        assert!(empty_s < 40.0, "empty {empty_s:.0}");
    }
}
