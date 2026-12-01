//! Read-path benchmarks: point reads, index lanes, queries, joins, decode and
//! ingest. `cargo bench --bench read`.

use std::hint::black_box;
use std::sync::Arc;
use std::thread;

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use praguedb::wire::{self, Decimal, Decode, Reader, Uuid};
use praguedb::{Cache, Keyed, join_one};

const N: i64 = 100_000;

#[derive(Debug, Clone, Default)]
struct Product {
    id: i64,
    sku: String,
    category: i32,
    price: i64,
    name: String,
    brand: Uuid,
    published: bool,
    tags: Vec<String>,
    amount: Decimal,
}

impl Keyed for Product {
    type Key = i64;
    fn cache_key(&self) -> i64 {
        self.id
    }
}

impl Decode for Product {
    fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
        let mut x = Self::default();
        if r.try_nil()? {
            return Ok(x);
        }
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r).map_err(|e| e.at("Product", 0))?,
                1 => x.sku = Decode::decode(r).map_err(|e| e.at("Product", 1))?,
                2 => x.category = Decode::decode(r).map_err(|e| e.at("Product", 2))?,
                3 => x.price = Decode::decode(r).map_err(|e| e.at("Product", 3))?,
                4 => x.name = Decode::decode(r).map_err(|e| e.at("Product", 4))?,
                5 => x.brand = Decode::decode(r).map_err(|e| e.at("Product", 5))?,
                6 => x.published = Decode::decode(r).map_err(|e| e.at("Product", 6))?,
                7 => x.tags = Decode::decode(r).map_err(|e| e.at("Product", 7))?,
                8 => x.amount = Decode::decode(r).map_err(|e| e.at("Product", 8))?,
                _ => r.skip()?,
            }
        }
        Ok(x)
    }
}

fn product(id: i64) -> Product {
    Product {
        id,
        sku: format!("SKU-{id:08}"),
        category: (id % 100) as i32,
        price: (id * 7919) % 10_000,
        name: format!("Product number {id}"),
        brand: Uuid([(id % 50) as u8; 16]),
        published: id % 3 != 0,
        tags: vec!["a".into(), "b".into()],
        amount: Decimal::new(id * 13, 2),
    }
}

/// MessagePack of a Product, as MessagePack-CSharp writes it.
fn encoded(id: i64) -> Vec<u8> {
    fn str(b: &mut Vec<u8>, s: &str) {
        assert!(s.len() < 256);
        if s.len() < 32 {
            b.push(0xa0 | s.len() as u8);
        } else {
            b.extend([0xd9, s.len() as u8]);
        }
        b.extend_from_slice(s.as_bytes());
    }
    let p = product(id);
    let mut b = vec![0x99];
    b.push(0xd3);
    b.extend(p.id.to_be_bytes());
    str(&mut b, &p.sku);
    b.push(0xd2);
    b.extend(p.category.to_be_bytes());
    b.push(0xd3);
    b.extend(p.price.to_be_bytes());
    str(&mut b, &p.name);
    str(&mut b, &p.brand.to_string());
    b.push(if p.published { 0xc3 } else { 0xc2 });
    b.push(0x92);
    str(&mut b, "a");
    str(&mut b, "b");
    str(&mut b, &p.amount.to_string());
    b
}

fn filled() -> Arc<Cache<i64, Product>> {
    let c = Cache::new("products");
    for id in 0..N {
        c.upsert(product(id), 0);
    }
    c
}

fn reads(c: &mut Criterion) {
    let cache = filled();
    let by_sku = cache.add_unique(|p: &Product| p.sku.clone());
    let by_cat = cache.add_many(|p: &Product| p.category);
    let by_price = cache.add_range(|p: &Product| p.price);
    let keys: Vec<i64> = (0..1000).map(|i| (i * 97) % N).collect();

    let mut g = c.benchmark_group("read");
    g.bench_function("get", |b| {
        let mut i = 0usize;
        b.iter(|| {
            i = (i + 1) % keys.len();
            black_box(cache.get(&keys[i]))
        })
    });
    g.bench_function("get_miss", |b| {
        b.iter(|| black_box(cache.get(&black_box(-1))))
    });
    g.throughput(Throughput::Elements(keys.len() as u64));
    g.bench_function("get_many_1000", |b| {
        b.iter(|| black_box(cache.get_many(&keys)))
    });
    g.throughput(Throughput::Elements(1));
    g.bench_function("unique_get", |b| {
        let sku = "SKU-00004242".to_string();
        b.iter(|| black_box(by_sku.get(&sku)))
    });
    g.bench_function("many_lookup_1000", |b| {
        b.iter(|| black_box(by_cat.lookup(&42)))
    });
    g.bench_function("query_eq_unique", |b| {
        b.iter(|| {
            black_box(
                cache
                    .query()
                    .with(by_sku.eq("SKU-00004242".to_string()))
                    .execute(),
            )
        })
    });
    g.bench_function("query_many_and_range_page20", |b| {
        b.iter(|| {
            black_box(
                cache
                    .query()
                    .with(by_cat.eq(42))
                    .with(by_price.gte(1000).lt(5000))
                    .page(0, 20)
                    .execute(),
            )
        })
    });
    g.bench_function("query_many_sorted_page20", |b| {
        b.iter(|| {
            black_box(
                cache
                    .query()
                    .with(by_cat.any_of([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]))
                    .sort(|a, b| a.price.cmp(&b.price).then(a.id.cmp(&b.id)))
                    .page(20, 20)
                    .execute(),
            )
        })
    });
    g.bench_function("query_range_count", |b| {
        b.iter(|| black_box(cache.query().with(by_price.lt(2000)).count()))
    });
    g.sample_size(20);
    g.bench_function("scan_filter_count", |b| {
        b.iter(|| {
            black_box(
                cache
                    .query()
                    .filter(|p| p.published && p.price < 500)
                    .count(),
            )
        })
    });
    g.bench_function("scan_sorted_page20", |b| {
        b.iter(|| {
            black_box(
                cache
                    .query()
                    .filter(|p| p.published)
                    .sort(|a, b| b.price.cmp(&a.price).then(a.id.cmp(&b.id)))
                    .page(0, 20)
                    .execute(),
            )
        })
    });
    g.bench_function("join_one_1000", |b| {
        let rows: Vec<i64> = keys.clone();
        b.iter(|| black_box(join_one(rows.iter().copied(), &cache, |k| Some(*k), false)))
    });
    g.finish();
}

fn concurrent(c: &mut Criterion) {
    let cache = filled();
    let mut g = c.benchmark_group("concurrent");
    g.sample_size(20);
    for threads in [1usize, 4, 8] {
        const PER: usize = 200_000;
        g.throughput(Throughput::Elements((threads * PER) as u64));
        g.bench_function(format!("get_x{threads}"), |b| {
            b.iter(|| {
                thread::scope(|s| {
                    for t in 0..threads {
                        let cache = &cache;
                        s.spawn(move || {
                            let mut k = t as i64;
                            for _ in 0..PER {
                                k = (k * 31 + 7) % N;
                                black_box(cache.get(&k));
                            }
                        });
                    }
                })
            })
        });
    }
    // Readers while one writer rewrites values as fast as it can: what a
    // write's lock costs the readers.
    const PER: usize = 200_000;
    g.throughput(Throughput::Elements((4 * PER) as u64));
    g.bench_function("get_x4_with_writer", |b| {
        let values: Vec<Product> = (0..1000).map(|i| product(i * 97 % N)).collect();
        b.iter(|| {
            let done = std::sync::atomic::AtomicBool::new(false);
            thread::scope(|s| {
                let (cache, done, values) = (&cache, &done, &values);
                s.spawn(move || {
                    let mut i = 0;
                    while !done.load(std::sync::atomic::Ordering::Relaxed) {
                        cache.upsert(values[i % values.len()].clone(), 0);
                        i += 1;
                    }
                });
                let readers: Vec<_> = (0..4)
                    .map(|t| {
                        s.spawn(move || {
                            let mut k = i64::from(t);
                            for _ in 0..PER {
                                k = (k * 31 + 7) % N;
                                black_box(cache.get(&k));
                            }
                        })
                    })
                    .collect();
                for r in readers {
                    r.join().unwrap();
                }
                done.store(true, std::sync::atomic::Ordering::Relaxed);
            })
        })
    });
    g.finish();
}

#[path = "common/rows.rs"]
mod rows;

fn decode(c: &mut Criterion) {
    let bytes = encoded(4242);
    assert_eq!(wire::decode::<Product>(&bytes).unwrap().sku, "SKU-00004242");
    let mut g = c.benchmark_group("decode");
    g.throughput(Throughput::Bytes(bytes.len() as u64));
    let row = rows::encoded_row(4242);
    let mut interner = wire::Interner::new();
    g.bench_function("row_strings", |b| {
        b.iter(|| black_box(wire::decode::<rows::RowString>(black_box(&row))))
    });
    g.bench_function("row_interned", |b| {
        b.iter(|| {
            black_box(wire::decode_with::<rows::RowIStr>(
                black_box(&row),
                &mut interner,
            ))
        })
    });
    // 8 threads decoding different rows at once: the pool's shards under load.
    let many: Vec<Vec<u8>> = (0..10_000).map(rows::encoded_row).collect();
    g.throughput(Throughput::Elements(8 * many.len() as u64));
    for (name, interned) in [("rows_x8_strings", false), ("rows_x8_interned", true)] {
        g.bench_function(name, |b| {
            b.iter(|| {
                thread::scope(|s| {
                    for t in 0..8 {
                        let many = &many;
                        s.spawn(move || {
                            // Each decoder owns its interner, as each feed does.
                            let mut interner = wire::Interner::new();
                            for i in 0..many.len() {
                                let r = &many[(i + t * 1250) % many.len()];
                                if interned {
                                    black_box(
                                        wire::decode_with::<rows::RowIStr>(r, &mut interner)
                                            .unwrap(),
                                    );
                                } else {
                                    black_box(wire::decode::<rows::RowString>(r).unwrap());
                                }
                            }
                        });
                    }
                })
            })
        });
    }
    g.throughput(Throughput::Bytes(bytes.len() as u64));
    g.bench_function("product", |b| {
        b.iter(|| black_box(wire::decode::<Product>(black_box(&bytes))))
    });
    let key = [0xce, 0, 1, 0x86, 0xa0];
    g.bench_function("key_i64", |b| {
        b.iter(|| black_box(wire::decode::<i64>(black_box(&key))))
    });
    g.finish();
}

fn ingest(c: &mut Criterion) {
    let values: Vec<Product> = (0..N).map(product).collect();
    let mut g = c.benchmark_group("ingest");
    g.sample_size(10);
    g.throughput(Throughput::Elements(N as u64));
    g.bench_function("apply_100k_3_indexes", |b| {
        b.iter_batched(
            || {
                let c: Arc<Cache<i64, Product>> = Cache::new("p");
                let u = c.add_unique(|p: &Product| p.sku.clone());
                let m = c.add_many(|p: &Product| p.category);
                let r = c.add_range(|p: &Product| p.price);
                (c, u, m, r, values.clone())
            },
            |(c, _u, _m, _r, vs)| {
                for (i, v) in vs.into_iter().enumerate() {
                    c.apply(v.id, v, i as u64 + 1, 0);
                }
                c
            },
            BatchSize::LargeInput,
        )
    });
    g.finish();
}

criterion_group!(benches, reads, concurrent, decode, ingest);
criterion_main!(benches);
