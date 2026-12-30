//! Story production (120-list #1 scriptwriting, #4 animatics,
//! #6 continuity tracking, #12 reference boards). Plain-text screenplay
//! parsing (INT./EXT. headings, CHARACTER dialogue), animatic timing from
//! shot durations, continuity checks across shots, reference-board data.
use std::collections::BTreeMap;

#[derive(Clone,Debug,PartialEq)]
pub enum ScriptLine{SceneHeading(String),Action(String),
 Dialogue{character:String,text:String},Transition(String)}
#[derive(Clone,Debug,PartialEq)]
pub struct Scene{pub heading:String,pub lines:Vec<ScriptLine>}
#[derive(Clone,Debug,Default)]
pub struct Screenplay{pub title:String,pub scenes:Vec<Scene>}
impl Screenplay{
 pub fn characters(&self)->Vec<String>{let mut v:Vec<String>=vec![];
  for s in &self.scenes{for l in &s.lines{
   if let ScriptLine::Dialogue{character,..}=l{
    if !v.contains(character){v.push(character.clone())}}}}v}
 pub fn dialogue_words(&self)->usize{self.scenes.iter().flat_map(|s|&s.lines)
  .map(|l|if let ScriptLine::Dialogue{text,..}=l{text.split_whitespace().count()}else{0}).sum()}
 /// Rough screen time: ~150 dialogue words/minute + 2s per action line.
 pub fn estimated_minutes(&self)->f32{let actions=self.scenes.iter()
  .flat_map(|s|&s.lines).filter(|l|matches!(l,ScriptLine::Action(_))).count();
  self.dialogue_words() as f32/150.+actions as f32*2./60.}
}
fn is_heading(s:&str)->bool{let u=s.to_uppercase();
 u.starts_with("INT.")||u.starts_with("EXT.")||u.starts_with("INT/EXT")}
fn is_character(s:&str)->bool{!s.is_empty()&&s.len()<=40
 &&s.chars().all(|c|c.is_uppercase()||c.is_ascii_digit()||" .'-()".contains(c))
 &&s.chars().any(|c|c.is_alphabetic())}
pub fn parse_screenplay(text:&str)->Screenplay{
 let mut sp=Screenplay::default();let mut pending_char:Option<String>=None;
 for raw in text.lines(){let line=raw.trim();
  if line.is_empty(){pending_char=None;continue}
  if sp.title.is_empty()&&sp.scenes.is_empty()&&line.to_uppercase().starts_with("TITLE:"){
   sp.title=line[6..].trim().to_string();continue}
  if is_heading(line){sp.scenes.push(Scene{heading:line.to_string(),lines:vec![]});
   pending_char=None;continue}
  if sp.scenes.is_empty(){sp.scenes.push(Scene{heading:"UNTITLED".into(),lines:vec![]})}
  let scene=sp.scenes.last_mut().unwrap();
  if line.ends_with("TO:")&&is_character(line){
   scene.lines.push(ScriptLine::Transition(line.to_string()));pending_char=None}
  else if let Some(ch)=pending_char.take(){
   scene.lines.push(ScriptLine::Dialogue{character:ch,text:line.to_string()})}
  else if is_character(line){pending_char=Some(line.trim_end_matches("(CONT'D)").trim().to_string())}
  else{scene.lines.push(ScriptLine::Action(line.to_string()))}}
 sp}

/// Animatic: timed storyboard panels -> total runtime + panel at time t.
#[derive(Clone,Debug)]
pub struct AnimaticPanel{pub shot:String,pub duration_secs:f32,pub note:String}
#[derive(Clone,Debug,Default)]
pub struct Animatic{pub panels:Vec<AnimaticPanel>}
impl Animatic{
 pub fn total_secs(&self)->f32{self.panels.iter().map(|p|p.duration_secs.max(0.)).sum()}
 pub fn panel_at(&self,t:f32)->Option<(usize,&AnimaticPanel)>{
  let mut acc=0.;for (i,p) in self.panels.iter().enumerate(){
   if t<acc+p.duration_secs{return Some((i,p))}acc+=p.duration_secs}None}
 pub fn from_screenplay(sp:&Screenplay,secs_per_scene:f32)->Self{
  Self{panels:sp.scenes.iter().enumerate().map(|(i,s)|AnimaticPanel{
   shot:format!("SC{:02}",i+1),duration_secs:secs_per_scene,note:s.heading.clone()}).collect()}}
}

/// Continuity: track prop/character state per shot, flag unexplained changes.
#[derive(Clone,Debug,Default)]
pub struct ContinuityTracker{pub shots:Vec<BTreeMap<String,String>>}
impl ContinuityTracker{
 pub fn add_shot(&mut self,state:BTreeMap<String,String>){self.shots.push(state)}
 /// Items whose state changed between consecutive shots without being
 /// listed in `explained` (e.g. "apple_king.cape" changed on purpose).
 pub fn unexplained_changes(&self,explained:&[&str])->Vec<(usize,String,String,String)>{
  let mut out=vec![];
  for i in 1..self.shots.len(){for (k,v) in &self.shots[i]{
   if let Some(prev)=self.shots[i-1].get(k){
    if prev!=v&&!explained.contains(&k.as_str()){
     out.push((i,k.clone(),prev.clone(),v.clone()))}}}}
  out}
}

/// Reference board: grouped references with tags (concept/mood/character...).
#[derive(Clone,Debug,Default)]
pub struct ReferenceBoard{pub items:Vec<(String,String,Vec<String>)>} // title,path,tags
impl ReferenceBoard{
 pub fn add(&mut self,title:&str,path:&str,tags:&[&str]){
  self.items.push((title.into(),path.into(),tags.iter().map(|s|s.to_string()).collect()))}
 pub fn by_tag(&self,tag:&str)->Vec<&str>{self.items.iter()
  .filter(|(_,_,t)|t.iter().any(|x|x==tag)).map(|(t,_,_)|t.as_str()).collect()}
 pub fn tags(&self)->Vec<String>{let mut v:Vec<String>=vec![];
  for (_,_,t) in &self.items{for x in t{if !v.contains(x){v.push(x.clone())}}}v}
}
#[cfg(test)]mod tests{use super::*;
 const SCRIPT:&str="TITLE: Fruit Wars\n\nINT. CASTLE - NIGHT\nApple King enters.\nAPPLE KING\nWe fight at dawn.\nCUT TO:\nEXT. BATTLEFIELD - DAWN\nDark King waits.\nDARK KING\nCome, little king.\nAPPLE KING\nFor the kingdom!\n";
 #[test]fn parse_script(){let sp=parse_screenplay(SCRIPT);
  assert_eq!(sp.title,"Fruit Wars");assert_eq!(sp.scenes.len(),2);
  assert_eq!(sp.characters(),vec!["APPLE KING","DARK KING"]);
  assert!(sp.dialogue_words()>=8);assert!(sp.estimated_minutes()>0.)}
 #[test]fn animatic_timing(){let sp=parse_screenplay(SCRIPT);
  let a=Animatic::from_screenplay(&sp,30.);
  assert_eq!(a.total_secs(),60.);assert_eq!(a.panel_at(45.).unwrap().0,1);
  assert!(a.panel_at(61.).is_none())}
 #[test]fn continuity_flags(){let mut c=ContinuityTracker::default();
  c.add_shot([("cape".into(),"red".into()),("sword".into(),"held".into())].into());
  c.add_shot([("cape".into(),"blue".into()),("sword".into(),"held".into())].into());
  assert_eq!(c.unexplained_changes(&[]).len(),1);
  assert_eq!(c.unexplained_changes(&["cape"]).len(),0)}
 #[test]fn reference_board(){let mut b=ReferenceBoard::default();
  b.add("Castle mood","refs/castle.png",&["environment","mood"]);
  b.add("Apple King sheet","refs/apple.png",&["character"]);
  assert_eq!(b.by_tag("character"),vec!["Apple King sheet"]);
  assert_eq!(b.tags().len(),3)}
}
