# Benchmarks

## Environment
- macOS, Apple Silicon
- Redis 7.0.12 (Homebrew, single-threaded)
- MicroStore 0.1.0

## How to Run

```bash
# Full benchmark suite (tests 1, 2, 4, 8 threads vs Redis)
./bench.sh

# Specific thread count
./bench.sh 4

# Criterion micro-benchmarks
cargo bench
```

## Results

Run `./bench.sh` and paste results here.

### Single Connection (no pipelining)

| Command | MicroStore 1T | MicroStore 4T | MicroStore 8T | Redis |
|---------|--------------|--------------|--------------|-------|
| PING    | -            | -            | -            | -     |
| SET     | -            | -            | -            | -     |
| GET     | -            | -            | -            | -     |

### Pipelined (P=16)

| Command | MicroStore 1T | MicroStore 4T | MicroStore 8T | Redis |
|---------|--------------|--------------|--------------|-------|
| SET     | -            | -            | -            | -     |
| GET     | -            | -            | -            | -     |

### Criterion Micro-Benchmarks

Run `cargo bench` to see per-operation latencies for:
- `store_set` — ShardedStore SET operation
- `store_get_hit` — ShardedStore GET (key exists)
- `store_get_miss` — ShardedStore GET (key missing)
- `store_incr` — ShardedStore INCR operation
- `resp_parse_set` — RESP parser for SET command
- `resp_serialize_set` — RESP serializer for SET command
