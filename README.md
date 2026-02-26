# MicroStore

A Redis-like in-memory key-value store built in Rust, designed to outperform Redis through multi-core utilization, sharded storage, and modern async I/O.

## Features

- **RESP v2 protocol** — full compatibility with `redis-cli` and Redis client libraries
- **Inline protocol** — also supports simple text commands via `nc`/`telnet`
- **Auto-detect protocol** — inspects first byte to choose RESP vs inline
- **Thread-per-core architecture** — N independent acceptors via `SO_REUSEPORT`
- **Sharded storage** — 64 shards with `parking_lot::RwLock` for minimal contention
- **Pipelining** — parses all buffered commands before responding
- **Key expiration** — lazy (on access) + active (background sampling) cleanup
- **Integer type** — automatic integer detection for INCR/DECR operations

## Supported Commands

| Command | Description |
|---------|-------------|
| `PING` | Returns PONG |
| `SET key value [EX s] [PX ms]` | Set a key with optional expiry |
| `GET key` | Get a key's value |
| `DEL key` | Delete a key |
| `EXISTS key` | Check if key exists |
| `INCR key` | Increment integer value |
| `DECR key` | Decrement integer value |
| `INCRBY key n` | Increment by n |
| `DECRBY key n` | Decrement by n |
| `MGET key [key ...]` | Get multiple keys |
| `MSET key val [key val ...]` | Set multiple keys |
| `KEYS pattern` | Find keys matching glob pattern |
| `TTL key` | Get remaining TTL in seconds |
| `PTTL key` | Get remaining TTL in milliseconds |
| `EXPIRE key seconds` | Set key expiry |
| `PERSIST key` | Remove key expiry |
| `DBSIZE` | Return number of keys |
| `FLUSHDB` | Delete all keys |
| `INFO` | Server information |
| `COMMAND` | Command metadata (stub) |
| `QUIT` | Close connection |

## Build & Run

```bash
cargo build --release
./target/release/microstore --port 6380 --threads 8
```

### CLI Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `--port` | 6380 | TCP port to listen on |
| `--threads` | num CPUs | Number of acceptor threads |

## Usage

```bash
# With redis-cli
redis-cli -p 6380
127.0.0.1:6380> SET hello world
OK
127.0.0.1:6380> GET hello
"world"

# With netcat (inline protocol)
echo "SET foo bar" | nc localhost 6380
echo "GET foo" | nc localhost 6380
```

## Architecture

```
                    ┌─────────────────────────┐
                    │     SO_REUSEPORT         │
                    │    Port 6380             │
                    └─────────┬───────────────┘
                              │
              ┌───────────────┼───────────────┐
              │               │               │
    ┌─────────▼──┐  ┌────────▼───┐  ┌────────▼───┐
    │  Thread 0  │  │  Thread 1  │  │  Thread N  │
    │            │  │            │  │            │
    │ TcpListener│  │ TcpListener│  │ TcpListener│
    │ Tokio RT   │  │ Tokio RT   │  │ Tokio RT   │
    │ ShardedStore│  │ ShardedStore│  │ ShardedStore│
    │ (64 shards)│  │ (64 shards)│  │ (64 shards)│
    │ Expiry task│  │            │  │            │
    └────────────┘  └────────────┘  └────────────┘
```

Each thread has its own:
- `TcpListener` (kernel load-balances via SO_REUSEPORT)
- Single-threaded Tokio runtime
- Independent `ShardedStore` (64 shards, each with `parking_lot::RwLock`)

### Trade-offs

- **Shared-nothing**: Each thread has its own store. Keys are not shared across threads — a SET on thread 0 is invisible to thread 1. This matches Dragonfly's approach and maximizes throughput.
- **No persistence**: All data is in-memory only.
- **Single-key commands only**: No multi-key transactions across shards.

### Key Expiration

- **Lazy**: Expired keys are cleaned up on access (GET, EXISTS, etc.)
- **Active**: Background task (thread 0 only) samples 20 keys/shard every 100ms. If >25% are expired, repeats immediately. Matches Redis's approach.

## Benchmarks

Run benchmarks against Redis:

```bash
# Full comparison across thread counts
./bench.sh

# Specific thread count
./bench.sh 4

# Criterion micro-benchmarks
cargo bench
```

See [BENCHMARKS.md](BENCHMARKS.md) for results.

## Profiling

### With Instruments (macOS)

```bash
cargo build --release
# CPU profiling
xcrun xctrace record --template "Time Profiler" --launch ./target/release/microstore -- --port 6380
# Then run redis-benchmark in another terminal
```

### With flamegraph

```bash
cargo install flamegraph
cargo flamegraph --bin microstore -- --port 6380
# Then run redis-benchmark in another terminal, Ctrl-C microstore when done
```

## Development

```bash
cargo test          # Run all tests
cargo clippy        # Lint
cargo fmt           # Format
cargo bench         # Criterion benchmarks
```

## Known Limitations

- Shared-nothing architecture means keys are per-thread (not globally visible)
- No persistence (RDB/AOF)
- No replication
- No Lua scripting
- No pub/sub
- No cluster mode
- Limited to string and integer value types
- KEYS command scans all shards (O(n))

## Future Improvements

- Global shared store option (for correctness over throughput)
- RDB snapshot persistence
- Pub/sub support
- List/Set/Hash data types
- Connection pooling and multiplexing
- TLS support
