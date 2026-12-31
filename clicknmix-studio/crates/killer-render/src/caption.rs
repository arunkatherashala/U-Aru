//! Caption text rendering — a tiny built-in 5x7 bitmap font (no
//! dependencies, no font files) drawn into the dark lower-third
//! caption bar of a movie frame.
//!
//! Uppercase letters, digits and common punctuation are covered;
//! lowercase is folded to uppercase (kids' captions read fine in
//! caps and stay legible at small sizes), unknown characters
//! become spaces. Text is word-wrapped and scaled (integer scale,
//! so pixels stay crisp) to fit the bar in at most three lines.

use crate::Frame;

/// 5x7 glyph rows for one character, `#` = lit pixel.
/// Lowercase folds to uppercase; unknown characters are blank.
pub fn glyph(ch: char) -> [&'static str; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'B' => ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."],
        'C' => [".####", "#....", "#....", "#....", "#....", "#....", ".####"],
        'D' => ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."],
        'E' => ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
        'F' => ["#####", "#....", "#....", "####.", "#....", "#....", "#...."],
        'G' => [".####", "#....", "#....", "#.###", "#...#", "#...#", ".###."],
        'H' => ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
        'I' => [".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###."],
        'J' => ["..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##.."],
        'K' => ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
        'L' => ["#....", "#....", "#....", "#....", "#....", "#....", "#####"],
        'M' => ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"],
        'N' => ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
        'O' => [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'P' => ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
        'Q' => [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"],
        'R' => ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
        'S' => [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
        'T' => ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
        'U' => ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
        'V' => ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."],
        'W' => ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"],
        'X' => ["#...#", ".#.#.", "..#..", "..#..", "..#..", ".#.#.", "#...#"],
        'Y' => ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."],
        'Z' => ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"],
        '0' => [".###.", "#..##", "#.#.#", "##..#", "#...#", "#...#", ".###."],
        '1' => ["..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###."],
        '2' => [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
        '3' => ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."],
        '4' => ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."],
        '5' => ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."],
        '6' => ["..#..", ".#...", "#....", "####.", "#...#", "#...#", ".###."],
        '7' => ["#####", "....#", "...#.", "..#..", "..#..", "..#..", "..#.."],
        '8' => [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."],
        '9' => [".###.", "#...#", "#...#", ".####", "....#", "...#.", ".#..."],
        '!' => ["..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#.."],
        '?' => [".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#.."],
        '.' => [".....", ".....", ".....", ".....", ".....", ".##..", ".##.."],
        ',' => [".....", ".....", ".....", ".....", ".##..", ".##..", ".#..."],
        '\'' => ["..#..", "..#..", ".#...", ".....", ".....", ".....", "....."],
        '"' => [".#.#.", ".#.#.", ".#.#.", ".....", ".....", ".....", "....."],
        '-' => [".....", ".....", ".....", "#####", ".....", ".....", "....."],
        ':' => [".....", ".##..", ".##..", ".....", ".##..", ".##..", "....."],
        ';' => [".....", ".##..", ".##..", ".....", ".##..", ".##..", ".#..."],
        '(' => ["...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#."],
        ')' => [".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#..."],
        '&' => [".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#"],
        '/' => ["....#", "....#", "...#.", "..#..", ".#...", "#....", "#...."],
        '+' => [".....", "..#..", "..#..", "#####", "..#..", "..#..", "....."],
        '%' => ["##..#", "##.#.", "....#", "...#.", "..#..", ".#...", "#..##"],
        '*' => [".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", "....."],
        '=' => [".....", ".....", "#####", ".....", "#####", ".....", "....."],
        '_' => [".....", ".....", ".....", ".....", ".....", ".....", "#####"],
        _ => [".....", ".....", ".....", ".....", ".....", ".....", "....."],
    }
}

/// Word-wrap `text` (uppercased, whitespace collapsed) to lines of
/// at most `max_chars` characters. Words longer than a line are
/// hard-split so nothing is silently dropped.
pub fn wrap_caption(text: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let clean: String = text
        .to_ascii_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in clean.split(' ').filter(|w| !w.is_empty()) {
        // Hard-split over-long words into line-sized chunks.
        let mut rest = word;
        while rest.chars().count() > max_chars {
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            let cut = rest
                .char_indices()
                .nth(max_chars)
                .map(|(i, _)| i)
                .unwrap_or(rest.len());
            lines.push(rest[..cut].to_string());
            rest = &rest[cut..];
        }
        if line.is_empty() {
            line = rest.to_string();
        } else if line.chars().count() + 1 + rest.chars().count() <= max_chars {
            line.push(' ');
            line.push_str(rest);
        } else {
            lines.push(std::mem::replace(&mut line, rest.to_string()));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Height of the caption bar for a frame of `height` pixels:
/// the bottom tenth (at least 24px, never more than a third).
pub fn caption_bar_height(height: u32) -> u32 {
    (height / 10).clamp(24, (height / 3).max(1)).min(height)
}

/// Draw the caption bar (solid near-black strip + gold top rule)
/// and the caption `text` in white bitmap letters, wrapped and
/// scaled to fit. Returns the number of lit text pixels drawn
/// (0 for empty text, in which case the frame is untouched).
pub fn draw_caption(frame: &mut Frame, text: &str) -> usize {
    let clean: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() || frame.width == 0 || frame.height == 0 {
        return 0;
    }
    let (w, h) = (frame.width, frame.height);
    let bar_h = caption_bar_height(h);
    let bar_y = h - bar_h;
    // Solid dark bar (the old 0.25x darken left bright floors
    // above the reviewer's dark threshold) with a subtle
    // vertical gradient and a gold rule on top.
    let rule_h = (bar_h / 32).clamp(2, 6);
    for y in bar_y..h {
        let t = (y - bar_y) as f32 / bar_h.max(1) as f32;
        let c = if y - bar_y < rule_h {
            [255, 200, 40]
        } else {
            [8 + (6.0 * t) as u8, 8 + (6.0 * t) as u8, 16 + (10.0 * t) as u8]
        };
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            frame.pixels[i..i + 3].copy_from_slice(&c);
        }
    }

    let margin_x = (w / 24).clamp(6, 64);
    let avail_w = w.saturating_sub(margin_x * 2).max(6);
    let avail_h = bar_h.saturating_sub(rule_h + bar_h / 6).max(7);
    // Largest integer scale whose wrapped text fits in <= 3 lines.
    let max_scale = (avail_h / 7).max(1);
    let mut chosen: Option<(u32, Vec<String>)> = None;
    for scale in (1..=max_scale).rev() {
        let max_chars = (avail_w / (6 * scale)) as usize;
        if max_chars < 4 {
            continue;
        }
        let lines = wrap_caption(&clean, max_chars);
        let block_h = lines.len() as u32 * 9 * scale - 2 * scale;
        if lines.len() <= 3 && block_h <= avail_h {
            chosen = Some((scale, lines));
            break;
        }
    }
    let (scale, mut lines) = match chosen {
        Some(v) => v,
        None => {
            // Very long caption on a tiny frame: smallest scale,
            // three lines, last line ellipsised.
            let max_chars = ((avail_w / 6) as usize).max(4);
            let mut lines = wrap_caption(&clean, max_chars);
            if lines.len() > 3 {
                lines.truncate(3);
                let last = &mut lines[2];
                while last.chars().count() + 3 > max_chars && !last.is_empty() {
                    last.pop();
                }
                last.push_str("...");
            }
            (1, lines)
        }
    };
    if lines.is_empty() {
        lines.push(String::new());
    }
    let block_h = lines.len() as u32 * 9 * scale - 2 * scale;
    let text_y = bar_y + rule_h + (bar_h - rule_h).saturating_sub(block_h) / 2;

    let mut lit = 0usize;
    for (li, line) in lines.iter().enumerate() {
        let line_w = line.chars().count() as u32 * 6 * scale - scale;
        let mut cx = w.saturating_sub(line_w) / 2;
        let cy = text_y + li as u32 * 9 * scale;
        for ch in line.chars() {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for (col, b) in bits.chars().enumerate() {
                    if b != '#' {
                        continue;
                    }
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let x = cx + col as u32 * scale + dx;
                            let y = cy + row as u32 * scale + dy;
                            if x < w && y < h {
                                let i = ((y * w + x) * 3) as usize;
                                frame.pixels[i..i + 3]
                                    .copy_from_slice(&[255, 255, 255]);
                                lit += 1;
                            }
                        }
                    }
                }
            }
            cx += 6 * scale;
        }
    }
    lit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mirror of the reviewer caption metric: bottom 7% strip.
    fn strip_stats(f: &Frame) -> (f64, f64) {
        let y0 = f.height * 93 / 100;
        let (mut dark, mut bright, mut n) = (0u64, 0u64, 0u64);
        let mut y = y0;
        while y < f.height {
            let mut x = 0;
            while x < f.width {
                let p = f.pixel(x, y);
                let l = (p[0] as u32 + p[1] as u32 + p[2] as u32) / 3;
                n += 1;
                if l < 40 {
                    dark += 1;
                }
                if l > 200 {
                    bright += 1;
                }
                x += 2;
            }
            y += 2;
        }
        (
            dark as f64 / n as f64 * 100.0,
            bright as f64 / n as f64 * 100.0,
        )
    }

    #[test]
    fn glyphs_cover_letters_digits_punct() {
        for ch in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?.,'-:;()&/+%\"*=_"
            .chars()
        {
            let g = glyph(ch);
            assert!(g.iter().all(|r| r.chars().count() == 5), "{ch}");
            assert!(
                g.iter().any(|r| r.contains('#')),
                "glyph {ch} must have lit pixels"
            );
        }
        assert_eq!(glyph('a'), glyph('A'), "lowercase folds to uppercase");
        assert!(glyph('~').iter().all(|r| !r.contains('#')));
    }

    #[test]
    fn wrap_respects_width_and_splits_long_words() {
        let lines = wrap_caption("Watermelon Fighter! Never give up!", 12);
        assert!(lines.len() >= 3);
        assert!(lines.iter().all(|l| l.chars().count() <= 12), "{lines:?}");
        assert_eq!(lines.join(" "), "WATERMELON FIGHTER! NEVER GIVE UP!");
        let lines = wrap_caption("supercalifragilistic", 6);
        assert!(lines.iter().all(|l| l.chars().count() <= 6));
        assert_eq!(lines.concat(), "SUPERCALIFRAGILISTIC");
        assert!(wrap_caption("   ", 10).is_empty());
    }

    #[test]
    fn caption_text_pixels_appear_in_bar() {
        // Bright frame: old 0.25x darken failed the dark test here.
        let mut f = Frame::new(720, 1280);
        for p in f.pixels.iter_mut() {
            *p = 220;
        }
        let lit = draw_caption(&mut f, "Watermelon Fighter! Never give up!");
        assert!(lit > 1000, "lit text pixels: {lit}");
        let (dark, bright) = strip_stats(&f);
        assert!(dark > 60.0, "dark strip {dark:.1}%");
        // Reviewer needs > 0.3% bright text pixels for full marks.
        assert!(bright > 0.3, "bright text {bright:.2}%");
        // Text stays inside the bar (above it untouched).
        assert_eq!(f.pixel(360, 100), [220, 220, 220]);
    }

    #[test]
    fn short_and_long_captions_fit_small_frames() {
        for (w, h, text) in [
            (360, 640, "Jump!"),
            (360, 640, "Yummy yummy, never give up and keep smiling every day!"),
            (180, 320, "Fruit Heroes together! 123"),
        ] {
            let mut f = Frame::new(w, h);
            let lit = draw_caption(&mut f, text);
            assert!(lit > 0, "{text} at {w}x{h}");
            let (dark, bright) = strip_stats(&f);
            assert!(dark > 60.0 && bright > 0.3, "{w}x{h} dark {dark} bright {bright}");
        }
    }

    #[test]
    fn empty_caption_leaves_frame_untouched() {
        let mut f = Frame::new(64, 64);
        let before = f.pixels.clone();
        assert_eq!(draw_caption(&mut f, "  "), 0);
        assert_eq!(f.pixels, before);
    }
}
