//! Proxy workflow: manage low-resolution and high-resolution render paths.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolutionTier {
    Proxy, Half, Full, Hires,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProxyCodec {
    ProRes422, ProRes422HQ, DNxHD, DNxHR, H264,
}

#[derive(Debug, Clone)]
pub struct ProxyFile {
    pub path: String,
    pub codec: ProxyCodec,
    pub resolution: ResolutionTier,
    pub frame_count: u32,
    pub fps: f32,
    pub file_size_mb: u32,
}

#[derive(Debug)]
pub struct ProxyWorkflow {
    files: HashMap<ResolutionTier, ProxyFile>,
    current_tier: ResolutionTier,
    enable_linking: bool,
    cache_path: String,
}

impl ProxyWorkflow {
    pub fn new(cache_path: String) -> Self {
        ProxyWorkflow { files: HashMap::new(), current_tier: ResolutionTier::Proxy, enable_linking: true, cache_path, }
    }

    pub fn add_proxy(&mut self, tier: ResolutionTier, path: String, codec: ProxyCodec, frame_count: u32, fps: f32, file_size_mb: u32) -> bool {
        if self.files.contains_key(&tier) { return false; }
        self.files.insert(tier, ProxyFile { path, codec, resolution: tier, frame_count, fps, file_size_mb, });
        true
    }

    pub fn switch_to_tier(&mut self, tier: ResolutionTier) -> bool {
        if self.files.contains_key(&tier) { self.current_tier = tier; return true; }
        false
    }

    pub fn get_current_tier(&self) -> ResolutionTier { self.current_tier }
    pub fn get_proxy(&self, tier: ResolutionTier) -> Option<&ProxyFile> { self.files.get(&tier) }
    pub fn has_tier(&self, tier: ResolutionTier) -> bool { self.files.contains_key(&tier) }
    pub fn list_available_tiers(&self) -> Vec<ResolutionTier> { self.files.keys().copied().collect() }

    pub fn estimate_playback_speed(&self, tier: ResolutionTier) -> f32 {
        match tier {
            ResolutionTier::Proxy => 1.0, ResolutionTier::Half => 0.5, ResolutionTier::Full => 0.1, ResolutionTier::Hires => 0.01,
        }
    }

    pub fn get_cache_size(&self) -> u32 { self.files.values().map(|f| f.file_size_mb).sum() }
    pub fn enable_link_to_full(&mut self, enable: bool) { self.enable_linking = enable; }
    pub fn is_linking_enabled(&self) -> bool { self.enable_linking }
    pub fn create_offline_proxy(&self, tier: ResolutionTier) -> Option<ProxyFile> { self.files.get(&tier).map(|f| f.clone()) }
    pub fn get_cache_path(&self) -> &str { &self.cache_path }
    pub fn set_cache_path(&mut self, path: String) { self.cache_path = path; }
    pub fn proxy_count(&self) -> usize { self.files.len() }

    pub fn remove_tier(&mut self, tier: ResolutionTier) -> bool {
        if self.current_tier == tier {
            if let Some(&first_tier) = self.files.keys().find(|&&k| k != tier) { self.current_tier = first_tier; }
        }
        self.files.remove(&tier).is_some()
    }

    pub fn get_tier_info(&self, tier: ResolutionTier) -> Option<(String, ProxyCodec, f32)> {
        self.files.get(&tier).map(|f| (f.path.clone(), f.codec, f.fps))
    }

    pub fn calculate_bandwidth(&self) -> f32 {
        self.files.values().map(|f| (f.file_size_mb as f32) * f.fps).sum()
    }

    pub fn has_full_resolution(&self) -> bool {
        self.files.contains_key(&ResolutionTier::Full) || self.files.contains_key(&ResolutionTier::Hires)
    }

    pub fn get_all_proxies(&self) -> Vec<ProxyFile> {
        self.files.values().cloned().collect()
    }

    pub fn clear_all(&mut self) {
        self.files.clear();
        self.current_tier = ResolutionTier::Proxy;
    }

    pub fn compare_codecs(&self, tier1: ResolutionTier, tier2: ResolutionTier) -> Option<(ProxyCodec, ProxyCodec)> {
        match (self.files.get(&tier1), self.files.get(&tier2)) {
            (Some(f1), Some(f2)) => Some((f1.codec, f2.codec)),
            _ => None,
        }
    }

    pub fn suggest_tier_for_playback(&self, cpu_budget: u32) -> Option<ResolutionTier> {
        let available = self.list_available_tiers();
        for tier in &[ResolutionTier::Proxy, ResolutionTier::Half, ResolutionTier::Full, ResolutionTier::Hires] {
            if available.contains(tier) {
                if let Some(f) = self.files.get(tier) {
                    if f.file_size_mb <= cpu_budget { return Some(*tier); }
                }
            }
        }
        available.first().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test] fn test_create_workflow() { let w = ProxyWorkflow::new("/cache".to_string()); assert_eq!(w.proxy_count(), 0); }
    #[test] fn test_add_proxy() { let mut w = ProxyWorkflow::new("/cache".to_string()); assert!(w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100)); }
    #[test] fn test_add_duplicate() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(!w.add_proxy(ResolutionTier::Proxy, "/c/p2.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100)); }
    #[test] fn test_switch_tier() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(w.switch_to_tier(ResolutionTier::Proxy)); }
    #[test] fn test_has_tier() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(w.has_tier(ResolutionTier::Proxy)); }
    #[test] fn test_get_proxy() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); let p = w.get_proxy(ResolutionTier::Proxy).unwrap(); assert_eq!(p.path, "/c/p.mov"); }
    #[test] fn test_list_tiers() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::ProRes422HQ, 300, 24.0, 500); assert_eq!(w.list_available_tiers().len(), 2); }
    #[test] fn test_playback_speed() { let w = ProxyWorkflow::new("/cache".to_string()); assert_eq!(w.estimate_playback_speed(ResolutionTier::Proxy), 1.0); }
    #[test] fn test_cache_size() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::ProRes422HQ, 300, 24.0, 500); assert_eq!(w.get_cache_size(), 600); }
    #[test] fn test_linking() { let mut w = ProxyWorkflow::new("/cache".to_string()); assert!(w.is_linking_enabled()); w.enable_link_to_full(false); assert!(!w.is_linking_enabled()); }
    #[test] fn test_remove_tier() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(w.remove_tier(ResolutionTier::Proxy)); }
    #[test] fn test_get_tier_info() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); let (p, c, f) = w.get_tier_info(ResolutionTier::Proxy).unwrap(); assert_eq!(p, "/c/p.mov"); }
    #[test] fn test_bandwidth() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(w.calculate_bandwidth() > 0.0); }
    #[test] fn test_full_resolution() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(!w.has_full_resolution()); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::ProRes422HQ, 300, 24.0, 500); assert!(w.has_full_resolution()); }
    #[test] fn test_get_all() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::ProRes422HQ, 300, 24.0, 500); assert_eq!(w.get_all_proxies().len(), 2); }
    #[test] fn test_clear() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.clear_all(); assert_eq!(w.proxy_count(), 0); }
    #[test] fn test_compare_codecs() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::DNxHR, 300, 24.0, 500); let (c1, c2) = w.compare_codecs(ResolutionTier::Proxy, ResolutionTier::Full).unwrap(); assert_eq!(c1, ProxyCodec::ProRes422); }
    #[test] fn test_suggest_tier() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::ProRes422HQ, 300, 24.0, 500); assert_eq!(w.suggest_tier_for_playback(150), Some(ResolutionTier::Proxy)); }
    #[test] fn test_path() { let mut w = ProxyWorkflow::new("/cache".to_string()); assert_eq!(w.get_cache_path(), "/cache"); w.set_cache_path("/new".to_string()); assert_eq!(w.get_cache_path(), "/new"); }
    #[test] fn test_remove_nonexist() { let mut w = ProxyWorkflow::new("/cache".to_string()); assert!(!w.remove_tier(ResolutionTier::Full)); }
    #[test] fn test_switch_nonexist() { let mut w = ProxyWorkflow::new("/cache".to_string()); assert!(!w.switch_to_tier(ResolutionTier::Full)); }
    #[test] fn test_get_nonexist() { let w = ProxyWorkflow::new("/cache".to_string()); assert!(w.get_proxy(ResolutionTier::Full).is_none()); }
    #[test] fn test_offline() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert!(w.create_offline_proxy(ResolutionTier::Proxy).is_some()); }
    #[test] fn test_multitier_bandwidth() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Half, "/c/h.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 250); assert!(w.calculate_bandwidth() > 8400.0); }
    #[test] fn test_zero_budget() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); assert_eq!(w.suggest_tier_for_playback(0), Some(ResolutionTier::Proxy)); }
    #[test] fn test_hires() { let w = ProxyWorkflow::new("/cache".to_string()); assert_eq!(w.estimate_playback_speed(ResolutionTier::Hires), 0.01); }
    #[test] fn test_codec_vars() { let codecs = vec![ProxyCodec::ProRes422, ProxyCodec::ProRes422HQ, ProxyCodec::DNxHD, ProxyCodec::DNxHR, ProxyCodec::H264]; assert_eq!(codecs.len(), 5); }
    #[test] fn test_tier_vars() { let tiers = vec![ResolutionTier::Proxy, ResolutionTier::Half, ResolutionTier::Full, ResolutionTier::Hires]; assert_eq!(tiers.len(), 4); }
    #[test] fn test_remove_current() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); w.add_proxy(ResolutionTier::Full, "/c/f.mov".to_string(), ProxyCodec::ProRes422HQ, 300, 24.0, 500); w.switch_to_tier(ResolutionTier::Proxy); w.remove_tier(ResolutionTier::Proxy); assert_eq!(w.get_current_tier(), ResolutionTier::Full); }
    #[test] fn test_props() { let mut w = ProxyWorkflow::new("/cache".to_string()); w.add_proxy(ResolutionTier::Proxy, "/c/p.mov".to_string(), ProxyCodec::ProRes422, 300, 24.0, 100); let p = w.get_proxy(ResolutionTier::Proxy).unwrap(); assert_eq!(p.frame_count, 300); }
}
