use std::sync::Arc;
use std::time::Instant;

use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::TcpListener;

use microstore::command::handlers;
use microstore::connection;
use microstore::expiry;
use microstore::store::sharded::ShardedStore;
use microstore::store::Store;

fn main() {
    let mut port: u16 = 6380;
    let mut threads: usize = num_cpus::get();
    let mut shared_mode = false;

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                i += 1;
                port = args[i].parse().expect("invalid port");
            }
            "--threads" => {
                i += 1;
                threads = args[i].parse().expect("invalid thread count");
            }
            "--shared" => {
                shared_mode = true;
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

    let mode_label = if shared_mode {
        "shared store"
    } else {
        "per-thread stores"
    };
    println!(
        "microstore listening on 127.0.0.1:{} with {} threads ({})",
        port, threads, mode_label
    );

    let global_store: Option<Arc<ShardedStore>> = if shared_mode {
        Some(Arc::new(ShardedStore::new()))
    } else {
        None
    };

    let mut handles = Vec::with_capacity(threads);

    for thread_id in 0..threads {
        let global_store = global_store.clone();
        let handle = std::thread::Builder::new()
            .name(format!("microstore-{}", thread_id))
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("failed to build runtime");

                rt.block_on(async move {
                    let listener = create_reuse_port_listener(port).await;
                    let sharded = match global_store {
                        Some(store) => store,
                        None => Arc::new(ShardedStore::new()),
                    };

                    // Only spawn expiry task on thread 0
                    if thread_id == 0 {
                        expiry::spawn_expiry_task(Arc::clone(&sharded));
                    }

                    let store: Arc<dyn Store> = sharded;

                    loop {
                        let (stream, _) = listener.accept().await.expect("failed to accept");
                        let store = Arc::clone(&store);
                        tokio::spawn(async move {
                            connection::handle(stream, store).await;
                        });
                    }
                });
            })
            .expect("failed to spawn thread");

        handles.push(handle);
    }

    for handle in handles {
        handle.join().expect("thread panicked");
    }
}

async fn create_reuse_port_listener(port: u16) -> TcpListener {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))
        .expect("failed to create socket");

    socket
        .set_reuse_port(true)
        .expect("failed to set SO_REUSEPORT");
    socket
        .set_reuse_address(true)
        .expect("failed to set SO_REUSEADDR");
    socket
        .set_nonblocking(true)
        .expect("failed to set nonblocking");

    let addr: std::net::SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
    socket.bind(&addr.into()).expect("failed to bind");
    socket.listen(1024).expect("failed to listen");

    let std_listener: std::net::TcpListener = socket.into();
    TcpListener::from_std(std_listener).expect("failed to convert to tokio listener")
}
