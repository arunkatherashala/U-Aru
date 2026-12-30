//! Concept art + precision (120-list #7-11, #18, #23, #32).
//! Digital painting canvas/layers, seeded concept variants, character
//! sheets, environment/matte layers, CAD snap/dimension/tolerance,
//! anatomical proportions, digital-double point-cloud measurements.
use crate::math::Vec3;
use crate::scene::Color;

fn rng(seed:&mut u64)->f32{*seed=seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);((*seed>>33) as f32)/(1u64<<31) as f32}
fn mix(a:Color,b:Color,t:f32)->Color{Color::rgb(a.r+(b.r-a.r)*t,a.g+(b.g-a.g)*t,a.b+(b.b-a.b)*t)}

/// #7 Digital painting: RGBA canvas, soft brush strokes, layer composite.
#[derive(Clone,Debug)]
pub struct PaintCanvas{pub w:usize,pub h:usize,pub px:Vec<[f32;4]>}
impl PaintCanvas{
 pub fn new(w:usize,h:usize,bg:Color)->Self{Self{w,h,px:vec![[bg.r,bg.g,bg.b,1.0];w*h]}}
 pub fn stroke(&mut self,x0:f32,y0:f32,x1:f32,y1:f32,radius:f32,color:Color,opacity:f32){
  let steps=((x1-x0).hypot(y1-y0).ceil() as usize).max(1);
  for s in 0..=steps{let t=s as f32/steps as f32;let cx=x0+(x1-x0)*t;let cy=y0+(y1-y0)*t;
   let r=radius.max(0.5);let (xa,xb)=(((cx-r).floor() as i32).max(0),((cx+r).ceil() as i32).min(self.w as i32-1));
   let (ya,yb)=(((cy-r).floor() as i32).max(0),((cy+r).ceil() as i32).min(self.h as i32-1));
   for y in ya..=yb{for x in xa..=xb{let d=((x as f32-cx).powi(2)+(y as f32-cy).powi(2)).sqrt()/r;
    if d<1.0{let a=opacity.clamp(0.,1.)*(1.-d*d);let p=&mut self.px[y as usize*self.w+x as usize];
     p[0]+= (color.r-p[0])*a;p[1]+=(color.g-p[1])*a;p[2]+=(color.b-p[2])*a;p[3]=p[3]+(1.-p[3])*a;}}}}}
 pub fn pixel(&self,x:usize,y:usize)->[f32;4]{self.px[y.min(self.h-1)*self.w+x.min(self.w-1)]}
 pub fn composite_over(&self,top:&PaintCanvas)->PaintCanvas{let mut o=self.clone();
  for i in 0..o.px.len().min(top.px.len()){let a=top.px[i][3].clamp(0.,1.);
   for c in 0..3{o.px[i][c]=top.px[i][c]*a+o.px[i][c]*(1.-a);}o.px[i][3]=1.;}o}
 pub fn coverage(&self,bg:Color)->f32{let n=self.px.iter().filter(|p|(p[0]-bg.r).abs()+(p[1]-bg.g).abs()+(p[2]-bg.b).abs()>0.05).count();
  n as f32/self.px.len().max(1) as f32}
}

/// #8 Concept design: seeded silhouette variants + harmonious palette.
#[derive(Clone,Debug,PartialEq)]
pub struct ConceptVariant{pub seed:u64,pub proportions:[f32;4],pub palette:Vec<Color>,pub silhouette_area:f32}
pub fn concept_variants(seed:u64,count:usize,base:Color)->Vec<ConceptVariant>{
 (0..count).map(|i|{let mut s=seed.wrapping_add(i as u64*7919+1);
  let p=[0.7+rng(&mut s)*0.6,0.7+rng(&mut s)*0.6,0.7+rng(&mut s)*0.6,0.7+rng(&mut s)*0.6];
  let palette=(0..5).map(|k|mix(base,Color::rgb(rng(&mut s),rng(&mut s),rng(&mut s)),0.25+0.15*k as f32)).collect();
  ConceptVariant{seed:seed+i as u64,proportions:p,palette,silhouette_area:p.iter().product()}}).collect()}

/// #9 Character sheet: standard views layout + palette swatches.
#[derive(Clone,Debug)]
pub struct CharacterSheet{pub name:String,pub views:Vec<(String,f32,f32)>,pub palette:Vec<Color>,pub height_heads:f32}
pub fn character_sheet(name:&str,palette:Vec<Color>,height_heads:f32)->CharacterSheet{
 let views=["front","side","back","three_quarter","expression"].iter().enumerate()
  .map(|(i,v)|(v.to_string(),i as f32*0.2,0.0)).collect();
 CharacterSheet{name:name.into(),views,palette,height_heads:height_heads.clamp(2.,10.)}}

/// #10/#11 Environment concept + matte painting: depth layers, parallax.
#[derive(Clone,Debug)]
pub struct MatteLayer{pub name:String,pub depth:f32,pub color:Color,pub horizon:f32}
#[derive(Clone,Debug,Default)]
pub struct MattePainting{pub layers:Vec<MatteLayer>}
impl MattePainting{
 pub fn add(&mut self,name:&str,depth:f32,color:Color,horizon:f32){self.layers.push(MatteLayer{name:name.into(),depth:depth.max(0.1),color,horizon:horizon.clamp(0.,1.)});
  self.layers.sort_by(|a,b|b.depth.partial_cmp(&a.depth).unwrap());}
 /// Parallax offset: near layers move more with camera.
 pub fn parallax(&self,cam_x:f32)->Vec<(String,f32)>{self.layers.iter().map(|l|(l.name.clone(),cam_x/l.depth)).collect()}
 pub fn sample(&self,u:f32,v:f32)->Color{let mut c=Color::rgb(0.05,0.05,0.1);
  for l in &self.layers{let ridge=l.horizon+0.05*((u*12.0+l.depth).sin());
   if v>ridge{c=mix(c,l.color,0.85);}}c}
}
pub fn environment_concept(seed:u64)->MattePainting{let mut s=seed;let mut m=MattePainting::default();
 for (i,(name,depth)) in [("sky",100.),("mountains",40.),("forest",15.),("foreground",5.)].iter().enumerate(){
  m.add(name,*depth,Color::rgb(0.2+0.15*i as f32+rng(&mut s)*0.1,0.35,0.6-0.1*i as f32),0.35+0.13*i as f32);}m}

/// #18 CAD precision: snap, units, dimension, tolerance.
pub fn cad_snap(v:f32,grid:f32)->f32{if grid<=0.{v}else{(v/grid).round()*grid}}
pub fn cad_snap_point(p:Vec3,grid:f32)->Vec3{Vec3::new(cad_snap(p.x,grid),cad_snap(p.y,grid),cad_snap(p.z,grid))}
pub fn mm_to_units(mm:f32,units_per_meter:f32)->f32{mm/1000.*units_per_meter}
pub fn dimension(a:Vec3,b:Vec3)->f32{(b-a).length()}
pub fn within_tolerance(measured:f32,nominal:f32,tol:f32)->bool{(measured-nominal).abs()<=tol.abs()}
pub fn angle_deg(a:Vec3,b:Vec3)->f32{let d=a.normalize().dot(b.normalize()).clamp(-1.,1.);d.acos().to_degrees()}

/// #23 Anatomical sculpting: head-unit proportions + landmark heights.
pub fn anatomy_landmarks(height:f32,heads:f32)->Vec<(&'static str,f32)>{
 let h=height.max(0.01);let u=h/heads.clamp(2.,10.);
 vec![("chin",h-u),("shoulder",h-1.5*u),("nipple",h-2.*u),("navel",h-3.*u),
      ("crotch",h-4.*u),("knee",h-6.*u),("ankle",0.25*u),("ground",0.)]}
pub fn proportion_error(landmarks:&[(&str,f32)],height:f32,heads:f32)->f32{
 let ideal=anatomy_landmarks(height,heads);let mut e=0.;let mut n=0;
 for (name,y) in landmarks{if let Some((_,iy))=ideal.iter().find(|(n,_)|n==name){e+=(y-iy).abs();n+=1;}}
 if n==0{0.}else{e/n as f32}}

/// #32 Digital double: point-cloud bounds, symmetry, centroid, scale fit.
#[derive(Clone,Debug)]
pub struct DigitalDouble{pub points:Vec<Vec3>}
impl DigitalDouble{
 pub fn bounds(&self)->(Vec3,Vec3){let mut lo=Vec3::new(f32::MAX,f32::MAX,f32::MAX);
  let mut hi=Vec3::new(f32::MIN,f32::MIN,f32::MIN);
  for p in &self.points{lo=Vec3::new(lo.x.min(p.x),lo.y.min(p.y),lo.z.min(p.z));
   hi=Vec3::new(hi.x.max(p.x),hi.y.max(p.y),hi.z.max(p.z));}(lo,hi)}
 pub fn centroid(&self)->Vec3{if self.points.is_empty(){Vec3::ZERO}else{
  self.points.iter().fold(Vec3::ZERO,|a,p|a+*p)*(1./self.points.len() as f32)}}
 pub fn height(&self)->f32{let (lo,hi)=self.bounds();hi.y-lo.y}
 /// Mean |x| asymmetry about centroid plane (0 = perfectly symmetric).
 pub fn symmetry_error(&self)->f32{let c=self.centroid();if self.points.is_empty(){0.}else{
  self.points.iter().map(|p|{let mx=2.*c.x-p.x;
   self.points.iter().map(|q|(q.x-mx).abs()+(q.y-p.y).abs()+(q.z-p.z).abs())
    .fold(f32::MAX,f32::min)}).sum::<f32>()/self.points.len() as f32}}
 pub fn scaled_to_height(&self,target:f32)->DigitalDouble{let h=self.height().max(1e-6);
  let s=target/h;let c=self.centroid();
  DigitalDouble{points:self.points.iter().map(|p|c+(*p-c)*s).collect()}}
}

#[cfg(test)]
mod tests{use super::*;
 #[test]fn painting_stroke_and_layers(){let bg=Color::rgb(1.,1.,1.);
  let mut c=PaintCanvas::new(32,32,bg);c.stroke(4.,16.,28.,16.,3.,Color::rgb(1.,0.,0.),1.);
  assert!(c.coverage(bg)>0.05);assert!(c.pixel(16,16)[0]>0.9&&c.pixel(16,16)[1]<0.2);
  let mut top=PaintCanvas::new(32,32,Color::rgb(0.,0.,1.));top.px.iter_mut().for_each(|p|p[3]=0.5);
  let out=c.composite_over(&top);assert!(out.pixel(0,0)[2]>0.4);}
 #[test]fn concept_sheet_matte(){let v=concept_variants(42,4,Color::rgb(0.8,0.2,0.2));
  assert_eq!(v.len(),4);assert!(v.iter().all(|x|x.palette.len()==5&&x.silhouette_area>0.));
  assert_ne!(v[0].proportions,v[1].proportions);
  let sheet=character_sheet("AppleKing",v[0].palette.clone(),7.5);
  assert_eq!(sheet.views.len(),5);
  let m=environment_concept(7);assert_eq!(m.layers.len(),4);
  let par=m.parallax(10.);assert!(par.last().unwrap().1>par.first().unwrap().1);
  let _=m.sample(0.5,0.9);}
 #[test]fn cad_anatomy_double(){assert_eq!(cad_snap(1.26,0.25),1.25);
  assert!(within_tolerance(10.05,10.,0.1)&&!within_tolerance(10.2,10.,0.1));
  assert!((mm_to_units(1000.,1.)-1.).abs()<1e-6);
  assert!((angle_deg(Vec3::new(1.,0.,0.),Vec3::new(0.,1.,0.))-90.).abs()<0.01);
  let lm=anatomy_landmarks(1.8,7.5);assert!(proportion_error(&lm,1.8,7.5)<1e-6);
  let d=DigitalDouble{points:vec![Vec3::new(-1.,0.,0.),Vec3::new(1.,0.,0.),Vec3::new(0.,2.,0.)]};
  assert!((d.height()-2.).abs()<1e-6);assert!(d.symmetry_error()<0.7);
  assert!((d.scaled_to_height(4.).height()-4.).abs()<1e-5);}
}
