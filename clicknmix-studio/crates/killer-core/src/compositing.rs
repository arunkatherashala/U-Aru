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
    /// From display bytes (renderer Frame RGB) to linear HDR.
    pub fn from_rgb8(width: usize, height: usize, rgb: &[u8]) -> Image {
        let mut pixels = Vec::with_capacity(width * height);
        for i in 0..width * height {
            let c = |j: usize| {
                let v = rgb.get(i * 3 + j).copied().unwrap_or(0) as f32 / 255.0;
                v.powf(2.2) // sRGB -> linear approx
            };
            pixels.push([c(0), c(1), c(2), 1.0]);
        }
        Image { width, height, pixels }
    }
    /// To display bytes with filmic-ish rolloff + gamma, so HDR
    /// bloom highlights compress instead of clipping flat.
    pub fn to_rgb8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.width * self.height * 3);
        for p in &self.pixels {
            for c in 0..3 {
                let v = p[c].max(0.0);
                let filmic = v / (1.0 + v); // Reinhard rolloff
                out.push((filmic.powf(1.0 / 2.2) * 255.0).clamp(0.0, 255.0) as u8);
            }
        }
        out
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

/// Execution report from `evaluate_with_stats`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CompStats {
    pub nodes_evaluated: usize,
    pub cache_hits: usize,
    pub pixels: usize,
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
    /// Validate before execution: refs in range, known passes,
    /// no cycles. The editor calls this on every graph edit.
    pub fn validate(&self) -> Result<(), String> {
        if self.nodes.is_empty() { return Err("empty comp graph".into()); }
        if self.output >= self.nodes.len() {
            return Err(format!("output node {} out of range", self.output));
        }
        for (i, node) in self.nodes.iter().enumerate() {
            if let CompNode::Input(name) = node {
                if !matches!(name.as_str(),
                    "beauty" | "depth" | "normal" | "emission") {
                    return Err(format!("unknown pass '{name}'"));
                }
            }
            for dep in Self::deps(node) {
                if dep >= self.nodes.len() {
                    return Err(format!("node {i} references missing node {dep}"));
                }
            }
        }
        // Cycle check via DFS colouring from every node.
        fn visit(g: &CompGraph, idx: usize, state: &mut [u8]) -> Result<(), String> {
            match state[idx] {
                1 => return Err(format!("compositor cycle at node {idx}")),
                2 => return Ok(()),
                _ => {}
            }
            state[idx] = 1;
            for dep in CompGraph::deps(&g.nodes[idx]) { visit(g, dep, state)?; }
            state[idx] = 2;
            Ok(())
        }
        let mut state = vec![0u8; self.nodes.len()];
        for i in 0..self.nodes.len() { visit(self, i, &mut state)?; }
        Ok(())
    }

    /// Build a linear chain graph from a Killer-friendly spec:
    /// `"beauty>bloom:0.8,0.6>grade:1.1,1.15,1.05>vignette:0.35"`.
    /// Nodes: beauty/depth/normal/emission inputs, bloom, grade,
    /// blur, vignette. Unknown node/params are errors, not panics.
    pub fn from_spec(spec: &str) -> Result<CompGraph, String> {
        let mut g = CompGraph::default();
        let mut current: Option<usize> = None;
        for part in spec.split('>').map(|p| p.trim()).filter(|p| !p.is_empty()) {
            let (name, params) = match part.split_once(':') {
                Some((n, rest)) => (n.trim(), rest.split(',')
                    .map(|v| v.trim().parse::<f32>()
                        .map_err(|_| format!("bad number in '{part}'")))
                    .collect::<Result<Vec<f32>, String>>()?),
                None => (part, Vec::new()),
            };
            let input = |g: &CompGraph, current: Option<usize>|
                -> Result<usize, String> {
                let _ = g;
                current.ok_or_else(|| format!("'{name}' needs an input first"))
            };
            let p = |i: usize, d: f32| params.get(i).copied().unwrap_or(d);
            current = Some(match name {
                "beauty" | "depth" | "normal" | "emission" =>
                    g.add(CompNode::Input(name.into())),
                "bloom" => { let i = input(&g, current)?;
                    g.add(CompNode::Bloom { input: i,
                        threshold: p(0, 0.8), strength: p(1, 0.6) }) }
                "grade" => { let i = input(&g, current)?;
                    g.add(CompNode::Grade { input: i, exposure: p(0, 1.0),
                        saturation: p(1, 1.0), contrast: p(2, 1.0) }) }
                "blur" => { let i = input(&g, current)?;
                    g.add(CompNode::Blur { input: i,
                        radius: p(0, 1.0).clamp(0.0, 16.0) as usize }) }
                "vignette" => { let i = input(&g, current)?;
                    g.add(CompNode::Vignette { input: i, strength: p(0, 0.35) }) }
                other => return Err(format!("unknown comp node '{other}'")),
            });
        }
        g.output = current.ok_or("empty comp spec")?;
        g.validate()?;
        Ok(g)
    }

    /// Evaluate with memoization + cycle detection.
    pub fn evaluate(&self, passes: &RenderPasses) -> Result<Image, String> {
        Ok(self.evaluate_with_stats(passes)?.0)
    }
    /// Execute the graph and report what ran (editor profiler):
    /// nodes actually computed vs served from the memo cache.
    pub fn evaluate_with_stats(&self, passes: &RenderPasses)
        -> Result<(Image, CompStats), String> {
        self.validate()?;
        let mut cache: HashMap<usize, Image> = HashMap::new();
        let mut visiting: Vec<usize> = Vec::new();
        let mut stats = CompStats::default();
        let img = self.eval_node(self.output, passes, &mut cache,
                                 &mut visiting, &mut stats)?;
        stats.pixels = img.width * img.height;
        Ok((img, stats))
    }
    fn eval_node(&self, idx: usize, passes: &RenderPasses,
                 cache: &mut HashMap<usize, Image>,
                 visiting: &mut Vec<usize>,
                 stats: &mut CompStats) -> Result<Image, String> {
        if let Some(img) = cache.get(&idx) {
            stats.cache_hits += 1;
            return Ok(img.clone());
        }
        if visiting.contains(&idx) {
            return Err(format!("compositor cycle at node {idx}"));
        }
        let node = self.nodes.get(idx).ok_or(format!("node {idx} out of range"))?;
        visiting.push(idx);
        let mut inputs = Vec::new();
        for dep in Self::deps(node) {
            inputs.push(self.eval_node(dep, passes, cache, visiting, stats)?);
        }
        visiting.pop();
        stats.nodes_evaluated += 1;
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
    fn spec_graph_executes_with_stats() {
        let p = passes();
        let g = CompGraph::from_spec(
            "beauty>bloom:0.8,0.6>grade:1.1,1.15,1.05>vignette:0.35").unwrap();
        let (out, stats) = g.evaluate_with_stats(&p).unwrap();
        assert_eq!(stats.nodes_evaluated, 4);
        assert_eq!(stats.pixels, 256);
        assert!(out.get(9, 8)[0] > 0.25, "bloom spread {}", out.get(9,8)[0]);
        // Shared input is computed once, then cache-hit.
        let mut g2 = CompGraph::default();
        let b = g2.add(CompNode::Input("beauty".into()));
        let blur = g2.add(CompNode::Blur { input: b, radius: 1 });
        g2.output = g2.add(CompNode::Mix { a: blur, b, factor: 0.5 });
        let (_, stats2) = g2.evaluate_with_stats(&p).unwrap();
        assert_eq!(stats2.nodes_evaluated, 3);
        assert_eq!(stats2.cache_hits, 1);
        // Bad specs are errors.
        assert!(CompGraph::from_spec("beauty>magic:1").is_err());
        assert!(CompGraph::from_spec("bloom:0.8").is_err());
        assert!(CompGraph::from_spec("").is_err());
        assert!(CompGraph::from_spec("beauty>grade:fast").is_err());
        // Byte conversion round-trips roughly and rolls off HDR.
        let img = Image::from_rgb8(2, 1, &[128, 64, 255, 0, 0, 0]);
        let back = img.to_rgb8();
        assert!((back[0] as i32 - 128).abs() < 40, "{back:?}");
        let hdr = Image::new(1, 1, [8.0, 8.0, 8.0, 1.0]).to_rgb8();
        assert!(hdr[0] > 200 && hdr[0] < 255, "filmic rolloff {hdr:?}");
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
