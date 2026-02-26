use std::sync::Arc;
use tokio::net::TcpListener;

use microstore::connection;
use microstore::store::sharded::ShardedStore;
use microstore::store::Store;

#[tokio::main]
async fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(6380);

    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).await.expect("failed to bind");

    println!("microstore listening on {}", addr);

    let store: Arc<dyn Store> = Arc::new(ShardedStore::new());

    loop {
        let (stream, _) = listener.accept().await.expect("failed to accept");
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            connection::handle(stream, store).await;
        });
    }
}
