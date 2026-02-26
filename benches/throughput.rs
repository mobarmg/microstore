use bytes::BytesMut;
use criterion::{black_box, criterion_group, criterion_main, Criterion};

use microstore::protocol::resp::{self, RespValue};
use microstore::store::sharded::ShardedStore;
use microstore::store::Store;

fn bench_store_set(c: &mut Criterion) {
    let store = ShardedStore::new();
    c.bench_function("store_set", |b| {
        let mut i = 0u64;
        b.iter(|| {
            let key = format!("key:{}", i);
            store.set(black_box(&key), black_box("value"));
            i += 1;
        });
    });
}

fn bench_store_get(c: &mut Criterion) {
    let store = ShardedStore::new();
    for i in 0..10000 {
        store.set(&format!("key:{}", i), "value");
    }

    c.bench_function("store_get_hit", |b| {
        let mut i = 0u64;
        b.iter(|| {
            let key = format!("key:{}", i % 10000);
            black_box(store.get(black_box(&key)));
            i += 1;
        });
    });

    c.bench_function("store_get_miss", |b| {
        b.iter(|| {
            black_box(store.get(black_box("nonexistent")));
        });
    });
}

fn bench_store_incr(c: &mut Criterion) {
    let store = ShardedStore::new();
    c.bench_function("store_incr", |b| {
        b.iter(|| {
            black_box(store.incr(black_box("counter"), 1).unwrap());
        });
    });
}

fn bench_resp_parse(c: &mut Criterion) {
    let cmd = b"*3\r\n$3\r\nSET\r\n$5\r\nmykey\r\n$7\r\nmyvalue\r\n";
    let buf = BytesMut::from(&cmd[..]);

    c.bench_function("resp_parse_set", |b| {
        b.iter(|| {
            black_box(resp::parse(black_box(&buf)).unwrap());
        });
    });
}

fn bench_resp_serialize(c: &mut Criterion) {
    let value = RespValue::Array(vec![
        RespValue::BulkString("SET".to_string()),
        RespValue::BulkString("mykey".to_string()),
        RespValue::BulkString("myvalue".to_string()),
    ]);

    c.bench_function("resp_serialize_set", |b| {
        b.iter(|| {
            black_box(resp::serialize(black_box(&value)));
        });
    });
}

criterion_group!(
    benches,
    bench_store_set,
    bench_store_get,
    bench_store_incr,
    bench_resp_parse,
    bench_resp_serialize,
);
criterion_main!(benches);
