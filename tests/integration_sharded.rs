use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use microstore::connection;
use microstore::store::sharded::ShardedStore;
use microstore::store::Store;

async fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let store: Arc<dyn Store> = Arc::new(ShardedStore::new());

    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                connection::handle(stream, store).await;
            });
        }
    });

    port
}

async fn send_command(stream: &mut BufReader<TcpStream>, cmd: &str) -> String {
    stream
        .get_mut()
        .write_all(format!("{}\n", cmd).as_bytes())
        .await
        .unwrap();
    let mut response = String::new();
    stream.read_line(&mut response).await.unwrap();

    if response.starts_with('$') && !response.starts_with("$-1") {
        let mut data = String::new();
        stream.read_line(&mut data).await.unwrap();
        response.push_str(&data);
    }

    response
}

#[tokio::test]
async fn test_dbsize_and_flushdb() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    let resp = send_command(&mut reader, "DBSIZE").await;
    assert_eq!(resp, ":0\r\n");

    send_command(&mut reader, "SET k1 v1").await;
    send_command(&mut reader, "SET k2 v2").await;
    send_command(&mut reader, "SET k3 v3").await;

    let resp = send_command(&mut reader, "DBSIZE").await;
    assert_eq!(resp, ":3\r\n");

    let resp = send_command(&mut reader, "FLUSHDB").await;
    assert_eq!(resp, "+OK\r\n");

    let resp = send_command(&mut reader, "DBSIZE").await;
    assert_eq!(resp, ":0\r\n");
}

#[tokio::test]
async fn test_concurrent_writers() {
    let store = Arc::new(ShardedStore::new());
    let mut handles = Vec::new();

    for task_id in 0..50 {
        let store = Arc::clone(&store);
        handles.push(tokio::spawn(async move {
            for i in 0..1000 {
                let key = format!("task{}:key{}", task_id, i);
                store.set(&key, &format!("val{}", i));
            }
        }));
    }

    for h in handles {
        h.await.unwrap();
    }

    assert_eq!(store.dbsize(), 50_000);
}

#[tokio::test]
async fn test_concurrent_readers_writers() {
    let store = Arc::new(ShardedStore::new());

    // Pre-populate
    for i in 0..1000 {
        store.set(&format!("key{}", i), &format!("val{}", i));
    }

    let mut handles = Vec::new();

    // 50 writers
    for task_id in 0..50 {
        let store = Arc::clone(&store);
        handles.push(tokio::spawn(async move {
            for i in 0..1000 {
                store.set(&format!("w{}:{}", task_id, i), "v");
            }
        }));
    }

    // 50 readers
    for _ in 0..50 {
        let store = Arc::clone(&store);
        handles.push(tokio::spawn(async move {
            for i in 0..1000 {
                let _ = store.get(&format!("key{}", i));
            }
        }));
    }

    for h in handles {
        h.await.unwrap();
    }

    // Original 1000 + 50*1000 written
    assert_eq!(store.dbsize(), 51_000);
}
