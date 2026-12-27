//! Integration tests for studio-compress

use studio_compress::{
    brotli, lz4, streaming, zstd, CompressionAlgorithm, CompressionError, Result,
};

#[test]
fn test_all_algorithms_basic() {
    let data = b"Integration test data";

    // LZ4
    let compressed_lz4 = lz4::compress(data, 4).expect("lz4 compress failed");
    let decompressed_lz4 = lz4::decompress(&compressed_lz4).expect("lz4 decompress failed");
    assert_eq!(data, &decompressed_lz4[..]);

    // Zstd
    let compressed_zstd = zstd::compress(data, 3).expect("zstd compress failed");
    let decompressed_zstd = zstd::decompress(&compressed_zstd).expect("zstd decompress failed");
    assert_eq!(data, &decompressed_zstd[..]);

    // Brotli
    let compressed_brotli = brotli::compress(data, 11).expect("brotli compress failed");
    let decompressed_brotli =
        brotli::decompress(&compressed_brotli).expect("brotli decompress failed");
    assert_eq!(data, &decompressed_brotli[..]);
}

#[test]
fn test_unified_compress_decompress() {
    let data = b"Unified API test";

    for algorithm in &[
        CompressionAlgorithm::Lz4,
        CompressionAlgorithm::Zstd,
        CompressionAlgorithm::Brotli,
    ] {
        let compressed = studio_compress::compress(*algorithm, data, 4)
            .unwrap_or_else(|_| studio_compress::compress(*algorithm, data, 3).unwrap());
        let decompressed =
            studio_compress::decompress(*algorithm, &compressed).expect("decompress failed");
        assert_eq!(data, &decompressed[..]);
    }
}

#[test]
fn test_lz4_text_compression() {
    let text = "The quick brown fox jumps over the lazy dog. \
                The quick brown fox jumps over the lazy dog. \
                The quick brown fox jumps over the lazy dog.";

    let compressed = lz4::compress(text.as_bytes(), 4).expect("compress failed");
    let decompressed = lz4::decompress(&compressed).expect("decompress failed");

    assert_eq!(text.as_bytes(), &decompressed[..]);
}

#[test]
fn test_zstd_text_compression() {
    let text = "The quick brown fox jumps over the lazy dog. \
                The quick brown fox jumps over the lazy dog. \
                The quick brown fox jumps over the lazy dog.";

    let compressed = zstd::compress(text.as_bytes(), 3).expect("compress failed");
    let decompressed = zstd::decompress(&compressed).expect("decompress failed");

    assert_eq!(text.as_bytes(), &decompressed[..]);
}

#[test]
fn test_brotli_text_compression() {
    let text = "The quick brown fox jumps over the lazy dog. \
                The quick brown fox jumps over the lazy dog. \
                The quick brown fox jumps over the lazy dog.";

    let compressed = brotli::compress(text.as_bytes(), 11).expect("compress failed");
    let decompressed = brotli::decompress(&compressed).expect("decompress failed");

    assert_eq!(text.as_bytes(), &decompressed[..]);
}

#[test]
fn test_lz4_binary_data() {
    let data: Vec<u8> = (0..256).cycle().take(10000).collect();

    let compressed = lz4::compress(&data, 4).expect("compress failed");
    let decompressed = lz4::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_zstd_binary_data() {
    let data: Vec<u8> = (0..256).cycle().take(10000).collect();

    let compressed = zstd::compress(&data, 3).expect("compress failed");
    let decompressed = zstd::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_brotli_binary_data() {
    let data: Vec<u8> = (0..256).cycle().take(10000).collect();

    let compressed = brotli::compress(&data, 11).expect("compress failed");
    let decompressed = brotli::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_lz4_repetitive_pattern() {
    let pattern = vec![1u8, 2, 3, 4, 5];
    let data: Vec<u8> = pattern.iter().cycle().take(100000).copied().collect();

    let compressed = lz4::compress(&data, 4).expect("compress failed");
    let decompressed = lz4::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_zstd_repetitive_pattern() {
    let pattern = vec![1u8, 2, 3, 4, 5];
    let data: Vec<u8> = pattern.iter().cycle().take(100000).copied().collect();

    let compressed = zstd::compress(&data, 3).expect("compress failed");
    let decompressed = zstd::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_brotli_repetitive_pattern() {
    let pattern = vec![1u8, 2, 3, 4, 5];
    let data: Vec<u8> = pattern.iter().cycle().take(100000).copied().collect();

    let compressed = brotli::compress(&data, 11).expect("compress failed");
    let decompressed = brotli::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_all_algorithms_empty_data() {
    let empty = b"";

    let lz4_result = lz4::compress(empty, 4).expect("lz4 compress failed");
    assert!(lz4_result.is_empty());

    let zstd_result = zstd::compress(empty, 3).expect("zstd compress failed");
    assert!(zstd_result.is_empty());

    let brotli_result = brotli::compress(empty, 11).expect("brotli compress failed");
    assert!(brotli_result.is_empty());
}

#[test]
fn test_streaming_lz4_basic() {
    let mut compressor = streaming::StreamingCompressor::new(CompressionAlgorithm::Lz4, 4);
    let data = vec![42u8; 100000];

    let compressed = compressor.compress(&data).expect("compress failed");
    assert!(!compressed.is_empty());
}

#[test]
fn test_streaming_zstd_basic() {
    let mut compressor = streaming::StreamingCompressor::new(CompressionAlgorithm::Zstd, 3);
    let data = vec![99u8; 100000];

    let compressed = compressor.compress(&data).expect("compress failed");
    assert!(!compressed.is_empty());
}

#[test]
fn test_streaming_brotli_basic() {
    let mut compressor = streaming::StreamingCompressor::new(CompressionAlgorithm::Brotli, 11);
    let data = vec![77u8; 100000];

    let compressed = compressor.compress(&data).expect("compress failed");
    assert!(!compressed.is_empty());
}

#[test]
fn test_streaming_decompress_lz4() {
    let data = b"streaming decompression test";
    let compressed = lz4::compress(data, 4).expect("compress failed");

    let mut decompressor = streaming::StreamingDecompressor::new(CompressionAlgorithm::Lz4);
    let decompressed = decompressor.decompress(&compressed).expect("decompress failed");

    assert_eq!(data, &decompressed[..]);
}

#[test]
fn test_streaming_decompress_zstd() {
    let data = b"streaming decompression test";
    let compressed = zstd::compress(data, 3).expect("compress failed");

    let mut decompressor = streaming::StreamingDecompressor::new(CompressionAlgorithm::Zstd);
    let decompressed = decompressor.decompress(&compressed).expect("decompress failed");

    assert_eq!(data, &decompressed[..]);
}

#[test]
fn test_streaming_decompress_brotli() {
    let data = b"streaming decompression test";
    let compressed = brotli::compress(data, 11).expect("compress failed");

    let mut decompressor = streaming::StreamingDecompressor::new(CompressionAlgorithm::Brotli);
    let decompressed = decompressor.decompress(&compressed).expect("decompress failed");

    assert_eq!(data, &decompressed[..]);
}

#[test]
fn test_compression_ratio_calculation() {
    let original = 1000;
    let compressed = 500;

    let ratio = streaming::compression_ratio(original, compressed);
    assert!(ratio >= 49.0 && ratio <= 51.0);
}

#[test]
fn test_compression_ratio_zero_original() {
    let ratio = streaming::compression_ratio(0, 100);
    assert_eq!(ratio, 0.0);
}

#[test]
fn test_lz4_different_levels() {
    let data = b"Level testing data";

    let compressed_1 = lz4::compress(data, 1).expect("level 1 failed");
    let compressed_4 = lz4::compress(data, 4).expect("level 4 failed");
    let compressed_12 = lz4::compress(data, 12).expect("level 12 failed");

    let decompressed_1 = lz4::decompress(&compressed_1).expect("decompress 1 failed");
    let decompressed_4 = lz4::decompress(&compressed_4).expect("decompress 4 failed");
    let decompressed_12 = lz4::decompress(&compressed_12).expect("decompress 12 failed");

    assert_eq!(data, &decompressed_1[..]);
    assert_eq!(data, &decompressed_4[..]);
    assert_eq!(data, &decompressed_12[..]);
}

#[test]
fn test_zstd_different_levels() {
    let data = b"Level testing data";

    let compressed_1 = zstd::compress(data, 1).expect("level 1 failed");
    let compressed_3 = zstd::compress(data, 3).expect("level 3 failed");
    let compressed_22 = zstd::compress(data, 22).expect("level 22 failed");

    let decompressed_1 = zstd::decompress(&compressed_1).expect("decompress 1 failed");
    let decompressed_3 = zstd::decompress(&compressed_3).expect("decompress 3 failed");
    let decompressed_22 = zstd::decompress(&compressed_22).expect("decompress 22 failed");

    assert_eq!(data, &decompressed_1[..]);
    assert_eq!(data, &decompressed_3[..]);
    assert_eq!(data, &decompressed_22[..]);
}

#[test]
fn test_brotli_different_levels() {
    let data = b"Level testing data";

    let compressed_0 = brotli::compress(data, 0).expect("level 0 failed");
    let compressed_6 = brotli::compress(data, 6).expect("level 6 failed");
    let compressed_11 = brotli::compress(data, 11).expect("level 11 failed");

    let decompressed_0 = brotli::decompress(&compressed_0).expect("decompress 0 failed");
    let decompressed_6 = brotli::decompress(&compressed_6).expect("decompress 6 failed");
    let decompressed_11 = brotli::decompress(&compressed_11).expect("decompress 11 failed");

    assert_eq!(data, &decompressed_0[..]);
    assert_eq!(data, &decompressed_6[..]);
    assert_eq!(data, &decompressed_11[..]);
}

#[test]
fn test_large_data_lz4() {
    let data = vec![123u8; 1000000];

    let compressed = lz4::compress(&data, 4).expect("compress failed");
    let decompressed = lz4::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_large_data_zstd() {
    let data = vec![123u8; 1000000];

    let compressed = zstd::compress(&data, 3).expect("compress failed");
    let decompressed = zstd::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_large_data_brotli() {
    let data = vec![123u8; 500000];

    let compressed = brotli::compress(&data, 11).expect("compress failed");
    let decompressed = brotli::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_mixed_content_lz4() {
    let mut data = vec![1u8, 2, 3, 4, 5; 10000];
    data.extend_from_slice(b"Mixed text content");
    data.extend_from_slice(&vec![0xAB, 0xCD, 0xEF; 1000]);

    let compressed = lz4::compress(&data, 4).expect("compress failed");
    let decompressed = lz4::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_mixed_content_zstd() {
    let mut data = vec![1u8, 2, 3, 4, 5; 10000];
    data.extend_from_slice(b"Mixed text content");
    data.extend_from_slice(&vec![0xAB, 0xCD, 0xEF; 1000]);

    let compressed = zstd::compress(&data, 3).expect("compress failed");
    let decompressed = zstd::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_mixed_content_brotli() {
    let mut data = vec![1u8, 2, 3, 4, 5; 10000];
    data.extend_from_slice(b"Mixed text content");
    data.extend_from_slice(&vec![0xAB, 0xCD, 0xEF; 1000]);

    let compressed = brotli::compress(&data, 11).expect("compress failed");
    let decompressed = brotli::decompress(&compressed).expect("decompress failed");

    assert_eq!(data, decompressed);
}

#[test]
fn test_streaming_with_callback() {
    let mut compressor = streaming::StreamingCompressor::new(CompressionAlgorithm::Lz4, 4);
    let data = vec![99u8; 200000];
    let mut collected = Vec::new();

    compressor
        .compress_chunked(&data, |chunk| {
            collected.extend_from_slice(chunk);
            Ok(())
        })
        .expect("chunked compress failed");

    assert!(!collected.is_empty());
}

#[test]
fn test_streaming_custom_chunk_size() {
    let mut compressor = streaming::StreamingCompressor::new(CompressionAlgorithm::Zstd, 3)
        .with_chunk_size(32768);

    let data = vec![42u8; 500000];
    let compressed = compressor.compress(&data).expect("compress failed");

    assert!(!compressed.is_empty());
}

#[test]
fn test_lz4_compression_info() {
    let info = lz4::compression_info();
    assert_eq!(info.algorithm, "LZ4");
    assert_eq!(info.min_level, 1);
    assert_eq!(info.max_level, 12);
    assert_eq!(info.default_level, 4);
}

#[test]
fn test_zstd_compression_info() {
    let info = zstd::compression_info();
    assert_eq!(info.algorithm, "Zstandard");
    assert_eq!(info.min_level, 1);
    assert_eq!(info.max_level, 22);
    assert_eq!(info.default_level, 3);
}

#[test]
fn test_brotli_compression_info() {
    let info = brotli::compression_info();
    assert_eq!(info.algorithm, "Brotli");
    assert_eq!(info.min_level, 0);
    assert_eq!(info.max_level, 11);
    assert_eq!(info.default_level, 11);
}

#[test]
fn test_streaming_lz4_chunked_decompress() {
    let data = b"Chunked streaming test data";
    let compressed = lz4::compress(data, 4).expect("compress failed");

    let mut decompressor = streaming::StreamingDecompressor::new(CompressionAlgorithm::Lz4)
        .with_chunk_size(16384);

    let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
    assert_eq!(data, &decompressed[..]);
}

#[test]
fn test_streaming_zstd_chunked_decompress() {
    let data = b"Chunked streaming test data";
    let compressed = zstd::compress(data, 3).expect("compress failed");

    let mut decompressor = streaming::StreamingDecompressor::new(CompressionAlgorithm::Zstd)
        .with_chunk_size(16384);

    let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
    assert_eq!(data, &decompressed[..]);
}

#[test]
fn test_streaming_brotli_chunked_decompress() {
    let data = b"Chunked streaming test data";
    let compressed = brotli::compress(data, 11).expect("compress failed");

    let mut decompressor = streaming::StreamingDecompressor::new(CompressionAlgorithm::Brotli)
        .with_chunk_size(16384);

    let decompressed = decompressor.decompress(&compressed).expect("decompress failed");
    assert_eq!(data, &decompressed[..]);
}

#[test]
fn test_all_algorithms_interop() {
    let data = b"Interop test data for all compression algorithms";

    for algorithm in &[
        CompressionAlgorithm::Lz4,
        CompressionAlgorithm::Zstd,
        CompressionAlgorithm::Brotli,
    ] {
        let level = match algorithm {
            CompressionAlgorithm::Lz4 => 4,
            CompressionAlgorithm::Zstd => 3,
            CompressionAlgorithm::Brotli => 11,
        };

        let compressed = studio_compress::compress(*algorithm, data, level)
            .expect("compress failed");
        let decompressed = studio_compress::decompress(*algorithm, &compressed)
            .expect("decompress failed");

        assert_eq!(data, &decompressed[..]);
    }
}

#[test]
fn test_round_trip_all_algorithms() {
    let test_data = vec![
        b"short".to_vec(),
        b"medium length test data for compression".to_vec(),
        vec![42u8; 100000],
    ];

    for data in test_data {
        for algorithm in &[
            CompressionAlgorithm::Lz4,
            CompressionAlgorithm::Zstd,
            CompressionAlgorithm::Brotli,
        ] {
            let level = match algorithm {
                CompressionAlgorithm::Lz4 => 4,
                CompressionAlgorithm::Zstd => 3,
                CompressionAlgorithm::Brotli => 11,
            };

            let compressed =
                studio_compress::compress(*algorithm, &data, level).expect("compress failed");
            let decompressed =
                studio_compress::decompress(*algorithm, &compressed).expect("decompress failed");

            assert_eq!(data, decompressed);
        }
    }
}
