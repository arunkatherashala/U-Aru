//! Captions, drawn by the CPU so that their pixels are the same everywhere.
//!
//! Fonts: "sans" is Ubuntu Light (Ubuntu Font Licence 1.0), "mono" is Hack
//! (MIT and Bitstream Vera licence), both followed by Noto Emoji (SIL Open Font
//! Licence 1.1); they come with the crate `epaint_default_fonts`. More fonts
//! are files in `killer/fonts`.

use crate::Image;
use skrifa::{DrawMemory, Font, GlyphId, PathSink, ScalerFont};
use std::sync::{Arc, OnceLock};
use studio_core::captions::Shown;
use studio_core::timeline::Align;

/// Pictures of captions that are kept.
const KEPT: usize = 64;
/// Steps per pixel row; across, coverage is exact.
const STEPS: usize = 16;

/// A drawn caption: colours with alpha (not multiplied), rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A caption in the picture.
#[derive(Clone, Debug)]
pub struct Placed {
    pub sprite: Arc<Sprite>,
    pub x: i32,
    pub y: i32,
    /// 0 to 256.
    pub opacity: u32,
}

/// Everything a sprite's pixels depend on.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    text: String,
    font: String,
    /// Bits of the numbers of the look.
    look: [u32; 13],
    align: Align,
    letters: usize,
    picture: (u32, u32),
}

/// Draws captions and keeps the ones drawn last.
#[derive(Default)]
pub struct Captions {
    kept: Vec<(Key, (i32, i32), Arc<Sprite>)>,
    drawn: usize,
}

impl Captions {
    /// How many sprites were drawn from outlines so far.
    pub fn drawn(&self) -> usize {
        self.drawn
    }

    /// Sprites and places for a picture of the given size, lowest first. The
    /// final frame and the viewport both show exactly these.
    pub fn place(&mut self, shown: &[Shown], picture: (u32, u32)) -> Vec<Placed> {
        shown.iter().filter_map(|s| self.place_one(s, picture)).collect()
    }

    /// Puts the captions on a finished frame.
    pub fn draw(&mut self, image: &mut Image, shown: &[Shown]) {
        for p in self.place(shown, (image.width, image.height)) {
            blend(image, &p);
        }
    }

    fn place_one(&mut self, s: &Shown, picture: (u32, u32)) -> Option<Placed> {
        let opacity = (s.opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
        let c = &s.caption;
        if opacity == 0 || picture.0 == 0 || picture.1 == 0 {
            return None;
        }
        let (w, h) = (picture.0 as f32, picture.1 as f32);
        let em = c.size * h * s.zoom;
        if !(em > 0.0 && em.is_finite()) {
            return None;
        }
        let mut layout = None;
        let mut lay = || {
            // In letter sizes, and without the zoom, so that lines never break differently.
            layout.get_or_insert_with(|| Layout::new(&c.text, &c.font, c.width * w / (c.size * h), c.align)).clone()
        };
        let letters = if s.letters >= 1.0 { usize::MAX } else { (lay().count as f32 * s.letters.max(0.0)) as usize };
        let [r, g, b] = c.color;
        let [or, og, ob] = c.outline_color;
        let [px, py] = c.position;
        let look = [em, c.weight, c.width, r, g, b, or, og, ob, c.outline, c.plate, px, py].map(f32::to_bits);
        let key = Key { text: c.text.clone(), font: c.font.clone(), look, align: c.align, letters, picture };
        let i = match self.kept.iter().position(|(k, ..)| *k == key) {
            Some(i) => i,
            None => {
                self.drawn += 1;
                let (at, sprite) = draw(&lay(), s, em, letters, picture);
                if self.kept.len() >= KEPT {
                    self.kept.remove(0);
                }
                self.kept.push((key, at, Arc::new(sprite)));
                self.kept.len() - 1
            }
        };
        let (_, at, sprite) = &self.kept[i];
        if sprite.rgba.is_empty() {
            return None;
        }
        let shift = |v: f32| (v * h).round() as i32;
        Some(Placed { sprite: sprite.clone(), x: at.0, y: at.1 + shift(s.shift), opacity })
    }
}

fn blend(image: &mut Image, p: &Placed) {
    let (w, h) = (image.width as i32, image.height as i32);
    for row in 0..p.sprite.height as i32 {
        let y = p.y + row;
        if !(0..h).contains(&y) {
            continue;
        }
        for column in 0..p.sprite.width as i32 {
            let x = p.x + column;
            if !(0..w).contains(&x) {
                continue;
            }
            let from = (row * p.sprite.width as i32 + column) as usize * 4;
            let s = &p.sprite.rgba[from..from + 4];
            // 0 to 65280 = 255 * 256.
            let a = u32::from(s[3]) * p.opacity;
            if a > 0 {
                let to = (y as usize * w as usize + x as usize) * 3;
                for (d, s) in image.rgb[to..to + 3].iter_mut().zip(s) {
                    *d = ((u32::from(*d) * (65280 - a) + u32::from(*s) * a + 32640) / 65280) as u8;
                }
            }
        }
    }
}

// ------------------------------------------------------------ fonts

struct Face {
    name: String,
    font: Font,
    /// Font units per letter size.
    units: f32,
}

fn faces() -> &'static [Face] {
    static FACES: OnceLock<Vec<Face>> = OnceLock::new();
    FACES.get_or_init(|| {
        let mut out = Vec::new();
        let mut add = |name: &str, data: Vec<u8>| match Font::new(data, 0) {
            Some(font) => {
                let units = f32::from(font.units_per_em()).max(1.0);
                out.push(Face { name: name.into(), font, units });
            }
            None => log::warn!("font {name}: not a font file"),
        };
        add("sans", epaint_default_fonts::UBUNTU_LIGHT.to_vec());
        add("mono", epaint_default_fonts::HACK_REGULAR.to_vec());
        for (name, path) in killer_vm::content::font_files() {
            match std::fs::read(&path) {
                Ok(data) => add(&name, data),
                Err(e) => log::warn!("{}: {e}", path.display()),
            }
        }
        add("emoji", epaint_default_fonts::NOTO_EMOJI_REGULAR.to_vec());
        out
    })
}

/// Names a caption can use as its font.
pub fn font_names() -> Vec<&'static str> {
    faces().iter().map(|f| f.name.as_str()).collect()
}

fn joins(c: char) -> bool {
    // Marks and joiners that belong to the letter before them.
    matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{0300}'..='\u{036f}' | '\u{1f3fb}'..='\u{1f3ff}')
}

/// The face for every character: the wanted one, else the first that has it.
fn face_of(c: char, wanted: usize, before: Option<usize>) -> usize {
    let has = |i: usize| faces()[i].font.charmap().map_unicode(c).is_some_and(|g| g != GlyphId::NOTDEF);
    match before {
        Some(b) if joins(c) || (c.is_whitespace() && has(b)) => b,
        _ if has(wanted) => wanted,
        _ => (0..faces().len()).find(|i| has(*i)).unwrap_or(wanted),
    }
}

// ------------------------------------------------------------ layout

#[derive(Clone, Copy, Debug)]
struct Glyph {
    face: usize,
    id: GlyphId,
    x: f32,
    y: f32,
    /// Number of the letter it belongs to, for letters that appear one by one.
    letter: usize,
}

/// Lines of glyphs in letter sizes, y down, first base line at 0.
#[derive(Clone, Debug, Default)]
struct Layout {
    glyphs: Vec<Glyph>,
    count: usize,
    width: f32,
    lines: usize,
}

const LINE: f32 = 1.22;
/// Above and below the base line.
const ASCENT: f32 = 0.95;
const DESCENT: f32 = 0.27;

/// One letter with everything joined to it.
struct Cluster {
    glyphs: Vec<Glyph>,
    advance: f32,
    is_space: bool,
}

impl Layout {
    fn new(text: &str, font: &str, limit: f32, align: Align) -> Layout {
        let wanted = faces().iter().position(|f| f.name == font).unwrap_or(0);
        let mut lines: Vec<Vec<Cluster>> = Vec::new();
        for paragraph in text.split('\n') {
            break_lines(shape(paragraph, wanted), limit, &mut lines);
        }
        let measure = |l: &[Cluster]| {
            // Spaces at the end do not count.
            let end = l.iter().rposition(|c| !c.is_space).map_or(0, |i| i + 1);
            l[..end].iter().map(|c| c.advance).sum::<f32>()
        };
        let mut out = Layout { lines: lines.len(), ..Layout::default() };
        out.width = lines.iter().map(|l| measure(l)).fold(0.0, f32::max);
        for (i, line) in lines.iter().enumerate() {
            let room = out.width - measure(line);
            let mut x = match align {
                Align::Left => 0.0,
                Align::Center => room * 0.5,
                Align::Right => room,
            };
            for c in line {
                for g in &c.glyphs {
                    out.glyphs.push(Glyph { x: g.x + x, y: g.y + i as f32 * LINE, letter: out.count, ..*g });
                }
                out.count += 1;
                x += c.advance;
            }
        }
        out
    }

    fn height(&self) -> f32 {
        ASCENT + DESCENT + (self.lines.max(1) - 1) as f32 * LINE
    }
}

fn shape(text: &str, wanted: usize) -> Vec<Cluster> {
    let clean: String = text
        .chars()
        .filter_map(|c| match c {
            '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    let mut runs: Vec<(usize, String)> = Vec::new();
    for c in clean.chars() {
        let face = face_of(c, wanted, runs.last().map(|r| r.0));
        match runs.last_mut() {
            Some((f, run)) if *f == face => run.push(c),
            _ => runs.push((face, c.to_string())),
        }
    }
    let mut out: Vec<Cluster> = Vec::new();
    for (index, run) in runs {
        let face = &faces()[index];
        let mut buffer = harfrust::Buffer::new();
        buffer.push_str(&run);
        buffer.guess_segment_properties();
        let shaper = harfrust::ShaperFont::new(&face.font);
        if harfrust::shape(&shaper, &mut buffer, harfrust::ShapeOptions::new()).is_err() {
            continue;
        }
        let mut last = None;
        for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
            if last != Some(info.cluster) {
                last = Some(info.cluster);
                let first = run.get(info.cluster as usize..).and_then(|s| s.chars().next());
                let is_space = first.is_some_and(|c| c.is_whitespace() && c != '\u{a0}');
                out.push(Cluster { glyphs: Vec::new(), advance: 0.0, is_space });
            }
            let Some(c) = out.last_mut() else { continue };
            c.glyphs.push(Glyph {
                face: index,
                id: GlyphId::new(info.glyph_id),
                x: c.advance + pos.x_offset as f32 / face.units,
                y: -(pos.y_offset as f32) / face.units,
                letter: 0,
            });
            c.advance += pos.x_advance as f32 / face.units;
        }
    }
    out
}

/// Breaks at spaces; a word that is wider than a line breaks anywhere.
fn break_lines(clusters: Vec<Cluster>, limit: f32, lines: &mut Vec<Vec<Cluster>>) {
    let mut line: Vec<Cluster> = Vec::new();
    let mut width = 0.0f32;
    for c in clusters {
        if !c.is_space && !line.is_empty() && width + c.advance > limit {
            let word = line.iter().rposition(|c| c.is_space).map_or(line.len(), |i| i + 1);
            let rest = line.split_off(word);
            lines.push(std::mem::replace(&mut line, rest));
            width = line.iter().map(|c| c.advance).sum();
        }
        width += c.advance;
        line.push(c);
    }
    lines.push(line);
}

// ------------------------------------------------------------ pixels

/// The part of the picture a caption may cover, with room for its movement.
struct Window {
    x: i32,
    y: i32,
    width: usize,
    height: usize,
}

fn draw(l: &Layout, s: &Shown, em: f32, letters: usize, picture: (u32, u32)) -> ((i32, i32), Sprite) {
    let c = &s.caption;
    let (w, h) = (picture.0 as f32, picture.1 as f32);
    let (width, height) = (l.width * em, l.height() * em);
    let x = c.position[0] * w
        - match c.align {
            Align::Left => 0.0,
            Align::Center => width * 0.5,
            Align::Right => width,
        };
    let y = c.position[1] * h - height * 0.5;
    // A block that fits is moved into the picture: two lines at the bottom stay readable.
    let edge = 0.02 * h;
    let inside = |at: f32, size: f32, room: f32| {
        if size + 2.0 * edge <= room {
            at.clamp(edge, room - edge - size)
        } else {
            at
        }
    };
    let (x, y) = (inside(x, width, w).round(), inside(y, height, h).round());
    let (bold, outline) = (c.weight * em * 0.035, c.outline * em);
    let pad = if c.plate > 0.0 { em * 0.3 } else { 0.0 }.max(bold + outline).ceil() + 1.0;
    let room = h + pad;
    let left = (x - pad).max(-pad) as i32;
    let top = (y - pad).max(-room) as i32;
    let right = (x + width + pad).min(w + pad) as i32;
    let bottom = (y + height + pad).min(h + room) as i32;
    let empty = Sprite { width: 0, height: 0, rgba: Vec::new() };
    if right <= left || bottom <= top || (l.glyphs.is_empty() && c.plate == 0.0) {
        return ((0, 0), empty);
    }
    let window = Window { x: left, y: top, width: (right - left) as usize, height: (bottom - top) as usize };

    let mut lines = Lines { rows: vec![Vec::new(); window.height * STEPS], ..Lines::default() };
    let origin = (x - left as f32, y - top as f32 + ASCENT * em);
    for (index, face) in faces().iter().enumerate() {
        if !l.glyphs.iter().any(|g| g.face == index) {
            continue;
        }
        let scaler = ScalerFont::unhinted(face.font.clone(), Some(em));
        for g in l.glyphs.iter().filter(|g| g.face == index && g.letter < letters) {
            if let Some(o) = scaler.outline(g.id) {
                lines.origin = (origin.0 + g.x * em, origin.1 + g.y * em);
                let _ = o.draw(DrawMemory::Scratch, &mut lines);
                lines.close();
            }
        }
    }
    let fill = grown(&lines.coverage(window.width), &window, bold);
    let around = if outline > 0.0 { grown(&fill, &window, outline) } else { Vec::new() };
    let mut rgba = Vec::with_capacity(fill.len() * 4);
    let to_byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    for (i, f) in fill.iter().enumerate() {
        // From below: plate, outline, letters.
        let under = around.get(i).copied().unwrap_or(0.0);
        let mut a = c.plate;
        let mut rgb = [0.02f32; 3];
        for (color, cover) in [(c.outline_color, under), (c.color, *f)] {
            let all = cover + a * (1.0 - cover);
            if all > 0.0 {
                rgb = std::array::from_fn(|k| (color[k] * cover + rgb[k] * a * (1.0 - cover)) / all);
            }
            a = all;
        }
        rgba.extend([to_byte(rgb[0]), to_byte(rgb[1]), to_byte(rgb[2]), to_byte(a)]);
    }
    ((left, top), Sprite { width: window.width as u32, height: window.height as u32, rgba })
}

/// Makes shapes thicker by `r` pixels: the most covered of the places around.
fn grown(cover: &[f32], window: &Window, r: f32) -> Vec<f32> {
    if r <= 0.01 {
        return cover.to_vec();
    }
    if r > 2.0 {
        let far = distances(cover, window);
        return cover.iter().zip(far).map(|(c, d)| c.max((r + 0.5 - d).clamp(0.0, 1.0))).collect();
    }
    // 16 directions as fixed numbers: no sine that could differ between machines.
    const HALF: f32 = 0.707_106_77;
    const LONG: f32 = 0.923_879_5;
    const SHORT: f32 = 0.382_683_43;
    let quarter = [(1.0, 0.0), (LONG, SHORT), (HALF, HALF), (SHORT, LONG)];
    let mut around = Vec::new();
    let mut ring = r;
    while ring > 0.01 {
        for (a, b) in quarter {
            around.extend([(a, b), (-b, a), (-a, -b), (b, -a)].map(|(x, y): (f32, f32)| (x * ring, y * ring)));
        }
        ring -= 1.5;
    }
    let (w, h) = (window.width, window.height);
    let mut out = cover.to_vec();
    // Only near something covered.
    let reach = r.ceil() as usize + 1;
    let busy: Vec<Option<(usize, usize)>> = cover
        .chunks_exact(w)
        .map(|row| Some((row.iter().position(|v| *v > 0.0)?, row.iter().rposition(|v| *v > 0.0)?)))
        .collect();
    for (dx, dy) in around {
        let (ix, iy) = (dx.floor(), dy.floor());
        let (fx, fy) = (dx - ix, dy - iy);
        let (ix, iy) = (ix as isize, iy as isize);
        let at = |x: isize, y: isize| {
            if (0..w as isize).contains(&x) && (0..h as isize).contains(&y) {
                cover[y as usize * w + x as usize]
            } else {
                0.0
            }
        };
        for y in 0..h {
            let rows = [y as isize + iy, y as isize + iy + 1];
            let spans = rows.iter().filter_map(|r| *busy.get(usize::try_from(*r).ok()?)?);
            let Some((from, to)) = spans.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { continue };
            for x in from.saturating_sub(reach)..(to + reach + 1).min(w) {
                let (sx, sy) = (x as isize + ix, y as isize + iy);
                let above = at(sx, sy) * (1.0 - fx) + at(sx + 1, sy) * fx;
                let below = at(sx, sy + 1) * (1.0 - fx) + at(sx + 1, sy + 1) * fx;
                let v = above * (1.0 - fy) + below * fy;
                let o = &mut out[y * w + x];
                *o = o.max(v);
            }
        }
    }
    out
}

/// Distance of every pixel to the shape, in pixels.
fn distances(cover: &[f32], window: &Window) -> Vec<f32> {
    let (w, h) = (window.width, window.height);
    // A pixel that is partly covered is that much nearer to the edge.
    let start = |c: &f32| if *c > 0.0 { (0.5 - c).max(0.0) * (0.5 - c).max(0.0) } else { 1e12 };
    let mut squares: Vec<f32> = cover.iter().map(start).collect();
    let mut line = Vec::new();
    for x in 0..w {
        line.clear();
        line.extend((0..h).map(|y| squares[y * w + x]));
        for (y, v) in nearest(&line).into_iter().enumerate() {
            squares[y * w + x] = v;
        }
    }
    for row in squares.chunks_exact_mut(w) {
        let near = nearest(row);
        row.copy_from_slice(&near);
    }
    squares.into_iter().map(f32::sqrt).collect()
}

/// For every place the least `square + distance * distance` over the line: the
/// lower edge of parabolas (Felzenszwalb and Huttenlocher).
fn nearest(line: &[f32]) -> Vec<f32> {
    let value = |i: usize| f64::from(line[i]) + (i * i) as f64;
    // Parabolas on the edge, and from where on each one is the lowest.
    let mut edge: Vec<(usize, f64)> = vec![(0, f64::NEG_INFINITY)];
    for i in 1..line.len() {
        loop {
            let (last, from) = edge[edge.len() - 1];
            let meet = (value(i) - value(last)) / (2.0 * (i - last) as f64);
            if meet > from {
                edge.push((i, meet));
                break;
            }
            edge.pop();
        }
    }
    let mut k = 0;
    (0..line.len())
        .map(|i| {
            while edge.get(k + 1).is_some_and(|e| e.1 < i as f64) {
                k += 1;
            }
            let d = i as f64 - edge[k].0 as f64;
            (f64::from(line[edge[k].0]) + d * d) as f32
        })
        .collect()
}

/// Outlines cut into straight lines, sorted into pixel-row steps.
#[derive(Default)]
struct Lines {
    /// Per step: where a line crosses it, and whether it goes down or up.
    rows: Vec<Vec<(f32, i32)>>,
    origin: (f32, f32),
    start: (f32, f32),
    at: (f32, f32),
}

impl Lines {
    fn line(&mut self, to: (f32, f32)) {
        let (a, b) = (self.at, to);
        self.at = to;
        let place = |p: (f32, f32)| (self.origin.0 + p.0, (self.origin.1 - p.1) * STEPS as f32);
        let ((x0, y0), (x1, y1)) = (place(a), place(b));
        if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) || y0 == y1 {
            return;
        }
        let (low, high, way) = if y0 < y1 { (y0, y1, 1) } else { (y1, y0, -1) };
        // Steps whose middle lies between the ends.
        let first = (low - 0.5).ceil().max(0.0) as usize;
        let last = (high - 0.5).ceil().clamp(0.0, self.rows.len() as f32) as usize;
        let slope = (x1 - x0) / (y1 - y0);
        for row in first..last {
            self.rows[row].push((x0 + (row as f32 + 0.5 - y0) * slope, way));
        }
    }

    fn curve(&mut self, end: (f32, f32), length: f32, at: impl Fn(f32) -> (f32, f32)) {
        let n = (length.sqrt() * 1.5).ceil().clamp(2.0, 64.0) as usize;
        for i in 1..n {
            self.line(at(i as f32 / n as f32));
        }
        self.line(end);
    }

    /// Covered part of every pixel, 0 to 1.
    fn coverage(mut self, width: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; self.rows.len() / STEPS * width];
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            let line = &mut out[i / STEPS * width..][..width];
            let mut inside = 0;
            for w in row.windows(2) {
                inside += w[0].1;
                if inside != 0 {
                    span(line, w[0].0, w[1].0);
                }
            }
        }
        out.iter_mut().for_each(|v| *v = v.min(1.0));
        out
    }
}

fn span(line: &mut [f32], from: f32, to: f32) {
    let part = 1.0 / STEPS as f32;
    let (from, to) = (from.max(0.0), to.min(line.len() as f32));
    if to <= from {
        return;
    }
    let (a, b) = (from as usize, to as usize);
    if a == b {
        line[a] += (to - from) * part;
        return;
    }
    line[a] += (a as f32 + 1.0 - from) * part;
    line[a + 1..b].iter_mut().for_each(|v| *v += part);
    if b < line.len() {
        line[b] += (to - b as f32) * part;
    }
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)).sqrt()
}

impl PathSink for Lines {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        (self.start, self.at) = ((x, y), (x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.line((x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, c, b) = (self.at, (cx, cy), (x, y));
        self.curve(b, distance(a, c) + distance(c, b), |t| {
            let u = 1.0 - t;
            let mix = |a: f32, c: f32, b: f32| a * u * u + 2.0 * c * u * t + b * t * t;
            (mix(a.0, c.0, b.0), mix(a.1, c.1, b.1))
        });
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (a, c, d, b) = (self.at, (cx0, cy0), (cx1, cy1), (x, y));
        self.curve(b, distance(a, c) + distance(c, d) + distance(d, b), |t| {
            let u = 1.0 - t;
            let mix = |a: f32, c: f32, d: f32, b: f32| {
                a * u * u * u + 3.0 * c * u * u * t + 3.0 * d * u * t * t + b * t * t * t
            };
            (mix(a.0, c.0, d.0, b.0), mix(a.1, c.1, d.1, b.1))
        });
    }
    fn close(&mut self) {
        if self.at != self.start {
            self.line(self.start);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256_hex;
    use studio_core::timeline::Caption;

    fn shown(c: Caption) -> Shown {
        Shown { caption: c, opacity: 1.0, shift: 0.0, zoom: 1.0, letters: 1.0 }
    }

    fn text(t: &str) -> Caption {
        Caption { text: t.into(), size: 0.1, position: [0.5, 0.5], ..Caption::default() }
    }

    const GREY: u8 = 90;

    fn blank(width: u32, height: u32) -> Image {
        Image { width, height, rgb: vec![GREY; (width * height * 3) as usize] }
    }

    fn picture(all: &[Shown], (w, h): (u32, u32)) -> Image {
        let mut i = blank(w, h);
        Captions::default().draw(&mut i, all);
        i
    }

    /// Smallest rectangle around everything that changed.
    fn changed(i: &Image) -> Option<[u32; 4]> {
        let mut out: Option<[u32; 4]> = None;
        for y in 0..i.height {
            for x in 0..i.width {
                if i.pixel(x, y) != [GREY; 3] {
                    let [a, b, c, d] = out.unwrap_or([x, y, x, y]);
                    out = Some([a.min(x), b.min(y), c.max(x), d.max(y)]);
                }
            }
        }
        out
    }

    #[test]
    fn d5_the_same_caption_gives_the_same_pixels() {
        let mut c = text("Fruit Wars: \u{201c}\u{e9}pisode\u{201d} 1\nline two");
        (c.outline, c.weight, c.plate, c.color) = (0.08, 0.6, 0.4, [1.0, 0.8, 0.2]);
        let all = [shown(c), Shown { opacity: 0.4, zoom: 1.3, shift: 0.1, letters: 0.5, ..shown(text("typed")) }];
        let first = picture(&all, (640, 360));
        let mut captions = Captions::default();
        for round in 0..3 {
            let mut again = blank(640, 360);
            captions.draw(&mut again, &all);
            assert!(again == first, "round {round}");
        }
        assert_eq!(captions.drawn(), 2, "D9: kept, not drawn again");
        // Recorded by another run of this program.
        assert_eq!(sha256_hex(&first.rgb), "39d64f1bb24af43c899ee92ac28aa84c8c85b03026d46cc8e1cab7f8103ab65c");
    }

    #[test]
    fn letters_look_like_letters() {
        // An I is a bar: as high as a capital, dark at the sides, full inside.
        let c = Caption { weight: 0.0, outline: 0.0, size: 0.5, ..text("I") };
        let i = picture(&[shown(c.clone())], (400, 400));
        let [x0, y0, x1, y1] = changed(&i).unwrap();
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        assert!((120..=160).contains(&h) && (8..=30).contains(&w), "{w} x {h}");
        assert_eq!(i.pixel((x0 + x1) / 2, (y0 + y1) / 2), [255; 3]);
        assert!(((x0 + x1) as i32 / 2 - 200).abs() < 4, "in the middle");
        // Heavier letters and an outline only add.
        let [a0, _, a1, _] = changed(&picture(&[shown(Caption { weight: 1.0, ..c.clone() })], (400, 400))).unwrap();
        assert!(a1 - a0 > x1 - x0 + 4);
        let [b0, _, b1, _] = changed(&picture(&[shown(Caption { outline: 0.05, ..c })], (400, 400))).unwrap();
        assert!((b1 - b0) as i32 - (x1 - x0) as i32 >= 18, "10 pixels on both sides");
        // An O has a hole.
        let i = picture(&[shown(Caption { weight: 0.0, outline: 0.0, size: 0.5, ..text("O") })], (400, 400));
        let [x0, y0, x1, y1] = changed(&i).unwrap();
        assert_eq!(i.pixel((x0 + x1) / 2, (y0 + y1) / 2), [GREY; 3]);
    }

    #[test]
    fn places_alignment_and_lines() {
        let at = |c: Caption| changed(&picture(&[shown(c)], (800, 400))).unwrap();
        let base = Caption { outline: 0.0, size: 0.08, ..text("Hello") };
        let left = at(Caption { align: Align::Left, position: [0.25, 0.5], ..base.clone() });
        let right = at(Caption { align: Align::Right, position: [0.25, 0.5], ..base.clone() });
        assert!((195..=208).contains(&left[0]) && (192..=205).contains(&right[2]), "{left:?} {right:?}");
        // Words go to the next line, and stay in the picture at its edge.
        let long =
            Caption { text: "one two three four five six seven".into(), width: 0.3, position: [0.5, 0.95], ..base };
        let b = at(long.clone());
        assert!(b[2] - b[0] <= 240 && b[3] - b[1] > 60 && b[3] < 400, "{b:?}");
        // One word that is too long is broken inside.
        let b = at(Caption { text: "Donaudampfschifffahrtsgesellschaft".into(), ..long });
        assert!(b[2] - b[0] <= 245, "{b:?}");
    }

    #[test]
    fn letters_appear_one_by_one_without_moving() {
        let c = Caption { outline: 0.0, ..text("abcdefgh") };
        let part = |letters: f32| changed(&picture(&[Shown { letters, ..shown(c.clone()) }], (800, 200)));
        assert_eq!(part(0.0), None);
        let (half, all) = (part(0.5).unwrap(), part(1.0).unwrap());
        assert!(half[0] == all[0] && half[2] < all[2] - 40, "{half:?} {all:?}");
    }

    #[test]
    fn d6_any_text_at_any_size() {
        let long = "word ".repeat(300);
        let texts = [
            "",
            " ",
            "\n\n",
            "\u{e9}\u{df}\u{f1} \u{3b1}\u{3b2}\u{3b3} \u{416}\u{434}",
            "\u{1f600} \u{2764}\u{fe0f}",
            "\u{0c26}\u{0c42}\u{0c15}\u{0c41}",
            "e\u{301}\u{302}\u{303}",
            "\u{0}\u{7}\u{1b}[0m\r\t",
            "\u{202e}abc",
            "\u{5d0}\u{5d1} \u{645}\u{631}",
            "\u{10ffff}\u{e000}",
            "\u{200d}\u{200d}",
            &long,
        ];
        let sizes = [(1, 1), (1, 40), (64, 3), (320, 180)];
        for t in texts {
            for size in sizes {
                for (letter, zoom, shift) in [(0.005, 1.0, 0.0), (0.1, 0.7, 0.5), (1.0, 1.3, -2.0)] {
                    for x in [-2.0, 0.5, 3.0] {
                        let c = Caption { size: letter, plate: 0.5, position: [x, 0.5], ..text(t) };
                        let s = Shown { zoom, shift, ..shown(c) };
                        // Writing outside of the picture would panic.
                        let i = picture(&[s], size);
                        assert_eq!(i.rgb.len() as u32, size.0 * size.1 * 3);
                    }
                }
            }
        }
        let seen = |t: &str| changed(&picture(&[shown(text(t))], (320, 180))).is_some();
        assert!(seen("\u{e9}") && seen("\u{416}") && seen("\u{3b1}") && seen("\u{1f600}"));
        assert!(seen("\u{10ffff}"), "a box for a letter that no font has");
        assert!(!seen("") && !seen(" ") && !seen("\u{7}"));
        // An accent that is written on its own joins its letter.
        let mark = |t: &str| picture(&[shown(text(t))], (320, 180));
        assert!(mark("e\u{301}") == mark("\u{e9}"));
    }

    #[test]
    fn fonts_have_their_names() {
        let names = font_names();
        assert_eq!(names[..2], ["sans", "mono"]);
        let with = |f: &str| picture(&[shown(Caption { font: f.into(), ..text("Film") })], (320, 180));
        assert!(with("sans") != with("mono"));
        assert!(with("sans") == with("no such font"));
    }
}
