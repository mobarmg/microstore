pub mod sharded;
pub mod simple;

use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    String(String),
    Integer(i64),
}

impl Value {
    pub fn as_string(&self) -> String {
        match self {
            Value::String(s) => s.clone(),
            Value::Integer(n) => n.to_string(),
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Value::Integer(n) => Some(*n),
            Value::String(s) => s.parse::<i64>().ok(),
        }
    }
}

pub trait Store: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str);
    fn set_with_expiry(&self, key: &str, value: &str, ttl: Duration);
    fn del(&self, key: &str) -> bool;
    fn dbsize(&self) -> usize;
    fn flushdb(&self);
    fn incr(&self, key: &str, delta: i64) -> Result<i64, String>;
    fn mget(&self, keys: &[String]) -> Vec<Option<String>>;
    fn mset(&self, pairs: &[(String, String)]);
    fn exists(&self, key: &str) -> bool;
    fn keys(&self, pattern: &str) -> Vec<String>;
    fn ttl(&self, key: &str) -> i64;
    fn pttl(&self, key: &str) -> i64;
    fn expire(&self, key: &str, seconds: u64) -> bool;
    fn persist(&self, key: &str) -> bool;
}
