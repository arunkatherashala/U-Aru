//! Curves & NURBS (120-list #14): Bezier, Catmull-Rom, rational B-spline
//! evaluation, arc-length tables and parallel-transport frames for sweeps.
use crate::math::Vec3;

pub fn cubic_bezier(p:[Vec3;4],t:f32)->Vec3{let t=t.clamp(0.,1.);let u=1.-t;
 p[0]*(u*u*u)+p[1]*(3.*u*u*t)+p[2]*(3.*u*t*t)+p[3]*(t*t*t)}
pub fn cubic_bezier_tangent(p:[Vec3;4],t:f32)->Vec3{let t=t.clamp(0.,1.);let u=1.-t;
 ((p[1]-p[0])*(3.*u*u)+(p[2]-p[1])*(6.*u*t)+(p[3]-p[2])*(3.*t*t)).normalize()}
pub fn catmull_rom(p:[Vec3;4],t:f32)->Vec3{let t=t.clamp(0.,1.);let t2=t*t;let t3=t2*t;
 (p[1]*2.+(p[2]-p[0])*t+(p[0]*2.-p[1]*5.+p[2]*4.-p[3])*t2+(p[3]-p[0]+(p[1]-p[2])*3.)*t3)*0.5}

/// Rational B-spline (NURBS) curve with clamped uniform knots.
#[derive(Clone,Debug)]
pub struct NurbsCurve{pub points:Vec<Vec3>,pub weights:Vec<f32>,pub degree:usize}
impl NurbsCurve{
 pub fn new(points:Vec<Vec3>,weights:Vec<f32>,degree:usize)->Result<Self,String>{
  if points.len()<2{return Err("need >=2 points".into())}
  if weights.len()!=points.len(){return Err("weights must match points".into())}
  if degree==0||degree>=points.len(){return Err("degree out of range".into())}
  if weights.iter().any(|w|!w.is_finite()||*w<=0.){return Err("weights must be positive".into())}
  Ok(Self{points,weights,degree})}
 fn knots(&self)->Vec<f32>{let n=self.points.len()-1;let d=self.degree;let mut k=vec![0.;d+1];
  let inner=n-d; for i in 1..=inner{k.push(i as f32/(inner+1) as f32)} k.extend(vec![1.;d+1]);k}
 pub fn evaluate(&self,t:f32)->Vec3{
  let t=t.clamp(0.,1.); if t>=1.{return *self.points.last().unwrap()}
  let knots=self.knots();let d=self.degree;
  // Cox-de Boor basis
  let mut basis=vec![0.;self.points.len()];
  for i in 0..self.points.len(){ if t>=knots[i]&&t<knots[i+1]{basis[i]=1.}}
  for deg in 1..=d{let mut next=vec![0.;self.points.len()];
   for i in 0..self.points.len(){let mut v=0.;
    let d1=knots[i+deg]-knots[i]; if d1>1e-9{v+=(t-knots[i])/d1*basis[i]}
    if i+1<self.points.len(){let d2=knots[i+deg+1]-knots[i+1];
     if d2>1e-9{v+=(knots[i+deg+1]-t)/d2*basis[i+1]}}
    next[i]=v} basis=next}
  let mut num=Vec3::ZERO;let mut den=0.;
  for i in 0..self.points.len(){let w=basis[i]*self.weights[i];num=num+self.points[i]*w;den+=w}
  if den<1e-9{self.points[0]}else{num*(1./den)}}
 pub fn sample(&self,n:usize)->Vec<Vec3>{(0..n.max(2)).map(|i|self.evaluate(i as f32/(n.max(2)-1) as f32)).collect()}
}
pub fn arc_length(points:&[Vec3])->f32{points.windows(2).map(|w|(w[1]-w[0]).length()).sum()}
/// Resample a polyline at (near) equal arc-length spacing.
pub fn resample_equal(points:&[Vec3],count:usize)->Vec<Vec3>{
 if points.len()<2||count<2{return points.to_vec()}
 let total=arc_length(points);let mut out=vec![points[0]];let mut acc=0.;let mut target=total/(count-1) as f32;
 for w in points.windows(2){let seg=(w[1]-w[0]).length();if seg<1e-9{continue}
  while acc+seg>=target&&out.len()<count-1{let f=(target-acc)/seg;out.push(w[0].lerp(w[1],f));target+=total/(count-1) as f32}
  acc+=seg}
 out.push(*points.last().unwrap());out}
/// Parallel-transport frames (tangent, normal, binormal) avoiding twist flips.
pub fn transport_frames(points:&[Vec3])->Vec<(Vec3,Vec3,Vec3)>{
 if points.len()<2{return vec![]}
 let mut frames=Vec::new();
 let mut tangent=(points[1]-points[0]).normalize();
 let seed=if tangent.y.abs()<0.9{Vec3::Y}else{Vec3::new(1.,0.,0.)};
 let mut normal=(seed-tangent*seed.dot(tangent)).normalize();
 for i in 0..points.len(){
  let t=if i+1<points.len(){(points[i+1]-points[i]).normalize()}else{tangent};
  if t.length()>0.5{ // rotate normal minimally onto new tangent plane
   let projected=normal-t*normal.dot(t);
   normal=if projected.length()<1e-6{ // 90-degree turn: pick any perpendicular
     let seed=if t.y.abs()<0.9{Vec3::Y}else{Vec3::new(1.,0.,0.)};
     (seed-t*seed.dot(t)).normalize()}else{projected.normalize()};
   tangent=t;}
  let binormal=tangent.cross(normal).normalize();
  frames.push((tangent,normal,binormal));}
 frames}
#[cfg(test)]mod tests{use super::*;
 fn v(x:f32,y:f32,z:f32)->Vec3{Vec3::new(x,y,z)}
 #[test]fn bezier_endpoints_and_mid(){let p=[v(0.,0.,0.),v(0.,1.,0.),v(1.,1.,0.),v(1.,0.,0.)];
  assert_eq!(cubic_bezier(p,0.),p[0]);assert_eq!(cubic_bezier(p,1.),p[3]);
  assert!((cubic_bezier(p,0.5).y-0.75).abs()<1e-6)}
 #[test]fn catmull_passes_through_inner(){let p=[v(-1.,0.,0.),v(0.,0.,0.),v(1.,1.,0.),v(2.,1.,0.)];
  assert!((catmull_rom(p,0.)-p[1]).length()<1e-6);assert!((catmull_rom(p,1.)-p[2]).length()<1e-6)}
 #[test]fn nurbs_circle_quarter_and_weight_pull(){
  // rational quadratic quarter circle: middle weight cos45
  let c=NurbsCurve::new(vec![v(1.,0.,0.),v(1.,1.,0.),v(0.,1.,0.)],vec![1.,0.70710678,1.],2).unwrap();
  for p in c.sample(9){assert!((p.length()-1.).abs()<1e-4,"r={}",p.length())}
  let heavy=NurbsCurve::new(vec![v(0.,0.,0.),v(1.,1.,0.),v(2.,0.,0.)],vec![1.,10.,1.],2).unwrap();
  assert!(heavy.evaluate(0.5).y>0.8)}
 #[test]fn nurbs_validation(){assert!(NurbsCurve::new(vec![v(0.,0.,0.)],vec![1.],1).is_err());
  assert!(NurbsCurve::new(vec![v(0.,0.,0.),v(1.,0.,0.)],vec![1.,0.],1).is_err())}
 #[test]fn resample_and_frames(){let pts=vec![v(0.,0.,0.),v(1.,0.,0.),v(1.,1.,0.),v(1.,1.,1.)];
  let r=resample_equal(&pts,7);assert_eq!(r.len(),7);
  let f=transport_frames(&pts);assert_eq!(f.len(),4);
  for (t,n,b) in f{assert!(t.dot(n).abs()<1e-4);assert!((b.length()-1.).abs()<1e-4)}}
}
