use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Supported export formats
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExportFormat {
    PNG,
    JPG,
    WebP,
    PSD,
    SVG,
    PDF,
    TGA,
    OpenEXR,
}

impl ExportFormat {
    pub fn extension(&self) -> &str {
        match self {
            ExportFormat::PNG => "png",
            ExportFormat::JPG => "jpg",
            ExportFormat::WebP => "webp",
            ExportFormat::PSD => "psd",
            ExportFormat::SVG => "svg",
            ExportFormat::PDF => "pdf",
            ExportFormat::TGA => "tga",
            ExportFormat::OpenEXR => "exr",
        }
    }

    pub fn mime_type(&self) -> &str {
        match self {
            ExportFormat::PNG => "image/png",
            ExportFormat::JPG => "image/jpeg",
            ExportFormat::WebP => "image/webp",
            ExportFormat::PSD => "image/vnd.adobe.photoshop",
            ExportFormat::SVG => "image/svg+xml",
            ExportFormat::PDF => "application/pdf",
            ExportFormat::TGA => "image/x-tga",
            ExportFormat::OpenEXR => "image/x-exr",
        }
    }

    pub fn supports_layers(&self) -> bool {
        matches!(self, ExportFormat::PSD | ExportFormat::OpenEXR)
    }

    pub fn supports_transparency(&self) -> bool {
        matches!(
            self,
            ExportFormat::PNG | ExportFormat::WebP | ExportFormat::TGA | ExportFormat::OpenEXR
        )
    }

    pub fn is_lossy(&self) -> bool {
        matches!(self, ExportFormat::JPG | ExportFormat::WebP)
    }
}

/// Export options for customizing output
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportOptions {
    pub format: ExportFormat,
    pub width: u32,
    pub height: u32,
    pub quality: u8,
    pub preserve_layers: bool,
    pub include_metadata: bool,
    pub color_space: String,
    pub compression: CompressionLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum CompressionLevel {
    None,
    Low,
    Medium,
    High,
    Maximum,
}

impl CompressionLevel {
    pub fn value(&self) -> u8 {
        match self {
            CompressionLevel::None => 0,
            CompressionLevel::Low => 25,
            CompressionLevel::Medium => 50,
            CompressionLevel::High => 75,
            CompressionLevel::Maximum => 100,
        }
    }
}

impl ExportOptions {
    pub fn new(format: ExportFormat, width: u32, height: u32) -> Self {
        Self {
            format,
            width: width.max(1),
            height: height.max(1),
            quality: 85,
            preserve_layers: false,
            include_metadata: true,
            color_space: "sRGB".to_string(),
            compression: CompressionLevel::Medium,
        }
    }

    pub fn with_quality(mut self, quality: u8) -> Self {
        self.quality = quality.max(1).min(100);
        self
    }

    pub fn with_compression(mut self, compression: CompressionLevel) -> Self {
        self.compression = compression;
        self
    }

    pub fn with_layers(mut self, preserve: bool) -> Self {
        if preserve && !self.format.supports_layers() {
            self.preserve_layers = false;
        } else {
            self.preserve_layers = preserve;
        }
        self
    }

    pub fn pixel_count(&self) -> u64 {
        self.width as u64 * self.height as u64
    }

    pub fn estimated_file_size(&self) -> u64 {
        let base_size = self.pixel_count() * 4; // 4 bytes per pixel (RGBA)

        let compression_factor = match self.compression {
            CompressionLevel::None => 1.0,
            CompressionLevel::Low => 0.6,
            CompressionLevel::Medium => 0.4,
            CompressionLevel::High => 0.25,
            CompressionLevel::Maximum => 0.1,
        };

        (base_size as f32 * compression_factor) as u64
    }
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self::new(ExportFormat::PNG, 1920, 1080)
    }
}

/// Metadata for exported files
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportMetadata {
    pub title: String,
    pub author: String,
    pub description: String,
    pub tags: Vec<String>,
    pub created_at: u64,
    pub modified_at: u64,
    pub version: String,
}

impl ExportMetadata {
    pub fn new(title: String, author: String) -> Self {
        Self {
            title,
            author,
            description: String::new(),
            tags: Vec::new(),
            created_at: 0,
            modified_at: 0,
            version: "1.0".to_string(),
        }
    }

    pub fn add_tag(&mut self, tag: String) {
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
        }
    }

    pub fn to_map(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("title".to_string(), self.title.clone());
        map.insert("author".to_string(), self.author.clone());
        map.insert("description".to_string(), self.description.clone());
        map.insert("tags".to_string(), self.tags.join(","));
        map.insert("created_at".to_string(), self.created_at.to_string());
        map.insert("modified_at".to_string(), self.modified_at.to_string());
        map.insert("version".to_string(), self.version.clone());
        map
    }
}

impl Default for ExportMetadata {
    fn default() -> Self {
        Self::new("Untitled".to_string(), "Unknown".to_string())
    }
}

/// Export result information
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportResult {
    pub success: bool,
    pub output_path: String,
    pub format: ExportFormat,
    pub file_size: u64,
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub error_message: Option<String>,
}

impl ExportResult {
    pub fn success(
        output_path: String,
        format: ExportFormat,
        file_size: u64,
        width: u32,
        height: u32,
        duration_ms: u64,
    ) -> Self {
        Self {
            success: true,
            output_path,
            format,
            file_size,
            width,
            height,
            duration_ms,
            error_message: None,
        }
    }

    pub fn failure(error_message: String) -> Self {
        Self {
            success: false,
            output_path: String::new(),
            format: ExportFormat::PNG,
            file_size: 0,
            width: 0,
            height: 0,
            duration_ms: 0,
            error_message: Some(error_message),
        }
    }
}

/// Concept art exporter
pub struct ConceptExporter {
    export_history: Vec<ExportResult>,
    max_history: usize,
}

impl ConceptExporter {
    pub fn new(max_history: usize) -> Self {
        Self {
            export_history: Vec::new(),
            max_history,
        }
    }

    pub fn export(
        &mut self,
        options: ExportOptions,
        metadata: Option<ExportMetadata>,
    ) -> ExportResult {
        // Simulate export process
        let file_size = options.estimated_file_size();
        let output_path = format!(
            "export_{}.{}",
            metadata.as_ref().map(|m| &m.title).unwrap_or(&"untitled".to_string()),
            options.format.extension()
        );

        let result = ExportResult::success(
            output_path,
            options.format,
            file_size,
            options.width,
            options.height,
            100,
        );

        if self.export_history.len() >= self.max_history {
            self.export_history.remove(0);
        }
        self.export_history.push(result.clone());

        result
    }

    pub fn batch_export(&mut self, options: ExportOptions, formats: &[ExportFormat]) -> Vec<ExportResult> {
        formats
            .iter()
            .map(|format| {
                let mut opts = options.clone();
                opts.format = *format;
                self.export(opts, None)
            })
            .collect()
    }

    pub fn get_history(&self) -> &[ExportResult] {
        &self.export_history
    }

    pub fn clear_history(&mut self) {
        self.export_history.clear();
    }

    pub fn history_count(&self) -> usize {
        self.export_history.len()
    }
}

impl Default for ConceptExporter {
    fn default() -> Self {
        Self::new(50)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_export_format_png() {
        assert_eq!(ExportFormat::PNG.extension(), "png");
        assert_eq!(ExportFormat::PNG.mime_type(), "image/png");
        assert!(ExportFormat::PNG.supports_transparency());
        assert!(!ExportFormat::PNG.is_lossy());
    }

    #[test]
    fn test_export_format_jpg() {
        assert_eq!(ExportFormat::JPG.extension(), "jpg");
        assert_eq!(ExportFormat::JPG.mime_type(), "image/jpeg");
        assert!(!ExportFormat::JPG.supports_transparency());
        assert!(ExportFormat::JPG.is_lossy());
    }

    #[test]
    fn test_export_format_webp() {
        assert_eq!(ExportFormat::WebP.extension(), "webp");
        assert!(ExportFormat::WebP.supports_transparency());
        assert!(ExportFormat::WebP.is_lossy());
    }

    #[test]
    fn test_export_format_psd() {
        assert_eq!(ExportFormat::PSD.extension(), "psd");
        assert!(ExportFormat::PSD.supports_layers());
    }

    #[test]
    fn test_export_format_svg() {
        assert_eq!(ExportFormat::SVG.extension(), "svg");
        assert!(ExportFormat::SVG.supports_transparency());
        assert!(!ExportFormat::SVG.is_lossy());
    }

    #[test]
    fn test_export_format_pdf() {
        assert_eq!(ExportFormat::PDF.extension(), "pdf");
        assert!(!ExportFormat::PDF.is_lossy());
    }

    #[test]
    fn test_export_format_tga() {
        assert_eq!(ExportFormat::TGA.extension(), "tga");
        assert!(ExportFormat::TGA.supports_transparency());
    }

    #[test]
    fn test_export_format_exr() {
        assert_eq!(ExportFormat::OpenEXR.extension(), "exr");
        assert!(ExportFormat::OpenEXR.supports_layers());
        assert!(ExportFormat::OpenEXR.supports_transparency());
    }

    #[test]
    fn test_compression_level_values() {
        assert_eq!(CompressionLevel::None.value(), 0);
        assert_eq!(CompressionLevel::Low.value(), 25);
        assert_eq!(CompressionLevel::Medium.value(), 50);
        assert_eq!(CompressionLevel::High.value(), 75);
        assert_eq!(CompressionLevel::Maximum.value(), 100);
    }

    #[test]
    fn test_export_options_creation() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);
        assert_eq!(options.format, ExportFormat::PNG);
        assert_eq!(options.width, 1920);
        assert_eq!(options.height, 1080);
        assert_eq!(options.quality, 85);
    }

    #[test]
    fn test_export_options_with_quality() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080).with_quality(95);
        assert_eq!(options.quality, 95);
    }

    #[test]
    fn test_export_options_quality_clamping() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080).with_quality(150);
        assert_eq!(options.quality, 100);
    }

    #[test]
    fn test_export_options_with_compression() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080)
            .with_compression(CompressionLevel::High);
        assert_eq!(options.compression, CompressionLevel::High);
    }

    #[test]
    fn test_export_options_pixel_count() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);
        assert_eq!(options.pixel_count(), 1920 * 1080);
    }

    #[test]
    fn test_export_options_estimated_file_size() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080)
            .with_compression(CompressionLevel::Medium);

        let size = options.estimated_file_size();
        assert!(size > 0);
        assert!(size < 1920 * 1080 * 4); // Less than uncompressed
    }

    #[test]
    fn test_export_metadata_creation() {
        let metadata = ExportMetadata::new("MyArt".to_string(), "John Doe".to_string());
        assert_eq!(metadata.title, "MyArt");
        assert_eq!(metadata.author, "John Doe");
    }

    #[test]
    fn test_export_metadata_add_tag() {
        let mut metadata = ExportMetadata::new("MyArt".to_string(), "John Doe".to_string());
        metadata.add_tag("character".to_string());
        metadata.add_tag("concept".to_string());

        assert_eq!(metadata.tags.len(), 2);
    }

    #[test]
    fn test_export_metadata_to_map() {
        let mut metadata = ExportMetadata::new("MyArt".to_string(), "John Doe".to_string());
        metadata.add_tag("character".to_string());

        let map = metadata.to_map();
        assert_eq!(map.get("title").unwrap(), "MyArt");
        assert_eq!(map.get("author").unwrap(), "John Doe");
    }

    #[test]
    fn test_export_result_success() {
        let result = ExportResult::success(
            "output.png".to_string(),
            ExportFormat::PNG,
            1024,
            1920,
            1080,
            100,
        );

        assert!(result.success);
        assert_eq!(result.output_path, "output.png");
        assert!(result.error_message.is_none());
    }

    #[test]
    fn test_export_result_failure() {
        let result = ExportResult::failure("Failed to export".to_string());

        assert!(!result.success);
        assert!(result.error_message.is_some());
    }

    #[test]
    fn test_concept_exporter_creation() {
        let exporter = ConceptExporter::new(50);
        assert_eq!(exporter.history_count(), 0);
    }

    #[test]
    fn test_concept_exporter_export() {
        let mut exporter = ConceptExporter::new(50);
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);

        let result = exporter.export(options, None);

        assert!(result.success);
        assert_eq!(exporter.history_count(), 1);
    }

    #[test]
    fn test_concept_exporter_batch_export() {
        let mut exporter = ConceptExporter::new(50);
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);
        let formats = vec![ExportFormat::PNG, ExportFormat::JPG, ExportFormat::WebP];

        let results = exporter.batch_export(options, &formats);

        assert_eq!(results.len(), 3);
        assert!(results.iter().all(|r| r.success));
    }

    #[test]
    fn test_concept_exporter_history() {
        let mut exporter = ConceptExporter::new(50);
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);

        exporter.export(options.clone(), None);
        exporter.export(options, None);

        assert_eq!(exporter.history_count(), 2);
    }

    #[test]
    fn test_concept_exporter_clear_history() {
        let mut exporter = ConceptExporter::new(50);
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);

        exporter.export(options, None);
        exporter.clear_history();

        assert_eq!(exporter.history_count(), 0);
    }

    #[test]
    fn test_concept_exporter_max_history() {
        let mut exporter = ConceptExporter::new(3);
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080);

        for _ in 0..5 {
            exporter.export(options.clone(), None);
        }

        assert_eq!(exporter.history_count(), 3);
    }

    #[test]
    fn test_export_options_with_layers_unsupported() {
        let options = ExportOptions::new(ExportFormat::PNG, 1920, 1080)
            .with_layers(true);

        assert!(!options.preserve_layers);
    }

    #[test]
    fn test_export_options_with_layers_supported() {
        let options = ExportOptions::new(ExportFormat::PSD, 1920, 1080)
            .with_layers(true);

        assert!(options.preserve_layers);
    }
}
