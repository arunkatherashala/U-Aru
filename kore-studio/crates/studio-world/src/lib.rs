//! Worlds for KORE Studio: makes what the recipe of a project describes.
//!
//! * [`terrain`] builds ground from noise, hills and even places,
//! * [`sky`] gives colours and light for the height of the sun,
//! * [`scatter`] places props, [`props`] builds them from `.killer` files,
//! * [`weather`] says where every drop and flake is at a moment,
//! * [`show`] puts all of it into the copy of a project made for one picture,
//! * [`bake`] runs the physics and writes the movement as keys into a clip.
//!
//! Everything depends on the recipe and the time alone.

pub mod bake;
pub mod convert;
pub mod props;
pub mod scatter;
pub mod show;
pub mod sky;
pub mod terrain;
pub mod weather;

pub use bake::{bake, bake_missing, Baked};
pub use show::show;

use std::sync::{Arc, Mutex};

/// Finished parts by their recipe; the ones not used for longest are dropped.
pub(crate) struct Cache<K, V> {
    known: Mutex<Vec<(K, Arc<V>)>>,
    limit: usize,
}

impl<K: PartialEq + Clone, V> Cache<K, V> {
    pub(crate) const fn new(limit: usize) -> Self {
        Cache { known: Mutex::new(Vec::new()), limit }
    }

    pub(crate) fn get(&self, key: &K, make: impl FnOnce() -> V) -> Arc<V> {
        let find = |known: &mut Vec<(K, Arc<V>)>| {
            let i = known.iter().position(|(k, _)| k == key)?;
            let entry = known.remove(i);
            let value = entry.1.clone();
            known.push(entry);
            Some(value)
        };
        if let Some(v) = find(&mut self.known.lock().unwrap_or_else(|e| e.into_inner())) {
            return v;
        }
        // Made without the lock, so that a maker may use the cache too.
        let value = Arc::new(make());
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        known.push((key.clone(), value.clone()));
        if known.len() > self.limit {
            known.remove(0);
        }
        value
    }
}

/// Numbers that depend on a seed alone.
pub(crate) struct Random(u64);

impl Random {
    pub(crate) fn new(seed: u32, stream: u32) -> Random {
        Random((u64::from(seed) << 32 | u64::from(stream)).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D)
    }
    /// 0 up to, but not, 1.
    pub(crate) fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
}
