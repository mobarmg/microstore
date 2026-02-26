use crate::command::Command;

pub fn parse(line: &str) -> Command {
    let line = line.trim();
    let parts: Vec<&str> = line.splitn(3, ' ').collect();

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
            Command::Set {
                key: parts[1].to_string(),
                value: parts[2].to_string(),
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
        "QUIT" => Command::Quit,
        other => Command::Unknown(other.to_string()),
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
                value: "bar".to_string()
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
}
