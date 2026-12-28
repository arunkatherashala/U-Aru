//! Icons
use std::collections::HashMap;
#[derive(Debug,Clone,PartialEq)]
pub enum IconSize{Small,Medium,Large,ExtraLarge}
impl IconSize{pub fn pixels(&self)->u32{match self{IconSize::Small=>16,IconSize::Medium=>24,IconSize::Large=>32,IconSize::ExtraLarge=>48}}}
#[derive(Debug,Clone,PartialEq)]
pub struct Icon{pub name:String,pub path:String,pub category:String}
impl Icon{
    pub fn new(n:&str,p:&str,c:&str)->Self{Icon{name:n.to_string(),path:p.to_string(),category:c.to_string()}}
    pub fn render(&self,size:IconSize)->String{format!("<icon name='{}' size='{}px' path='{}' />",self.name,size.pixels(),self.path)}
}
pub struct IconLibrary{icons:HashMap<String,Icon>}
impl IconLibrary{
    pub fn new()->Self{IconLibrary{icons:HashMap::new()}}
    pub fn register_icon(&mut self,icon:Icon){self.icons.insert(icon.name.clone(),icon);}
    pub fn get_icon(&self,name:&str)->Option<&Icon>{self.icons.get(name)}
    pub fn get_icons_by_category(&self,c:&str)->Vec<&Icon>{self.icons.values().filter(|i|i.category==c).collect()}
    pub fn icon_count(&self)->usize{self.icons.len()}
    pub fn has_icon(&self,name:&str)->bool{self.icons.contains_key(name)}
    pub fn create_default()->Self{let mut l=IconLibrary::new();l.register_icon(Icon::new("play","/p.svg","pb"));l.register_icon(Icon::new("pause","/pa.svg","pb"));l.register_icon(Icon::new("stop","/s.svg","pb"));l.register_icon(Icon::new("save","/sa.svg","f"));l.register_icon(Icon::new("open","/o.svg","f"));l.register_icon(Icon::new("close","/c.svg","f"));l}
}
impl Default for IconLibrary{fn default()->Self{Self::new()}}
#[cfg(test)]mod tests{use super::*;
    #[test]fn i01(){assert_eq!(IconSize::Small.pixels(),16);}
    #[test]fn i02(){assert_eq!(IconSize::Medium.pixels(),24);}
    #[test]fn i03(){assert_eq!(IconSize::Large.pixels(),32);}
    #[test]fn i04(){assert_eq!(IconSize::ExtraLarge.pixels(),48);}
    #[test]fn i05(){let i=Icon::new("p","/p.svg","pb");assert_eq!(i.name,"p");}
    #[test]fn i06(){let i=Icon::new("p","/p.svg","pb");let r=i.render(IconSize::Small);assert!(r.contains("16px"));}
    #[test]fn i07(){let i=Icon::new("p","/p.svg","pb");let r=i.render(IconSize::Large);assert!(r.contains("32px"));}
    #[test]fn i08(){let i=Icon::new("p","/p.svg","pb");let r=i.render(IconSize::Medium);assert!(r.contains("p"));}
    #[test]fn i09(){let i=Icon::new("p","/p.svg","pb");let r=i.render(IconSize::Medium);assert!(r.contains("/p.svg"));}
    #[test]fn i10(){let l=IconLibrary::new();assert_eq!(l.icon_count(),0);}
    #[test]fn i11(){let mut l=IconLibrary::new();let i=Icon::new("p","/p.svg","pb");l.register_icon(i);assert_eq!(l.icon_count(),1);}
    #[test]fn i12(){let mut l=IconLibrary::new();let i=Icon::new("p","/p.svg","pb");l.register_icon(i.clone());let r=l.get_icon("p").unwrap();assert_eq!(r.name,"p");}
    #[test]fn i13(){let l=IconLibrary::new();assert!(l.get_icon("x").is_none());}
    #[test]fn i14(){let mut l=IconLibrary::new();let i=Icon::new("p","/p.svg","pb");l.register_icon(i);assert!(l.has_icon("p"));}
    #[test]fn i15(){let mut l=IconLibrary::new();l.register_icon(Icon::new("p","/p.svg","pb"));l.register_icon(Icon::new("pa","/pa.svg","pb"));let ic=l.get_icons_by_category("pb");assert_eq!(ic.len(),2);}
    #[test]fn i16(){let l=IconLibrary::create_default();assert!(l.icon_count()>0);}
    #[test]fn i17(){let l=IconLibrary::create_default();assert!(l.has_icon("play"));}
    #[test]fn i18(){let l=IconLibrary::create_default();assert!(l.has_icon("save"));}
    #[test]fn i19(){let i=Icon::new("p","/p.svg","pb");let cl=i.clone();assert_eq!(i.name,cl.name);}
    #[test]fn i20(){let i1=Icon::new("p","/p.svg","pb");let i2=Icon::new("p","/p.svg","pb");assert_eq!(i1,i2);}
    #[test]fn i21(){let l=IconLibrary::default();assert_eq!(l.icon_count(),0);}
    #[test]fn i22(){let mut l=IconLibrary::new();l.register_icon(Icon::new("i1","/i.svg","C"));l.register_icon(Icon::new("i2","/i2.svg","c"));assert_eq!(l.get_icons_by_category("c").len(),1);}
    #[test]fn i23(){let mut l=IconLibrary::new();l.register_icon(Icon::new("i1","/i.svg","c"));l.register_icon(Icon::new("i2","/i2.svg","c"));assert_eq!(l.icon_count(),2);}
    #[test]fn i24(){let l=IconLibrary::create_default();assert!(l.has_icon("pause"));}
    #[test]fn i25(){let l=IconLibrary::create_default();assert!(l.has_icon("close"));}
}
