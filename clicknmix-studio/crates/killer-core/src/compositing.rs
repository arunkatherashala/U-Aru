//! K Studios Compositing engine, phase 1 (missing-6 build).
//!
//! Node graph compositor over linear HDR float images: render
//! passes (beauty/depth/normal/emission) as inputs, Grade, Blur,
//! Bloom, Vignette, ChromaKey, Over, Mix — evaluated in dependency
//! order with cycle detection. This is the node compositor the
//! audit found missing (only fixed camera effects existed).

use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Linear HDR RGBA, row-major.
    pub pixels: Vec<[f32; 4]>,
}
impl Image {
    pub fn new(width: usize, height: usize, fill: [f32; 4]) -> Image {
        Image { width, height, pixels: vec![fill; width * height] }
    }
    pub fn get(&self, x: usize, y: usize) -> [f32; 4] {
        self.pixels[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }
    pub fn average_luma(&self) -> f32 {
        if self.pixels.is_empty() { return 0.0; }
        self.pixels.iter().map(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
            .sum::<f32>() / self.pixels.len() as f32
    }
}

/// The render passes a shot hands to the compositor.
#[derive(Clone, Debug)]
pub struct RenderPasses {
    pub beauty: Image,
    pub depth: Image,
    pub normal: Image,
    pub emission: Image,
}

#[derive(Clone, Debug)]
pub enum CompNode {
    Input(String),                    // pass name: beauty/depth/normal/emission
    Grade { input: usize, exposure: f32, saturation: f32, contrast: f32 },
    Blur { input: usize, radius: usize },
    Bloom { input: usize, threshold: f32, strength: f32 },
    Vignette { input: usize, strength: f32 },
    ChromaKey { input: usize, key: [f32; 3], tolerance: f32 },
    Over { foreground: usize, background: usize },
    Mix { a: usize, b: usize, factor: f32 },
    DepthFog { beauty: usize, depth: usize, fog_color: [f32; 3], density: f32 },
}

#[derive(Clone, Debug, Default)]
pub struct CompGraph {
    pub nodes: Vec<CompNode>,
    pub output: usize,
}
impl CompGraph {
    pub fn add(&mut self, node: CompNode) -> usize {
        self.nodes.push(node);
        self.nodes.len() - 1
    }
    fn deps(node: &CompNode) -> Vec<usize> {
        match node {
            CompNode::Input(_) => vec![],
            CompNode::Grade { input, .. } | CompNode::Blur { input, .. }
            | CompNode::Bloom { input, .. } | CompNode::Vignette { input, .. }
            | CompNode::ChromaKey { input, .. } => vec![*input],
            CompNode::Over { foreground, background } => vec![*foreground, *background],
            CompNode::Mix { a, b, .. } => vec![*a, *b],
            CompNode::DepthFog { beauty, depth, .. } => vec![*beauty, *depth],
        }
    }
    /// Evaluate with memoization + cycle detection.
    pub fn evaluate(&self, passes: &RenderPasses) -> Result<Image, String> {
        let mut cache: HashMap<usize, Image> = HashMap::new();
        let mut visiting: Vec<usize> = Vec::new();
        self.eval_node(self.output, passes, &mut cache, &mut visiting)
    }
    fn eval_node(&self, idx: usize, passes: &RenderPasses,
                 cache: &mut HashMap<usize, Image>,
                 visiting: &mut Vec<usize>) -> Result<Image, String> {
        if let Some(img) = cache.get(&idx) { return Ok(img.clone()); }
        if visiting.contains(&idx) {
            return Err(format!("compositor cycle at node {idx}"));
        }
        let node = self.nodes.get(idx).ok_or(format!("node {idx} out of range"))?;
        visiting.push(idx);
        let mut inputs = Vec::new();
        for dep in Self::deps(node) {
            inputs.push(self.eval_node(dep, passes, cache, visiting)?);
        }
        visiting.pop();
        let out = apply(node, &inputs, passes)?;
        cache.insert(idx, out.clone());
        Ok(out)
    }
}

fn apply(node: &CompNode, inputs: &[Image], passes: &RenderPasses)
    -> Result<Image, String> {
    Ok(match node {
        CompNode::Input(name) => match name.as_str() {
            "beauty" => passes.beauty.clone(),
            "depth" => passes.depth.clone(),
            "normal" => passes.normal.clone(),
            "emission" => passes.emission.clone(),
            other => return Err(format!("unknown pass '{other}'")),
        },
        CompNode::Grade { exposure, saturation, contrast, .. } => {
            let mut img = inputs[0].clone();
            for p in &mut img.pixels {
                let luma = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                for c in 0..3 {
                    let mut v = p[c] * exposure;
                    v = luma * exposure + (v - luma * exposure) * saturation;
                    v = (v - 0.18) * contrast + 0.18;
                    p[c] = v.max(0.0);
                }
            }
            img
        }
        CompNode::Blur { radius, .. } => blur(&inputs[0], *radius),
        CompNode::Bloom { threshold, strength, .. } => {
            let src = &inputs[0];
            let mut bright = src.clone();
            for p in &mut bright.pixels {
                let luma = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                let f = ((luma - threshold) / threshold.max(0.01)).clamp(0.0, 1.0);
                for c in 0..3 { p[c] *= f; }
            }
            let glow = blur(&blur(&bright, 2), 2);
            let mut img = src.clone();
            for (p, g) in img.pixels.iter_mut().zip(&glow.pixels) {
                for c in 0..3 { p[c] += g[c] * strength; }
            }
            img
        }
        CompNode::Vignette { strength, .. } => {
            let mut img = inputs[0].clone();
            let (cx, cy) = (img.width as f32 / 2.0, img.height as f32 / 2.0);
            let max_d = (cx * cx + cy * cy).sqrt();
            for y in 0..img.height { for x in 0..img.width {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / max_d;
                let f = 1.0 - strength.clamp(0.0, 1.0) * d * d;
                let p = &mut img.pixels[y * img.width + x];
                for c in 0..3 { p[c] *= f; }
            }}
            img
        }
        CompNode::ChromaKey { key, tolerance, .. } => {
            let mut img = inputs[0].clone();
            for p in &mut img.pixels {
                let dist = ((p[0]-key[0]).powi(2) + (p[1]-key[1]).powi(2)
                    + (p[2]-key[2]).powi(2)).sqrt();
                p[3] = (dist / tolerance.max(0.01)).clamp(0.0, 1.0);
            }
            img
        }
        CompNode::Over { .. } => {
            let (fg, bg) = (&inputs[0], &inputs[1]);
            let mut img = bg.clone();
            for (p, f) in img.pixels.iter_mut().zip(&fg.pixels) {
                let a = f[3].clamp(0.0, 1.0);
                for c in 0..3 { p[c] = f[c] * a + p[c] * (1.0 - a); }
                p[3] = a + p[3] * (1.0 - a);
            }
            img
        }
        CompNode::Mix { factor, .. } => {
            let f = factor.clamp(0.0, 1.0);
            let mut img = inputs[0].clone();
            for (p, b) in img.pixels.iter_mut().zip(&inputs[1].pixels) {
                for c in 0..4 { p[c] = p[c] * (1.0 - f) + b[c] * f; }
            }
            img
        }
        CompNode::DepthFog { fog_color, density, .. } => {
            let mut img = inputs[0].clone();
            for (p, d) in img.pixels.iter_mut().zip(&inputs[1].pixels) {
                let f = 1.0 - (-density.max(0.0) * d[0].max(0.0)).exp();
                for c in 0..3 { p[c] = p[c] * (1.0 - f) + fog_color[c] * f; }
            }
            img
        }
    })
}

fn blur(src: &Image, radius: usize) -> Image {
    if radius == 0 { return src.clone(); }
    let mut out = src.clone();
    let r = radius as i32;
    for y in 0..src.height as i32 { for x in 0..src.width as i32 {
        let mut sum = [0.0f32; 4];
        let mut count = 0.0;
        for dy in -r..=r { for dx in -r..=r {
            let (sx, sy) = ((x + dx).clamp(0, src.width as i32 - 1) as usize,
                            (y + dy).clamp(0, src.height as i32 - 1) as usize);
            let p = src.get(sx, sy);
            for c in 0..4 { sum[c] += p[c]; }
            count += 1.0;
        }}
        out.pixels[y as usize * src.width + x as usize] =
            [sum[0]/count, sum[1]/count, sum[2]/count, sum[3]/count];
    }}
    out
}

/// The standard K Studios film-look graph: beauty -> bloom ->
/// grade -> vignette, emission mixed in. One call in Killer.
pub fn film_look_graph() -> CompGraph {
    let mut g = CompGraph::default();
    let beauty = g.add(CompNode::Input("beauty".into()));
    let emission = g.add(CompNode::Input("emission".into()));
    let bloom = g.add(CompNode::Bloom { input: beauty, threshold: 0.8, strength: 0.6 });
    let mix = g.add(CompNode::Mix { a: bloom, b: emission, factor: 0.25 });
    let grade = g.add(CompNode::Grade { input: mix, exposure: 1.1, saturation: 1.15, contrast: 1.05 });
    g.output = g.add(CompNode::Vignette { input: grade, strength: 0.35 });
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes() -> RenderPasses {
        let mut beauty = Image::new(16, 16, [0.2, 0.2, 0.2, 1.0]);
        beauty.pixels[8 * 16 + 8] = [4.0, 3.0, 1.0, 1.0]; // bright magic spark
        RenderPasses {
            beauty,
            depth: Image::new(16, 16, [5.0, 5.0, 5.0, 1.0]),
            normal: Image::new(16, 16, [0.5, 0.5, 1.0, 1.0]),
            emission: Image::new(16, 16, [0.1, 0.0, 0.2, 1.0]),
        }
    }

    #[test]
    fn film_look_graph_evaluates() {
        let p = passes();
        let out = film_look_graph().evaluate(&p).unwrap();
        // Bloom spreads the spark: neighbour brighter than base.
        assert!(out.get(9, 8)[0] > 0.25, "{}", out.get(9, 8)[0]);
        // Vignette darkens corners vs center.
        assert!(out.get(0, 0)[0] < out.get(8, 8)[0]);
    }

    #[test]
    fn key_over_and_fog() {
        let p = passes();
        let mut g = CompGraph::default();
        let beauty = g.add(CompNode::Input("beauty".into()));
        let keyed = g.add(CompNode::ChromaKey { input: beauty, key: [0.2, 0.2, 0.2], tolerance: 0.3 });
        g.output = keyed;
        let out = g.evaluate(&p).unwrap();
        assert!(out.get(0, 0)[3] < 0.1);       // grey keyed out
        assert!(out.get(8, 8)[3] > 0.9);       // spark kept
        // Depth fog pushes far pixels toward fog color.
        let mut g2 = CompGraph::default();
        let b = g2.add(CompNode::Input("beauty".into()));
        let d = g2.add(CompNode::Input("depth".into()));
        g2.output = g2.add(CompNode::DepthFog { beauty: b, depth: d,
            fog_color: [0.8, 0.85, 1.0], density: 0.2 });
        let fogged = g2.evaluate(&p).unwrap();
        assert!(fogged.get(0, 0)[2] > 0.4);
        // Unknown pass + cycle are errors, not crashes.
        let mut g3 = CompGraph::default();
        g3.output = g3.add(CompNode::Input("magic".into()));
        assert!(g3.evaluate(&p).is_err());
        let mut g4 = CompGraph::default();
        g4.add(CompNode::Blur { input: 1, radius: 1 });
        g4.output = g4.add(CompNode::Blur { input: 0, radius: 1 });
        assert!(g4.evaluate(&p).is_err());
    }
}
