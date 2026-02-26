use std::collections::HashMap;
use std::sync::RwLock;

use ahash::AHasher;
use std::hash::{Hash, Hasher};

use super::Store;

const NUM_SHARDS: usize = 64;

pub struct ShardedStore {
    shards: Vec<RwLock<HashMap<String, String>>>,
}

impl Default for ShardedStore {
    fn default() -> Self {
        let mut shards = Vec::with_capacity(NUM_SHARDS);
        for _ in 0..NUM_SHARDS {
            shards.push(RwLock::new(HashMap::new()));
        }
        Self { shards }
    }
}

impl ShardedStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn shard_index(&self, key: &str) -> usize {
        let mut hasher = AHasher::default();
        key.hash(&mut hasher);
        hasher.finish() as usize % NUM_SHARDS
    }
}

impl Store for ShardedStore {
    fn get(&self, key: &str) -> Option<String> {
        let idx = self.shard_index(key);
        self.shards[idx].read().unwrap().get(key).cloned()
    }

    fn set(&self, key: &str, value: &str) {
        let idx = self.shard_index(key);
        self.shards[idx]
            .write()
            .unwrap()
            .insert(key.to_string(), value.to_string());
    }

    fn del(&self, key: &str) -> bool {
        let idx = self.shard_index(key);
        self.shards[idx].write().unwrap().remove(key).is_some()
    }

    fn dbsize(&self) -> usize {
        self.shards.iter().map(|s| s.read().unwrap().len()).sum()
    }

    fn flushdb(&self) {
        for shard in &self.shards {
            shard.write().unwrap().clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_operations() {
        let store = ShardedStore::new();
        assert_eq!(store.get("key"), None);

        store.set("key", "value");
        assert_eq!(store.get("key"), Some("value".to_string()));

        assert!(store.del("key"));
        assert_eq!(store.get("key"), None);
        assert!(!store.del("key"));
    }

    #[test]
    fn test_dbsize_and_flushdb() {
        let store = ShardedStore::new();
        assert_eq!(store.dbsize(), 0);

        for i in 0..100 {
            store.set(&format!("key{}", i), "val");
        }
        assert_eq!(store.dbsize(), 100);

        store.flushdb();
        assert_eq!(store.dbsize(), 0);
    }
}
