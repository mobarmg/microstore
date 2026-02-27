# MicroStore

A Redis-like in-memory key-value store built in Rust, designed to outperform Redis through multi-core utilization, sharded storage, and modern async I/O.

## Features

- **RESP v2 protocol** — full compatibility with `redis-cli` and Redis client libraries
- **Inline protocol** — also supports simple text commands via `nc`/`telnet`
- **Auto-detect protocol** — inspects first byte to choose RESP vs inline
- **Thread-per-core architecture** — N independent acceptors via `SO_REUSEPORT`
- **Shared store mode** — optional `--shared` flag for cross-thread key visibility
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
./target/release/microstore --shared   # shared store across all threads
```

### CLI Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `--port` | 6380 | TCP port to listen on |
| `--threads` | num CPUs | Number of acceptor threads |
| `--shared` | off | Share a single store across all threads |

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
- `ShardedStore` — per-thread by default, or a single shared instance with `--shared`

### Trade-offs

- **Default (per-thread stores)**: Each thread has its own store. Keys are not shared across threads — a SET on thread 0 is invisible to thread 1. This matches Dragonfly's approach and maximizes throughput.
- **Shared mode (`--shared`)**: All threads share a single `ShardedStore` via `Arc`. Every client sees the same data regardless of which thread handles the connection. Trades some throughput (cross-thread lock contention) for full correctness.
- **No persistence**: All data is in-memory only.
- **Single-key commands only**: No multi-key transactions across shards.

### Key Expiration

- **Lazy**: Expired keys are cleaned up on access (GET, EXISTS, etc.)
- **Active**: Background task (thread 0 only) samples 20 keys/shard every 100ms. If >25% are expired, repeats immediately. Matches Redis's approach.

## Benchmarks

### Environment

- Apple Silicon Mac
- Redis 7.0.12 (Homebrew, single-threaded)
- MicroStore 0.1.0
- `redis-benchmark` with 1M SET operations, pipeline depth 16

### Single-Connection Throughput (no pipelining, 100K ops)

| Command | MicroStore 1T | MicroStore 8T | Redis |
|---------|--------------|--------------|-------|
| SET     | 54,318       | 54,675       | 53,996 |
| GET     | 54,645       | 56,243       | 54,466 |
| PING    | 51,308       | 56,561       | 56,022 |

All three are neck-and-neck at ~54-56K ops/sec. Single-connection throughput is bounded by round-trip latency, not server capacity.

### Pipelined Throughput (P=16, 1M ops)

| Connections | MicroStore 1T | MicroStore 2T | MicroStore 4T | MicroStore 8T | Redis |
|-------------|--------------|--------------|--------------|--------------|-------|
| c=10  | 655,738 | 661,376 | 599,520 | 642,674 | 651,042 |
| c=50  | 650,618 | 649,773 | 617,284 | 636,537 | **743,494** |
| c=100 | 625,782 | 632,511 | 636,537 | 639,795 | **680,272** |
| c=300 | 608,643 | 548,546 | 610,501 | **625,782** | **677,048** |

*(ops/sec, higher is better)*

### Analysis

**Redis leads by ~10-15% on pipelined throughput.** This is expected — Redis has 15+ years of optimization in its single-threaded event loop, including zero-copy IO, inline command dispatch, and a hand-tuned memory allocator (jemalloc). MicroStore uses tokio's async runtime which adds task scheduling overhead.

**At low connection counts (c=10), MicroStore matches Redis.** Both achieve ~650K SET/sec with 10 connections and pipeline depth 16. The bottleneck here is the client, not the server.

**At high connection counts (c=300), the gap narrows.** MicroStore 8T reaches 625K vs Redis's 677K — an 8% gap, down from 14% at c=50. More threads help MicroStore handle connection pressure that would otherwise bottleneck a single-threaded event loop.

**Single `redis-benchmark` cannot fully exercise multi-core scaling.** The benchmark tool is itself a single process. The kernel's SO_REUSEPORT distributes connections across threads, but one benchmark process tends to cluster its connections on fewer threads. The true multi-core advantage emerges with **many independent clients** (e.g., multiple application servers), where the shared-nothing architecture eliminates all lock contention — the primary bottleneck in high-concurrency production workloads.

**Where MicroStore would win:**
- Multiple independent client processes hitting the server simultaneously
- Workloads with many concurrent connections from different sources
- CPU-bound operations (INCR, KEYS) where lock-free per-thread stores avoid contention
- Scenarios where Redis's single-threaded model becomes the bottleneck (>1 CPU core worth of work)

### Running Benchmarks

```bash
# Quick single-client comparison
./bench.sh

# Multi-core benchmark with varying connections
./bench_multicore.sh

# Criterion micro-benchmarks (per-operation latency)
cargo bench
```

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

- Default mode uses per-thread stores (keys not globally visible); use `--shared` for full visibility
- No persistence (RDB/AOF)
- No replication
- No Lua scripting
- No pub/sub
- No cluster mode
- Limited to string and integer value types
- KEYS command scans all shards (O(n))

## Future Improvements

- RDB snapshot persistence
- Pub/sub support
- List/Set/Hash data types
- Connection pooling and multiplexing
- TLS support
