/// Integration tests for path tracer
#[cfg(test)]
mod tests {
    use studio_pathtrace::{
        aov::{AovBuffer, AovType},
        camera::Camera,
        ray::Ray,
        materials::Material,
        sampler::Sampler,
        integrator::{PathIntegrator, RenderTarget},
    };
    use glam::Vec3;

    #[test]
    fn test_aov_system() {
        // Create multiple AOV buffers
        let mut beauty_buffer = AovBuffer::new(AovType::Beauty, 1920, 1080);
        let mut normal_buffer = AovBuffer::new(AovType::Normal, 1920, 1080);
        let mut depth_buffer = AovBuffer::new(AovType::Depth, 1920, 1080);

        // Set pixel values
        beauty_buffer.set_pixel(100, 100, &[1.0, 0.5, 0.2]);
        normal_buffer.set_pixel(100, 100, &[0.0, 1.0, 0.0]);
        depth_buffer.set_pixel(100, 100, &[5.0]);

        // Verify retrieval
        assert_eq!(beauty_buffer.get_pixel(100, 100)[0], 1.0);
        assert_eq!(normal_buffer.get_pixel(100, 100)[1], 1.0);
        assert_eq!(depth_buffer.get_pixel(100, 100)[0], 5.0);
    }

    #[test]
    fn test_camera_operations() {
        let mut camera = Camera::default();

        // Test ray generation
        let mut rng = || 0.5;
        let (origin, direction) = camera.generate_ray(960.0, 540.0, 1920, 1080, &mut rng);

        assert!(origin.is_finite());
        assert!(direction.is_finite());
        assert!((direction.length() - 1.0).abs() < 0.001);

        // Test transformations
        camera.rotate_around_target(45.0, 0.0);
        camera.pan(1.0, 0.0);
        camera.dolly(1.0);

        assert!(camera.position.is_finite());
        assert!(camera.target.is_finite());
    }

    #[test]
    fn test_material_creation() {
        let diffuse = Material::diffuse(Vec3::new(0.8, 0.8, 0.8));
        assert_eq!(diffuse.roughness, 1.0);
        assert_eq!(diffuse.metallic, 0.0);

        let specular = Material::specular(Vec3::ONE);
        assert_eq!(specular.roughness, 0.0);
        assert_eq!(specular.metallic, 1.0);

        let glass = Material::glass(1.5);
        assert_eq!(glass.transmission, 1.0);
        assert_eq!(glass.ior, 1.5);
    }

    #[test]
    fn test_sampler_determinism() {
        let mut s1 = Sampler::new(Some(42));
        let v1 = s1.next_f32();

        let mut s2 = Sampler::new(Some(42));
        let v2 = s2.next_f32();

        assert_eq!(v1, v2);
    }

    #[test]
    fn test_ray_operations() {
        let ray = Ray::new(Vec3::ZERO, Vec3::Z);

        let point1 = ray.at(1.0);
        let point2 = ray.at(2.0);

        assert!((point1 - Vec3::new(0.0, 0.0, 1.0)).length() < 0.001);
        assert!((point2 - Vec3::new(0.0, 0.0, 2.0)).length() < 0.001);
    }

    #[test]
    fn test_render_target_multiple_aovs() {
        let mut target = RenderTarget::new(1920, 1080).unwrap();

        let beauty = AovBuffer::new(AovType::Beauty, 1920, 1080);
        let normal = AovBuffer::new(AovType::Normal, 1920, 1080);
        let depth = AovBuffer::new(AovType::Depth, 1920, 1080);

        target.add_aov(beauty).unwrap();
        target.add_aov(normal).unwrap();
        target.add_aov(depth).unwrap();

        assert_eq!(target.aovs.len(), 3);
    }

    #[test]
    fn test_path_integrator_basics() {
        let integrator = PathIntegrator::new(16);
        assert_eq!(integrator.max_bounces(), 16);

        let radiance = integrator.trace(960, 540);
        assert!(radiance.is_finite());
    }

    #[test]
    fn test_accumulated_rendering() {
        let mut target = RenderTarget::new(640, 480).unwrap();
        let mut beauty = AovBuffer::new(AovType::Beauty, 640, 480);

        // Accumulate multiple samples
        for _ in 0..10 {
            beauty.accumulate_sample(100, 100, &[1.0, 0.5, 0.2]);
        }

        assert!(beauty.average_samples() > 0);
    }

    #[test]
    fn test_all_aov_types() {
        let aov_types = vec![
            AovType::Beauty,
            AovType::Diffuse,
            AovType::Specular,
            AovType::Normal,
            AovType::Depth,
            AovType::Uv,
            AovType::ObjectId,
            AovType::MaterialId,
            AovType::Ao,
            AovType::Direct,
            AovType::Indirect,
            AovType::Emission,
            AovType::Position,
            AovType::Albedo,
            AovType::Roughness,
            AovType::Metallic,
        ];

        for aov_type in aov_types {
            let buffer = AovBuffer::new(aov_type, 100, 100);
            assert_eq!(buffer.width, 100);
            assert_eq!(buffer.height, 100);
            assert!(buffer.aov_type.channels() > 0);
        }
    }
}
