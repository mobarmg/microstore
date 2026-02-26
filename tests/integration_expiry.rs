use std::sync::Arc;
use std::time::Duration;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use microstore::connection;
use microstore::protocol::resp::{self, RespValue};
use microstore::store::sharded::ShardedStore;
use microstore::store::Store;

async fn start_server() -> (u16, Arc<ShardedStore>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let sharded = Arc::new(ShardedStore::new());
    let store: Arc<dyn Store> = Arc::clone(&sharded) as Arc<dyn Store>;

    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let store = Arc::clone(&store);
            tokio::spawn(async move {
                connection::handle(stream, store).await;
            });
        }
    });

    (port, sharded)
}

async fn send_resp(stream: &mut TcpStream, value: &RespValue) -> RespValue {
    let bytes = resp::serialize(value);
    stream.write_all(&bytes).await.unwrap();

    let mut buf = BytesMut::with_capacity(4096);
    loop {
        stream.read_buf(&mut buf).await.unwrap();
        match resp::parse(&buf) {
            Ok((val, _)) => return val,
            Err(resp::ParseError::Incomplete) => continue,
            Err(e) => panic!("parse error: {:?}", e),
        }
    }
}

fn cmd(args: &[&str]) -> RespValue {
    RespValue::Array(
        args.iter()
            .map(|s| RespValue::BulkString(s.to_string()))
            .collect(),
    )
}

#[tokio::test]
async fn test_incr_decr() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["INCR", "counter"])).await;
    assert_eq!(resp, RespValue::Integer(1));

    let resp = send_resp(&mut stream, &cmd(&["INCR", "counter"])).await;
    assert_eq!(resp, RespValue::Integer(2));

    let resp = send_resp(&mut stream, &cmd(&["DECR", "counter"])).await;
    assert_eq!(resp, RespValue::Integer(1));

    let resp = send_resp(&mut stream, &cmd(&["INCRBY", "counter", "10"])).await;
    assert_eq!(resp, RespValue::Integer(11));

    let resp = send_resp(&mut stream, &cmd(&["DECRBY", "counter", "5"])).await;
    assert_eq!(resp, RespValue::Integer(6));
}

#[tokio::test]
async fn test_incr_non_integer() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    send_resp(&mut stream, &cmd(&["SET", "key", "notnum"])).await;
    let resp = send_resp(&mut stream, &cmd(&["INCR", "key"])).await;
    match resp {
        RespValue::Error(e) => assert!(e.contains("not an integer")),
        other => panic!("expected error, got {:?}", other),
    }
}

#[tokio::test]
async fn test_mget_mset() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["MSET", "a", "1", "b", "2", "c", "3"])).await;
    assert_eq!(resp, RespValue::SimpleString("OK".to_string()));

    let resp = send_resp(&mut stream, &cmd(&["MGET", "a", "b", "missing", "c"])).await;
    match resp {
        RespValue::Array(items) => {
            assert_eq!(items.len(), 4);
            assert_eq!(items[0], RespValue::BulkString("1".to_string()));
            assert_eq!(items[1], RespValue::BulkString("2".to_string()));
            assert_eq!(items[2], RespValue::Null);
            assert_eq!(items[3], RespValue::BulkString("3".to_string()));
        }
        other => panic!("expected array, got {:?}", other),
    }
}

#[tokio::test]
async fn test_exists() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["EXISTS", "key"])).await;
    assert_eq!(resp, RespValue::Integer(0));

    send_resp(&mut stream, &cmd(&["SET", "key", "val"])).await;

    let resp = send_resp(&mut stream, &cmd(&["EXISTS", "key"])).await;
    assert_eq!(resp, RespValue::Integer(1));
}

#[tokio::test]
async fn test_set_with_expiry() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    send_resp(&mut stream, &cmd(&["SET", "expkey", "val", "PX", "100"])).await;

    let resp = send_resp(&mut stream, &cmd(&["GET", "expkey"])).await;
    assert_eq!(resp, RespValue::BulkString("val".to_string()));

    tokio::time::sleep(Duration::from_millis(150)).await;

    let resp = send_resp(&mut stream, &cmd(&["GET", "expkey"])).await;
    assert_eq!(resp, RespValue::Null);
}

#[tokio::test]
async fn test_ttl_and_expire() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    // TTL of missing key
    let resp = send_resp(&mut stream, &cmd(&["TTL", "missing"])).await;
    assert_eq!(resp, RespValue::Integer(-2));

    // SET key without expiry
    send_resp(&mut stream, &cmd(&["SET", "key", "val"])).await;
    let resp = send_resp(&mut stream, &cmd(&["TTL", "key"])).await;
    assert_eq!(resp, RespValue::Integer(-1));

    // EXPIRE the key
    let resp = send_resp(&mut stream, &cmd(&["EXPIRE", "key", "10"])).await;
    assert_eq!(resp, RespValue::Integer(1));

    let resp = send_resp(&mut stream, &cmd(&["TTL", "key"])).await;
    match resp {
        RespValue::Integer(n) => assert!(n > 0 && n <= 10),
        other => panic!("expected integer, got {:?}", other),
    }
}

#[tokio::test]
async fn test_persist() {
    let (port, _) = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    send_resp(&mut stream, &cmd(&["SET", "key", "val"])).await;

    // PERSIST on key without TTL
    let resp = send_resp(&mut stream, &cmd(&["PERSIST", "key"])).await;
    assert_eq!(resp, RespValue::Integer(0));

    // Add TTL then persist
    send_resp(&mut stream, &cmd(&["EXPIRE", "key", "10"])).await;
    let resp = send_resp(&mut stream, &cmd(&["PERSIST", "key"])).await;
    assert_eq!(resp, RespValue::Integer(1));

    let resp = send_resp(&mut stream, &cmd(&["TTL", "key"])).await;
    assert_eq!(resp, RespValue::Integer(-1));
}

#[tokio::test]
async fn test_lazy_expiration() {
    let store = ShardedStore::new();
    store.set_with_expiry("key", "val", Duration::from_millis(50));

    assert!(store.exists("key"));
    std::thread::sleep(Duration::from_millis(60));

    // Lazy: get should return None and clean up
    assert_eq!(store.get("key"), None);
    assert!(!store.exists("key"));
}
