use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{Duration, Instant};

use ahash::AHasher;
use std::hash::{Hash, Hasher};

use super::{Store, Value};

const NUM_SHARDS: usize = 64;

struct Entry {
    value: Value,
    expires_at: Option<Instant>,
}

impl Entry {
    fn is_expired(&self) -> bool {
        self.expires_at.is_some_and(|t| Instant::now() >= t)
    }
}

pub struct ShardedStore {
    shards: Vec<RwLock<HashMap<String, Entry>>>,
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

    pub fn cleanup_expired(&self) {
        for shard in &self.shards {
            let mut map = shard.write().unwrap();
            map.retain(|_, entry| !entry.is_expired());
        }
    }

    pub fn sample_and_cleanup(&self) {
        use rand::seq::IteratorRandom;
        let mut rng = rand::rng();

        for shard in &self.shards {
            loop {
                let expired_count = {
                    let map = shard.read().unwrap();
                    if map.is_empty() {
                        break;
                    }
                    let sample: Vec<&String> = map.keys().choose_multiple(&mut rng, 20);
                    let expired: Vec<String> = sample
                        .into_iter()
                        .filter(|k| map.get(*k).is_some_and(|e| e.is_expired()))
                        .cloned()
                        .collect();
                    let count = expired.len();
                    drop(map);

                    let mut map = shard.write().unwrap();
                    for key in &expired {
                        if let Some(entry) = map.get(key) {
                            if entry.is_expired() {
                                map.remove(key);
                            }
                        }
                    }
                    count
                };

                // If less than 25% of sampled keys were expired, stop
                if expired_count < 5 {
                    break;
                }
            }
        }
    }
}

impl Store for ShardedStore {
    fn get(&self, key: &str) -> Option<String> {
        let idx = self.shard_index(key);
        let map = self.shards[idx].read().unwrap();
        match map.get(key) {
            Some(entry) if !entry.is_expired() => Some(entry.value.as_string()),
            Some(_) => {
                // Lazy expiration: need write lock
                drop(map);
                let mut map = self.shards[idx].write().unwrap();
                if let Some(entry) = map.get(key) {
                    if entry.is_expired() {
                        map.remove(key);
                    }
                }
                None
            }
            None => None,
        }
    }

    fn set(&self, key: &str, value: &str) {
        let idx = self.shard_index(key);
        let val = match value.parse::<i64>() {
            Ok(n) => Value::Integer(n),
            Err(_) => Value::String(value.to_string()),
        };
        self.shards[idx].write().unwrap().insert(
            key.to_string(),
            Entry {
                value: val,
                expires_at: None,
            },
        );
    }

    fn set_with_expiry(&self, key: &str, value: &str, ttl: Duration) {
        let idx = self.shard_index(key);
        let val = match value.parse::<i64>() {
            Ok(n) => Value::Integer(n),
            Err(_) => Value::String(value.to_string()),
        };
        self.shards[idx].write().unwrap().insert(
            key.to_string(),
            Entry {
                value: val,
                expires_at: Some(Instant::now() + ttl),
            },
        );
    }

    fn del(&self, key: &str) -> bool {
        let idx = self.shard_index(key);
        self.shards[idx].write().unwrap().remove(key).is_some()
    }

    fn dbsize(&self) -> usize {
        self.shards
            .iter()
            .map(|s| {
                s.read()
                    .unwrap()
                    .values()
                    .filter(|e| !e.is_expired())
                    .count()
            })
            .sum()
    }

    fn flushdb(&self) {
        for shard in &self.shards {
            shard.write().unwrap().clear();
        }
    }

    fn incr(&self, key: &str, delta: i64) -> Result<i64, String> {
        let idx = self.shard_index(key);
        let mut map = self.shards[idx].write().unwrap();

        match map.get(key) {
            Some(entry) if entry.is_expired() => {
                map.remove(key);
                map.insert(
                    key.to_string(),
                    Entry {
                        value: Value::Integer(delta),
                        expires_at: None,
                    },
                );
                Ok(delta)
            }
            Some(entry) => {
                let current = entry
                    .value
                    .as_integer()
                    .ok_or_else(|| "ERR value is not an integer or out of range".to_string())?;
                let new_val = current
                    .checked_add(delta)
                    .ok_or_else(|| "ERR increment would overflow".to_string())?;
                let expires_at = entry.expires_at;
                map.insert(
                    key.to_string(),
                    Entry {
                        value: Value::Integer(new_val),
                        expires_at,
                    },
                );
                Ok(new_val)
            }
            None => {
                map.insert(
                    key.to_string(),
                    Entry {
                        value: Value::Integer(delta),
                        expires_at: None,
                    },
                );
                Ok(delta)
            }
        }
    }

    fn mget(&self, keys: &[String]) -> Vec<Option<String>> {
        keys.iter().map(|k| self.get(k)).collect()
    }

    fn mset(&self, pairs: &[(String, String)]) {
        for (key, value) in pairs {
            self.set(key, value);
        }
    }

    fn exists(&self, key: &str) -> bool {
        let idx = self.shard_index(key);
        let map = self.shards[idx].read().unwrap();
        match map.get(key) {
            Some(entry) => !entry.is_expired(),
            None => false,
        }
    }

    fn keys(&self, pattern: &str) -> Vec<String> {
        let match_all = pattern == "*";
        let mut result = Vec::new();

        for shard in &self.shards {
            let map = shard.read().unwrap();
            for (key, entry) in map.iter() {
                if !entry.is_expired() && (match_all || glob_match(pattern, key)) {
                    result.push(key.clone());
                }
            }
        }

        result
    }

    fn ttl(&self, key: &str) -> i64 {
        let idx = self.shard_index(key);
        let map = self.shards[idx].read().unwrap();
        match map.get(key) {
            Some(entry) if entry.is_expired() => -2,
            Some(entry) => match entry.expires_at {
                Some(t) => {
                    let remaining = t.saturating_duration_since(Instant::now());
                    remaining.as_secs() as i64
                }
                None => -1,
            },
            None => -2,
        }
    }

    fn pttl(&self, key: &str) -> i64 {
        let idx = self.shard_index(key);
        let map = self.shards[idx].read().unwrap();
        match map.get(key) {
            Some(entry) if entry.is_expired() => -2,
            Some(entry) => match entry.expires_at {
                Some(t) => {
                    let remaining = t.saturating_duration_since(Instant::now());
                    remaining.as_millis() as i64
                }
                None => -1,
            },
            None => -2,
        }
    }

    fn expire(&self, key: &str, seconds: u64) -> bool {
        let idx = self.shard_index(key);
        let mut map = self.shards[idx].write().unwrap();
        match map.get_mut(key) {
            Some(entry) if !entry.is_expired() => {
                entry.expires_at = Some(Instant::now() + Duration::from_secs(seconds));
                true
            }
            _ => false,
        }
    }

    fn persist(&self, key: &str) -> bool {
        let idx = self.shard_index(key);
        let mut map = self.shards[idx].write().unwrap();
        match map.get_mut(key) {
            Some(entry) if !entry.is_expired() && entry.expires_at.is_some() => {
                entry.expires_at = None;
                true
            }
            _ => false,
        }
    }
}

fn glob_match(pattern: &str, s: &str) -> bool {
    let p = pattern.as_bytes();
    let s = s.as_bytes();
    let mut pi = 0;
    let mut si = 0;
    let mut star_p = usize::MAX;
    let mut star_s = 0;

    while si < s.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == s[si]) {
            pi += 1;
            si += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_p = pi;
            star_s = si;
            pi += 1;
        } else if star_p != usize::MAX {
            pi = star_p + 1;
            star_s += 1;
            si = star_s;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }

    pi == p.len()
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

    #[test]
    fn test_incr() {
        let store = ShardedStore::new();
        assert_eq!(store.incr("counter", 1).unwrap(), 1);
        assert_eq!(store.incr("counter", 1).unwrap(), 2);
        assert_eq!(store.incr("counter", 5).unwrap(), 7);
        assert_eq!(store.incr("counter", -3).unwrap(), 4);

        store.set("notnum", "hello");
        assert!(store.incr("notnum", 1).is_err());
    }

    #[test]
    fn test_mget_mset() {
        let store = ShardedStore::new();
        store.mset(&[
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
            ("c".to_string(), "3".to_string()),
        ]);

        let results = store.mget(&["a".to_string(), "b".to_string(), "missing".to_string()]);
        assert_eq!(results[0], Some("1".to_string()));
        assert_eq!(results[1], Some("2".to_string()));
        assert_eq!(results[2], None);
    }

    #[test]
    fn test_exists() {
        let store = ShardedStore::new();
        assert!(!store.exists("key"));
        store.set("key", "val");
        assert!(store.exists("key"));
    }

    #[test]
    fn test_keys_pattern() {
        let store = ShardedStore::new();
        store.set("user:1", "a");
        store.set("user:2", "b");
        store.set("item:1", "c");

        let mut keys = store.keys("user:*");
        keys.sort();
        assert_eq!(keys, vec!["user:1", "user:2"]);

        let all = store.keys("*");
        assert_eq!(all.len(), 3);
    }

    #[test]
    fn test_glob_match() {
        assert!(glob_match("*", "anything"));
        assert!(glob_match("user:*", "user:123"));
        assert!(!glob_match("user:*", "item:123"));
        assert!(glob_match("h?llo", "hello"));
        assert!(glob_match("h?llo", "hallo"));
        assert!(!glob_match("h?llo", "hllo"));
    }

    #[test]
    fn test_expiry() {
        let store = ShardedStore::new();
        store.set_with_expiry("key", "val", Duration::from_millis(50));
        assert_eq!(store.get("key"), Some("val".to_string()));

        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(store.get("key"), None);
    }

    #[test]
    fn test_ttl_pttl() {
        let store = ShardedStore::new();
        assert_eq!(store.ttl("missing"), -2);

        store.set("key", "val");
        assert_eq!(store.ttl("key"), -1);

        store.expire("key", 10);
        let ttl = store.ttl("key");
        assert!(ttl > 0 && ttl <= 10);
    }

    #[test]
    fn test_persist() {
        let store = ShardedStore::new();
        store.set("key", "val");
        assert!(!store.persist("key")); // no TTL

        store.expire("key", 10);
        assert!(store.persist("key"));
        assert_eq!(store.ttl("key"), -1);
    }
}
