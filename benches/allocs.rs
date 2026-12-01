//! Allocations per operation on the read paths, decode and ingest, counted by
//! a wrapping global allocator. `cargo bench --bench allocs` prints a table;
//! it times nothing.
#![allow(
    unsafe_code,
    reason = "a counting global allocator cannot be written without it"
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use praguedb::wire::{self, Decimal, Decode, Reader, Uuid};
use praguedb::{Cache, Keyed, join_one};

struct Counting;

static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

// SAFETY: every call is forwarded to System unchanged; the counters are
// side effects that touch no memory the allocator hands out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        // SAFETY: the caller upholds alloc's contract, passed on as is.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: as above.
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(n.saturating_sub(l.size()) as u64, Relaxed);
        // SAFETY: as above.
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// Runs `f` `n` times and prints allocations and bytes per call.
fn measure<R>(name: &str, n: u64, mut f: impl FnMut() -> R) {
    black_box(f()); // warm: lazily built state is not the operation's cost
    let (a0, b0) = (ALLOCS.load(Relaxed), BYTES.load(Relaxed));
    for _ in 0..n {
        black_box(f());
    }
    let (a, b) = (ALLOCS.load(Relaxed) - a0, BYTES.load(Relaxed) - b0);
    println!(
        "{name:<34} {:>10.2} allocs/op {:>12.1} bytes/op",
        a as f64 / n as f64,
        b as f64 / n as f64
    );
}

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
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r)?,
                1 => x.sku = Decode::decode(r)?,
                2 => x.category = Decode::decode(r)?,
                3 => x.price = Decode::decode(r)?,
                4 => x.name = Decode::decode(r)?,
                5 => x.brand = Decode::decode(r)?,
                6 => x.published = Decode::decode(r)?,
                7 => x.tags = Decode::decode(r)?,
                8 => x.amount = Decode::decode(r)?,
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

fn encoded(id: i64) -> Vec<u8> {
    fn str(b: &mut Vec<u8>, s: &str) {
        b.push(0xd9);
        b.push(s.len() as u8);
        b.extend_from_slice(s.as_bytes());
    }
    let p = product(id);
    let mut b = vec![0x99, 0xd3];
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

#[path = "common/rows.rs"]
mod rows;
use rows::{RowCompact, RowIStr, RowString, encoded_row};

/// Decodes `n` rows and keeps them: bytes allocated is what they retain.
fn retained<T: Decode>(name: &str, rows: &[Vec<u8>]) -> Vec<T> {
    // As a Kafka feed decodes: through one interner, which is counted too.
    let mut interner = wire::Interner::new();
    let (a0, b0) = (ALLOCS.load(Relaxed), BYTES.load(Relaxed));
    let kept: Vec<T> = rows
        .iter()
        .map(|b| wire::decode_with::<T>(b, &mut interner).unwrap())
        .collect();
    let (a, b) = (ALLOCS.load(Relaxed) - a0, BYTES.load(Relaxed) - b0);
    let n = rows.len() as f64;
    println!(
        "{name:<34} {:>10.2} allocs/row {:>11.1} bytes/row",
        a as f64 / n,
        b as f64 / n
    );
    kept
}

fn main() {
    let cache: Arc<Cache<i64, Product>> = Cache::new("products");
    for id in 0..N {
        cache.upsert(product(id), 0);
    }
    let by_sku = cache.add_unique(|p: &Product| p.sku.clone());
    let by_cat = cache.add_many(|p: &Product| p.category);
    let by_price = cache.add_range(|p: &Product| p.price);
    let keys: Vec<i64> = (0..1000).map(|i| (i * 97) % N).collect();
    let sku = "SKU-00004242".to_string();

    println!("{:<34} {:>20} {:>21}", "operation", "", "");
    measure("read/get", 10_000, || cache.get(&4242));
    measure("read/get_miss", 10_000, || cache.get(&-1));
    measure("read/get_many_1000", 1_000, || cache.get_many(&keys));
    measure("read/unique_get", 10_000, || by_sku.get(&sku));
    measure("read/many_lookup_1000", 1_000, || by_cat.lookup(&42));
    measure("read/query_eq_unique", 10_000, || {
        cache.query().with(by_sku.eq(sku.clone())).execute()
    });
    measure("read/query_many_and_range_page20", 1_000, || {
        cache
            .query()
            .with(by_cat.eq(42))
            .with(by_price.gte(1000).lt(5000))
            .page(0, 20)
            .execute()
    });
    measure("read/query_many_sorted_page20", 100, || {
        cache
            .query()
            .with(by_cat.any_of([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]))
            .sort(|a, b| a.price.cmp(&b.price).then(a.id.cmp(&b.id)))
            .page(20, 20)
            .execute()
    });
    measure("read/query_range_count", 100, || {
        cache.query().with(by_price.lt(2000)).count()
    });
    measure("read/scan_filter_count", 20, || {
        cache
            .query()
            .filter(|p| p.published && p.price < 500)
            .count()
    });
    measure("read/scan_sorted_page20", 20, || {
        cache
            .query()
            .filter(|p| p.published)
            .sort(|a, b| b.price.cmp(&a.price).then(a.id.cmp(&b.id)))
            .page(0, 20)
            .execute()
    });
    measure("read/join_one_1000", 1_000, || {
        join_one(keys.iter().copied(), &cache, |k| Some(*k), false)
    });

    let bytes = encoded(4242);
    let key = [0xce, 0, 1, 0x86, 0xa0];
    measure("decode/product", 10_000, || wire::decode::<Product>(&bytes));
    measure("decode/key_i64", 10_000, || wire::decode::<i64>(&key));

    // Ingest: per record, values built beforehand so only the cache's own
    // allocations count. Fresh keys (Add), then the same keys again (Update).
    let fresh: Arc<Cache<i64, Product>> = Cache::new("p");
    let _u = fresh.add_unique(|p: &Product| p.sku.clone());
    let _m = fresh.add_many(|p: &Product| p.category);
    let _r = fresh.add_range(|p: &Product| p.price);
    let mut adds = (0..N).map(product).collect::<Vec<_>>().into_iter();
    measure("ingest/apply_add_3_indexes", (N - 1) as u64, || {
        let v = adds.next().unwrap();
        fresh.apply(v.id, v, 1, 0)
    });
    let mut updates = (0..N)
        .map(|id| Product {
            price: id % 7,
            ..product(id)
        })
        .collect::<Vec<_>>()
        .into_iter();
    measure("ingest/apply_update_3_indexes", (N - 1) as u64, || {
        let v = updates.next().unwrap();
        fresh.apply(v.id, v, 2, 0)
    });

    // Interning: 100k rows decoded and kept, strings as String, then as IStr.
    let rows: Vec<Vec<u8>> = (0..N).map(encoded_row).collect();
    let a = retained::<RowString>("intern/100k_rows_string", &rows);
    let b = retained::<RowIStr>("intern/100k_rows_istr", &rows);
    let c = retained::<RowCompact>("intern/100k_rows_compact", &rows);
    black_box((a, b, c));
}
