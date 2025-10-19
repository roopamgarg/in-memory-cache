use std::hash::{BuildHasher, BuildHasherDefault};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use ahash::AHasher;
use bytes::Bytes;

use crate::cache::shard::Shard;

pub mod lru;
pub mod shard;

/// Configuration for the cache.
#[derive(Debug, Clone)]
pub struct CacheConfig {
    pub shards: usize,
    pub max_bytes: usize,
}

impl CacheConfig {
    pub fn builder() -> CacheBuilder {
        CacheBuilder::default()
    }
}

#[derive(Debug, Default, Clone)]
pub struct CacheBuilder {
    shards: Option<usize>,
    max_bytes: Option<usize>,
}

impl CacheBuilder {
    pub fn shards(mut self, shards: usize) -> Self {
        self.shards = Some(shards.max(1));
        self
    }

    pub fn max_bytes(mut self, max_bytes: usize) -> Self {
        self.max_bytes = Some(max_bytes);
        self
    }

    pub fn build(self) -> CacheConfig {
        let shard_count = self.shards.unwrap_or_else(num_cpus::get);
        let max_bytes = self.max_bytes.unwrap_or(128 * 1024 * 1024); // 128MB default
        CacheConfig {
            shards: shard_count,
            max_bytes,
        }
    }
}

/// Metrics counters for the cache.
#[derive(Debug, Default)]
pub struct CacheStats {
    hits: AtomicU64,
    misses: AtomicU64,
    evictions: AtomicU64,
}

impl CacheStats {
    fn incr_hit(&self) {
        self.hits.fetch_add(1, Ordering::Relaxed);
    }

    fn incr_miss(&self) {
        self.misses.fetch_add(1, Ordering::Relaxed);
    }

    fn incr_eviction(&self, count: u64) {
        self.evictions.fetch_add(count, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        StatsSnapshot {
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            evictions: self.evictions.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StatsSnapshot {
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

/// Main cache facade that distributes operations across shards.
pub struct Cache {
    shards: Vec<Shard>,
    stats: Arc<CacheStats>,
    hasher: BuildHasherDefault<AHasher>,
}

impl Cache {
    pub fn new(config: CacheConfig) -> Self {
        let per_shard_bytes = (config.max_bytes / config.shards.max(1)).max(1);

        let stats = Arc::new(CacheStats::default());
        let shards = (0..config.shards)
            .map(|_| Shard::new(per_shard_bytes))
            .collect();

        Cache {
            shards,
            stats,
            hasher: BuildHasherDefault::<AHasher>::default(),
        }
    }

    #[inline]
    fn shard_for(&self, key: &[u8]) -> &Shard {
        use std::hash::Hasher;

        let mut hasher = self.hasher.build_hasher();
        hasher.write(key);
        let idx = (hasher.finish() as usize) % self.shards.len();
        &self.shards[idx]
    }

    /// Retrieve a value, returning zero-copy shared bytes when present.
    pub fn get(&self, key: &[u8]) -> Option<Arc<Bytes>> {
        let shard = self.shard_for(key);
        let result = shard.get(key);
        match result {
            Some(_) => self.stats.incr_hit(),
            None => self.stats.incr_miss(),
        }
        result
    }

    /// Insert or update a value.
    pub fn set(&self, key: Bytes, value: Bytes) {
        let shard = self.shard_for(&key);
        let evicted = shard.set(key, value);
        if evicted > 0 {
            self.stats.incr_eviction(evicted);
        }
    }

    /// Remove a key if present.
    pub fn delete(&self, key: &[u8]) -> bool {
        let shard = self.shard_for(key);
        shard.delete(key)
    }

    pub fn stats(&self) -> StatsSnapshot {
        self.stats.snapshot()
    }
}

