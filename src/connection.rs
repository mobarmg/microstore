use std::sync::atomic::Ordering;
use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::command::handlers::{self, Response, CONNECTED_CLIENTS};
use crate::protocol::{inline, resp};
use crate::store::Store;

pub async fn handle(mut stream: TcpStream, store: Arc<dyn Store>) {
    CONNECTED_CLIENTS.fetch_add(1, Ordering::Relaxed);

    let mut buf = BytesMut::with_capacity(4096);

    loop {
        if buf.is_empty() || !has_complete_message(&buf) {
            let n = match stream.read_buf(&mut buf).await {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            if n == 0 {
                break;
            }
        }

        let (cmd, consumed) = if !buf.is_empty() && (buf[0] == b'*' || buf[0] == b'$') {
            // RESP protocol
            match resp::parse(&buf) {
                Ok((value, consumed)) => {
                    let cmd = resp::resp_to_command(&value);
                    (cmd, consumed)
                }
                Err(resp::ParseError::Incomplete) => continue,
                Err(resp::ParseError::Invalid(msg)) => {
                    let err = format!("-ERR {}\r\n", msg);
                    let _ = stream.write_all(err.as_bytes()).await;
                    break;
                }
            }
        } else {
            // Inline protocol — find newline
            match buf.iter().position(|&b| b == b'\n') {
                Some(pos) => {
                    let line = String::from_utf8_lossy(&buf[..pos]).to_string();
                    let cmd = inline::parse(&line);
                    (cmd, pos + 1)
                }
                None => continue,
            }
        };

        let _ = buf.split_to(consumed);

        let response = handlers::execute(&cmd, store.as_ref());
        let serialized = response.serialize();

        if stream.write_all(serialized.as_bytes()).await.is_err() {
            break;
        }

        if matches!(response, Response::Quit) {
            break;
        }
    }

    CONNECTED_CLIENTS.fetch_sub(1, Ordering::Relaxed);
}

fn has_complete_message(buf: &BytesMut) -> bool {
    if buf.is_empty() {
        return false;
    }

    if buf[0] == b'*' || buf[0] == b'$' {
        resp::parse(buf).is_ok()
    } else {
        buf.contains(&b'\n')
    }
}
