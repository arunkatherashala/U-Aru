#!/bin/bash
cd kore-studio/crates/studio-assetlib
# Create a temporary standalone Cargo.toml for testing
cp Cargo.toml Cargo.toml.bak
cat > Cargo.toml.test << 'CARGO'
[package]
name = "studio-assetlib"
version = "0.1.0"
edition = "2021"
license = "MIT"

[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
tokio = { version = "1.0", features = ["full"] }
regex = "1.0"
sha2 = "0.10"
thiserror = "1.0"
chrono = { version = "0.4", features = ["serde"] }

[dev-dependencies]
tempfile = "3.0"
CARGO
# Try to build with the test Cargo.toml
CARGO_MANIFEST_DIR=. cargo build --manifest-path Cargo.toml.test 2>&1 | tail -50
