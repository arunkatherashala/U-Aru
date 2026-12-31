//! K-Studios editor viewport UI model (Track 1).
//!
//! The usable editor surface in front of the existing systems:
//! scene hierarchy rows (nested, selectable, visibility), a
//! transform panel readout (position / rotation-euler / scale
//! with the planning clamp [0.80, 1.30] shown, never hidden),
//! gizmo drag + snapping, breakdown-pass toggle
//! (rig/clay/normals/textures/final, reusing the breakdown
//! sheet's pass order), identity/clamp gate display (planning
//! `compare_gate`), and a software preview canvas any frontend
//! can blit — toolbar / outliner / viewport / inspector regions
//! from `editor::layout`, projected object bounds, gizmo axes,
//! pass tabs and the gate banner drawn from real editor state.
//! Camera orbit/pan/zoom/fly + picking live in `viewport.rs`;
//! this module is the UI state + presentation layer over them.
//! Killer-first: driven via `studio.editor("...")` commands.

use crate::math::{Quat, Vec3};
use crate::planning::{scale_in_clamp, SCALE_MAX, SCALE_MIN};
use crate::scene::Node;
use crate::viewport::ShadingMode;

// ---------------------------------------------------------- breakdown pass

/// Breakdown pass shown in the viewport (same order as the
/// `studio.breakdown` sheet: structure first, final last).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakdownPass { Rig, Animation, Clay, Normals, Textures, Final }

impl BreakdownPass {
    pub const ALL: [BreakdownPass; 6] = [
        BreakdownPass::Rig, BreakdownPass::Animation, BreakdownPass::Clay,
        BreakdownPass::Normals, BreakdownPass::Textures, BreakdownPass::Final,
    ];
    pub fn parse(s: &str) -> Result<BreakdownPass, String> {
        Ok(match s {
            "rig" => BreakdownPass::Rig,
            "animation" | "anim" => BreakdownPass::Animation,
            "clay" => BreakdownPass::Clay,
            "normals" | "normal" => BreakdownPass::Normals,
            "textures" | "texture" | "albedo" => BreakdownPass::Textures,
            "final" | "beauty" => BreakdownPass::Final,
            other => return Err(format!(
                "unknown breakdown pass '{other}' (rig/animation/clay/normals/textures/final)")),
        })
    }
    pub fn name(&self) -> &'static str {
        match self {
            BreakdownPass::Rig => "rig", BreakdownPass::Animation => "animation",
            BreakdownPass::Clay => "clay", BreakdownPass::Normals => "normals",
            BreakdownPass::Textures => "textures", BreakdownPass::Final => "final",
        }
    }
    pub fn code(&self) -> f32 {
        BreakdownPass::ALL.iter().position(|p| p == self).unwrap_or(5) as f32
    }
    pub fn next(&self) -> BreakdownPass {
        let i = BreakdownPass::ALL.iter().position(|p| p == self).unwrap_or(5);
        BreakdownPass::ALL[(i + 1) % BreakdownPass::ALL.len()]
    }
    /// Viewport shading that best previews this pass live; the
    /// exact pass pixels come from the breakdown renderer.
    pub fn shading(&self) -> ShadingMode {
        match self {
            BreakdownPass::Rig => ShadingMode::Wireframe,
            BreakdownPass::Animation | BreakdownPass::Clay => ShadingMode::Solid,
            BreakdownPass::Normals | BreakdownPass::Textures => ShadingMode::Material,
            BreakdownPass::Final => ShadingMode::Rendered,
        }
    }
}

// ---------------------------------------------------------- hierarchy

/// One outliner row: nested path, depth, own faces, visibility.
#[derive(Clone, Debug, PartialEq)]
pub struct HierarchyRow {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub faces: usize,
    pub visible: bool,
    pub selected: bool,
    pub has_children: bool,
}
impl HierarchyRow {
    pub fn summary(&self) -> String {
        format!("{}{}{} ({}f{})", "  ".repeat(self.depth),
                if self.selected { "* " } else { "- " }, self.path,
                self.faces, if self.visible { "" } else { ", hidden" })
    }
}

/// Flatten a node tree into outliner rows (parent before children).
pub fn hierarchy_rows(root: &Node, parent_path: &str, depth: usize,
                      selection: Option<&str>, out: &mut Vec<HierarchyRow>) {
    let path = if parent_path.is_empty() {
        root.name.clone()
    } else {
        format!("{parent_path}/{}", root.name)
    };
    out.push(HierarchyRow {
        selected: selection == Some(path.as_str())
            || selection == Some(root.name.as_str()),
        faces: root.mesh.as_ref().map(|m| m.indices.len()).unwrap_or(0),
        visible: root.visible,
        has_children: !root.children.is_empty(),
        name: root.name.clone(), path: path.clone(), depth,
    });
    for child in &root.children {
        hierarchy_rows(child, &path, depth + 1, selection, out);
    }
}

/// Find a node by full path (`Parent/Child`) or bare name.
pub fn find_node<'a>(root: &'a Node, parent_path: &str, key: &str) -> Option<&'a Node> {
    let path = if parent_path.is_empty() {
        root.name.clone()
    } else {
        format!("{parent_path}/{}", root.name)
    };
    if path == key || root.name == key { return Some(root); }
    root.children.iter().find_map(|c| find_node(c, &path, key))
}
pub fn find_node_mut<'a>(root: &'a mut Node, parent_path: &str, key: &str)
    -> Option<&'a mut Node> {
    let path = if parent_path.is_empty() {
        root.name.clone()
    } else {
        format!("{parent_path}/{}", root.name)
    };
    if path == key || root.name == key { return Some(root); }
    root.children.iter_mut().find_map(|c| find_node_mut(c, &path, key))
}

/// World-ish bounds of a subtree (rotation ignored: editor
/// framing/picking approximation, documented as such).
pub fn subtree_bounds(node: &Node, offset: Vec3) -> Option<(Vec3, Vec3)> {
    let pos = offset + node.transform.position;
    let mut acc: Option<(Vec3, Vec3)> = None;
    let mut grow = |lo: Vec3, hi: Vec3| {
        acc = Some(match acc {
            None => (lo, hi),
            Some((a, b)) => (Vec3::new(a.x.min(lo.x), a.y.min(lo.y), a.z.min(lo.z)),
                             Vec3::new(b.x.max(hi.x), b.y.max(hi.y), b.z.max(hi.z))),
        });
    };
    if let Some(mesh) = &node.mesh {
        if !mesh.positions.is_empty() {
            let (lo, hi) = mesh.bounds();
            let s = node.transform.scale;
            grow(pos + Vec3::new(lo.x * s.x, lo.y * s.y, lo.z * s.z),
                 pos + Vec3::new(hi.x * s.x, hi.y * s.y, hi.z * s.z));
        }
    }
    for child in &node.children {
        if let Some((lo, hi)) = subtree_bounds(child, pos) { grow(lo, hi); }
    }
    acc
}

// ---------------------------------------------------------- transform panel

/// Euler degrees for the transform panel. Inverse of
/// `Quat::from_euler` (applied Z then Y then X).
pub fn euler_degrees(q: Quat) -> Vec3 {
    let q = q.normalize();
    let (x, y, z, w) = (q.x, q.y, q.z, q.w);
    // Rotation matrix entries (row-major m[row][col]).
    let m02 = 2.0 * (x * z + y * w);
    let m12 = 2.0 * (y * z - x * w);
    let m22 = 1.0 - 2.0 * (x * x + y * y);
    let m00 = 1.0 - 2.0 * (y * y + z * z);
    let m01 = 2.0 * (x * y - z * w);
    // R = Rx * Ry * Rz: row0 = [cy*cz, -cy*sz, sy],
    // m12 = -sin(rx), m22 = cos(rx).
    let ry = m02.clamp(-1.0, 1.0).asin();
    let rx = (-m12).atan2(m22);
    let rz = if ry.cos().abs() > 1e-4 { (-m01).atan2(m00) } else { 0.0 };
    let clean = |v: f32| if v.abs() < 0.05 { 0.0 } else { v };
    Vec3::new(clean(rx.to_degrees()), clean(ry.to_degrees()),
              clean(rz.to_degrees()))
}
pub fn quat_from_euler_degrees(e: Vec3) -> Quat {
    Quat::from_euler(e.x.to_radians(), e.y.to_radians(), e.z.to_radians())
}

/// Gizmo/field snapping (Maya-style increments, toggleable).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapSettings {
    pub enabled: bool,
    pub translate: f32,   // world units
    pub rotate_deg: f32,
    pub scale: f32,
}
impl Default for SnapSettings {
    fn default() -> Self {
        Self { enabled: false, translate: 0.25, rotate_deg: 15.0, scale: 0.05 }
    }
}
impl SnapSettings {
    pub fn snap(&self, value: f32, step: f32) -> f32 {
        if self.enabled && step > 0.0 { (value / step).round() * step } else { value }
    }
    pub fn snap_vec(&self, v: Vec3, step: f32) -> Vec3 {
        Vec3::new(self.snap(v.x, step), self.snap(v.y, step), self.snap(v.z, step))
    }
}

/// Transform panel readout for one node, clamp status included.
#[derive(Clone, Debug, PartialEq)]
pub struct TransformReadout {
    pub name: String,
    pub position: Vec3,
    pub euler_deg: Vec3,
    pub scale: Vec3,
    pub clamp_ok: bool,
}
impl TransformReadout {
    pub fn of(node: &Node) -> TransformReadout {
        let t = &node.transform;
        TransformReadout {
            name: node.name.clone(), position: t.position,
            euler_deg: euler_degrees(t.rotation), scale: t.scale,
            clamp_ok: scale_in_clamp(t.scale.x) && scale_in_clamp(t.scale.y)
                && scale_in_clamp(t.scale.z),
        }
    }
    pub fn summary(&self) -> String {
        format!("{} pos=({:.2},{:.2},{:.2}) rot=({:.1},{:.1},{:.1})deg \
                 scale=({:.2},{:.2},{:.2}) clamp[{:.2},{:.2}] {}",
                self.name, self.position.x, self.position.y, self.position.z,
                self.euler_deg.x, self.euler_deg.y, self.euler_deg.z,
                self.scale.x, self.scale.y, self.scale.z,
                SCALE_MIN, SCALE_MAX,
                if self.clamp_ok { "OK" } else { "OUT" })
    }
}

// ---------------------------------------------------------- gate display

/// Identity/clamp gate result as the inspector banner shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct GateDisplay {
    pub character: String,
    pub passed: bool,
    pub coverage: f32,
    pub identity_score: f32,
    pub reasons: Vec<String>,
}
impl GateDisplay {
    pub fn summary(&self) -> String {
        format!("GATE {} {} coverage={:.2} identity={:.2}{}",
                if self.passed { "PASS" } else { "FAIL" }, self.character,
                self.coverage, self.identity_score,
                if self.reasons.is_empty() { String::new() }
                else { format!(": {}", self.reasons.join("; ")) })
    }
}

// ---------------------------------------------------------- preview canvas

/// RGB preview image a frontend blits (or the CLI writes as PNG).
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>, // RGB8 row-major
}
impl PreviewImage {
    pub fn new(width: u32, height: u32, fill: [u8; 3]) -> PreviewImage {
        let mut pixels = vec![0u8; (width * height * 3) as usize];
        for px in pixels.chunks_exact_mut(3) { px.copy_from_slice(&fill); }
        PreviewImage { width, height, pixels }
    }
    pub fn set(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32 {
            let i = ((y as u32 * self.width + x as u32) * 3) as usize;
            self.pixels[i..i + 3].copy_from_slice(&c);
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h { for xx in x..x + w { self.set(xx, yy, c); } }
    }
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        if w <= 0 || h <= 0 { return; }
        self.rect(x, y, w, 1, c); self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c); self.rect(x + w - 1, y, 1, h, c);
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 3]) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for s in 0..=steps {
            self.set(x0 + (x1 - x0) * s / steps, y0 + (y1 - y0) * s / steps, c);
            self.set(x0 + (x1 - x0) * s / steps, y0 + (y1 - y0) * s / steps + 1, c);
        }
    }
    /// 3x5 micro-font text (uppercase; unknown glyphs are spaces).
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: [u8; 3], scale: i32) {
        for (i, ch) in s.chars().enumerate() {
            let g = glyph(ch.to_ascii_uppercase());
            for (row, bits) in g.iter().enumerate() {
                for (col, b) in bits.bytes().enumerate() {
                    if b == b'1' {
                        self.rect(x + (i as i32 * 4 + col as i32) * scale,
                                  y + row as i32 * scale, scale, scale, c);
                    }
                }
            }
        }
    }
    pub fn text_width(s: &str, scale: i32) -> i32 {
        (s.chars().count() as i32 * 4).max(0) * scale
    }
    /// Non-background pixel share — preview-is-not-blank evidence.
    pub fn ink_ratio(&self, bg: [u8; 3]) -> f32 {
        let n = (self.width * self.height).max(1) as f32;
        let ink = self.pixels.chunks_exact(3).filter(|p| *p != bg).count();
        ink as f32 / n
    }
}

fn glyph(c: char) -> [&'static str; 5] {
    match c {
        'A' => ["010","101","111","101","101"], 'B' => ["110","101","110","101","110"],
        'C' => ["011","100","100","100","011"], 'D' => ["110","101","101","101","110"],
        'E' => ["111","100","110","100","111"], 'F' => ["111","100","110","100","100"],
        'G' => ["011","100","101","101","011"], 'H' => ["101","101","111","101","101"],
        'I' => ["111","010","010","010","111"], 'J' => ["001","001","001","101","010"],
        'K' => ["101","110","100","110","101"], 'L' => ["100","100","100","100","111"],
        'M' => ["101","111","111","101","101"], 'N' => ["101","111","111","101","101"],
        'O' => ["010","101","101","101","010"], 'P' => ["110","101","110","100","100"],
        'Q' => ["010","101","101","110","011"], 'R' => ["110","101","110","101","101"],
        'S' => ["011","100","010","001","110"], 'T' => ["111","010","010","010","010"],
        'U' => ["101","101","101","101","111"], 'V' => ["101","101","101","101","010"],
        'W' => ["101","101","111","111","101"], 'X' => ["101","101","010","101","101"],
        'Y' => ["101","101","010","010","010"], 'Z' => ["111","001","010","100","111"],
        '0' => ["111","101","101","101","111"], '1' => ["010","110","010","010","111"],
        '2' => ["110","001","010","100","111"], '3' => ["110","001","010","001","110"],
        '4' => ["101","101","111","001","001"], '5' => ["111","100","110","001","110"],
        '6' => ["011","100","110","101","010"], '7' => ["111","001","010","010","010"],
        '8' => ["010","101","010","101","010"], '9' => ["010","101","011","001","110"],
        '.' => ["000","000","000","000","010"], '-' => ["000","000","111","000","000"],
        '+' => ["000","010","111","010","000"], '/' => ["001","001","010","100","100"],
        '(' => ["001","010","010","010","001"], ')' => ["100","010","010","010","100"],
        '[' => ["011","010","010","010","011"], ']' => ["110","010","010","010","110"],
        '=' => ["000","111","000","111","000"], ':' => ["000","010","000","010","000"],
        '*' => ["101","010","101","000","000"], '_' => ["000","000","000","000","111"],
        '%' => ["101","001","010","100","101"], '>' => ["100","010","001","010","100"],
        '<' => ["001","010","100","010","001"], ',' => ["000","000","000","010","100"],
        _ => ["000","000","000","000","000"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Material, Mesh, Color};

    #[test]
    fn breakdown_pass_cycle_and_shading() {
        assert_eq!(BreakdownPass::parse("clay").unwrap(), BreakdownPass::Clay);
        assert_eq!(BreakdownPass::parse("albedo").unwrap(), BreakdownPass::Textures);
        assert!(BreakdownPass::parse("beauty2").is_err());
        let mut p = BreakdownPass::Rig;
        for _ in 0..6 { p = p.next(); }
        assert_eq!(p, BreakdownPass::Rig);
        assert_eq!(BreakdownPass::Rig.shading(), ShadingMode::Wireframe);
        assert_eq!(BreakdownPass::Final.shading(), ShadingMode::Rendered);
    }

    #[test]
    fn euler_roundtrip_and_clamp_readout() {
        for e in [Vec3::ZERO, Vec3::new(0.0, 35.0, 0.0),
                  Vec3::new(10.0, -20.0, 15.0), Vec3::new(-30.0, 45.0, -10.0)] {
            let back = euler_degrees(quat_from_euler_degrees(e));
            assert!((back - e).length() < 0.5, "{e:?} -> {back:?}");
        }
        let mut node = Node::new("Hero")
            .with_mesh(Mesh::sphere(0.5, 12, 8), Material::matte(Color::rgb(1.0, 0.0, 0.0)));
        node.transform.scale = Vec3::new(1.1, 1.0, 1.0);
        assert!(TransformReadout::of(&node).clamp_ok);
        node.transform.scale = Vec3::new(1.6, 1.0, 1.0);
        let r = TransformReadout::of(&node);
        assert!(!r.clamp_ok && r.summary().contains("OUT"));
    }

    #[test]
    fn hierarchy_rows_paths_and_bounds() {
        let child = Node::new("Eye")
            .with_mesh(Mesh::sphere(0.2, 10, 8), Material::matte(Color::rgb(0.0, 0.0, 0.0)))
            .at(Vec3::new(0.0, 1.0, 0.5));
        let root = Node::new("Hero").add(child).at(Vec3::new(2.0, 0.0, 0.0));
        let mut rows = Vec::new();
        hierarchy_rows(&root, "", 0, Some("Hero/Eye"), &mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].path, "Hero/Eye");
        assert!(rows[1].selected && rows[1].depth == 1);
        assert_eq!(find_node(&root, "", "Eye").unwrap().name, "Eye");
        let (lo, hi) = subtree_bounds(&root, Vec3::ZERO).unwrap();
        assert!(hi.y > 1.0 && lo.x > 1.5, "{lo:?} {hi:?}");
    }

    #[test]
    fn snap_and_preview_canvas() {
        let mut snap = SnapSettings::default();
        assert_eq!(snap.snap(0.31, 0.25), 0.31);
        snap.enabled = true;
        assert_eq!(snap.snap(0.31, 0.25), 0.25);
        let mut img = PreviewImage::new(120, 40, [10, 10, 14]);
        img.text(4, 4, "GATE PASS 1.0", [240, 240, 240], 2);
        img.frame(2, 20, 60, 16, [255, 180, 0]);
        assert!(img.ink_ratio([10, 10, 14]) > 0.02);
    }
}
