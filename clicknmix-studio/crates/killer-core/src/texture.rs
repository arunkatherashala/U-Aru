//! Texture / UV painting (K Studios item 25,28,30 basics).
use crate::scene::{Color, Mesh};

#[derive(Clone, Debug)]
pub struct Texture { pub w: usize, pub h: usize, pub pixels: Vec<Color> }
impl Texture {
    pub fn new(w: usize, h: usize, fill: Color) -> Self { Self { w, h, pixels: vec![fill; w*h] } }
    pub fn sample(&self, u: f32, v: f32) -> Color {
        let x = ((u.rem_euclid(1.0)) * self.w as f32) as usize % self.w;
        let y = ((v.rem_euclid(1.0)) * self.h as f32) as usize % self.h;
        self.pixels[y*self.w+x]
    }
    /// Paint brush in UV space with falloff. Returns texels changed.
    pub fn paint_uv(&mut self, u: f32, v: f32, radius: f32, color: Color, strength: f32) -> usize {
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
    #[test] fn checker_and_bake() {
        let t = Texture::checker(32,32,4,Color::rgb(1.0,1.0,1.0),Color::rgb(0.0,0.0,0.0));
        assert_ne!(t.sample(0.1,0.1).r, t.sample(0.35,0.1).r);
        let m = Mesh::sphere(1.0,8,6);
        let cols = vec![Color::rgb(1.0,0.5,0.0); m.positions.len()];
        let baked = bake_vertex_colors(&m,&cols,32,32);
        assert!(baked.pixels.iter().any(|p| p.r>0.8));
    }
}
