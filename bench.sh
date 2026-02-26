#!/bin/bash
set -e

echo "=== MicroStore vs Redis Benchmark ==="
echo ""

# Build release
cargo build --release 2>/dev/null

THREADS=${1:-0}

run_benchmark() {
    local label=$1
    local port=$2

    echo "$label (port $port):"
    redis-benchmark -p "$port" -t set -n 100000 -q
    redis-benchmark -p "$port" -t get -n 100000 -q
    redis-benchmark -p "$port" -t ping -n 100000 -q
    echo ""
}

run_pipeline_benchmark() {
    local label=$1
    local port=$2

    echo "$label (port $port) P=16:"
    redis-benchmark -p "$port" -t set -n 1000000 -P 16 -q
    redis-benchmark -p "$port" -t get -n 1000000 -P 16 -q
    echo ""
}

if [ "$THREADS" -gt 0 ] 2>/dev/null; then
    # Single thread-count run
    pkill -f "target/release/microstore" 2>/dev/null || true
    sleep 0.5

    ./target/release/microstore --port 6380 --threads "$THREADS" &
    MICRO_PID=$!
    sleep 0.5

    echo "--- MicroStore ($THREADS threads) ---"
    run_benchmark "MicroStore" 6380
    run_pipeline_benchmark "MicroStore" 6380

    kill $MICRO_PID 2>/dev/null || true
else
    # Full comparison
    for t in 1 2 4 8; do
        pkill -f "target/release/microstore" 2>/dev/null || true
        sleep 0.5

        ./target/release/microstore --port 6380 --threads $t &
        MICRO_PID=$!
        sleep 0.5

        echo "--- MicroStore ($t threads) ---"
        run_benchmark "MicroStore" 6380
        run_pipeline_benchmark "MicroStore" 6380

        kill $MICRO_PID 2>/dev/null || true
    done

    echo "--- Redis (single-threaded) ---"
    run_benchmark "Redis" 6379
    run_pipeline_benchmark "Redis" 6379
fi

echo "=== Done ==="
