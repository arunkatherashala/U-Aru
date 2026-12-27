/// Integration tests for denoiser
#[cfg(test)]
mod tests {
    use studio_denoiser::{
        BilateralDenoiser,
        TemporalDenoiser,
    };

    #[test]
    fn test_bilateral_denoising() {
        let denoiser = BilateralDenoiser::default();

        // Create a simple noisy image (1920x1080, RGB)
        let size = 1920 * 1080 * 3;
        let mut data = vec![0.5; size];

        // Add some noise
        for i in (0..size).step_by(100) {
            data[i] = 0.7;
        }

        let result = denoiser.denoise(&data, 1920, 1080, 3).unwrap();

        assert_eq!(result.width, 1920);
        assert_eq!(result.height, 1080);
        assert_eq!(result.data.len(), size);
    }

    #[test]
    fn test_temporal_accumulation() {
        let denoiser = TemporalDenoiser::new(0.1);

        let frame1 = vec![1.0; 100];
        let frame2 = vec![0.9; 100];

        let result = denoiser.accumulate(&frame2, &frame1, 10, 10, 1).unwrap();

        assert_eq!(result.width, 10);
        assert_eq!(result.height, 10);
        assert_eq!(result.data.len(), 100);

        // Result should be blend of frame1 and frame2
        assert!(result.data[0] < 1.0 && result.data[0] > 0.9);
    }

    #[test]
    fn test_motion_compensated_accumulation() {
        let denoiser = TemporalDenoiser::new(0.1);

        let current = vec![1.0; 100];
        let previous = vec![0.9; 100];
        let motion = vec![(0.0, 0.0); 100];

        let result = denoiser.accumulate_with_motion(&current, &previous, &motion, 10, 10, 1).unwrap();

        assert_eq!(result.width, 10);
        assert_eq!(result.height, 10);
        assert_eq!(result.data.len(), 100);
    }

    #[test]
    fn test_denoiser_parameters() {
        let bilateral = BilateralDenoiser::new(2.0, 0.2);
        assert_eq!(bilateral.spatial_sigma, 2.0);
        assert_eq!(bilateral.range_sigma, 0.2);

        let temporal = TemporalDenoiser::new(0.05);
        assert_eq!(temporal.alpha, 0.05);
    }
}
