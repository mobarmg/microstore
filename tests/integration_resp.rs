use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use microstore::connection;
use microstore::protocol::resp::{self, RespValue};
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
async fn test_resp_ping() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["PING"])).await;
    assert_eq!(resp, RespValue::BulkString("PONG".to_string()));
}

#[tokio::test]
async fn test_resp_set_get() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["SET", "mykey", "myvalue"])).await;
    assert_eq!(resp, RespValue::SimpleString("OK".to_string()));

    let resp = send_resp(&mut stream, &cmd(&["GET", "mykey"])).await;
    assert_eq!(resp, RespValue::BulkString("myvalue".to_string()));
}

#[tokio::test]
async fn test_resp_get_nonexistent() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["GET", "nosuchkey"])).await;
    assert_eq!(resp, RespValue::Null);
}

#[tokio::test]
async fn test_resp_del() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    send_resp(&mut stream, &cmd(&["SET", "delme", "value"])).await;

    let resp = send_resp(&mut stream, &cmd(&["DEL", "delme"])).await;
    assert_eq!(resp, RespValue::Integer(1));

    let resp = send_resp(&mut stream, &cmd(&["DEL", "delme"])).await;
    assert_eq!(resp, RespValue::Integer(0));
}

#[tokio::test]
async fn test_resp_dbsize() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["DBSIZE"])).await;
    assert_eq!(resp, RespValue::Integer(0));

    send_resp(&mut stream, &cmd(&["SET", "k1", "v1"])).await;
    send_resp(&mut stream, &cmd(&["SET", "k2", "v2"])).await;

    let resp = send_resp(&mut stream, &cmd(&["DBSIZE"])).await;
    assert_eq!(resp, RespValue::Integer(2));
}

#[tokio::test]
async fn test_resp_command() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["COMMAND"])).await;
    assert_eq!(resp, RespValue::SimpleString("OK".to_string()));
}

#[tokio::test]
async fn test_resp_info() {
    let port = start_server().await;
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();

    let resp = send_resp(&mut stream, &cmd(&["INFO"])).await;
    match resp {
        RespValue::BulkString(s) => {
            assert!(s.contains("microstore_version"));
            assert!(s.contains("connected_clients"));
        }
        other => panic!("expected bulk string, got {:?}", other),
    }
}
