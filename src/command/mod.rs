pub mod handlers;

#[derive(Debug, PartialEq)]
pub enum Command {
    Ping,
    Get { key: String },
    Set { key: String, value: String },
    Del { key: String },
    DbSize,
    FlushDb,
    CommandCmd,
    Info,
    Quit,
    Unknown(String),
}
