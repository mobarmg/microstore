use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::Store;

#[derive(Clone)]
pub struct SimpleStore {
    data: Arc<Mutex<HashMap<String, String>>>,
}

impl Default for SimpleStore {
    fn default() -> Self {
        Self {
            data: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl SimpleStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Store for SimpleStore {
    fn get(&self, key: &str) -> Option<String> {
        self.data.lock().unwrap().get(key).cloned()
    }

    fn set(&self, key: &str, value: &str) {
        self.data
            .lock()
            .unwrap()
            .insert(key.to_string(), value.to_string());
    }

    fn set_with_expiry(&self, key: &str, value: &str, _ttl: Duration) {
        self.set(key, value);
    }

    fn del(&self, key: &str) -> bool {
        self.data.lock().unwrap().remove(key).is_some()
    }

    fn dbsize(&self) -> usize {
        self.data.lock().unwrap().len()
    }

    fn flushdb(&self) {
        self.data.lock().unwrap().clear();
    }

    fn incr(&self, key: &str, delta: i64) -> Result<i64, String> {
        let mut map = self.data.lock().unwrap();
        let current = match map.get(key) {
            Some(v) => v
                .parse::<i64>()
                .map_err(|_| "ERR value is not an integer or out of range".to_string())?,
            None => 0,
        };
        let new_val = current
            .checked_add(delta)
            .ok_or_else(|| "ERR increment would overflow".to_string())?;
        map.insert(key.to_string(), new_val.to_string());
        Ok(new_val)
    }

    fn mget(&self, keys: &[String]) -> Vec<Option<String>> {
        let map = self.data.lock().unwrap();
        keys.iter().map(|k| map.get(k).cloned()).collect()
    }

    fn mset(&self, pairs: &[(String, String)]) {
        let mut map = self.data.lock().unwrap();
        for (k, v) in pairs {
            map.insert(k.clone(), v.clone());
        }
    }

    fn exists(&self, key: &str) -> bool {
        self.data.lock().unwrap().contains_key(key)
    }

    fn keys(&self, _pattern: &str) -> Vec<String> {
        self.data.lock().unwrap().keys().cloned().collect()
    }

    fn ttl(&self, key: &str) -> i64 {
        if self.data.lock().unwrap().contains_key(key) {
            -1
        } else {
            -2
        }
    }

    fn pttl(&self, key: &str) -> i64 {
        self.ttl(key)
    }

    fn expire(&self, key: &str, _seconds: u64) -> bool {
        self.data.lock().unwrap().contains_key(key)
    }

    fn persist(&self, _key: &str) -> bool {
        false
    }
}
