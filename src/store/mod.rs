pub mod sharded;
pub mod simple;

pub trait Store: Send + Sync {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str);
    fn del(&self, key: &str) -> bool;
    fn dbsize(&self) -> usize;
    fn flushdb(&self);
}
