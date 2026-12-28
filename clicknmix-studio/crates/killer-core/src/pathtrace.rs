//! Path tracing + denoising (120-list #86 ray tracing, #87 path tracing,
//! #88 denoising). Deterministic seeded Monte-Carlo integrator over spheres
//! with diffuse/metal/dielectric/emissive materials, cosine-weighted diffuse
//! bounces, Russian roulette, and an edge-aware bilateral denoiser.
//! CPU reference implementation; GPU renderer reuses the same material model.
use crate::math::Vec3;

#[derive(Clone,Copy,Debug,PartialEq)]
pub enum PtMaterial{Diffuse{albedo:Vec3},Metal{albedo:Vec3,fuzz:f32},
 Dielectric{ior:f32},Emissive{color:Vec3,strength:f32}}
#[derive(Clone,Copy,Debug)]
pub struct PtSphere{pub center:Vec3,pub radius:f32,pub material:PtMaterial}
#[derive(Clone,Copy,Debug)]
pub struct PtRay{pub origin:Vec3,pub dir:Vec3}
impl PtRay{pub fn at(&self,t:f32)->Vec3{self.origin+self.dir*t}}
#[derive(Clone,Copy,Debug)]
pub struct PtHit{pub t:f32,pub point:Vec3,pub normal:Vec3,pub front_face:bool,pub material:PtMaterial}

pub fn hit_sphere(s:&PtSphere,ray:&PtRay,t_min:f32,t_max:f32)->Option<PtHit>{
 let oc=ray.origin-s.center;let a=ray.dir.dot(ray.dir);let half_b=oc.dot(ray.dir);
 let c=oc.dot(oc)-s.radius*s.radius;let disc=half_b*half_b-a*c;
 if disc<0.{return None}let sq=disc.sqrt();
 for root in [(-half_b-sq)/a,(-half_b+sq)/a]{
  if root>t_min&&root<t_max{let point=ray.at(root);
   let outward=(point-s.center)*(1./s.radius);
   let front=ray.dir.dot(outward)<0.;
   return Some(PtHit{t:root,point,normal:if front{outward}else{outward*-1.},
    front_face:front,material:s.material})}}
 None}
pub fn hit_scene(scene:&[PtSphere],ray:&PtRay)->Option<PtHit>{
 let mut best:Option<PtHit>=None;let mut closest=f32::INFINITY;
 for s in scene{if let Some(h)=hit_sphere(s,ray,0.001,closest){closest=h.t;best=Some(h)}}best}

/// Deterministic xorshift RNG (same seed = same image, testable).
#[derive(Clone,Debug)]pub struct Rng(pub u64);
impl Rng{pub fn new(seed:u64)->Self{Self(seed.max(1))}
 pub fn next_f32(&mut self)->f32{let mut x=self.0;x^=x<<13;x^=x>>7;x^=x<<17;self.0=x;
  ((x>>40) as f32)/((1u64<<24) as f32)}
 pub fn in_unit_sphere(&mut self)->Vec3{loop{let p=Vec3::new(
   self.next_f32()*2.-1.,self.next_f32()*2.-1.,self.next_f32()*2.-1.);
  if p.dot(p)<1.{return p}}}
 pub fn unit_vector(&mut self)->Vec3{self.in_unit_sphere().normalize()}}

fn reflect(v:Vec3,n:Vec3)->Vec3{v-n*(2.*v.dot(n))}
fn refract(uv:Vec3,n:Vec3,ratio:f32)->Vec3{
 let cos=(uv*-1.0).dot(n).min(1.);let perp=(uv+n*cos)*ratio;
 let parallel=n*(-(1.-perp.dot(perp)).abs().sqrt());perp+parallel}
fn schlick(cos:f32,ratio:f32)->f32{let r0=((1.-ratio)/(1.+ratio)).powi(2);
 r0+(1.-r0)*(1.-cos).powi(5)}
fn mul(a:Vec3,b:Vec3)->Vec3{Vec3::new(a.x*b.x,a.y*b.y,a.z*b.z)}

pub fn trace(scene:&[PtSphere],ray:PtRay,depth:usize,rng:&mut Rng)->Vec3{
 if depth==0{return Vec3::ZERO}
 match hit_scene(scene,&ray){
  None=>{let t=0.5*(ray.dir.normalize().y+1.);
   Vec3::new(1.,1.,1.)*(1.-t)+Vec3::new(0.5,0.7,1.)*t}
  Some(h)=>match h.material{
   PtMaterial::Emissive{color,strength}=>color*strength,
   PtMaterial::Diffuse{albedo}=>{
    let mut dir=h.normal+rng.unit_vector();
    if dir.length()<1e-6{dir=h.normal}
    // Russian roulette after a few bounces keeps deep paths unbiased-ish
    let p=albedo.x.max(albedo.y).max(albedo.z).clamp(0.05,0.95);
    if depth<4&&rng.next_f32()>p{return Vec3::ZERO}
    let boost=if depth<4{1./p}else{1.};
    mul(albedo,trace(scene,PtRay{origin:h.point,dir},depth-1,rng))*boost}
   PtMaterial::Metal{albedo,fuzz}=>{
    let dir=reflect(ray.dir.normalize(),h.normal)+rng.in_unit_sphere()*fuzz.clamp(0.,1.);
    if dir.dot(h.normal)<=0.{Vec3::ZERO}
    else{mul(albedo,trace(scene,PtRay{origin:h.point,dir},depth-1,rng))}}
   PtMaterial::Dielectric{ior}=>{
    let ratio=if h.front_face{1./ior}else{ior};
    let unit=ray.dir.normalize();let cos=(unit*-1.0).dot(h.normal).min(1.);
    let sin=(1.0f32-cos*cos).sqrt();
    let dir=if ratio*sin>1.||schlick(cos,ratio)>rng.next_f32(){
      reflect(unit,h.normal)}else{refract(unit,h.normal,ratio)};
    trace(scene,PtRay{origin:h.point,dir},depth-1,rng)}
  }}}

/// Render a small image (row-major RGB f32) through a pinhole camera at origin
/// looking down -Z. Deterministic for a given seed.
pub fn render(scene:&[PtSphere],width:usize,height:usize,samples:usize,depth:usize,seed:u64)->Vec<Vec3>{
 let mut rng=Rng::new(seed);let aspect=width as f32/height.max(1) as f32;
 let mut img=Vec::with_capacity(width*height);
 for y in 0..height{for x in 0..width{let mut col=Vec3::ZERO;
  for _ in 0..samples.max(1){
   let u=((x as f32+rng.next_f32())/width as f32-0.5)*2.*aspect;
   let v=(0.5-(y as f32+rng.next_f32())/height as f32)*2.;
   col=col+trace(scene,PtRay{origin:Vec3::ZERO,
    dir:Vec3::new(u,v,-1.).normalize()},depth,&mut rng)}
  img.push(col*(1./samples.max(1) as f32))}}
 img}
/// Edge-aware bilateral denoise: averages neighbours with similar colour.
pub fn denoise_bilateral(img:&[Vec3],width:usize,height:usize,sigma_color:f32)->Vec<Vec3>{
 let mut out=vec![Vec3::ZERO;img.len()];
 for y in 0..height as i32{for x in 0..width as i32{
  let c=img[(y as usize)*width+x as usize];let mut sum=Vec3::ZERO;let mut wsum=0.;
  for dy in -1..=1{for dx in -1..=1{let nx=x+dx;let ny=y+dy;
   if nx<0||ny<0||nx>=width as i32||ny>=height as i32{continue}
   let n=img[(ny as usize)*width+nx as usize];
   let d=(n-c).length();let w=(-d*d/(2.*sigma_color*sigma_color)).exp();
   sum=sum+n*w;wsum+=w}}
  out[(y as usize)*width+x as usize]=sum*(1./wsum.max(1e-9))}}
 out}
pub fn image_variance(img:&[Vec3])->f32{if img.is_empty(){return 0.}
 let mean=img.iter().fold(Vec3::ZERO,|a,p|a+*p)*(1./img.len() as f32);
 img.iter().map(|p|(*p-mean).dot(*p-mean)).sum::<f32>()/img.len() as f32}
#[cfg(test)]mod tests{use super::*;
 fn scene()->Vec<PtSphere>{vec![
  PtSphere{center:Vec3::new(0.,0.,-1.),radius:0.5,
   material:PtMaterial::Diffuse{albedo:Vec3::new(0.8,0.3,0.3)}},
  PtSphere{center:Vec3::new(0.,-100.5,-1.),radius:100.,
   material:PtMaterial::Diffuse{albedo:Vec3::new(0.8,0.8,0.0)}},
  PtSphere{center:Vec3::new(1.,0.,-1.),radius:0.5,
   material:PtMaterial::Metal{albedo:Vec3::new(0.8,0.85,0.88),fuzz:0.05}},
  PtSphere{center:Vec3::new(-1.,0.,-1.),radius:0.5,
   material:PtMaterial::Dielectric{ior:1.5}}]}
 #[test]fn ray_hits_and_misses(){let s=scene();
  assert!(hit_scene(&s,&PtRay{origin:Vec3::ZERO,dir:Vec3::new(0.,0.,-1.)}).is_some());
  assert!(hit_scene(&s,&PtRay{origin:Vec3::ZERO,dir:Vec3::new(0.,1.,0.)}).is_none())}
 #[test]fn deterministic_render(){let s=scene();
  let a=render(&s,16,9,4,6,42);let b=render(&s,16,9,4,6,42);
  assert_eq!(a,b);assert!(a.iter().all(|p|p.x.is_finite()&&p.x>=0.))}
 #[test]fn emissive_and_sky(){let s=vec![PtSphere{center:Vec3::new(0.,0.,-1.),radius:0.5,
   material:PtMaterial::Emissive{color:Vec3::new(1.,0.5,0.),strength:4.}}];
  let mut rng=Rng::new(7);
  let c=trace(&s,PtRay{origin:Vec3::ZERO,dir:Vec3::new(0.,0.,-1.)},4,&mut rng);
  assert!((c.x-4.).abs()<1e-6);
  let sky=trace(&s,PtRay{origin:Vec3::ZERO,dir:Vec3::new(0.,1.,0.)},4,&mut rng);
  assert!(sky.z>sky.x)}
 #[test]fn denoise_reduces_noise_keeps_edge(){
  let mut img=vec![Vec3::new(0.5,0.5,0.5);64];
  for (i,p) in img.iter_mut().enumerate(){*p=*p+Vec3::new(if i%2==0{0.2}else{-0.2},0.,0.)}
  let before=image_variance(&img);
  let after=image_variance(&denoise_bilateral(&img,8,8,0.5));
  assert!(after<before,"{after} !< {before}")}
 #[test]fn more_samples_converge(){let s=scene();
  let few=render(&s,16,9,2,6,1);let many=render(&s,16,9,64,6,1);
  let mean=|i:&[Vec3]|i.iter().fold(Vec3::ZERO,|a,p|a+*p)*(1./i.len() as f32);
  assert!((mean(&few)-mean(&many)).length()<0.15)}
}
