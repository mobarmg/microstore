use bytes::BytesMut;

#[derive(Debug, Clone, PartialEq)]
pub enum RespValue {
    SimpleString(String),
    Error(String),
    Integer(i64),
    BulkString(String),
    Null,
    Array(Vec<RespValue>),
}

#[derive(Debug)]
pub enum ParseError {
    Incomplete,
    Invalid(String),
}

pub fn parse(buf: &BytesMut) -> Result<(RespValue, usize), ParseError> {
    if buf.is_empty() {
        return Err(ParseError::Incomplete);
    }

    match buf[0] {
        b'+' => parse_simple_string(buf),
        b'-' => parse_error(buf),
        b':' => parse_integer(buf),
        b'$' => parse_bulk_string(buf),
        b'*' => parse_array(buf),
        _ => Err(ParseError::Invalid(format!(
            "unknown type byte: {}",
            buf[0] as char
        ))),
    }
}

fn find_crlf(buf: &[u8], start: usize) -> Option<usize> {
    if buf.len() < start + 2 {
        return None;
    }
    (start..buf.len() - 1).find(|&i| buf[i] == b'\r' && buf[i + 1] == b'\n')
}

fn parse_line(buf: &[u8], start: usize) -> Result<(&str, usize), ParseError> {
    match find_crlf(buf, start) {
        Some(pos) => {
            let s = std::str::from_utf8(&buf[start..pos])
                .map_err(|e| ParseError::Invalid(e.to_string()))?;
            Ok((s, pos + 2))
        }
        None => Err(ParseError::Incomplete),
    }
}

fn parse_simple_string(buf: &BytesMut) -> Result<(RespValue, usize), ParseError> {
    let (s, consumed) = parse_line(buf, 1)?;
    Ok((RespValue::SimpleString(s.to_string()), consumed))
}

fn parse_error(buf: &BytesMut) -> Result<(RespValue, usize), ParseError> {
    let (s, consumed) = parse_line(buf, 1)?;
    Ok((RespValue::Error(s.to_string()), consumed))
}

fn parse_integer(buf: &BytesMut) -> Result<(RespValue, usize), ParseError> {
    let (s, consumed) = parse_line(buf, 1)?;
    let n: i64 = s
        .parse()
        .map_err(|_| ParseError::Invalid(format!("invalid integer: {}", s)))?;
    Ok((RespValue::Integer(n), consumed))
}

fn parse_bulk_string(buf: &BytesMut) -> Result<(RespValue, usize), ParseError> {
    let (len_str, after_len) = parse_line(buf, 1)?;
    let len: i64 = len_str
        .parse()
        .map_err(|_| ParseError::Invalid(format!("invalid bulk length: {}", len_str)))?;

    if len < 0 {
        return Ok((RespValue::Null, after_len));
    }

    let len = len as usize;
    let data_end = after_len + len;
    let total = data_end + 2; // +2 for trailing \r\n

    if buf.len() < total {
        return Err(ParseError::Incomplete);
    }

    let s = std::str::from_utf8(&buf[after_len..data_end])
        .map_err(|e| ParseError::Invalid(e.to_string()))?;
    Ok((RespValue::BulkString(s.to_string()), total))
}

fn parse_array(buf: &BytesMut) -> Result<(RespValue, usize), ParseError> {
    let (len_str, mut pos) = parse_line(buf, 1)?;
    let len: i64 = len_str
        .parse()
        .map_err(|_| ParseError::Invalid(format!("invalid array length: {}", len_str)))?;

    if len < 0 {
        return Ok((RespValue::Null, pos));
    }

    let len = len as usize;
    let mut items = Vec::with_capacity(len);

    for _ in 0..len {
        let remaining = BytesMut::from(&buf[pos..]);
        let (value, consumed) = parse(&remaining)?;
        items.push(value);
        pos += consumed;
    }

    Ok((RespValue::Array(items), pos))
}

pub fn serialize(value: &RespValue) -> Vec<u8> {
    match value {
        RespValue::SimpleString(s) => format!("+{}\r\n", s).into_bytes(),
        RespValue::Error(s) => format!("-{}\r\n", s).into_bytes(),
        RespValue::Integer(n) => format!(":{}\r\n", n).into_bytes(),
        RespValue::BulkString(s) => format!("${}\r\n{}\r\n", s.len(), s).into_bytes(),
        RespValue::Null => b"$-1\r\n".to_vec(),
        RespValue::Array(items) => {
            let mut out = format!("*{}\r\n", items.len()).into_bytes();
            for item in items {
                out.extend_from_slice(&serialize(item));
            }
            out
        }
    }
}

use std::time::Duration;

use crate::command::Command;

pub fn resp_to_command(value: &RespValue) -> Command {
    let parts = match value {
        RespValue::Array(parts) => parts,
        _ => return Command::Unknown("expected array".to_string()),
    };

    if parts.is_empty() {
        return Command::Unknown("empty command".to_string());
    }

    let cmd_name = match &parts[0] {
        RespValue::BulkString(s) => s.to_uppercase(),
        _ => return Command::Unknown("expected bulk string".to_string()),
    };

    let get_str = |idx: usize| -> Option<&str> {
        match parts.get(idx) {
            Some(RespValue::BulkString(s)) => Some(s.as_str()),
            _ => None,
        }
    };

    match cmd_name.as_str() {
        "PING" => Command::Ping,
        "GET" => match get_str(1) {
            Some(key) => Command::Get {
                key: key.to_string(),
            },
            None => Command::Unknown("GET".to_string()),
        },
        "SET" => match (get_str(1), get_str(2)) {
            (Some(key), Some(value)) => {
                let expiry = parse_set_expiry_resp(&parts[3..]);
                Command::Set {
                    key: key.to_string(),
                    value: value.to_string(),
                    expiry,
                }
            }
            _ => Command::Unknown("SET".to_string()),
        },
        "DEL" => match get_str(1) {
            Some(key) => Command::Del {
                key: key.to_string(),
            },
            None => Command::Unknown("DEL".to_string()),
        },
        "DBSIZE" => Command::DbSize,
        "FLUSHDB" => Command::FlushDb,
        "COMMAND" => Command::CommandCmd,
        "INFO" => Command::Info,
        "INCR" => match get_str(1) {
            Some(key) => Command::Incr {
                key: key.to_string(),
            },
            None => Command::Unknown("INCR".to_string()),
        },
        "DECR" => match get_str(1) {
            Some(key) => Command::Decr {
                key: key.to_string(),
            },
            None => Command::Unknown("DECR".to_string()),
        },
        "INCRBY" => match (get_str(1), get_str(2)) {
            (Some(key), Some(delta)) => match delta.parse::<i64>() {
                Ok(d) => Command::IncrBy {
                    key: key.to_string(),
                    delta: d,
                },
                Err(_) => Command::Unknown("INCRBY".to_string()),
            },
            _ => Command::Unknown("INCRBY".to_string()),
        },
        "DECRBY" => match (get_str(1), get_str(2)) {
            (Some(key), Some(delta)) => match delta.parse::<i64>() {
                Ok(d) => Command::DecrBy {
                    key: key.to_string(),
                    delta: d,
                },
                Err(_) => Command::Unknown("DECRBY".to_string()),
            },
            _ => Command::Unknown("DECRBY".to_string()),
        },
        "MGET" => {
            let keys: Vec<String> = (1..parts.len())
                .filter_map(|i| get_str(i).map(|s| s.to_string()))
                .collect();
            if keys.is_empty() {
                Command::Unknown("MGET".to_string())
            } else {
                Command::Mget { keys }
            }
        }
        "MSET" => {
            let mut pairs = Vec::new();
            let mut i = 1;
            while i + 1 < parts.len() {
                if let (Some(k), Some(v)) = (get_str(i), get_str(i + 1)) {
                    pairs.push((k.to_string(), v.to_string()));
                }
                i += 2;
            }
            if pairs.is_empty() {
                Command::Unknown("MSET".to_string())
            } else {
                Command::Mset { pairs }
            }
        }
        "EXISTS" => match get_str(1) {
            Some(key) => Command::Exists {
                key: key.to_string(),
            },
            None => Command::Unknown("EXISTS".to_string()),
        },
        "KEYS" => {
            let pattern = get_str(1).unwrap_or("*").to_string();
            Command::Keys { pattern }
        }
        "TTL" => match get_str(1) {
            Some(key) => Command::Ttl {
                key: key.to_string(),
            },
            None => Command::Unknown("TTL".to_string()),
        },
        "PTTL" => match get_str(1) {
            Some(key) => Command::Pttl {
                key: key.to_string(),
            },
            None => Command::Unknown("PTTL".to_string()),
        },
        "EXPIRE" => match (get_str(1), get_str(2)) {
            (Some(key), Some(secs)) => match secs.parse::<u64>() {
                Ok(s) => Command::Expire {
                    key: key.to_string(),
                    seconds: s,
                },
                Err(_) => Command::Unknown("EXPIRE".to_string()),
            },
            _ => Command::Unknown("EXPIRE".to_string()),
        },
        "PERSIST" => match get_str(1) {
            Some(key) => Command::Persist {
                key: key.to_string(),
            },
            None => Command::Unknown("PERSIST".to_string()),
        },
        "QUIT" => Command::Quit,
        other => Command::Unknown(other.to_string()),
    }
}

fn parse_set_expiry_resp(args: &[RespValue]) -> Option<Duration> {
    if args.len() < 2 {
        return None;
    }
    let flag = match &args[0] {
        RespValue::BulkString(s) => s.to_uppercase(),
        _ => return None,
    };
    let val = match &args[1] {
        RespValue::BulkString(s) => s.parse::<u64>().ok()?,
        _ => return None,
    };
    match flag.as_str() {
        "EX" => Some(Duration::from_secs(val)),
        "PX" => Some(Duration::from_millis(val)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_string() {
        let buf = BytesMut::from("+OK\r\n");
        let (val, consumed) = parse(&buf).unwrap();
        assert_eq!(val, RespValue::SimpleString("OK".to_string()));
        assert_eq!(consumed, 5);
    }

    #[test]
    fn test_parse_error() {
        let buf = BytesMut::from("-ERR bad\r\n");
        let (val, consumed) = parse(&buf).unwrap();
        assert_eq!(val, RespValue::Error("ERR bad".to_string()));
        assert_eq!(consumed, 10);
    }

    #[test]
    fn test_parse_integer() {
        let buf = BytesMut::from(":42\r\n");
        let (val, consumed) = parse(&buf).unwrap();
        assert_eq!(val, RespValue::Integer(42));
        assert_eq!(consumed, 5);
    }

    #[test]
    fn test_parse_bulk_string() {
        let buf = BytesMut::from("$5\r\nhello\r\n");
        let (val, consumed) = parse(&buf).unwrap();
        assert_eq!(val, RespValue::BulkString("hello".to_string()));
        assert_eq!(consumed, 11);
    }

    #[test]
    fn test_parse_null_bulk_string() {
        let buf = BytesMut::from("$-1\r\n");
        let (val, consumed) = parse(&buf).unwrap();
        assert_eq!(val, RespValue::Null);
        assert_eq!(consumed, 5);
    }

    #[test]
    fn test_parse_array() {
        let buf = BytesMut::from("*2\r\n$3\r\nGET\r\n$3\r\nfoo\r\n");
        let (val, consumed) = parse(&buf).unwrap();
        assert_eq!(
            val,
            RespValue::Array(vec![
                RespValue::BulkString("GET".to_string()),
                RespValue::BulkString("foo".to_string()),
            ])
        );
        assert_eq!(consumed, 22);
    }

    #[test]
    fn test_parse_incomplete() {
        let buf = BytesMut::from("$5\r\nhel");
        assert!(matches!(parse(&buf), Err(ParseError::Incomplete)));
    }

    #[test]
    fn test_serialize_roundtrip() {
        let val = RespValue::Array(vec![
            RespValue::BulkString("SET".to_string()),
            RespValue::BulkString("key".to_string()),
            RespValue::BulkString("value".to_string()),
        ]);
        let bytes = serialize(&val);
        let buf = BytesMut::from(bytes.as_slice());
        let (parsed, _) = parse(&buf).unwrap();
        assert_eq!(parsed, val);
    }
}
