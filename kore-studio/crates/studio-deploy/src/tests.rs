//! Integration tests for studio-deploy

#[cfg(test)]
mod integration_tests {
    use studio_deploy::*;

    #[test]
    fn test_full_deployment_workflow() {
        let mut release_manager = ReleaseManager::new();
        let mut version_manager = VersionManager::new();
        let mut update_manager = UpdateManager::new(Version::new(1, 0, 0));
        let mut rollback_manager = RollbackManager::new(30);

        // Create and release versions
        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);

        version_manager.add_version(v1.clone()).unwrap();
        version_manager.add_version(v2.clone()).unwrap();

        // Create releases
        let mut r1 = release_manager.create_release(v1.clone()).unwrap();
        let mut r2 = release_manager.create_release(v2.clone()).unwrap();

        let r1_id = r1.id.clone();
        let r2_id = r2.id.clone();

        // Release v1
        r1.stage().unwrap();
        r1.mark_released().unwrap();
        release_manager.get_release_mut(&r1_id).unwrap().stage().ok();
        release_manager.get_release_mut(&r1_id).unwrap().mark_released().ok();

        // Create rollback point for v1
        rollback_manager.create_rollback_point(v1.clone()).unwrap();

        // Update to v2
        let update = update_manager
            .create_update(v2.clone(), UpdateStrategy::Manual)
            .unwrap();
        let update_id = update.id.clone();

        update_manager.start_update(&update_id).unwrap();
        update_manager.complete_update(&update_id).unwrap();

        // Create rollback point for v2
        rollback_manager.create_rollback_point(v2.clone()).unwrap();

        // Verify state
        assert_eq!(update_manager.current_version(), &v2);
        assert_eq!(release_manager.list_released().len(), 1);
        assert_eq!(rollback_manager.list_available().len(), 2);
    }

    #[test]
    fn test_version_compatibility_check() {
        let mut vm = VersionManager::new();
        vm.add_version(Version::new(1, 0, 0)).unwrap();
        vm.add_version(Version::new(1, 5, 0)).unwrap();
        vm.add_version(Version::new(2, 0, 0)).unwrap();

        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 5, 0);
        let v3 = Version::new(2, 0, 0);

        assert!(vm.is_compatible(&v1, &v2).unwrap());
        assert!(!vm.is_compatible(&v1, &v3).unwrap());
    }

    #[test]
    fn test_update_with_rollback() {
        let mut um = UpdateManager::new(Version::new(1, 0, 0));
        let mut rm = RollbackManager::new(30);

        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);

        // Create rollback point before update
        let rp = rm.create_rollback_point(v1.clone()).unwrap();
        let rp_id = rp.id.clone();

        // Perform update
        let update = um.create_update(v2.clone(), UpdateStrategy::Manual).unwrap();
        let u_id = update.id.clone();

        um.start_update(&u_id).unwrap();
        um.complete_update(&u_id).unwrap();

        // Rollback if needed
        rm.start_rollback(&rp_id).ok();
        rm.complete_rollback(&rp_id).ok();

        assert_eq!(rm.get_rollback_point(&rp_id).unwrap().status, RollbackStatus::Completed);
    }

    #[test]
    fn test_multiple_releases_and_updates() {
        let mut rm = ReleaseManager::new();
        let mut um = UpdateManager::new(Version::new(0, 1, 0));

        for minor in 1..=5 {
            let v = Version::new(1, minor, 0);
            let r = rm.create_release(v.clone()).unwrap();
            let r_id = r.id.clone();
            rm.get_release_mut(&r_id).unwrap().stage().ok();
            rm.get_release_mut(&r_id).unwrap().mark_released().ok();
        }

        assert_eq!(rm.list_released().len(), 5);
    }

    #[test]
    fn test_failed_update_handling() {
        let mut um = UpdateManager::new(Version::new(1, 0, 0));

        let update = um
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Automatic)
            .unwrap();
        let u_id = update.id.clone();

        um.start_update(&u_id).unwrap();
        um.fail_update(&u_id, "Network timeout").unwrap();

        let failed = um.get_update(&u_id).unwrap();
        assert_eq!(failed.status, UpdateStatus::Failed);
        assert!(failed.error.is_some());
    }

    #[test]
    fn test_version_prerelease_ordering() {
        let mut vm = VersionManager::new();
        let v1 = Version::new(1, 0, 0).with_prerelease("alpha");
        let v2 = Version::new(1, 0, 0).with_prerelease("beta");
        let v3 = Version::new(1, 0, 0);

        vm.add_version(v1.clone()).unwrap();
        vm.add_version(v2.clone()).unwrap();
        vm.add_version(v3.clone()).unwrap();

        let all = vm.all();
        assert_eq!(all[0], &v1);
        assert_eq!(all[1], &v2);
        assert_eq!(all[2], &v3);
    }

    #[test]
    fn test_release_lifecycle() {
        let mut rm = ReleaseManager::new();
        let v = Version::new(1, 0, 0);

        let mut rel = rm.create_release(v).unwrap();
        let rel_id = rel.id.clone();

        // Draft -> Staged -> Released -> Deprecated -> Yanked
        rel.stage().unwrap();
        assert_eq!(rel.status, ReleaseStatus::Staged);

        rel.mark_released().unwrap();
        assert_eq!(rel.status, ReleaseStatus::Released);

        rel.deprecate().unwrap();
        assert_eq!(rel.status, ReleaseStatus::Deprecated);

        rel.yank().unwrap();
        assert_eq!(rel.status, ReleaseStatus::Yanked);
    }

    #[test]
    fn test_update_pause_resume() {
        let mut um = UpdateManager::new(Version::new(1, 0, 0));
        let u = um
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Progressive)
            .unwrap();
        let u_id = u.id.clone();

        um.start_update(&u_id).unwrap();
        um.get_update_mut(&u_id).unwrap().pause().unwrap();

        let paused = um.get_update(&u_id).unwrap();
        assert_eq!(paused.status, UpdateStatus::Paused);

        um.get_update_mut(&u_id).unwrap().resume().unwrap();
        let resumed = um.get_update(&u_id).unwrap();
        assert_eq!(resumed.status, UpdateStatus::InProgress);
    }

    #[test]
    fn test_rollback_point_expiration() {
        let mut rm = RollbackManager::new(0); // Expire immediately
        let p = rm.create_rollback_point(Version::new(1, 0, 0)).unwrap();
        let p_id = p.id.clone();

        std::thread::sleep(std::time::Duration::from_millis(100));

        let point = rm.get_rollback_point(&p_id).unwrap();
        assert!(point.is_expired());
    }

    #[test]
    fn test_version_bump_operations() {
        let v = Version::new(1, 2, 3);

        let major_bump = v.bump_major();
        assert_eq!(major_bump.major, 2);
        assert_eq!(major_bump.minor, 0);
        assert_eq!(major_bump.patch, 0);

        let minor_bump = v.bump_minor();
        assert_eq!(minor_bump.major, 1);
        assert_eq!(minor_bump.minor, 3);
        assert_eq!(minor_bump.patch, 0);

        let patch_bump = v.bump_patch();
        assert_eq!(patch_bump.major, 1);
        assert_eq!(patch_bump.minor, 2);
        assert_eq!(patch_bump.patch, 4);
    }

    #[test]
    fn test_release_with_assets_and_metadata() {
        let v = Version::new(1, 0, 0);
        let mut rel = Release::new(v)
            .with_changelog("Initial release")
            .with_metadata("author", "team@example.com")
            .with_metadata("branch", "main");

        rel.add_asset("linux-x86_64");
        rel.add_asset("windows-x86_64");
        rel.add_asset("macos-arm64");

        assert_eq!(rel.assets.len(), 3);
        assert_eq!(rel.metadata.len(), 2);
        assert!(rel.changelog.is_some());
    }

    #[test]
    fn test_update_manager_history() {
        let mut um = UpdateManager::new(Version::new(1, 0, 0));

        for i in 1..=3 {
            let u = um
                .create_update(
                    Version::new(1, i, 0),
                    UpdateStrategy::Automatic,
                )
                .unwrap();
            let u_id = u.id.clone();
            um.start_update(&u_id).unwrap();
            um.complete_update(&u_id).unwrap();
        }

        let history = um.history();
        assert_eq!(history.len(), 3);
    }

    #[test]
    fn test_version_serialization_roundtrip() {
        let v = Version::new(2, 1, 0)
            .with_prerelease("rc.1")
            .with_build("build.123");
        let json = serde_json::to_string(&v).unwrap();
        let deserialized: Version = serde_json::from_str(&json).unwrap();

        assert_eq!(v, deserialized);
        assert_eq!(v.prerelease, deserialized.prerelease);
        assert_eq!(v.build, deserialized.build);
    }

    #[test]
    fn test_release_manager_find_by_version() {
        let mut rm = ReleaseManager::new();
        let v = Version::new(1, 5, 0);

        rm.create_release(Version::new(1, 0, 0)).unwrap();
        rm.create_release(v.clone()).unwrap();
        rm.create_release(Version::new(2, 0, 0)).unwrap();

        let found = rm.find_by_version(&v).unwrap();
        assert_eq!(found.version, v);
    }

    #[test]
    fn test_update_strategy_variations() {
        let strategies = vec![
            UpdateStrategy::Manual,
            UpdateStrategy::Automatic,
            UpdateStrategy::Scheduled,
            UpdateStrategy::Progressive,
        ];

        for strategy in strategies {
            let u = Update::new(
                Version::new(1, 0, 0),
                Version::new(1, 1, 0),
                strategy.clone(),
            );
            assert_eq!(u.strategy, strategy);
        }
    }

    #[test]
    fn test_rollback_manager_cleanup_integration() {
        let mut rm = RollbackManager::new(0);

        for i in 0..5 {
            rm.create_rollback_point(Version::new(1, i, 0)).ok();
        }

        std::thread::sleep(std::time::Duration::from_millis(50));

        let cleaned = rm.cleanup_expired();
        assert!(cleaned > 0);
    }

    #[test]
    fn test_concurrent_release_operations() {
        let mut rm = ReleaseManager::new();

        let releases: Vec<_> = (0..10)
            .map(|i| {
                let v = Version::new(1, i, 0);
                rm.create_release(v).unwrap()
            })
            .collect();

        assert_eq!(rm.list_releases().len(), 10);
    }

    #[test]
    fn test_version_range_query() {
        let mut vm = VersionManager::new();

        for i in 0..10 {
            vm.add_version(Version::new(1, i, 0)).ok();
        }

        let from = Version::new(1, 2, 0);
        let to = Version::new(1, 7, 0);

        let range = vm.get_versions_between(&from, &to).unwrap();
        assert!(range.len() >= 4);
    }

    #[test]
    fn test_error_handling_various_scenarios() {
        let mut um = UpdateManager::new(Version::new(1, 0, 0));

        let u1 = um
            .create_update(Version::new(1, 1, 0), UpdateStrategy::Manual)
            .unwrap();
        let u1_id = u1.id.clone();

        // Start first update
        um.start_update(&u1_id).unwrap();

        // Try to start another concurrently
        let u2 = um
            .create_update(Version::new(1, 2, 0), UpdateStrategy::Manual)
            .unwrap();
        let u2_id = u2.id.clone();

        assert!(um.start_update(&u2_id).is_err());
    }

    #[test]
    fn test_deployment_state_consistency() {
        let mut vm = VersionManager::new();
        let mut rm = ReleaseManager::new();
        let mut um = UpdateManager::new(Version::new(1, 0, 0));

        let v1 = Version::new(1, 0, 0);
        let v2 = Version::new(1, 1, 0);

        vm.add_version(v1.clone()).unwrap();
        vm.add_version(v2.clone()).unwrap();

        let rel = rm.create_release(v1.clone()).unwrap();
        let rel_id = rel.id.clone();

        rm.get_release_mut(&rel_id).unwrap().stage().ok();
        rm.get_release_mut(&rel_id).unwrap().mark_released().ok();

        let u = um.create_update(v2.clone(), UpdateStrategy::Manual).unwrap();
        let u_id = u.id.clone();

        um.start_update(&u_id).unwrap();
        um.complete_update(&u_id).unwrap();

        assert_eq!(vm.latest().unwrap(), &v2);
        assert_eq!(um.current_version(), &v2);
    }
}
