use std::sync::Arc;

use bytes::Bytes;
use dashmap::DashMap;
use parking_lot::Mutex;

use crate::cache::lru::LruState;

type ShardMap = DashMap<Vec<u8>, Arc<Bytes>>;

pub struct Shard {
    map: ShardMap,
    lru: Mutex<LruState>,
}

impl Shard {
    pub fn new(max_bytes: usize) -> Self {
        Shard {
            map: DashMap::new(),
            lru: Mutex::new(LruState::new(max_bytes)),
        }
    }

    pub fn get(&self, key: &[u8]) -> Option<Arc<Bytes>> {
        if let Some(entry) = self.map.get(key) {
            let value = Arc::clone(&entry);
            drop(entry);
            self.touch(key);
            Some(value)
        } else {
            None
        }
    }

    pub fn set(&self, key: Bytes, value: Bytes) -> u64 {
        let key_vec = key.to_vec();
        let size = key_vec.len() + value.len();
        let value = Arc::new(value);

        let evicted_keys = {
            let mut lru = self.lru.lock();
            lru.record_set(key_vec.clone(), size)
        };

        self.map.insert(key_vec, value);

        let evicted = evicted_keys.len() as u64;
        if evicted > 0 {
            for k in evicted_keys {
                let _ = self.map.remove(&k);
            }
        }
        evicted
    }

    pub fn delete(&self, key: &[u8]) -> bool {
        let removed = self.map.remove(key).is_some();
        if removed {
            let mut lru = self.lru.lock();
            lru.record_delete(key);
        }
        removed
    }

    fn touch(&self, key: &[u8]) {
        let mut lru = self.lru.lock();
        lru.touch(key);
    }
}

