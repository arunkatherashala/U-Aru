//! Texture / UV painting (K Studios item 25,28,30 basics).
use crate::scene::{Color, Mesh};

#[derive(Clone, Debug)]
pub struct Texture { pub w: usize, pub h: usize, pub pixels: Vec<Color>,
    /// Mip chain below level 0: (w, h, pixels), box-filtered.
    /// Empty until `build_mips` — sampling then uses level 0.
    pub mips: Vec<(usize, usize, Vec<Color>)> }
impl Texture {
    pub fn new(w: usize, h: usize, fill: Color) -> Self { Self { w, h, pixels: vec![fill; w*h], mips: Vec::new() } }
    /// Real image texture from decoded RGB8 bytes (PNG/JPEG decode
    /// happens in killer-render; core stays dependency-free).
    /// Returns None on size mismatch instead of panicking.
    pub fn from_rgb8(w: usize, h: usize, bytes: &[u8]) -> Option<Self> {
        if w == 0 || h == 0 || bytes.len() < w * h * 3 { return None; }
        let pixels = bytes[..w*h*3].chunks_exact(3)
            .map(|c| Color::rgb(c[0] as f32/255.0, c[1] as f32/255.0, c[2] as f32/255.0)).collect();
        let mut t = Self { w, h, pixels, mips: Vec::new() };
        t.build_mips(); Some(t)
    }
    pub fn from_rgba8(w: usize, h: usize, bytes: &[u8]) -> Option<Self> {
        if w == 0 || h == 0 || bytes.len() < w * h * 4 { return None; }
        let pixels = bytes[..w*h*4].chunks_exact(4)
            .map(|c| Color::rgb(c[0] as f32/255.0, c[1] as f32/255.0, c[2] as f32/255.0)).collect();
        let mut t = Self { w, h, pixels, mips: Vec::new() };
        t.build_mips(); Some(t)
    }
    /// Box-filter mip chain down to 1x1. Industry standard
    /// (Blender/Unreal/Unity all mip): distant textured surfaces
    /// sample a prefiltered level instead of shimmering texels.
    pub fn build_mips(&mut self) {
        self.mips.clear();
        let (mut w, mut h, mut src) = (self.w, self.h, self.pixels.clone());
        while w > 1 || h > 1 {
            let (nw, nh) = ((w/2).max(1), (h/2).max(1));
            let mut dst = vec![Color::rgb(0.0,0.0,0.0); nw*nh];
            for y in 0..nh { for x in 0..nw {
                let (mut r, mut g, mut b, mut n) = (0.0f32,0.0f32,0.0f32,0.0f32);
                for dy in 0..2 { for dx in 0..2 {
                    let (sx, sy) = ((x*2+dx).min(w-1), (y*2+dy).min(h-1));
                    let c = src[sy*w+sx]; r+=c.r; g+=c.g; b+=c.b; n+=1.0;
                }}
                dst[y*nw+x] = Color::rgb(r/n, g/n, b/n);
            }}
            self.mips.push((nw, nh, dst.clone()));
            w = nw; h = nh; src = dst;
        }
    }
    fn level(&self, lod: usize) -> (usize, usize, &[Color]) {
        if lod == 0 || self.mips.is_empty() { (self.w, self.h, &self.pixels) }
        else { let m = &self.mips[(lod-1).min(self.mips.len()-1)]; (m.0, m.1, &m.2) }
    }
    /// Bilinear sample (wrap repeat). Nearest `sample` aliased
    /// hard on diagonal UVs; bilinear is the minimum industry
    /// filter and costs 4 taps.
    pub fn sample_bilinear(&self, u: f32, v: f32) -> Color { self.sample_lod(u, v, 0.0) }
    /// Trilinear: bilinear on two mip levels, blended by lod
    /// fraction. lod 0 = full res, +1 per halving of footprint.
    pub fn sample_lod(&self, u: f32, v: f32, lod: f32) -> Color {
        let max_lod = self.mips.len() as f32;
        let lod = lod.clamp(0.0, max_lod);
        let l0 = lod.floor() as usize;
        let frac = lod - l0 as f32;
        let a = self.bilinear_level(u, v, l0);
        if frac < 0.001 || l0 >= self.mips.len() { return a; }
        let b = self.bilinear_level(u, v, l0 + 1);
        Color::rgb(a.r+(b.r-a.r)*frac, a.g+(b.g-a.g)*frac, a.b+(b.b-a.b)*frac)
    }
    fn bilinear_level(&self, u: f32, v: f32, lod: usize) -> Color {
        let (w, h, px) = self.level(lod);
        if w == 0 || h == 0 || px.is_empty() { return Color::rgb(0.5,0.5,0.5); }
        let x = u.rem_euclid(1.0) * w as f32 - 0.5;
        let y = v.rem_euclid(1.0) * h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |xi: i64, yi: i64| px[(yi.rem_euclid(h as i64) as usize)*w + (xi.rem_euclid(w as i64) as usize)];
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (c00, c10, c01, c11) = (at(x0,y0), at(x0+1,y0), at(x0,y0+1), at(x0+1,y0+1));
        let mix = |a: f32, b: f32, c: f32, d: f32|
            (a*(1.0-fx)+b*fx)*(1.0-fy) + (c*(1.0-fx)+d*fx)*fy;
        Color::rgb(mix(c00.r,c10.r,c01.r,c11.r), mix(c00.g,c10.g,c01.g,c11.g), mix(c00.b,c10.b,c01.b,c11.b))
    }
    pub fn average_color(&self) -> Color {
        if let Some(m) = self.mips.last() { if m.0 == 1 && m.1 == 1 { return m.2[0]; } }
        if self.pixels.is_empty() { return Color::rgb(0.5,0.5,0.5); }
        let n = self.pixels.len() as f32;
        Color::rgb(self.pixels.iter().map(|c|c.r).sum::<f32>()/n,
                   self.pixels.iter().map(|c|c.g).sum::<f32>()/n,
                   self.pixels.iter().map(|c|c.b).sum::<f32>()/n)
    }
    pub fn sample(&self, u: f32, v: f32) -> Color {
        let x = ((u.rem_euclid(1.0)) * self.w as f32) as usize % self.w;
        let y = ((v.rem_euclid(1.0)) * self.h as f32) as usize % self.h;
        self.pixels[y*self.w+x]
    }
    /// Paint brush in UV space with falloff. Returns texels changed.
    pub fn paint_uv(&mut self, u: f32, v: f32, radius: f32, color: Color, strength: f32) -> usize {
        self.mips.clear(); // stale after paint; rebuild explicitly
        let mut changed = 0;
        for y in 0..self.h { for x in 0..self.w {
            let pu = (x as f32+0.5)/self.w as f32; let pv = (y as f32+0.5)/self.h as f32;
            let d = ((pu-u).powi(2)+(pv-v).powi(2)).sqrt();
            if d < radius {
                let t = (1.0 - d/radius) * strength.clamp(0.0,1.0);
                let p = &mut self.pixels[y*self.w+x];
                p.r += (color.r-p.r)*t; p.g += (color.g-p.g)*t; p.b += (color.b-p.b)*t;
                changed += 1;
            }
        }}
        changed
    }
    pub fn checker(w: usize, h: usize, cells: usize, a: Color, b: Color) -> Self {
        let mut t = Self::new(w,h,a);
        for y in 0..h { for x in 0..w {
            if ((x*cells/w)+(y*cells/h))%2==1 { t.pixels[y*w+x]=b; }
        }}
        t
    }
}

/// UV unwrap helpers: planar + spherical projection, island pack (shelf).
pub fn uv_planar(mesh: &mut Mesh) {
    if mesh.positions.is_empty() { return; }
    let (mut mnx, mut mxx, mut mny, mut mxy) = (f32::MAX,f32::MIN,f32::MAX,f32::MIN);
    for p in &mesh.positions { mnx=mnx.min(p.x); mxx=mxx.max(p.x); mny=mny.min(p.y); mxy=mxy.max(p.y); }
    let dx=(mxx-mnx).max(1e-6); let dy=(mxy-mny).max(1e-6);
    mesh.uvs = mesh.positions.iter().map(|p| [(p.x-mnx)/dx, (p.y-mny)/dy]).collect();
}
pub fn uv_spherical(mesh: &mut Mesh) {
    mesh.uvs = mesh.positions.iter().map(|p| {
        let l = (p.x*p.x+p.y*p.y+p.z*p.z).sqrt().max(1e-6);
        [0.5 + p.z.atan2(p.x)/(2.0*std::f32::consts::PI), 0.5 - (p.y/l).asin()/std::f32::consts::PI]
    }).collect();
}
/// Bake vertex colors / AO approx into texture via UVs (item 30 basics).
pub fn bake_vertex_colors(mesh: &Mesh, colors: &[Color], w: usize, h: usize) -> Texture {
    let mut tex = Texture::new(w,h,Color::rgb(0.5,0.5,0.5));
    for (i,c) in colors.iter().enumerate() {
        if let Some(uv) = mesh.uvs.get(i) { tex.paint_uv(uv[0], uv[1], 2.0/w as f32, *c, 1.0); }
    }
    tex
}
pub fn uv_coverage(mesh: &Mesh) -> f32 {
    if mesh.uvs.is_empty() { return 0.0; }
    mesh.uvs.iter().filter(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1])).count() as f32 / mesh.uvs.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn paint_changes_texels() {
        let mut t = Texture::new(64,64,Color::rgb(0.0,0.0,0.0));
        let n = t.paint_uv(0.5,0.5,0.2,Color::rgb(1.0,0.0,0.0),1.0);
        assert!(n>100); assert!(t.sample(0.5,0.5).r>0.9); assert!(t.sample(0.0,0.0).r<0.1);
    }
    #[test] fn uv_projections_in_range() {
        let mut m = Mesh::sphere(1.0, 12, 8);
        uv_spherical(&mut m); assert!(uv_coverage(&m)>0.99);
        uv_planar(&mut m); assert!(uv_coverage(&m)>0.99);
    }
    #[test] fn bilinear_and_mips() {
        // 2x1 black|white: bilinear midpoint is grey, nearest jumps.
        let t = Texture::from_rgb8(2, 1, &[0,0,0, 255,255,255]).unwrap();
        let mid = t.sample_bilinear(0.5, 0.5);
        assert!((mid.r - 0.5).abs() < 0.05, "mid {mid:?}");
        assert!(t.sample_bilinear(0.25, 0.5).r < 0.05);
        // Mip chain reaches 1x1 average; high lod = average colour.
        let mut c = Texture::checker(64, 64, 8, Color::rgb(1.0,0.0,0.0), Color::rgb(0.0,0.0,1.0));
        c.build_mips();
        assert_eq!(c.mips.last().map(|m| (m.0, m.1)), Some((1, 1)));
        let avg = c.sample_lod(0.13, 0.77, 99.0);
        assert!((avg.r - 0.5).abs() < 0.05 && (avg.b - 0.5).abs() < 0.05, "avg {avg:?}");
        // Shimmer proof: checker at lod 0 varies wildly by position,
        // at high lod it is stable (prefiltered).
        let near: Vec<f32> = (0..8).map(|i| c.sample_lod((i*8+4) as f32/64.0, 4.0/64.0, 0.0).r).collect();
        let far: Vec<f32> = (0..8).map(|i| c.sample_lod((i*8+4) as f32/64.0, 4.0/64.0, 5.0).r).collect();
        let spread = |v: &[f32]| v.iter().cloned().fold(0.0f32, f32::max) - v.iter().cloned().fold(1.0f32, f32::min);
        assert!(spread(&far) < spread(&near) * 0.25, "near {:?} far {:?}", near, far);
        assert!(Texture::from_rgb8(4, 4, &[0u8; 10]).is_none());
    }
    #[test] fn checker_and_bake() {
        let t = Texture::checker(32,32,4,Color::rgb(1.0,1.0,1.0),Color::rgb(0.0,0.0,0.0));
        assert_ne!(t.sample(0.1,0.1).r, t.sample(0.35,0.1).r);
        let m = Mesh::sphere(1.0,8,6);
        let cols = vec![Color::rgb(1.0,0.5,0.0); m.positions.len()];
        let baked = bake_vertex_colors(&m,&cols,32,32);
        assert!(baked.pixels.iter().any(|p| p.r>0.8));
    }
}
