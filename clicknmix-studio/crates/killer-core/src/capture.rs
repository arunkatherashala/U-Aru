//! Capture, comp, editing, audio, virtual production, AI, USD
//! (120-list #43-45,#48,#90,#93-95,#98,#99,#101,#104,#106-111,
//! #113,#114,#118). Deterministic CPU reference implementations.
use crate::math::Vec3;

// ---------- #43 body mocap / #45 markerless / #48 cleanup ----------
#[derive(Clone,Debug)]
pub struct MarkerTrack{pub name:String,pub frames:Vec<Option<Vec3>>}
impl MarkerTrack{
 /// Fill gaps by linear interpolation (ends hold nearest).
 pub fn fill_gaps(&mut self){let n=self.frames.len();
  for i in 0..n{if self.frames[i].is_none(){
   let prev=(0..i).rev().find_map(|j|self.frames[j].map(|p|(j,p)));
   let next=(i+1..n).find_map(|j|self.frames[j].map(|p|(j,p)));
   self.frames[i]=match(prev,next){(Some((a,pa)),Some((b,pb)))=>Some(pa.lerp(pb,(i-a) as f32/(b-a) as f32)),
    (Some((_,p)),None)|(None,Some((_,p)))=>Some(p),_=>Some(Vec3::ZERO)};}}}
 pub fn positions(&self)->Vec<Vec3>{self.frames.iter().map(|f|f.unwrap_or(Vec3::ZERO)).collect()}
}
pub fn joint_angle(a:Vec3,b:Vec3,c:Vec3)->f32{ // angle at b, degrees
 let u=(a-b).normalize();let v=(c-b).normalize();u.dot(v).clamp(-1.,1.).acos().to_degrees()}
/// Markerless: triangulate-ish depth from apparent size + smooth keypoints.
pub fn markerless_depth(apparent_px:f32,real_size:f32,focal_px:f32)->f32{
 if apparent_px<=0.{0.}else{real_size*focal_px/apparent_px}}
pub fn smooth_track(points:&[Vec3],alpha:f32)->Vec<Vec3>{let a=alpha.clamp(0.,1.);
 let mut out=vec![];let mut prev:Option<Vec3>=None;
 for p in points{let s=match prev{Some(q)=>q.lerp(*p,a),None=>*p};out.push(s);prev=Some(s);}out}
/// #48 cleanup: remove spikes (median-ish), lock feet below threshold.
pub fn cleanup_track(points:&[Vec3],spike:f32)->Vec<Vec3>{let mut out=points.to_vec();
 for i in 1..out.len().saturating_sub(1){let mid=out[i-1].lerp(out[i+1],0.5);
  if (out[i]-mid).length()>spike{out[i]=mid;}}out}
pub fn foot_lock(points:&mut [Vec3],ground:f32,eps:f32){let mut locked:Option<Vec3>=None;
 for p in points.iter_mut(){if p.y<=ground+eps{match locked{Some(l)=>{p.x=l.x;p.z=l.z;p.y=ground;}
  None=>{p.y=ground;locked=Some(*p);}}}else{locked=None;}}}

// ---------- #44 facial capture ----------
/// Solve blendshape weights w minimising |B w - target| (normal equations,
/// small dense Gaussian elimination), clamped 0..1.
pub fn solve_blendshapes(basis:&[Vec<f32>],target:&[f32])->Vec<f32>{
 let n=basis.len();if n==0{return vec![];}
 let mut a=vec![vec![0f32;n+1];n];
 for i in 0..n{for j in 0..n{a[i][j]=basis[i].iter().zip(&basis[j]).map(|(x,y)|x*y).sum::<f32>()
   +if i==j{1e-6}else{0.};}
  a[i][n]=basis[i].iter().zip(target).map(|(x,y)|x*y).sum();}
 for i in 0..n{let piv=(i..n).max_by(|&x,&y|a[x][i].abs().partial_cmp(&a[y][i].abs()).unwrap()).unwrap();
  a.swap(i,piv);let d=a[i][i];if d.abs()<1e-9{continue;}
  for j in i..=n{a[i][j]/=d;}
  for k in 0..n{if k!=i{let f=a[k][i];for j in i..=n{a[k][j]-=f*a[i][j];}}}}
 (0..n).map(|i|a[i][n].clamp(0.,1.)).collect()}

// ---------- #90 distributed rendering ----------
#[derive(Clone,Debug,PartialEq)]
pub struct RenderTile{pub x:usize,pub y:usize,pub w:usize,pub h:usize,pub worker:usize}
pub fn split_tiles(w:usize,h:usize,tile:usize,workers:usize)->Vec<RenderTile>{
 let tile=tile.max(1);let workers=workers.max(1);let mut out=vec![];let mut idx=0;
 let mut y=0;while y<h{let mut x=0;while x<w{
  out.push(RenderTile{x,y,w:tile.min(w-x),h:tile.min(h-y),worker:idx%workers});
  idx+=1;x+=tile;}y+=tile;}out}
pub fn tile_checksum(px:&[f32])->u64{px.iter().fold(1469598103934665603u64,|h,v|
 (h^v.to_bits() as u64).wrapping_mul(1099511628211))}

// ---------- #93 rotoscoping / #94 motion tracking / #95 deep comp ----------
#[derive(Clone,Debug)]
pub struct RotoShape{pub keys:Vec<(f32,Vec<(f32,f32)>)>} // (time, polygon)
impl RotoShape{
 pub fn polygon_at(&self,t:f32)->Vec<(f32,f32)>{if self.keys.is_empty(){return vec![];}
  if t<=self.keys[0].0{return self.keys[0].1.clone();}
  for w in self.keys.windows(2){if t<=w[1].0{let f=(t-w[0].0)/(w[1].0-w[0].0).max(1e-6);
   return w[0].1.iter().zip(&w[1].1).map(|(a,b)|(a.0+(b.0-a.0)*f,a.1+(b.1-a.1)*f)).collect();}}
  self.keys.last().unwrap().1.clone()}
 pub fn alpha_at(&self,t:f32,x:f32,y:f32,feather:f32)->f32{
  let poly=self.polygon_at(t);if poly.len()<3{return 0.;}
  let inside=point_in_polygon(&poly,x,y);
  let d=poly.iter().enumerate().map(|(i,a)|{let b=poly[(i+1)%poly.len()];
   dist_to_segment(x,y,a.0,a.1,b.0,b.1)}).fold(f32::MAX,f32::min);
  let f=feather.max(1e-4);
  if inside{(0.5+d/f).clamp(0.,1.)}else{(0.5-d/f).clamp(0.,1.)}}
}
pub fn point_in_polygon(poly:&[(f32,f32)],x:f32,y:f32)->bool{let mut inside=false;
 let mut j=poly.len()-1;for i in 0..poly.len(){let (xi,yi)=poly[i];let (xj,yj)=poly[j];
  if (yi>y)!=(yj>y)&&x<(xj-xi)*(y-yi)/(yj-yi)+xi{inside=!inside;}j=i;}inside}
fn dist_to_segment(px:f32,py:f32,ax:f32,ay:f32,bx:f32,by:f32)->f32{
 let (dx,dy)=(bx-ax,by-ay);let l2=dx*dx+dy*dy;
 let t=if l2<1e-9{0.}else{((px-ax)*dx+(py-ay)*dy)/l2}.clamp(0.,1.);
 ((px-(ax+dx*t)).powi(2)+(py-(ay+dy*t)).powi(2)).sqrt()}
/// #94 template match (SSD) search in grayscale frame.
pub fn track_template(frame:&[f32],fw:usize,fh:usize,tmpl:&[f32],tw:usize,th:usize)->Option<(usize,usize,f32)>{
 if tw>fw||th>fh||tmpl.len()<tw*th{return None;}
 let mut best=None;let mut best_err=f32::MAX;
 for y in 0..=fh-th{for x in 0..=fw-tw{let mut e=0.;
  for ty in 0..th{for tx in 0..tw{let d=frame[(y+ty)*fw+x+tx]-tmpl[ty*tw+tx];e+=d*d;}}
  if e<best_err{best_err=e;best=Some((x,y,e));}}}best}
/// #95 deep compositing: sorted depth samples, front-to-back alpha.
#[derive(Clone,Copy,Debug)]
pub struct DeepSample{pub depth:f32,pub color:[f32;3],pub alpha:f32}
pub fn deep_composite(samples:&[DeepSample])->[f32;4]{let mut s=samples.to_vec();
 s.sort_by(|a,b|a.depth.partial_cmp(&b.depth).unwrap());
 let (mut rgb,mut trans)=([0f32;3],1f32);
 for sm in s{let a=sm.alpha.clamp(0.,1.)*trans;
  for c in 0..3{rgb[c]+=sm.color[c]*a;}trans*=1.-sm.alpha.clamp(0.,1.);}
 [rgb[0],rgb[1],rgb[2],1.-trans]}

// ---------- #98 multicam / #99 proxy / #101 HDR mastering ----------
pub fn multicam_offset(reference:&[f32],other:&[f32],max_lag:usize)->i32{
 // lag>0 means `other` is delayed vs reference.
 let mut best=0i32;let mut best_score=f32::MIN;
 for lag in -(max_lag as i32)..=max_lag as i32{let mut score=0.;let mut n=0;
  for i in 0..reference.len(){let j=i as i32+lag;
   if j>=0&&(j as usize)<other.len(){score+=reference[i]*other[j as usize];n+=1;}}
  if n>0&&score>best_score{best_score=score;best=lag;}}best}
pub fn proxy_size(w:usize,h:usize,scale:f32)->(usize,usize){
 (((w as f32*scale).round() as usize).max(1),((h as f32*scale).round() as usize).max(1))}
pub fn proxy_ladder(w:usize,h:usize)->Vec<(f32,usize,usize)>{
 [1.,0.5,0.25,0.125].iter().map(|s|{let (a,b)=proxy_size(w,h,*s);(*s,a,b)}).collect()}
/// PQ (ST 2084) encode/decode, luminance in nits (0..10000).
pub fn pq_encode(nits:f32)->f32{let y=(nits.clamp(0.,10000.)/10000.).powf(0.1593017578125);
 ((0.8359375+18.8515625*y)/(1.+18.6875*y)).powf(78.84375)}
pub fn pq_decode(pq:f32)->f32{let p=pq.clamp(0.,1.).powf(1./78.84375);
 let num=(p-0.8359375).max(0.);let den=18.8515625-18.6875*p;
 10000.*(num/den.max(1e-9)).powf(1./0.1593017578125)}
pub fn hdr_metadata(frame_nits:&[f32])->(f32,f32){ // (MaxCLL, MaxFALL-ish mean)
 (frame_nits.iter().cloned().fold(0.,f32::max),
  if frame_nits.is_empty(){0.}else{frame_nits.iter().sum::<f32>()/frame_nits.len() as f32})}

// ---------- #104 foley / #106 music / #107 surround / #108 restore ----------
pub fn foley_footstep(seed:u64,sample_rate:usize,seconds:f32)->Vec<f32>{
 let n=(sample_rate as f32*seconds) as usize;let mut s=seed.max(1);
 (0..n).map(|i|{s=s.wrapping_mul(6364136223846793005).wrapping_add(1);
  let noise=((s>>33) as f32/(1u64<<31) as f32)-1.;
  let t=i as f32/sample_rate as f32;
  noise*(-t*18.).exp()*0.8+(t*2.*std::f32::consts::PI*70.).sin()*(-t*25.).exp()*0.5}).collect()}
pub fn foley_whoosh(sample_rate:usize,seconds:f32)->Vec<f32>{
 let n=(sample_rate as f32*seconds) as usize;
 (0..n).map(|i|{let t=i as f32/n.max(1) as f32;
  (t*40.*std::f32::consts::PI*(1.+t)).sin()*(std::f32::consts::PI*t).sin()*0.6}).collect()}
pub fn beat_grid(bpm:f32,beats:usize)->Vec<f32>{let spb=60./bpm.max(1.);
 (0..beats).map(|i|i as f32*spb).collect()}
pub fn loop_crossfade(samples:&[f32],fade:usize)->Vec<f32>{let mut out=samples.to_vec();
 let f=fade.min(out.len()/2);
 for i in 0..f{let t=i as f32/f.max(1) as f32;let tail=out[out.len()-f+i];
  out[i]=out[i]*t+tail*(1.-t);}out.truncate(out.len().saturating_sub(f));out}
/// 5.1-ish gains: [L,R,C,LFE,Ls,Rs] from azimuth degrees (0=front).
pub fn surround_gains(azimuth_deg:f32,distance:f32)->[f32;6]{
 let a=azimuth_deg.to_radians();let att=1./(1.+distance.max(0.));
 let pan=a.sin();let front=a.cos().max(0.);let back=(-a.cos()).max(0.);
 let mut g=[(0.5-0.5*pan)*front,(0.5+0.5*pan)*front,front*0.8,0.3,
            (0.5-0.5*pan)*back,(0.5+0.5*pan)*back];
 for v in g.iter_mut(){*v*=att;}g}
pub fn audio_declick(samples:&[f32],threshold:f32)->Vec<f32>{let mut out=samples.to_vec();
 for i in 1..out.len().saturating_sub(1){let mid=(out[i-1]+out[i+1])*0.5;
  if (out[i]-mid).abs()>threshold{out[i]=mid;}}out}
pub fn noise_gate(samples:&[f32],threshold:f32)->Vec<f32>{
 samples.iter().map(|s|if s.abs()<threshold{0.}else{*s}).collect()}

// ---------- #109 virtual sets / #110 cam tracking / #111 LED volume ----------
pub fn virtual_set_parallax(cam:Vec3,set_depth:f32)->f32{cam.x/set_depth.max(0.1)}
/// Project world point with tracked camera (yaw/pitch degrees) -> NDC.
pub fn tracked_project(cam:Vec3,yaw_deg:f32,pitch_deg:f32,fov_deg:f32,point:Vec3)->Option<(f32,f32,f32)>{
 let d=point-cam;let (sy,cy)=(yaw_deg.to_radians().sin(),yaw_deg.to_radians().cos());
 let (sp,cp)=(pitch_deg.to_radians().sin(),pitch_deg.to_radians().cos());
 let x=d.x*cy-d.z*sy;let z0=d.x*sy+d.z*cy;
 let y=d.y*cp-z0*sp;let z=d.y*sp+z0*cp;
 if z<=0.01{return None;}
 let f=1./(fov_deg.to_radians()*0.5).tan();
 Some((x*f/z,y*f/z,z))}
#[derive(Clone,Debug)]
pub struct LedTile{pub id:usize,pub centre:Vec3,pub brightness:f32}
pub fn led_tiles_visible(tiles:&[LedTile],cam:Vec3,yaw:f32,pitch:f32,fov:f32)->Vec<usize>{
 tiles.iter().filter(|t|tracked_project(cam,yaw,pitch,fov,t.centre)
  .map(|(x,y,_)|x.abs()<=1.2&&y.abs()<=1.2).unwrap_or(false)).map(|t|t.id).collect()}

// ---------- #113 AI animation / #114 AI production ----------
pub fn ai_inbetween(a:&[f32],b:&[f32],frames:usize)->Vec<Vec<f32>>{
 (0..=frames).map(|i|{let t=i as f32/frames.max(1) as f32;
  let e=t*t*(3.-2.*t); // smoothstep ease
  a.iter().zip(b).map(|(x,y)|x+(y-x)*e).collect()}).collect()}
#[derive(Clone,Debug)]
pub struct ProdTask{pub name:String,pub days:f32,pub deps:Vec<usize>}
/// Critical-path length + earliest start per task (topological by index deps).
pub fn production_schedule(tasks:&[ProdTask])->(Vec<f32>,f32){
 let mut start=vec![0f32;tasks.len()];let mut total=0f32;
 for i in 0..tasks.len(){let s=tasks[i].deps.iter().filter(|&&d|d<tasks.len())
   .map(|&d|start[d]+tasks[d].days).fold(0.,f32::max);
  start[i]=s;total=total.max(s+tasks[i].days);}(start,total)}

// ---------- #118 OpenUSD (USDA subset) ----------
#[derive(Clone,Debug,PartialEq)]
pub struct UsdPrim{pub kind:String,pub name:String,pub translate:Vec3}
pub fn usd_export(prims:&[UsdPrim])->String{let mut s="#usda 1.0\n".to_string();
 for p in prims{s+=&format!("def {} \"{}\" {{\n    double3 xformOp:translate = ({}, {}, {})\n}}\n",
  p.kind,p.name,p.translate.x,p.translate.y,p.translate.z);}s}
pub fn usd_import(text:&str)->Vec<UsdPrim>{let mut out=vec![];let mut cur:Option<UsdPrim>=None;
 for line in text.lines(){let l=line.trim();
  if let Some(rest)=l.strip_prefix("def "){let mut it=rest.split_whitespace();
   let kind=it.next().unwrap_or("Xform").to_string();
   let name=it.next().unwrap_or("\"Prim\"").trim_matches('"').to_string();
   cur=Some(UsdPrim{kind,name,translate:Vec3::ZERO});}
  else if l.contains("xformOp:translate"){if let Some(p)=cur.as_mut(){
   let rhs=l.split("=").nth(1).unwrap_or(l);
   let nums:Vec<f32>=rhs.split(|c:char|!(c.is_ascii_digit()||c=='.'||c=='-'))
    .filter(|t|!t.is_empty()&&*t!="-").filter_map(|t|t.parse().ok()).collect();
   if nums.len()>=3{p.translate=Vec3::new(nums[0],nums[1],nums[2]);}}}
  else if l=="}"{if let Some(p)=cur.take(){out.push(p);}}}
 out}

#[cfg(test)]
mod tests{use super::*;
 #[test]fn mocap_cleanup_facial(){let mut tr=MarkerTrack{name:"hip".into(),
   frames:vec![Some(Vec3::ZERO),None,Some(Vec3::new(2.,0.,0.))]};
  tr.fill_gaps();assert!((tr.positions()[1].x-1.).abs()<1e-6);
  assert!((joint_angle(Vec3::new(1.,0.,0.),Vec3::ZERO,Vec3::new(0.,1.,0.))-90.).abs()<0.1);
  assert!(markerless_depth(100.,1.8,1000.)>17.);
  let cleaned=cleanup_track(&[Vec3::ZERO,Vec3::new(0.,10.,0.),Vec3::ZERO],1.);
  assert!(cleaned[1].y<1.);
  let mut feet=vec![Vec3::new(0.,0.,0.),Vec3::new(0.5,0.,0.),Vec3::new(1.,1.,0.)];
  foot_lock(&mut feet,0.,0.01);assert_eq!(feet[1].x,0.);
  let w=solve_blendshapes(&[vec![1.,0.],vec![0.,1.]],&[0.7,0.2]);
  assert!((w[0]-0.7).abs()<0.01&&(w[1]-0.2).abs()<0.01);}
 #[test]fn roto_track_deep_tiles(){let roto=RotoShape{keys:vec![
   (0.,vec![(0.,0.),(10.,0.),(10.,10.),(0.,10.)]),
   (1.,vec![(10.,0.),(20.,0.),(20.,10.),(10.,10.)])]};
  assert_eq!(roto.polygon_at(0.5)[0].0,5.);
  assert!(roto.alpha_at(0.,5.,5.,1.)>0.9&&roto.alpha_at(0.,50.,5.,1.)<0.1);
  let frame=vec![0.,0.,0.,0., 0.,1.,2.,0., 0.,3.,4.,0., 0.,0.,0.,0.];
  let hit=track_template(&frame,4,4,&[1.,2.,3.,4.],2,2).unwrap();
  assert_eq!((hit.0,hit.1),(1,1));
  let deep=deep_composite(&[DeepSample{depth:2.,color:[0.,0.,1.],alpha:1.},
   DeepSample{depth:1.,color:[1.,0.,0.],alpha:0.5}]);
  assert!(deep[0]>0.49&&deep[2]>0.49&&deep[3]>0.99);
  let tiles=split_tiles(100,50,32,4);assert!(tiles.iter().all(|t|t.worker<4));
  assert_eq!(tiles.iter().map(|t|t.w*t.h).sum::<usize>(),5000);}
 #[test]fn editing_audio_virtual_ai_usd(){
  let reference:Vec<f32>=(0..64).map(|i|if i==20{1.}else{0.}).collect();
  let other:Vec<f32>=(0..64).map(|i|if i==25{1.}else{0.}).collect();
  assert_eq!(multicam_offset(&reference,&other,10),5);
  assert_eq!(proxy_size(1920,1080,0.5),(960,540));assert_eq!(proxy_ladder(1920,1080).len(),4);
  assert!((pq_decode(pq_encode(1000.))-1000.).abs()<5.);
  assert_eq!(hdr_metadata(&[100.,1000.]).0,1000.);
  assert!(foley_footstep(3,8000,0.2).iter().any(|s|s.abs()>0.05));
  assert_eq!(beat_grid(120.,4),vec![0.,0.5,1.,1.5]);
  assert_eq!(loop_crossfade(&[0.,1.,2.,3.],1).len(),3);
  let g=surround_gains(0.,0.);assert!(g[2]>g[4]);
  assert!(audio_declick(&[0.,10.,0.],1.)[1].abs()<0.1);
  assert_eq!(noise_gate(&[0.01,0.5],0.1),vec![0.,0.5]);
  let proj=tracked_project(Vec3::ZERO,0.,0.,60.,Vec3::new(0.,0.,10.)).unwrap();
  assert!(proj.0.abs()<0.01&&proj.2>9.);
  let tiles=vec![LedTile{id:1,centre:Vec3::new(0.,0.,10.),brightness:1.},
   LedTile{id:2,centre:Vec3::new(0.,0.,-10.),brightness:1.}];
  assert_eq!(led_tiles_visible(&tiles,Vec3::ZERO,0.,0.,60.),vec![1]);
  let frames=ai_inbetween(&[0.],&[10.],4);assert_eq!(frames.len(),5);
  assert!((frames[2][0]-5.).abs()<0.01);
  let tasks=vec![ProdTask{name:"model".into(),days:3.,deps:vec![]},
   ProdTask{name:"anim".into(),days:2.,deps:vec![0]},
   ProdTask{name:"render".into(),days:1.,deps:vec![1]}];
  assert_eq!(production_schedule(&tasks).1,6.);
  let prims=vec![UsdPrim{kind:"Mesh".into(),name:"AppleKing".into(),translate:Vec3::new(1.,2.,3.)}];
  let back=usd_import(&usd_export(&prims));assert_eq!(back,prims);}
}
