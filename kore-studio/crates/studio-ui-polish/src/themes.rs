//! Themes
use std::collections::HashMap;
#[derive(Debug,Clone,PartialEq)]
pub struct Color{pub r:u8,pub g:u8,pub b:u8,pub a:u8}
impl Color{
    pub fn new(r:u8,g:u8,b:u8)->Self{Color{r,g,b,a:255}}
    pub fn with_alpha(r:u8,g:u8,b:u8,a:u8)->Self{Color{r,g,b,a}}
    pub fn from_hex(hex:&str)->Option<Self>{if hex.len()!=7||!hex.starts_with('#'){return None}let r=u8::from_str_radix(&hex[1..3],16).ok()?;let g=u8::from_str_radix(&hex[3..5],16).ok()?;let b=u8::from_str_radix(&hex[5..7],16).ok()?;Some(Color{r,g,b,a:255})}
    pub fn to_hex(&self)->String{format!("#{:02x}{:02x}{:02x}",self.r,self.g,self.b)}
    pub fn brightness(&self)->f32{(self.r as f32*0.299+self.g as f32*0.587+self.b as f32*0.114)/255.0}
    pub fn is_dark(&self)->bool{self.brightness()<0.5}
}
#[derive(Debug,Clone)]
pub struct Theme{pub name:String,pub colors:HashMap<String,Color>}
impl Theme{
    pub fn new(name:&str)->Self{Theme{name:name.to_string(),colors:HashMap::new()}}
    pub fn set_color(&mut self,key:&str,color:Color){self.colors.insert(key.to_string(),color);}
    pub fn get_color(&self,key:&str)->Option<Color>{self.colors.get(key).cloned()}
    pub fn has_color(&self,key:&str)->bool{self.colors.contains_key(key)}
    pub fn create_light_theme()->Self{let mut t=Theme::new("Light");t.set_color("background",Color::new(255,255,255));t.set_color("foreground",Color::new(0,0,0));t.set_color("primary",Color::new(0,102,204));t}
    pub fn create_dark_theme()->Self{let mut t=Theme::new("Dark");t.set_color("background",Color::new(30,30,30));t.set_color("foreground",Color::new(255,255,255));t.set_color("primary",Color::new(100,180,255));t}
}
pub struct ThemeManager{themes:HashMap<String,Theme>,current_theme:String}
impl ThemeManager{
    pub fn new()->Self{let mut m=ThemeManager{themes:HashMap::new(),current_theme:"Light".to_string()};m.themes.insert("Light".to_string(),Theme::create_light_theme());m.themes.insert("Dark".to_string(),Theme::create_dark_theme());m}
    pub fn register_theme(&mut self,theme:Theme){self.themes.insert(theme.name.clone(),theme);}
    pub fn switch_theme(&mut self,name:&str)->bool{if self.themes.contains_key(name){self.current_theme=name.to_string();true}else{false}}
    pub fn get_current_theme(&self)->Option<&Theme>{self.themes.get(&self.current_theme)}
    pub fn get_theme(&self,name:&str)->Option<&Theme>{self.themes.get(name)}
    pub fn list_themes(&self)->Vec<String>{let mut t:Vec<_>=self.themes.keys().cloned().collect();t.sort();t}
    pub fn theme_count(&self)->usize{self.themes.len()}
}
impl Default for ThemeManager{fn default()->Self{Self::new()}}
#[cfg(test)]mod tests{use super::*;
    #[test]fn t01(){let c=Color::new(255,128,64);assert_eq!(c.r,255);}
    #[test]fn t02(){let c=Color::with_alpha(100,150,200,128);assert_eq!(c.a,128);}
    #[test]fn t03(){let c=Color::from_hex("#FF8040").unwrap();assert_eq!(c.r,255);}
    #[test]fn t04(){let c=Color::new(255,128,64);assert_eq!(c.to_hex(),"#ff8040");}
    #[test]fn t05(){let w=Color::new(255,255,255);assert_eq!(w.brightness(),1.0);}
    #[test]fn t06(){let d=Color::new(50,50,50);assert!(d.is_dark());}
    #[test]fn t07(){let l=Color::new(200,200,200);assert!(!l.is_dark());}
    #[test]fn t08(){let c1=Color::new(255,128,64);let c2=Color::new(255,128,64);assert_eq!(c1,c2);}
    #[test]fn t09(){let t=Theme::new("C");assert_eq!(t.name,"C");}
    #[test]fn t10(){let mut t=Theme::new("T");let c=Color::new(255,0,0);t.set_color("r",c.clone());assert_eq!(t.get_color("r"),Some(c));}
    #[test]fn t11(){let mut t=Theme::new("T");t.set_color("p",Color::new(0,102,204));assert!(t.has_color("p"));}
    #[test]fn t12(){let t=Theme::create_light_theme();assert_eq!(t.name,"Light");}
    #[test]fn t13(){let t=Theme::create_dark_theme();assert_eq!(t.name,"Dark");}
    #[test]fn t14(){let m=ThemeManager::new();assert_eq!(m.current_theme,"Light");}
    #[test]fn t15(){let mut m=ThemeManager::new();let c=Theme::new("C");m.register_theme(c);assert_eq!(m.theme_count(),3);}
    #[test]fn t16(){let mut m=ThemeManager::new();assert!(m.switch_theme("Dark"));assert_eq!(m.current_theme,"Dark");}
    #[test]fn t17(){let mut m=ThemeManager::new();assert!(!m.switch_theme("X"));}
    #[test]fn t18(){let m=ThemeManager::new();let t=m.get_current_theme().unwrap();assert_eq!(t.name,"Light");}
    #[test]fn t19(){let m=ThemeManager::new();let t=m.get_theme("Dark").unwrap();assert_eq!(t.name,"Dark");}
    #[test]fn t20(){let m=ThemeManager::new();let l=m.list_themes();assert_eq!(l.len(),2);}
    #[test]fn t21(){let m=ThemeManager::default();assert_eq!(m.theme_count(),2);}
    #[test]fn t22(){let o=Color::new(42,100,200);let h=o.to_hex();let r=Color::from_hex(&h).unwrap();assert_eq!(o,r);}
    #[test]fn t23(){let mut t=Theme::new("M");t.set_color("c1",Color::new(255,0,0));t.set_color("c2",Color::new(0,255,0));assert_eq!(t.colors.len(),2);}
    #[test]fn t24(){let mut t=Theme::new("O");let c1=Color::new(255,0,0);let c2=Color::new(0,255,0);t.set_color("p",c1);t.set_color("p",c2.clone());assert_eq!(t.get_color("p"),Some(c2));}
    #[test]fn t25(){let m=Color::new(128,128,128);let b=m.brightness();assert!(b>0.4&&b<0.6);}
    #[test]fn t26(){let mut m=ThemeManager::new();m.switch_theme("Dark");m.switch_theme("Light");assert_eq!(m.current_theme,"Light");}
    #[test]fn t27(){let c=Color::new(100,100,100);assert_eq!(c.a,255);}
    #[test]fn t28(){let mut t1=Theme::new("O");t1.set_color("p",Color::new(255,0,0));let t2=t1.clone();assert_eq!(t1.name,t2.name);}
    #[test]fn t29(){let c1=Color::new(100,150,200);let c2=c1.clone();assert_eq!(c1,c2);}
    #[test]fn t30(){let c=Color::from_hex("#FF8040").unwrap();assert_eq!(c.r,255);}
    #[test]fn t31(){let c=Color::from_hex("#ff8040").unwrap();assert_eq!(c.r,255);}
    #[test]fn t32(){assert!(Color::from_hex("FF8040").is_none());}
    #[test]fn t33(){let t=Theme::new("T");assert!(t.get_color("x").is_none());}
    #[test]fn t34(){let t=Theme::create_light_theme();assert!(t.has_color("background"));}
    #[test]fn t35(){let t=Theme::create_dark_theme();assert!(t.has_color("background"));}
    #[test]fn t36(){let m=ThemeManager::new();assert!(m.get_theme("X").is_none());}
    #[test]fn t37(){let b=Color::new(0,0,0);assert_eq!(b.brightness(),0.0);}
    #[test]fn t38(){let c=Color::new(0,102,204);assert!(!c.is_dark());}
    #[test]fn t39(){let t=Theme::new("E");assert_eq!(t.colors.len(),0);}
    #[test]fn t40(){let mut m=ThemeManager::new();let c1=Theme::new("C1");let c2=Theme::new("C2");m.register_theme(c1);m.register_theme(c2);assert!(m.theme_count()>2);}
}
