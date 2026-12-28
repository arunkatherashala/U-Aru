//! GI / volumetrics basics (items 82,83,65,84).
use crate::math::Vec3;
use crate::scene::Color;

/// Hemisphere irradiance probe: sky/ground + directional bounce approx.
#[derive(Clone, Copy, Debug)]
pub struct IrradianceProbe { pub sky: Color, pub ground: Color, pub bounce: Color, pub bounce_dir: Vec3 }
impl IrradianceProbe {
    pub fn sample(&self, normal: Vec3) -> Color {
        let t = normal.y.clamp(-1.0,1.0)*0.5+0.5;
        let base = Color::rgb(
            self.ground.r+(self.sky.r-self.ground.r)*t,
            self.ground.g+(self.sky.g-self.ground.g)*t,
            self.ground.b+(self.sky.b-self.ground.b)*t);
        let b = normal.dot(self.bounce_dir).max(0.0);
        Color::rgb(base.r+self.bounce.r*b, base.g+self.bounce.g*b, base.b+self.bounce.b*b)
    }
}

/// One-bounce GI estimate: albedo * irradiance / pi (Lambert).
pub fn gi_lambert(albedo: Color, probe: &IrradianceProbe, normal: Vec3) -> Color {
    let irr = probe.sample(normal);
    Color::rgb(albedo.r*irr.r, albedo.g*irr.g, albedo.b*irr.b)
}

/// Volumetric fog / light shaft: exponential transmittance along ray.
pub fn volumetric_transmittance(density: f32, distance: f32) -> f32 {
    (-density.max(0.0)*distance.max(0.0)).exp()
}
pub fn apply_fog(color: Color, fog: Color, density: f32, distance: f32) -> Color {
    let t = volumetric_transmittance(density, distance);
    Color::rgb(color.r*t+fog.r*(1.0-t), color.g*t+fog.g*(1.0-t), color.b*t+fog.b*(1.0-t))
}
/// God-ray approx: march density samples toward light, accumulate scattering.
pub fn volumetric_scatter(samples: &[f32], step: f32, light: Color, anisotropy_g: f32, cos_theta: f32) -> Color {
    // Henyey-Greenstein phase
    let g = anisotropy_g.clamp(-0.9,0.9);
    let denom = (1.0+g*g-2.0*g*cos_theta).max(1e-6).powf(1.5);
    let phase = (1.0-g*g)/(4.0*std::f32::consts::PI*denom);
    let mut trans = 1.0f32; let mut acc = 0.0f32;
    for &d in samples {
        acc += trans * d * step * phase;
        trans *= volumetric_transmittance(d, step);
        if trans < 0.01 { break; }
    }
    Color::rgb(light.r*acc, light.g*acc, light.b*acc)
}
/// HDR sky gradient (item 84 basics): zenith/horizon/ground by direction.
pub fn hdr_sky(dir: Vec3, zenith: Color, horizon: Color, ground: Color, sun_dir: Vec3, sun: Color) -> Color {
    let t = dir.y.clamp(-1.0,1.0);
    let base = if t >= 0.0 {
        Color::rgb(horizon.r+(zenith.r-horizon.r)*t, horizon.g+(zenith.g-horizon.g)*t, horizon.b+(zenith.b-horizon.b)*t)
    } else {
        Color::rgb(horizon.r+(ground.r-horizon.r)*(-t), horizon.g+(ground.g-horizon.g)*(-t), horizon.b+(ground.b-horizon.b)*(-t))
    };
    let s = dir.dot(sun_dir).max(0.0).powf(256.0);
    Color::rgb(base.r+sun.r*s, base.g+sun.g*s, base.b+sun.b*s)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn probe() -> IrradianceProbe { IrradianceProbe{ sky: Color::rgb(0.6,0.7,1.0), ground: Color::rgb(0.3,0.2,0.1), bounce: Color::rgb(0.2,0.1,0.0), bounce_dir: Vec3::new(0.0,1.0,0.0)} }
    #[test] fn gi_up_brighter_than_down() {
        let p=probe();
        assert!(p.sample(Vec3::new(0.0,1.0,0.0)).b > p.sample(Vec3::new(0.0,-1.0,0.0)).b);
        let c=gi_lambert(Color::rgb(1.0,1.0,1.0),&p,Vec3::new(0.0,1.0,0.0));
        assert!(c.b>0.5);
    }
    #[test] fn fog_and_transmittance() {
        assert!((volumetric_transmittance(0.0,10.0)-1.0).abs()<1e-6);
        assert!(volumetric_transmittance(0.5,10.0)<0.01);
        let c=apply_fog(Color::rgb(0.0,0.0,0.0),Color::rgb(1.0,1.0,1.0),1.0,10.0);
        assert!(c.r>0.99);
    }
    #[test] fn scatter_and_sky() {
        let s=volumetric_scatter(&[0.5;20],0.5,Color::rgb(1.0,1.0,1.0),0.5,1.0);
        assert!(s.r>0.0);
        let sky=hdr_sky(Vec3::new(0.0,1.0,0.0),Color::rgb(0.2,0.4,1.0),Color::rgb(0.8,0.8,0.9),Color::rgb(0.3,0.2,0.1),Vec3::new(0.0,1.0,0.0),Color::rgb(1.0,1.0,1.0));
        assert!(sky.b>1.0); // zenith + sun disc
    }
}
