#!/bin/bash
set -e

echo "=== Multi-Core Benchmark ==="
echo "1M SET ops, P=16, varying connections"
echo ""

cargo build --release 2>/dev/null

bench_set() {
    local label=$1
    local port=$2
    local conns=$3

    local result
    result=$(redis-benchmark -p "$port" -t set -n 1000000 -P 16 -c "$conns" -q 2>/dev/null | grep -oE '[0-9]+\.[0-9]+ requests per second')
    printf "  c=%-4s %s\n" "$conns" "$result"
}

for threads in 1 2 4 8; do
    pkill -f "target/release/microstore" 2>/dev/null || true
    sleep 0.5

    ./target/release/microstore --port 6380 --threads "$threads" 2>/dev/null &
    MICRO_PID=$!
    sleep 0.5

    echo "MicroStore ($threads threads):"
    bench_set "SET" 6380 10
    bench_set "SET" 6380 50
    bench_set "SET" 6380 100
    bench_set "SET" 6380 300
    echo ""

    kill $MICRO_PID 2>/dev/null || true
    sleep 0.5
done

echo "Redis (single-threaded):"
bench_set "SET" 6379 10
bench_set "SET" 6379 50
bench_set "SET" 6379 100
bench_set "SET" 6379 300
echo ""

echo "=== Done ==="
