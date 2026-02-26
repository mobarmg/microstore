use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

use microstore::connection;
use microstore::store::simple::SimpleStore;
use microstore::store::Store;

async fn start_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let store: Arc<dyn Store> = Arc::new(SimpleStore::new());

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

    // If it's a bulk string response, read the data line too
    if response.starts_with('$') && !response.starts_with("$-1") {
        let mut data = String::new();
        stream.read_line(&mut data).await.unwrap();
        response.push_str(&data);
    }

    response
}

#[tokio::test]
async fn test_ping() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    let resp = send_command(&mut reader, "PING").await;
    assert_eq!(resp, "$4\r\nPONG\r\n");
}

#[tokio::test]
async fn test_set_get() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    let resp = send_command(&mut reader, "SET mykey myvalue").await;
    assert_eq!(resp, "+OK\r\n");

    let resp = send_command(&mut reader, "GET mykey").await;
    assert_eq!(resp, "$7\r\nmyvalue\r\n");
}

#[tokio::test]
async fn test_get_nonexistent() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    let resp = send_command(&mut reader, "GET nosuchkey").await;
    assert_eq!(resp, "$-1\r\n");
}

#[tokio::test]
async fn test_del() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    send_command(&mut reader, "SET delme value").await;

    let resp = send_command(&mut reader, "DEL delme").await;
    assert_eq!(resp, ":1\r\n");

    let resp = send_command(&mut reader, "DEL delme").await;
    assert_eq!(resp, ":0\r\n");

    let resp = send_command(&mut reader, "GET delme").await;
    assert_eq!(resp, "$-1\r\n");
}

#[tokio::test]
async fn test_unknown_command() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    let resp = send_command(&mut reader, "FOOBAR").await;
    assert!(resp.starts_with("-ERR"));
}

#[tokio::test]
async fn test_quit() {
    let port = start_server().await;
    let stream = TcpStream::connect(format!("127.0.0.1:{}", port))
        .await
        .unwrap();
    let mut reader = BufReader::new(stream);

    let resp = send_command(&mut reader, "QUIT").await;
    assert_eq!(resp, "+OK\r\n");
}
