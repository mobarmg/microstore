use crate::command::Command;
use crate::store::Store;

pub enum Response {
    Ok,
    Nil,
    Value(String),
    Integer(i64),
    Error(String),
    Quit,
}

impl Response {
    pub fn serialize(&self) -> String {
        match self {
            Response::Ok => "+OK\r\n".to_string(),
            Response::Nil => "$-1\r\n".to_string(),
            Response::Value(v) => format!("${}\r\n{}\r\n", v.len(), v),
            Response::Integer(n) => format!(":{}\r\n", n),
            Response::Error(msg) => format!("-ERR {}\r\n", msg),
            Response::Quit => "+OK\r\n".to_string(),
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
        Command::Set { key, value } => {
            store.set(key, value);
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
        Command::Quit => Response::Quit,
        Command::Unknown(cmd) => Response::Error(format!("unknown command '{}'", cmd)),
    }
}
