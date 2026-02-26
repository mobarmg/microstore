use std::sync::atomic::Ordering;
use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufWriter};
use tokio::net::TcpStream;

use crate::command::handlers::{self, Response, CONNECTED_CLIENTS};
use crate::command::Command;
use crate::protocol::{inline, resp};
use crate::store::Store;

pub async fn handle(stream: TcpStream, store: Arc<dyn Store>) {
    CONNECTED_CLIENTS.fetch_add(1, Ordering::Relaxed);

    let (reader, writer) = stream.into_split();
    let mut reader = reader;
    let mut writer = BufWriter::new(writer);
    let mut buf = BytesMut::with_capacity(8192);
    let mut response_buf = String::with_capacity(4096);

    loop {
        // Read more data
        let n = match reader.read_buf(&mut buf).await {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        if n == 0 {
            break;
        }

        // Parse and execute ALL complete commands in buffer (pipelining)
        let mut should_quit = false;
        response_buf.clear();

        loop {
            if buf.is_empty() {
                break;
            }

            let parse_result = if buf[0] == b'*' || buf[0] == b'$' {
                parse_resp_command(&buf)
            } else {
                parse_inline_command(&buf)
            };

            match parse_result {
                Some((cmd, consumed)) => {
                    let _ = buf.split_to(consumed);
                    let response = handlers::execute(&cmd, store.as_ref());
                    response_buf.push_str(&response.serialize());

                    if matches!(response, Response::Quit) {
                        should_quit = true;
                        break;
                    }
                }
                None => break, // Incomplete data, need more reads
            }
        }

        if !response_buf.is_empty() {
            if writer.write_all(response_buf.as_bytes()).await.is_err() {
                break;
            }
            if writer.flush().await.is_err() {
                break;
            }
        }

        if should_quit {
            break;
        }
    }

    CONNECTED_CLIENTS.fetch_sub(1, Ordering::Relaxed);
}

fn parse_resp_command(buf: &BytesMut) -> Option<(Command, usize)> {
    match resp::parse(buf) {
        Ok((value, consumed)) => {
            let cmd = resp::resp_to_command(&value);
            Some((cmd, consumed))
        }
        Err(_) => None,
    }
}

fn parse_inline_command(buf: &BytesMut) -> Option<(Command, usize)> {
    buf.iter().position(|&b| b == b'\n').map(|pos| {
        let line = String::from_utf8_lossy(&buf[..pos]).to_string();
        let cmd = inline::parse(&line);
        (cmd, pos + 1)
    })
}
