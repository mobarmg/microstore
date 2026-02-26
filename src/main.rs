use std::sync::Arc;
use std::time::Instant;
use tokio::net::TcpListener;

use microstore::command::handlers;
use microstore::connection;
use microstore::store::sharded::ShardedStore;
use microstore::store::Store;

#[tokio::main]
async fn main() {
    let mut port: u16 = 6380;

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                port = args[i].parse().expect("invalid port");
            }
            _ => {
                if let Ok(p) = args[i].parse::<u16>() {
                    port = p;
                }
            }
        }
        i += 1;
    }

    handlers::set_server_start(Instant::now());

    let addr = format!("127.0.0.1:{}", port);
    let listener = TcpListener::bind(&addr).await.expect("failed to bind");

    println!("microstore listening on {}", addr);

    let sharded = Arc::new(ShardedStore::new());
    microstore::expiry::spawn_expiry_task(Arc::clone(&sharded));
    let store: Arc<dyn Store> = sharded;

    loop {
        let (stream, _) = listener.accept().await.expect("failed to accept");
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            connection::handle(stream, store).await;
        });
    }
}
