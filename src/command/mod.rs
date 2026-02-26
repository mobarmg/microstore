pub mod handlers;

use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Command {
    Ping,
    Get {
        key: String,
    },
    Set {
        key: String,
        value: String,
        expiry: Option<Duration>,
    },
    Del {
        key: String,
    },
    DbSize,
    FlushDb,
    CommandCmd,
    Info,
    Incr {
        key: String,
    },
    Decr {
        key: String,
    },
    IncrBy {
        key: String,
        delta: i64,
    },
    DecrBy {
        key: String,
        delta: i64,
    },
    Mget {
        keys: Vec<String>,
    },
    Mset {
        pairs: Vec<(String, String)>,
    },
    Exists {
        key: String,
    },
    Keys {
        pattern: String,
    },
    Ttl {
        key: String,
    },
    Pttl {
        key: String,
    },
    Expire {
        key: String,
        seconds: u64,
    },
    Persist {
        key: String,
    },
    Quit,
    Unknown(String),
}
