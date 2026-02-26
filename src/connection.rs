use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

use crate::command::handlers::{self, Response};
use crate::protocol::inline;
use crate::store::Store;

pub async fn handle(stream: TcpStream, store: Arc<dyn Store>) {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = match reader.read_line(&mut line).await {
            Ok(n) => n,
            Err(_) => break,
        };

        if bytes_read == 0 {
            break;
        }

        let cmd = inline::parse(&line);
        let response = handlers::execute(&cmd, store.as_ref());
        let serialized = response.serialize();

        if writer.write_all(serialized.as_bytes()).await.is_err() {
            break;
        }

        if matches!(response, Response::Quit) {
            break;
        }
    }
}
