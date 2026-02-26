use std::collections::HashMap;
use std::sync::{Arc, Mutex};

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

    fn del(&self, key: &str) -> bool {
        self.data.lock().unwrap().remove(key).is_some()
    }

    fn dbsize(&self) -> usize {
        self.data.lock().unwrap().len()
    }

    fn flushdb(&self) {
        self.data.lock().unwrap().clear();
    }
}
