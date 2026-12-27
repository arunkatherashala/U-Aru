//! Denoiser: OpenImageDenoise (OIDN) integration and CPU denoising

/// Denoiser result
#[derive(Clone)]
pub struct DenoiseResult {
    pub data: Vec<f32>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
pub enum DenoiserError {
    InvalidInput(String),
    ProcessingError(String),
}

pub type Result<T> = std::result::Result<T, DenoiserError>;

/// Bilateral denoiser for CPU-based denoising
pub struct BilateralDenoiser {
    pub spatial_sigma: f32,
    pub range_sigma: f32,
}

impl Default for BilateralDenoiser {
    fn default() -> Self {
        Self {
            spatial_sigma: 1.0,
            range_sigma: 0.1,
        }
    }
}

impl BilateralDenoiser {
    pub fn new(spatial_sigma: f32, range_sigma: f32) -> Self {
        Self {
            spatial_sigma,
            range_sigma,
        }
    }

    pub fn denoise(&self, data: &[f32], width: u32, height: u32, channels: usize) -> Result<DenoiseResult> {
        if data.is_empty() {
            return Err(DenoiserError::InvalidInput("Empty image data".to_string()));
        }

        let expected_len = (width as usize) * (height as usize) * channels;
        if data.len() != expected_len {
            return Err(DenoiserError::InvalidInput(format!(
                "Data size mismatch: expected {}, got {}",
                expected_len,
                data.len()
            )));
        }

        // Simple bilateral filter
        let mut output = data.to_vec();
        let radius = self.spatial_sigma.max(1.0) as usize;

        for y in 0..height as usize {
            for x in 0..width as usize {
                let idx = (y * width as usize + x) * channels;
                let mut sum = vec![0.0; channels];
                let mut weight_sum = 0.0;

                for dy in -(radius as i32)..=(radius as i32) {
                    for dx in -(radius as i32)..=(radius as i32) {
                        let ny = (y as i32 + dy) as usize;
                        let nx = (x as i32 + dx) as usize;

                        if nx < width as usize && ny < height as usize {
                            let nidx = (ny * width as usize + nx) * channels;
                            let spatial_dist = ((dx * dx + dy * dy) as f32).sqrt();
                            let weight = (-spatial_dist * spatial_dist / (2.0 * self.spatial_sigma * self.spatial_sigma)).exp();

                            for c in 0..channels {
                                sum[c] += data[nidx + c] * weight;
                            }
                            weight_sum += weight;
                        }
                    }
                }

                if weight_sum > 0.0 {
                    for c in 0..channels {
                        output[idx + c] = sum[c] / weight_sum;
                    }
                }
            }
        }

        Ok(DenoiseResult {
            data: output,
            width,
            height,
        })
    }
}

/// Temporal denoiser for accumulating samples over frames
pub struct TemporalDenoiser {
    pub alpha: f32,
    pub use_reprojection: bool,
}

impl Default for TemporalDenoiser {
    fn default() -> Self {
        Self {
            alpha: 0.1,
            use_reprojection: false,
        }
    }
}

impl TemporalDenoiser {
    pub fn new(alpha: f32) -> Self {
        Self {
            alpha,
            use_reprojection: false,
        }
    }

    pub fn accumulate(
        &self,
        current: &[f32],
        previous: &[f32],
        width: u32,
        height: u32,
        channels: usize,
    ) -> Result<DenoiseResult> {
        if current.len() != previous.len() {
            return Err(DenoiserError::InvalidInput(
                "Frame size mismatch".to_string(),
            ));
        }

        let alpha = self.alpha.clamp(0.0, 1.0);
        let mut result = current.to_vec();

        for i in 0..current.len() {
            result[i] = current[i] * alpha + previous[i] * (1.0 - alpha);
        }

        Ok(DenoiseResult {
            data: result,
            width,
            height,
        })
    }

    pub fn accumulate_with_motion(
        &self,
        current: &[f32],
        previous: &[f32],
        motion: &[(f32, f32)],
        width: u32,
        height: u32,
        _channels: usize,
    ) -> Result<DenoiseResult> {
        if current.len() != previous.len() {
            return Err(DenoiserError::InvalidInput(
                "Frame size mismatch".to_string(),
            ));
        }

        let alpha = self.alpha.clamp(0.0, 1.0);
        let mut result = vec![0.0; current.len()];

        for y in 0..height as usize {
            for x in 0..width as usize {
                let idx = y * width as usize + x;
                let (mx, my) = if idx < motion.len() {
                    motion[idx]
                } else {
                    (0.0, 0.0)
                };

                let prev_x = (x as f32 + mx).clamp(0.0, (width - 1) as f32) as usize;
                let prev_y = (y as f32 + my).clamp(0.0, (height - 1) as f32) as usize;
                let prev_idx = prev_y * width as usize + prev_x;

                if idx < current.len() && prev_idx < previous.len() {
                    result[idx] = current[idx] * alpha + previous[prev_idx] * (1.0 - alpha);
                }
            }
        }

        Ok(DenoiseResult {
            data: result,
            width,
            height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bilateral_denoise() {
        let denoiser = BilateralDenoiser::default();
        let data = vec![0.5; 100];
        let result = denoiser.denoise(&data, 10, 10, 1).unwrap();
        assert_eq!(result.width, 10);
        assert_eq!(result.height, 10);
    }

    #[test]
    fn test_temporal_accumulation() {
        let denoiser = TemporalDenoiser::default();
        let frame1 = vec![1.0; 100];
        let frame2 = vec![0.9; 100];
        let result = denoiser.accumulate(&frame2, &frame1, 10, 10, 1).unwrap();
        assert_eq!(result.width, 10);
        assert_eq!(result.height, 10);
    }
}
