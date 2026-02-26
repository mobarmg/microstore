#!/bin/bash
set -e

echo "=== MicroStore vs Redis Benchmark ==="
echo ""

# Build release
cargo build --release 2>/dev/null

# Kill any existing instances
pkill -f "target/release/microstore" 2>/dev/null || true
sleep 0.5

# Start microstore
./target/release/microstore --port 6380 &
MICRO_PID=$!
sleep 0.5

echo "--- SET benchmark ---"
echo ""
echo "MicroStore (port 6380):"
redis-benchmark -p 6380 -t set -n 100000 -q
echo ""
echo "Redis (port 6379):"
redis-benchmark -p 6379 -t set -n 100000 -q
echo ""

echo "--- GET benchmark ---"
echo ""
echo "MicroStore (port 6380):"
redis-benchmark -p 6380 -t get -n 100000 -q
echo ""
echo "Redis (port 6379):"
redis-benchmark -p 6379 -t get -n 100000 -q
echo ""

echo "--- PING benchmark ---"
echo ""
echo "MicroStore (port 6380):"
redis-benchmark -p 6380 -t ping -n 100000 -q
echo ""
echo "Redis (port 6379):"
redis-benchmark -p 6379 -t ping -n 100000 -q
echo ""

echo "--- Pipelined SET (P=16) ---"
echo ""
echo "MicroStore (port 6380):"
redis-benchmark -p 6380 -t set -n 1000000 -P 16 -q
echo ""
echo "Redis (port 6379):"
redis-benchmark -p 6379 -t set -n 1000000 -P 16 -q
echo ""

echo "--- Pipelined GET (P=16) ---"
echo ""
echo "MicroStore (port 6380):"
redis-benchmark -p 6380 -t get -n 1000000 -P 16 -q
echo ""
echo "Redis (port 6379):"
redis-benchmark -p 6379 -t get -n 1000000 -P 16 -q
echo ""

# Cleanup
kill $MICRO_PID 2>/dev/null || true

echo "=== Done ==="
