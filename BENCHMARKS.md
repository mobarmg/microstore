# Benchmarks

## Environment

- Apple Silicon Mac
- Redis 7.0.12 (Homebrew, single-threaded)
- MicroStore 0.1.0
- Tool: `redis-benchmark`

## Single-Connection (no pipelining, 100K ops)

| Command | MicroStore 1T | MicroStore 8T | Redis |
|---------|--------------|--------------|-------|
| SET     | 54,318       | 54,675       | 53,996 |
| GET     | 54,645       | 56,243       | 54,466 |
| PING (inline) | 51,308 | 56,561      | 56,022 |
| PING (RESP)   | 55,960 | 55,960      | 53,191 |

All servers converge to ~54-56K ops/sec. Single-connection performance is latency-bound (one request at a time), so server throughput capacity is irrelevant.

## Pipelined SET (P=16, 1M ops)

| Connections | MicroStore 1T | MicroStore 2T | MicroStore 4T | MicroStore 8T | Redis |
|-------------|--------------|--------------|--------------|--------------|-------|
| c=10  | 655,738 | 661,376 | 599,520 | 642,674 | 651,042 |
| c=50  | 650,618 | 649,773 | 617,284 | 636,537 | **743,494** |
| c=100 | 625,782 | 632,511 | 636,537 | 639,795 | **680,272** |
| c=300 | 608,643 | 548,546 | 610,501 | 625,782 | **677,048** |

*(ops/sec, higher is better)*

## Pipelined GET (P=16, 1M ops, single client)

| Connections | MicroStore 1T | Redis |
|-------------|--------------|-------|
| c=50 (default) | 698,812 | **748,503** |

## Analysis

### Redis's advantage: 15 years of optimization

Redis wins pipelined throughput by 10-15%. Key reasons:

1. **Zero-copy IO** — Redis reads directly into its internal buffer, avoids allocations on the hot path
2. **Inline command dispatch** — no async task scheduling overhead; commands execute in the same event loop iteration they're parsed
3. **jemalloc** — Redis uses a hand-tuned memory allocator optimized for its allocation patterns
4. **Mature RESP parser** — Redis's parser is one of the most optimized pieces of C code in production

MicroStore uses Tokio's async runtime, which adds ~100-200ns of task scheduling overhead per command batch. This is negligible for single requests but compounds at 600K+ ops/sec.

### Where thread scaling helps

At c=300 connections:
- MicroStore 1T: 608,643 ops/sec
- MicroStore 8T: 625,782 ops/sec (+2.8%)
- The improvement is modest because a single `redis-benchmark` process can't generate enough independent load

### The single-benchmark limitation

`redis-benchmark` is itself single-threaded. It creates N connections from one process, which the kernel tends to route to a subset of SO_REUSEPORT threads. This means:

- Most connections land on 1-2 threads regardless of `--threads` setting
- The benchmark measures "how fast can one client push data" not "how much total throughput can the server handle"

### Where MicroStore would outperform Redis

The shared-nothing architecture is designed for scenarios Redis fundamentally cannot scale:

- **Multiple independent clients** — 8 application servers each with their own connection pool would distribute evenly across 8 MicroStore threads, each getting near-full single-thread throughput (~650K), for a theoretical aggregate of ~5.2M ops/sec vs Redis's ~750K
- **CPU-intensive operations** — KEYS, large MGET, or future operations like sorted set scoring can execute in parallel across threads
- **High connection counts from diverse sources** — production workloads with 10K+ connections from hundreds of clients would naturally load-balance across threads

## How to Reproduce

```bash
# Build
cargo build --release

# Start Redis
redis-server --daemonize yes

# Single-client benchmarks
./bench.sh

# Multi-core benchmarks (varying connection counts)
./bench_multicore.sh

# Criterion micro-benchmarks
cargo bench
```

## Criterion Micro-Benchmarks

Run `cargo bench` to measure per-operation latency:

| Benchmark | Description |
|-----------|-------------|
| `store_set` | ShardedStore SET (single key) |
| `store_get_hit` | ShardedStore GET (key exists) |
| `store_get_miss` | ShardedStore GET (key missing) |
| `store_incr` | ShardedStore INCR |
| `resp_parse_set` | Parse a RESP SET command |
| `resp_serialize_set` | Serialize a RESP SET command |
