//! Accessibility
use std::collections::HashMap;
#[derive(Debug,Clone,Copy,PartialEq)]
pub enum ContrastLevel{AA,AAA}
impl ContrastLevel{pub fn min_ratio(&self)->f32{match self{ContrastLevel::AA=>4.5,ContrastLevel::AAA=>7.0}}}
#[derive(Debug,Clone)]
pub struct ColorBlindMode{pub name:String,pub filter_id:String}
impl ColorBlindMode{
    pub fn new(n:&str,f:&str)->Self{ColorBlindMode{name:n.to_string(),filter_id:f.to_string()}}
    pub fn protanopia()->Self{ColorBlindMode::new("Protanopia","protanopia")}
    pub fn deuteranopia()->Self{ColorBlindMode::new("Deuteranopia","deuteranopia")}
    pub fn tritanopia()->Self{ColorBlindMode::new("Tritanopia","tritanopia")}
    pub fn achromatomalopia()->Self{ColorBlindMode::new("Achromatomalopia","achromatomalopia")}
}
#[derive(Debug,Clone)]
pub struct AccessibilitySettings{pub high_contrast:bool,pub reduce_motion:bool,pub large_text:bool,pub color_blind_mode:Option<ColorBlindMode>,pub screen_reader_enabled:bool,pub focus_indicators:bool,pub keyboard_navigation:bool}
impl AccessibilitySettings{
    pub fn new()->Self{AccessibilitySettings{high_contrast:false,reduce_motion:false,large_text:false,color_blind_mode:None,screen_reader_enabled:false,focus_indicators:true,keyboard_navigation:true}}
    pub fn with_high_contrast(mut self,e:bool)->Self{self.high_contrast=e;self}
    pub fn with_reduce_motion(mut self,e:bool)->Self{self.reduce_motion=e;self}
    pub fn with_large_text(mut self,e:bool)->Self{self.large_text=e;self}
    pub fn with_color_blind_mode(mut self,m:Option<ColorBlindMode>)->Self{self.color_blind_mode=m;self}
    pub fn with_screen_reader(mut self,e:bool)->Self{self.screen_reader_enabled=e;self}
    pub fn get_text_scale(&self)->f32{if self.large_text{1.5}else{1.0}}
    pub fn get_animation_speed(&self)->f32{if self.reduce_motion{0.5}else{1.0}}
    pub fn has_any_enabled(&self)->bool{self.high_contrast||self.reduce_motion||self.large_text||self.color_blind_mode.is_some()||self.screen_reader_enabled}
}
impl Default for AccessibilitySettings{fn default()->Self{Self::new()}}
pub struct ContrastChecker;
impl ContrastChecker{
    pub fn calculate_luminance(r:u8,g:u8,b:u8)->f32{let r=(r as f32)/255.0;let g=(g as f32)/255.0;let b=(b as f32)/255.0;let r=if r<=0.03928{r/12.92}else{((r+0.055)/1.055).powf(2.4)};let g=if g<=0.03928{g/12.92}else{((g+0.055)/1.055).powf(2.4)};let b=if b<=0.03928{b/12.92}else{((b+0.055)/1.055).powf(2.4)};0.2126*r+0.7152*g+0.0722*b}
    pub fn calculate_contrast(r1:u8,g1:u8,b1:u8,r2:u8,g2:u8,b2:u8)->f32{let l1=Self::calculate_luminance(r1,g1,b1);let l2=Self::calculate_luminance(r2,g2,b2);let li=l1.max(l2);let da=l1.min(l2);(li+0.05)/(da+0.05)}
    pub fn meets_level(r1:u8,g1:u8,b1:u8,r2:u8,g2:u8,b2:u8,lv:ContrastLevel)->bool{let r=Self::calculate_contrast(r1,g1,b1,r2,g2,b2);r>=lv.min_ratio()}
}
pub struct AccessibilityValidator{rules:HashMap<String,bool>}
impl AccessibilityValidator{
    pub fn new()->Self{AccessibilityValidator{rules:HashMap::new()}}
    pub fn add_rule(&mut self,n:&str,s:bool){self.rules.insert(n.to_string(),s);}
    pub fn validate_all(&self)->bool{self.rules.values().all(|&v|v)}
    pub fn get_violations(&self)->Vec<String>{self.rules.iter().filter(|(_,&s)|!s).map(|(n,_)|n.clone()).collect()}
    pub fn violation_count(&self)->usize{self.get_violations().len()}
}
impl Default for AccessibilityValidator{fn default()->Self{Self::new()}}
#[cfg(test)]mod tests{use super::*;
    #[test]fn ac01(){assert_eq!(ContrastLevel::AA.min_ratio(),4.5);}
    #[test]fn ac02(){assert_eq!(ContrastLevel::AAA.min_ratio(),7.0);}
    #[test]fn ac03(){let m=ColorBlindMode::protanopia();assert_eq!(m.name,"Protanopia");}
    #[test]fn ac04(){let m=ColorBlindMode::deuteranopia();assert_eq!(m.name,"Deuteranopia");}
    #[test]fn ac05(){let m=ColorBlindMode::tritanopia();assert_eq!(m.name,"Tritanopia");}
    #[test]fn ac06(){let m=ColorBlindMode::achromatomalopia();assert_eq!(m.name,"Achromatomalopia");}
    #[test]fn ac07(){let m=ColorBlindMode::new("C","cf");assert_eq!(m.name,"C");}
    #[test]fn ac08(){let s=AccessibilitySettings::new();assert!(!s.high_contrast);assert!(s.focus_indicators);}
    #[test]fn ac09(){let s=AccessibilitySettings::new().with_high_contrast(true);assert!(s.high_contrast);}
    #[test]fn ac10(){let s=AccessibilitySettings::new().with_reduce_motion(true);assert!(s.reduce_motion);}
    #[test]fn ac11(){let s=AccessibilitySettings::new().with_large_text(true);assert!(s.large_text);}
    #[test]fn ac12(){let m=ColorBlindMode::protanopia();let s=AccessibilitySettings::new().with_color_blind_mode(Some(m));assert!(s.color_blind_mode.is_some());}
    #[test]fn ac13(){let s=AccessibilitySettings::new().with_screen_reader(true);assert!(s.screen_reader_enabled);}
    #[test]fn ac14(){let s=AccessibilitySettings::new();assert_eq!(s.get_text_scale(),1.0);}
    #[test]fn ac15(){let s=AccessibilitySettings::new().with_large_text(true);assert_eq!(s.get_text_scale(),1.5);}
    #[test]fn ac16(){let s=AccessibilitySettings::new();assert_eq!(s.get_animation_speed(),1.0);}
    #[test]fn ac17(){let s=AccessibilitySettings::new().with_reduce_motion(true);assert_eq!(s.get_animation_speed(),0.5);}
    #[test]fn ac18(){let s=AccessibilitySettings::new();assert!(!s.has_any_enabled());}
    #[test]fn ac19(){let s=AccessibilitySettings::new().with_large_text(true);assert!(s.has_any_enabled());}
    #[test]fn ac20(){let s=AccessibilitySettings::new().with_high_contrast(true).with_reduce_motion(true);assert!(s.high_contrast);assert!(s.reduce_motion);}
    #[test]fn ac21(){let r=ContrastChecker::calculate_contrast(255,255,255,0,0,0);assert!(r>20.0);}
    #[test]fn ac22(){let r=ContrastChecker::calculate_contrast(100,100,100,100,100,100);assert!(r<1.1);}
    #[test]fn ac23(){let l=ContrastChecker::calculate_luminance(255,255,255);assert_eq!(l,1.0);}
    #[test]fn ac24(){let l=ContrastChecker::calculate_luminance(0,0,0);assert_eq!(l,0.0);}
    #[test]fn ac25(){let m=ContrastChecker::meets_level(255,255,255,0,0,0,ContrastLevel::AA);assert!(m);}
    #[test]fn ac26(){let m=ContrastChecker::meets_level(255,255,255,0,0,0,ContrastLevel::AAA);assert!(m);}
    #[test]fn ac27(){let v=AccessibilityValidator::new();assert_eq!(v.violation_count(),0);}
    #[test]fn ac28(){let mut v=AccessibilityValidator::new();v.add_rule("c",true);assert_eq!(v.violation_count(),0);}
    #[test]fn ac29(){let mut v=AccessibilityValidator::new();v.add_rule("c",false);assert_eq!(v.violation_count(),1);}
    #[test]fn ac30(){let mut v=AccessibilityValidator::new();v.add_rule("c",true);v.add_rule("f",true);assert!(v.validate_all());}
    #[test]fn ac31(){let mut v=AccessibilityValidator::new();v.add_rule("c",true);v.add_rule("f",false);assert!(!v.validate_all());}
    #[test]fn ac32(){let mut v=AccessibilityValidator::new();v.add_rule("c",false);v.add_rule("f",false);v.add_rule("k",true);assert_eq!(v.get_violations().len(),2);}
    #[test]fn ac33(){let s=AccessibilitySettings::default();assert!(!s.high_contrast);}
    #[test]fn ac34(){let v=AccessibilityValidator::default();assert!(v.validate_all());}
    #[test]fn ac35(){let m1=ColorBlindMode::protanopia();let m2=m1.clone();assert_eq!(m1.name,m2.name);}
    #[test]fn ac36(){let s1=AccessibilitySettings::new().with_large_text(true);let s2=s1.clone();assert_eq!(s1.large_text,s2.large_text);}
    #[test]fn ac37(){let r1=ContrastChecker::calculate_contrast(100,150,200,50,75,100);let r2=ContrastChecker::calculate_contrast(50,75,100,100,150,200);assert_eq!(r1,r2);}
    #[test]fn ac38(){assert!(ContrastLevel::AAA.min_ratio()>ContrastLevel::AA.min_ratio());}
    #[test]fn ac39(){let m=ColorBlindMode::protanopia();assert_eq!(m.filter_id,"protanopia");}
    #[test]fn ac40(){let m=ColorBlindMode::new("Test","tid");assert_eq!(m.filter_id,"tid");}
    #[test]fn ac41(){let s=AccessibilitySettings::new().with_color_blind_mode(None);assert!(s.color_blind_mode.is_none());}
    #[test]fn ac42(){let s=AccessibilitySettings::new().with_high_contrast(false);assert!(!s.high_contrast);}
    #[test]fn ac43(){let m=ContrastChecker::calculate_luminance(128,128,128);assert!(m>0.2&&m<0.3);}
    #[test]fn ac44(){let r=ContrastChecker::calculate_contrast(200,200,200,100,100,100);assert!(r>1.0);}
    #[test]fn ac45(){let mut v=AccessibilityValidator::new();v.add_rule("r1",true);v.add_rule("r2",true);v.add_rule("r3",true);assert!(v.validate_all());}
    #[test]fn ac46(){let s=AccessibilitySettings::new().with_screen_reader(false);assert!(!s.screen_reader_enabled);}
}
