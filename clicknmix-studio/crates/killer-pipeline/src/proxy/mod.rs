//! Proxy workflow: manage low-resolution and high-resolution render paths.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResolutionTier {
    Proxy,      // 1/4 resolution
    Half,       // 1/2 resolution
    Full,       // Full resolution
    Hires,      // 4K+ resolution
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProxyCodec {
    ProRes422,
    ProRes422HQ,
    DNxHD,
    DNxHR,
    H264,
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
        ProxyWorkflow {
            files: HashMap::new(),
            current_tier: ResolutionTier::Proxy,
            enable_linking: true,
            cache_path,
        }
    }

    pub fn add_proxy(
        &mut self,
        tier: ResolutionTier,
        path: String,
        codec: ProxyCodec,
        frame_count: u32,
        fps: f32,
        file_size_mb: u32,
    ) -> bool {
        if self.files.contains_key(&tier) {
            return false;
        }
        self.files.insert(
            tier,
            ProxyFile {
                path,
                codec,
                resolution: tier,
                frame_count,
                fps,
                file_size_mb,
            },
        );
        true
    }

    pub fn switch_to_tier(&mut self, tier: ResolutionTier) -> bool {
        if self.files.contains_key(&tier) {
            self.current_tier = tier;
            return true;
        }
        false
    }

    pub fn get_current_tier(&self) -> ResolutionTier {
        self.current_tier
    }

    pub fn get_proxy(&self, tier: ResolutionTier) -> Option<&ProxyFile> {
        self.files.get(&tier)
    }

    pub fn has_tier(&self, tier: ResolutionTier) -> bool {
        self.files.contains_key(&tier)
    }

    pub fn list_available_tiers(&self) -> Vec<ResolutionTier> {
        self.files.keys().copied().collect()
    }

    pub fn estimate_playback_speed(&self, tier: ResolutionTier) -> f32 {
        match tier {
            ResolutionTier::Proxy => 1.0,
            ResolutionTier::Half => 0.5,
            ResolutionTier::Full => 0.1,
            ResolutionTier::Hires => 0.01,
        }
    }

    pub fn get_cache_size(&self) -> u32 {
        self.files.values().map(|f| f.file_size_mb).sum()
    }

    pub fn enable_link_to_full(&mut self, enable: bool) {
        self.enable_linking = enable;
    }

    pub fn is_linking_enabled(&self) -> bool {
        self.enable_linking
    }

    pub fn create_offline_proxy(&self, tier: ResolutionTier) -> Option<ProxyFile> {
        self.files.get(&tier).map(|f| f.clone())
    }

    pub fn get_cache_path(&self) -> &str {
        &self.cache_path
    }

    pub fn set_cache_path(&mut self, path: String) {
        self.cache_path = path;
    }

    pub fn proxy_count(&self) -> usize {
        self.files.len()
    }

    pub fn remove_tier(&mut self, tier: ResolutionTier) -> bool {
        if self.current_tier == tier {
            if let Some(&first_tier) = self.files.keys().find(|&&k| k != tier) {
                self.current_tier = first_tier;
            }
        }
        self.files.remove(&tier).is_some()
    }

    pub fn get_tier_info(&self, tier: ResolutionTier) -> Option<(String, ProxyCodec, f32)> {
        self.files
            .get(&tier)
            .map(|f| (f.path.clone(), f.codec, f.fps))
    }

    pub fn calculate_bandwidth(&self) -> f32 {
        self.files
            .values()
            .map(|f| (f.file_size_mb as f32) * f.fps)
            .sum()
    }

    pub fn has_full_resolution(&self) -> bool {
        self.files.contains_key(&ResolutionTier::Full)
            || self.files.contains_key(&ResolutionTier::Hires)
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
                    if f.file_size_mb <= cpu_budget {
                        return Some(*tier);
                    }
                }
            }
        }
        available.first().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_workflow() {
        let workflow = ProxyWorkflow::new("/cache".to_string());
        assert_eq!(workflow.proxy_count(), 0);
        assert_eq!(workflow.get_current_tier(), ResolutionTier::Proxy);
    }

    #[test]
    fn test_add_proxy() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        let result = workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        assert!(result);
        assert_eq!(workflow.proxy_count(), 1);
    }

    #[test]
    fn test_add_duplicate_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        let result = workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy2.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        assert!(!result);
    }

    #[test]
    fn test_switch_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let result = workflow.switch_to_tier(ResolutionTier::Proxy);
        assert!(result);
        assert_eq!(workflow.get_current_tier(), ResolutionTier::Proxy);
    }

    #[test]
    fn test_switch_nonexistent_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        let result = workflow.switch_to_tier(ResolutionTier::Full);
        assert!(!result);
    }

    #[test]
    fn test_has_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        assert!(workflow.has_tier(ResolutionTier::Proxy));
        assert!(!workflow.has_tier(ResolutionTier::Full));
    }

    #[test]
    fn test_get_proxy() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let proxy = workflow.get_proxy(ResolutionTier::Proxy).unwrap();
        assert_eq!(proxy.path, "/cache/proxy.mov");
    }

    #[test]
    fn test_list_available_tiers() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::ProRes422HQ,
            300,
            24.0,
            500,
        );

        let tiers = workflow.list_available_tiers();
        assert_eq!(tiers.len(), 2);
    }

    #[test]
    fn test_estimate_playback_speed() {
        let workflow = ProxyWorkflow::new("/cache".to_string());

        assert_eq!(workflow.estimate_playback_speed(ResolutionTier::Proxy), 1.0);
        assert_eq!(workflow.estimate_playback_speed(ResolutionTier::Half), 0.5);
        assert_eq!(workflow.estimate_playback_speed(ResolutionTier::Full), 0.1);
        assert_eq!(workflow.estimate_playback_speed(ResolutionTier::Hires), 0.01);
    }

    #[test]
    fn test_get_cache_size() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::ProRes422HQ,
            300,
            24.0,
            500,
        );

        assert_eq!(workflow.get_cache_size(), 600);
    }

    #[test]
    fn test_enable_linking() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        assert!(workflow.is_linking_enabled());

        workflow.enable_link_to_full(false);
        assert!(!workflow.is_linking_enabled());

        workflow.enable_link_to_full(true);
        assert!(workflow.is_linking_enabled());
    }

    #[test]
    fn test_create_offline_proxy() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let proxy = workflow.create_offline_proxy(ResolutionTier::Proxy).unwrap();
        assert_eq!(proxy.path, "/cache/proxy.mov");
    }

    #[test]
    fn test_cache_path() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        assert_eq!(workflow.get_cache_path(), "/cache");

        workflow.set_cache_path("/new_cache".to_string());
        assert_eq!(workflow.get_cache_path(), "/new_cache");
    }

    #[test]
    fn test_remove_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let result = workflow.remove_tier(ResolutionTier::Proxy);
        assert!(result);
        assert_eq!(workflow.proxy_count(), 0);
    }

    #[test]
    fn test_remove_nonexistent_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        let result = workflow.remove_tier(ResolutionTier::Full);
        assert!(!result);
    }

    #[test]
    fn test_get_tier_info() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let info = workflow.get_tier_info(ResolutionTier::Proxy);
        assert!(info.is_some());
        let (path, codec, fps) = info.unwrap();
        assert_eq!(path, "/cache/proxy.mov");
        assert_eq!(codec, ProxyCodec::ProRes422);
        assert_eq!(fps, 24.0);
    }

    #[test]
    fn test_calculate_bandwidth() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let bandwidth = workflow.calculate_bandwidth();
        assert!(bandwidth > 0.0);
    }

    #[test]
    fn test_has_full_resolution() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        assert!(!workflow.has_full_resolution());

        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::ProRes422HQ,
            300,
            24.0,
            500,
        );

        assert!(workflow.has_full_resolution());
    }

    #[test]
    fn test_get_all_proxies() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::ProRes422HQ,
            300,
            24.0,
            500,
        );

        let proxies = workflow.get_all_proxies();
        assert_eq!(proxies.len(), 2);
    }

    #[test]
    fn test_clear_all() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        workflow.clear_all();
        assert_eq!(workflow.proxy_count(), 0);
        assert_eq!(workflow.get_current_tier(), ResolutionTier::Proxy);
    }

    #[test]
    fn test_compare_codecs() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::DNxHR,
            300,
            24.0,
            500,
        );

        let (c1, c2) = workflow.compare_codecs(ResolutionTier::Proxy, ResolutionTier::Full).unwrap();
        assert_eq!(c1, ProxyCodec::ProRes422);
        assert_eq!(c2, ProxyCodec::DNxHR);
    }

    #[test]
    fn test_suggest_tier_for_playback() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::ProRes422HQ,
            300,
            24.0,
            500,
        );

        let tier = workflow.suggest_tier_for_playback(150);
        assert_eq!(tier, Some(ResolutionTier::Proxy));
    }

    #[test]
    fn test_all_codecs_available() {
        let codecs = vec![
            ProxyCodec::ProRes422,
            ProxyCodec::ProRes422HQ,
            ProxyCodec::DNxHD,
            ProxyCodec::DNxHR,
            ProxyCodec::H264,
        ];
        assert_eq!(codecs.len(), 5);
    }

    #[test]
    fn test_all_resolution_tiers() {
        let tiers = vec![
            ResolutionTier::Proxy,
            ResolutionTier::Half,
            ResolutionTier::Full,
            ResolutionTier::Hires,
        ];
        assert_eq!(tiers.len(), 4);
    }

    #[test]
    fn test_remove_current_tier() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Full,
            "/cache/full.mov".to_string(),
            ProxyCodec::ProRes422HQ,
            300,
            24.0,
            500,
        );

        workflow.switch_to_tier(ResolutionTier::Proxy);
        workflow.remove_tier(ResolutionTier::Proxy);

        assert_eq!(workflow.get_current_tier(), ResolutionTier::Full);
    }

    #[test]
    fn test_bandwidth_multiple_tiers() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );
        workflow.add_proxy(
            ResolutionTier::Half,
            "/cache/half.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            250,
        );

        let bandwidth = workflow.calculate_bandwidth();
        assert!(bandwidth > 8400.0);
    }

    #[test]
    fn test_proxy_file_properties() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let proxy = workflow.get_proxy(ResolutionTier::Proxy).unwrap();
        assert_eq!(proxy.frame_count, 300);
        assert_eq!(proxy.fps, 24.0);
        assert_eq!(proxy.file_size_mb, 100);
    }

    #[test]
    fn test_suggest_with_zero_budget() {
        let mut workflow = ProxyWorkflow::new("/cache".to_string());
        workflow.add_proxy(
            ResolutionTier::Proxy,
            "/cache/proxy.mov".to_string(),
            ProxyCodec::ProRes422,
            300,
            24.0,
            100,
        );

        let tier = workflow.suggest_tier_for_playback(0);
        assert_eq!(tier, Some(ResolutionTier::Proxy));
    }
}
