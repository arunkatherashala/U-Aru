//! Fluids basics (items 63,65,70): SPH particles + heightfield ocean waves.
use crate::math::Vec3;

#[derive(Clone, Debug)]
pub struct SphParticle { pub pos: Vec3, pub vel: Vec3, pub density: f32 }
#[derive(Clone, Debug)]
pub struct SphFluid { pub particles: Vec<SphParticle>, pub rest_density: f32, pub stiffness: f32, pub viscosity: f32, pub radius: f32, pub bounds_min: Vec3, pub bounds_max: Vec3 }
impl SphFluid {
    pub fn new_box(count: usize, min: Vec3, max: Vec3) -> Self {
        let mut particles = Vec::new();
        let side = (count as f32).cbrt().ceil() as usize;
        for i in 0..count {
            let x=i%side; let y=(i/side)%side; let z=i/(side*side);
            let f=|a:f32,b:f32,n:usize| a+(b-a)*(n as f32+0.5)/side as f32;
            particles.push(SphParticle{ pos: Vec3::new(f(min.x,max.x,x),f(min.y,max.y,y),f(min.z,max.z,z)), vel: Vec3::new(0.0,0.0,0.0), density: 1.0 });
        }
        Self{ particles, rest_density:1.0, stiffness:50.0, viscosity:0.1, radius:0.35, bounds_min:min, bounds_max:max }
    }
    fn kernel(&self, d: f32) -> f32 { let h=self.radius; if d>=h {0.0} else { let x=1.0-(d/h)*(d/h); x*x } }
    pub fn step(&mut self, dt: f32, gravity: f32) {
        let n=self.particles.len();
        // density
        for i in 0..n {
            let mut rho=0.0;
            for j in 0..n { let d=(self.particles[i].pos-self.particles[j].pos).length(); rho+=self.kernel(d); }
            self.particles[i].density=rho;
        }
        let mut forces=vec![Vec3::new(0.0,-gravity,0.0); n];
        for i in 0..n { for j in 0..n { if i==j {continue;}
            let diff=self.particles[i].pos-self.particles[j].pos; let d=diff.length();
            if d>1e-6 && d<self.radius {
                let pi=self.stiffness*(self.particles[i].density-self.rest_density);
                let pj=self.stiffness*(self.particles[j].density-self.rest_density);
                let f=diff*(1.0/d)*((pi+pj)*0.5*self.kernel(d));
                forces[i]=forces[i]+f;
                forces[i]=forces[i]+(self.particles[j].vel-self.particles[i].vel)*(self.viscosity*self.kernel(d));
            }
        }}
        for i in 0..n {
            self.particles[i].vel=self.particles[i].vel+forces[i]*dt;
            self.particles[i].pos=self.particles[i].pos+self.particles[i].vel*dt;
            // bounds collide (tank)
            let p=&mut self.particles[i];
            for (axis,min,max) in [(0,self.bounds_min.x,self.bounds_max.x),(1,self.bounds_min.y,self.bounds_max.y),(2,self.bounds_min.z,self.bounds_max.z)] {
                let (v,vel)=match axis{0=>(&mut p.pos.x,&mut p.vel.x),1=>(&mut p.pos.y,&mut p.vel.y),_=> (&mut p.pos.z,&mut p.vel.z)};
                if *v<min {*v=min; *vel=vel.abs()*0.3;} if *v>max {*v=max; *vel=-vel.abs()*0.3;}
            }
        }
    }
    pub fn avg_height(&self) -> f32 { self.particles.iter().map(|p|p.pos.y).sum::<f32>()/self.particles.len().max(1) as f32 }
    pub fn all_finite(&self) -> bool { self.particles.iter().all(|p| p.pos.x.is_finite()&&p.pos.y.is_finite()&&p.pos.z.is_finite()) }
}

/// Ocean heightfield: sum of Gerstner-lite sine waves (item 70 basics).
pub fn ocean_height(x: f32, z: f32, t: f32) -> f32 {
    0.25*(x*0.8+t*1.2).sin() + 0.18*(z*1.1-t*0.9).sin() + 0.10*((x+z)*0.5+t*2.0).sin()
}
pub fn ocean_normal(x: f32, z: f32, t: f32) -> Vec3 {
    let e=0.1;
    let dx=ocean_height(x+e,z,t)-ocean_height(x-e,z,t);
    let dz=ocean_height(x,z+e,t)-ocean_height(x,z-e,t);
    Vec3::new(-dx,2.0*e,-dz).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sph_settles_in_tank() {
        let mut f=SphFluid::new_box(64,Vec3::new(-1.0,0.0,-1.0),Vec3::new(1.0,2.0,1.0));
        for _ in 0..120 { f.step(1.0/120.0,9.8); }
        assert!(f.all_finite());
        assert!(f.particles.iter().all(|p| p.pos.y>=-0.01 && p.pos.y<=2.01));
        assert!(f.avg_height()<1.6);
    }
    #[test] fn ocean_waves_move() {
        assert_ne!(ocean_height(0.0,0.0,0.0), ocean_height(0.0,0.0,1.0));
        let n=ocean_normal(0.5,0.5,0.0);
        assert!((n.length()-1.0).abs()<1e-4); assert!(n.y>0.0);
    }
}
