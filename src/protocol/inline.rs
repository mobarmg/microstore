use std::time::Duration;

use crate::command::Command;

pub fn parse(line: &str) -> Command {
    let line = line.trim();
    let parts: Vec<&str> = line.split_whitespace().collect();

    if parts.is_empty() {
        return Command::Unknown("".to_string());
    }

    match parts[0].to_uppercase().as_str() {
        "PING" => Command::Ping,
        "GET" => {
            if parts.len() < 2 {
                return Command::Unknown("GET".to_string());
            }
            Command::Get {
                key: parts[1].to_string(),
            }
        }
        "SET" => {
            if parts.len() < 3 {
                return Command::Unknown("SET".to_string());
            }
            let expiry = parse_set_expiry(&parts[3..]);
            Command::Set {
                key: parts[1].to_string(),
                value: parts[2].to_string(),
                expiry,
            }
        }
        "DEL" => {
            if parts.len() < 2 {
                return Command::Unknown("DEL".to_string());
            }
            Command::Del {
                key: parts[1].to_string(),
            }
        }
        "DBSIZE" => Command::DbSize,
        "FLUSHDB" => Command::FlushDb,
        "COMMAND" => Command::CommandCmd,
        "INFO" => Command::Info,
        "INCR" => {
            if parts.len() < 2 {
                return Command::Unknown("INCR".to_string());
            }
            Command::Incr {
                key: parts[1].to_string(),
            }
        }
        "DECR" => {
            if parts.len() < 2 {
                return Command::Unknown("DECR".to_string());
            }
            Command::Decr {
                key: parts[1].to_string(),
            }
        }
        "INCRBY" => {
            if parts.len() < 3 {
                return Command::Unknown("INCRBY".to_string());
            }
            match parts[2].parse::<i64>() {
                Ok(delta) => Command::IncrBy {
                    key: parts[1].to_string(),
                    delta,
                },
                Err(_) => Command::Unknown("INCRBY".to_string()),
            }
        }
        "DECRBY" => {
            if parts.len() < 3 {
                return Command::Unknown("DECRBY".to_string());
            }
            match parts[2].parse::<i64>() {
                Ok(delta) => Command::DecrBy {
                    key: parts[1].to_string(),
                    delta,
                },
                Err(_) => Command::Unknown("DECRBY".to_string()),
            }
        }
        "EXISTS" => {
            if parts.len() < 2 {
                return Command::Unknown("EXISTS".to_string());
            }
            Command::Exists {
                key: parts[1].to_string(),
            }
        }
        "KEYS" => {
            let pattern = if parts.len() >= 2 {
                parts[1].to_string()
            } else {
                "*".to_string()
            };
            Command::Keys { pattern }
        }
        "TTL" => {
            if parts.len() < 2 {
                return Command::Unknown("TTL".to_string());
            }
            Command::Ttl {
                key: parts[1].to_string(),
            }
        }
        "PTTL" => {
            if parts.len() < 2 {
                return Command::Unknown("PTTL".to_string());
            }
            Command::Pttl {
                key: parts[1].to_string(),
            }
        }
        "EXPIRE" => {
            if parts.len() < 3 {
                return Command::Unknown("EXPIRE".to_string());
            }
            match parts[2].parse::<u64>() {
                Ok(seconds) => Command::Expire {
                    key: parts[1].to_string(),
                    seconds,
                },
                Err(_) => Command::Unknown("EXPIRE".to_string()),
            }
        }
        "PERSIST" => {
            if parts.len() < 2 {
                return Command::Unknown("PERSIST".to_string());
            }
            Command::Persist {
                key: parts[1].to_string(),
            }
        }
        "QUIT" => Command::Quit,
        other => Command::Unknown(other.to_string()),
    }
}

fn parse_set_expiry(args: &[&str]) -> Option<Duration> {
    if args.len() < 2 {
        return None;
    }
    match args[0].to_uppercase().as_str() {
        "EX" => args[1].parse::<u64>().ok().map(Duration::from_secs),
        "PX" => args[1].parse::<u64>().ok().map(Duration::from_millis),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ping() {
        assert_eq!(parse("PING"), Command::Ping);
        assert_eq!(parse("ping"), Command::Ping);
    }

    #[test]
    fn test_parse_set() {
        assert_eq!(
            parse("SET foo bar"),
            Command::Set {
                key: "foo".to_string(),
                value: "bar".to_string(),
                expiry: None,
            }
        );
    }

    #[test]
    fn test_parse_set_ex() {
        assert_eq!(
            parse("SET foo bar EX 10"),
            Command::Set {
                key: "foo".to_string(),
                value: "bar".to_string(),
                expiry: Some(Duration::from_secs(10)),
            }
        );
    }

    #[test]
    fn test_parse_set_px() {
        assert_eq!(
            parse("SET foo bar PX 5000"),
            Command::Set {
                key: "foo".to_string(),
                value: "bar".to_string(),
                expiry: Some(Duration::from_millis(5000)),
            }
        );
    }

    #[test]
    fn test_parse_get() {
        assert_eq!(
            parse("GET foo"),
            Command::Get {
                key: "foo".to_string()
            }
        );
    }

    #[test]
    fn test_parse_del() {
        assert_eq!(
            parse("DEL foo"),
            Command::Del {
                key: "foo".to_string()
            }
        );
    }

    #[test]
    fn test_parse_quit() {
        assert_eq!(parse("QUIT"), Command::Quit);
    }

    #[test]
    fn test_parse_incr() {
        assert_eq!(
            parse("INCR counter"),
            Command::Incr {
                key: "counter".to_string()
            }
        );
    }

    #[test]
    fn test_parse_incrby() {
        assert_eq!(
            parse("INCRBY counter 5"),
            Command::IncrBy {
                key: "counter".to_string(),
                delta: 5
            }
        );
    }
}
