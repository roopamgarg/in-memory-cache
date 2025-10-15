use std::collections::hash_map::RandomState;

use lru::LruCache;

/// Tracks recency and byte capacity per shard.
pub struct LruState {
    inner: LruCache<Vec<u8>, usize, RandomState>,
    current_bytes: usize,
    max_bytes: usize,
}

impl LruState {
    pub fn new(max_bytes: usize) -> Self {
        LruState {
            inner: LruCache::unbounded_with_hasher(RandomState::new()),
            current_bytes: 0,
            max_bytes,
        }
    }

    /// Move key to the front if present.
    pub fn touch(&mut self, key: &[u8]) {
        let _ = self.inner.get(key);
    }

    /// Record a set/update and return evicted keys (if any).
    pub fn record_set(&mut self, key: Vec<u8>, size: usize) -> Vec<Vec<u8>> {
        let mut evicted = Vec::new();

        if let Some(prev) = self.inner.put(key, size) {
            self.current_bytes = self.current_bytes.saturating_sub(prev);
        }
        self.current_bytes = self.current_bytes.saturating_add(size);

        while self.current_bytes > self.max_bytes {
            if let Some((old_key, old_size)) = self.inner.pop_lru() {
                self.current_bytes = self.current_bytes.saturating_sub(old_size);
                evicted.push(old_key);
            } else {
                break;
            }
        }

        evicted
    }

    /// Remove a key if present and return its tracked size.
    pub fn record_delete(&mut self, key: &[u8]) -> Option<usize> {
        self.inner.pop(key).map(|size| {
            self.current_bytes = self.current_bytes.saturating_sub(size);
            size
        })
    }
}

