use std::sync::Arc;
use std::time::Duration;

use crate::store::sharded::ShardedStore;

pub fn spawn_expiry_task(store: Arc<ShardedStore>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(100));
        loop {
            interval.tick().await;
            store.sample_and_cleanup();
        }
    });
}
