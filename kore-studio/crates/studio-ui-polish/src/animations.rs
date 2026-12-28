//! Animations
#[derive(Debug,Clone,Copy,PartialEq)]
pub enum EasingFunction{Linear,EaseIn,EaseOut,EaseInOut}
impl EasingFunction{
    pub fn apply(&self,t:f32)->f32{
        let t=t.clamp(0.0,1.0);
        match self{
            EasingFunction::Linear=>t,
            EasingFunction::EaseIn=>t*t,
            EasingFunction::EaseOut=>1.0-(1.0-t)*(1.0-t),
            EasingFunction::EaseInOut=>if t<0.5{2.0*t*t}else{-1.0+(4.0-2.0*t)*t}
        }
    }
}
#[derive(Debug,Clone,Copy)]
pub struct Animation{pub duration_ms:u32,pub delay_ms:u32,pub easing:EasingFunction,pub repeat:bool}
impl Animation{
    pub fn new(d:u32)->Self{Animation{duration_ms:d,delay_ms:0,easing:EasingFunction::Linear,repeat:false}}
    pub fn with_delay(mut self,d:u32)->Self{self.delay_ms=d;self}
    pub fn with_easing(mut self,e:EasingFunction)->Self{self.easing=e;self}
    pub fn with_repeat(mut self,r:bool)->Self{self.repeat=r;self}
    pub fn get_progress(&self,e:u32)->f32{if e<self.delay_ms{0.0}else{let a=e-self.delay_ms;if a>=self.duration_ms{1.0}else{let t=a as f32/self.duration_ms as f32;self.easing.apply(t)}}}
    pub fn is_complete(&self,e:u32)->bool{if !self.repeat{e>=self.delay_ms+self.duration_ms}else{false}}
    pub fn total_duration(&self)->u32{self.delay_ms+self.duration_ms}
}
#[derive(Debug,Clone)]
pub struct Transition{pub name:String,pub from_value:f32,pub to_value:f32,pub animation:Animation}
impl Transition{
    pub fn new(n:&str,f:f32,t:f32,d:u32)->Self{Transition{name:n.to_string(),from_value:f,to_value:t,animation:Animation::new(d)}}
    pub fn get_current_value(&self,e:u32)->f32{let p=self.animation.get_progress(e);self.from_value+(self.to_value-self.from_value)*p}
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn a01(){assert_eq!(EasingFunction::Linear.apply(0.0),0.0);assert_eq!(EasingFunction::Linear.apply(0.5),0.5);}
    #[test]fn a02(){let m=EasingFunction::EaseIn.apply(0.5);assert!(m<0.5);}
    #[test]fn a03(){let m=EasingFunction::EaseOut.apply(0.5);assert!(m>0.5);}
    #[test]fn a04(){let e=EasingFunction::EaseInOut.apply(0.25);let l=EasingFunction::EaseInOut.apply(0.75);assert!(e<0.25);assert!(l>0.75);}
    #[test]fn a05(){assert_eq!(EasingFunction::Linear.apply(-0.5),0.0);}
    #[test]fn a06(){assert_eq!(EasingFunction::Linear.apply(1.5),1.0);}
    #[test]fn a07(){let a=Animation::new(1000);assert_eq!(a.duration_ms,1000);assert_eq!(a.delay_ms,0);}
    #[test]fn a08(){let a=Animation::new(1000).with_delay(500);assert_eq!(a.delay_ms,500);}
    #[test]fn a09(){let a=Animation::new(1000).with_easing(EasingFunction::EaseIn);assert_eq!(a.easing,EasingFunction::EaseIn);}
    #[test]fn a10(){let a=Animation::new(1000).with_repeat(true);assert!(a.repeat);}
    #[test]fn a11(){let a=Animation::new(1000).with_delay(500).with_easing(EasingFunction::EaseOut);assert_eq!(a.duration_ms,1000);}
    #[test]fn a12(){let a=Animation::new(1000);assert_eq!(a.get_progress(0),0.0);}
    #[test]fn a13(){let a=Animation::new(1000);assert_eq!(a.get_progress(1000),1.0);}
    #[test]fn a14(){let a=Animation::new(1000);assert_eq!(a.get_progress(500),0.5);}
    #[test]fn a15(){let a=Animation::new(1000).with_delay(500);assert_eq!(a.get_progress(500),0.0);}
    #[test]fn a16(){let a=Animation::new(1000);assert!(!a.is_complete(500));}
    #[test]fn a17(){let a=Animation::new(1000);assert!(a.is_complete(1000));}
    #[test]fn a18(){let a=Animation::new(1000).with_repeat(true);assert!(!a.is_complete(2000));}
    #[test]fn a19(){let a=Animation::new(1000).with_delay(500);assert_eq!(a.total_duration(),1500);}
    #[test]fn a20(){let t=Transition::new("o",0.0,1.0,1000);assert_eq!(t.name,"o");}
    #[test]fn a21(){let t=Transition::new("o",0.0,1.0,1000);assert_eq!(t.get_current_value(0),0.0);}
    #[test]fn a22(){let t=Transition::new("o",0.0,1.0,1000);assert_eq!(t.get_current_value(1000),1.0);}
    #[test]fn a23(){let t=Transition::new("o",0.0,1.0,1000);assert_eq!(t.get_current_value(500),0.5);}
    #[test]fn a24(){let t=Transition::new("r",-90.0,90.0,1000);assert_eq!(t.get_current_value(0),-90.0);}
    #[test]fn a25(){let t=Transition::new("o",0.0,1.0,1000);let cl=t.clone();assert_eq!(t.name,cl.name);}
    #[test]fn a26(){let a=Animation::new(1000).with_easing(EasingFunction::EaseIn);let p=a.get_progress(500);assert!(p<0.5);}
    #[test]fn a27(){let a=Animation::new(1000).with_easing(EasingFunction::EaseOut);let p=a.get_progress(500);assert!(p>0.5);}
    #[test]fn a28(){let f=EasingFunction::EaseInOut.apply(0.3);let b=EasingFunction::EaseInOut.apply(0.7);assert!((f+b-1.0).abs()<0.01);}
    #[test]fn a29(){let a1=Animation::new(1000).with_delay(0);let a2=Animation::new(1000).with_delay(1000);assert_eq!(a1.delay_ms,0);assert_eq!(a2.delay_ms,1000);}
}
