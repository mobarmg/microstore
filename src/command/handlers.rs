use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use crate::command::Command;
use crate::store::Store;

pub static CONNECTED_CLIENTS: AtomicUsize = AtomicUsize::new(0);

static mut SERVER_START: Option<Instant> = None;

pub fn set_server_start(instant: Instant) {
    // Safety: called once before any concurrent access
    unsafe {
        SERVER_START = Some(instant);
    }
}

fn server_uptime_secs() -> u64 {
    unsafe { SERVER_START.map(|s| s.elapsed().as_secs()).unwrap_or(0) }
}

pub enum Response {
    Ok,
    Nil,
    Value(String),
    Integer(i64),
    Error(String),
    Array(Vec<Response>),
    Quit,
}

impl Response {
    pub fn serialize(&self) -> String {
        match self {
            Response::Ok => "+OK\r\n".to_string(),
            Response::Nil => "$-1\r\n".to_string(),
            Response::Value(v) => format!("${}\r\n{}\r\n", v.len(), v),
            Response::Integer(n) => format!(":{}\r\n", n),
            Response::Error(msg) => format!("-{}\r\n", msg),
            Response::Quit => "+OK\r\n".to_string(),
            Response::Array(items) => {
                let mut out = format!("*{}\r\n", items.len());
                for item in items {
                    out.push_str(&item.serialize());
                }
                out
            }
        }
    }
}

pub fn execute(cmd: &Command, store: &dyn Store) -> Response {
    match cmd {
        Command::Ping => Response::Value("PONG".to_string()),
        Command::Get { key } => match store.get(key) {
            Some(v) => Response::Value(v),
            None => Response::Nil,
        },
        Command::Set { key, value, expiry } => {
            match expiry {
                Some(ttl) => store.set_with_expiry(key, value, *ttl),
                None => store.set(key, value),
            }
            Response::Ok
        }
        Command::Del { key } => {
            let deleted = store.del(key);
            Response::Integer(if deleted { 1 } else { 0 })
        }
        Command::DbSize => Response::Integer(store.dbsize() as i64),
        Command::FlushDb => {
            store.flushdb();
            Response::Ok
        }
        Command::CommandCmd => Response::Ok,
        Command::Info => {
            let info = format!(
                "# Server\r\nmicrostore_version:0.1.0\r\nuptime_in_seconds:{}\r\n\r\n# Clients\r\nconnected_clients:{}\r\n\r\n# Keyspace\r\ndb0:keys={}\r\n",
                server_uptime_secs(),
                CONNECTED_CLIENTS.load(Ordering::Relaxed),
                store.dbsize(),
            );
            Response::Value(info)
        }
        Command::Incr { key } => match store.incr(key, 1) {
            Ok(n) => Response::Integer(n),
            Err(e) => Response::Error(e),
        },
        Command::Decr { key } => match store.incr(key, -1) {
            Ok(n) => Response::Integer(n),
            Err(e) => Response::Error(e),
        },
        Command::IncrBy { key, delta } => match store.incr(key, *delta) {
            Ok(n) => Response::Integer(n),
            Err(e) => Response::Error(e),
        },
        Command::DecrBy { key, delta } => match store.incr(key, -*delta) {
            Ok(n) => Response::Integer(n),
            Err(e) => Response::Error(e),
        },
        Command::Mget { keys } => {
            let values = store.mget(keys);
            let responses: Vec<Response> = values
                .into_iter()
                .map(|v| match v {
                    Some(s) => Response::Value(s),
                    None => Response::Nil,
                })
                .collect();
            Response::Array(responses)
        }
        Command::Mset { pairs } => {
            store.mset(pairs);
            Response::Ok
        }
        Command::Exists { key } => Response::Integer(if store.exists(key) { 1 } else { 0 }),
        Command::Keys { pattern } => {
            let keys = store.keys(pattern);
            let responses: Vec<Response> = keys.into_iter().map(Response::Value).collect();
            Response::Array(responses)
        }
        Command::Ttl { key } => Response::Integer(store.ttl(key)),
        Command::Pttl { key } => Response::Integer(store.pttl(key)),
        Command::Expire { key, seconds } => {
            Response::Integer(if store.expire(key, *seconds) { 1 } else { 0 })
        }
        Command::Persist { key } => Response::Integer(if store.persist(key) { 1 } else { 0 }),
        Command::Quit => Response::Quit,
        Command::Unknown(cmd) => Response::Error(format!("ERR unknown command '{}'", cmd)),
    }
}
