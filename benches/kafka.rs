//! The Kafka feed end to end, on Confluent's MockConsumer: a load of 100k
//! records into a cache with three indexes. `cargo bench --bench kafka`.

use std::collections::HashMap;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Duration;

use confluent_kafka::common::header::{RecordHeader, RecordHeaders};
use confluent_kafka::common::{PartitionInfo, TopicPartition};
use confluent_kafka::consumer::{ConsumerRecord, ConsumerRecordOptionsBuilder, MockConsumer};
use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use praguedb::kafka::{Config, Consumer, Options};
use praguedb::wire::{self, Decode, Reader};
use praguedb::{Cache, Keyed};

const TOPIC: &str = "Cache.7.Item";
const N: usize = 100_000;
const POLL: usize = 500;

#[derive(Debug, Clone, Default)]
struct Item {
    id: i64,
    sku: String,
    category: i32,
    price: i64,
    name: String,
}

impl Keyed for Item {
    type Key = i64;
    fn cache_key(&self) -> i64 {
        self.id
    }
}

impl Decode for Item {
    fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
        let mut x = Self::default();
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r)?,
                1 => x.sku = Decode::decode(r)?,
                2 => x.category = Decode::decode(r)?,
                3 => x.price = Decode::decode(r)?,
                4 => x.name = Decode::decode(r)?,
                _ => r.skip()?,
            }
        }
        Ok(x)
    }
}

fn str(b: &mut Vec<u8>, s: &str) {
    b.push(0xd9);
    b.push(s.len() as u8);
    b.extend_from_slice(s.as_bytes());
}

fn record(offset: usize, id: i64, version: i64) -> ConsumerRecord<Vec<u8>, Vec<u8>> {
    let mut key = vec![0xd3];
    key.extend(id.to_be_bytes());
    let mut v = vec![0x95, 0xd3];
    v.extend(id.to_be_bytes());
    str(&mut v, &format!("SKU-{id:08}"));
    v.push(0xd2);
    v.extend(((id % 100) as i32).to_be_bytes());
    v.push(0xd3);
    v.extend(((id * 7919 + version) % 10_000).to_be_bytes());
    str(
        &mut v,
        &format!("Product number {id}, a name of ordinary length"),
    );
    let headers = RecordHeaders::with_header_iter([RecordHeader::new(
        "x-region".into(),
        Some(b"eu".to_vec()),
    )]);
    let opts = ConsumerRecordOptionsBuilder::new()
        .set_topic(TOPIC)
        .set_partition(0)
        .set_offset(offset as i64)
        .set_timestamp(1)
        .set_key(Some(key))
        .set_value(Some(v))
        .set_headers(headers)
        .build()
        .unwrap();
    ConsumerRecord::with_options(opts)
}

/// A topic of `N` records: every key once, then (with `updates`) every key
/// again with a changed value. Delivered `POLL` records per poll.
fn mock(updates: bool) -> MockConsumer<Vec<u8>, Vec<u8>> {
    let mut recs = Vec::with_capacity(N);
    let keys = if updates { N / 2 } else { N };
    for i in 0..N {
        let id = (i % keys) as i64;
        recs.push(record(i, id, (i / keys) as i64));
    }
    let tp = TopicPartition::new(TOPIC, 0);
    let mut m = MockConsumer::new("earliest").unwrap();
    m.update_partitions(
        TOPIC,
        vec![PartitionInfo::new(TOPIC.into(), 0, None, vec![], vec![])],
    )
    .unwrap();
    m.update_beginning_offsets(HashMap::from([(tp.clone(), 0)]));
    m.update_end_offsets(HashMap::from([(tp, N as i64)]));
    let mut it = recs.into_iter();
    loop {
        let batch: Vec<_> = it.by_ref().take(POLL).collect();
        if batch.is_empty() {
            break;
        }
        m.schedule_poll_task(Box::new(move |c: &mut MockConsumer<Vec<u8>, Vec<u8>>| {
            for r in batch {
                c.add_record(r).unwrap();
            }
        }));
    }
    m
}

fn load(rt: &tokio::runtime::Runtime, m: MockConsumer<Vec<u8>, Vec<u8>>) -> Arc<Cache<i64, Item>> {
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let _sku = cache.add_unique(|p: &Item| p.sku.clone());
    let _cat = cache.add_many(|p: &Item| p.category);
    let _price = cache.add_range(|p: &Item| p.price);
    let mut c = Consumer::new(Config {
        vars: HashMap::from([("brandId".into(), "7".into())]),
        ..Default::default()
    });
    c.register(TOPIC, cache.clone(), Options::new()).unwrap();
    let loaded = c.loaded();
    rt.block_on(async move {
        let shutdown = async move {
            while !loaded.is_loaded() {
                tokio::time::sleep(Duration::from_micros(50)).await;
            }
        };
        c.run_with(m, shutdown).await.unwrap();
    });
    cache
}

fn feed(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let mut g = c.benchmark_group("kafka");
    g.sample_size(10);
    g.throughput(Throughput::Elements(N as u64));
    g.bench_function("load_100k_3_indexes", |b| {
        b.iter_batched(
            || mock(false),
            |m| black_box(load(&rt, m)),
            BatchSize::PerIteration,
        )
    });
    g.bench_function("load_50k_then_update_50k", |b| {
        b.iter_batched(
            || mock(true),
            |m| black_box(load(&rt, m)),
            BatchSize::PerIteration,
        )
    });
    g.finish();
}

criterion_group!(benches, feed);
criterion_main!(benches);
