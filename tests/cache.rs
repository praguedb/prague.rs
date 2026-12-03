#![cfg(feature = "cache")]

use std::sync::Arc;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};

use praguedb::{
    Cache, Keyed, Lane, ManyIndex, RangeIndex, UniqueIndex, UpdateType, join_many, join_one, or,
};

#[derive(Debug, Clone, Default)]
struct Item {
    id: i32,
    brand: &'static str,
    date: i64,
    code: Option<&'static str>,
}

impl Keyed for Item {
    type Key = i32;
    fn cache_key(&self) -> i32 {
        self.id
    }
}

struct Fixture {
    c: Arc<Cache<i32, Item>>,
    brand: ManyIndex<i32, Item, &'static str>,
    date: RangeIndex<i32, Item, i64>,
    code: UniqueIndex<i32, Item, &'static str>,
}

fn fixture() -> Fixture {
    let c = Cache::new("items");
    // Data before indexes: registration backfills.
    c.upsert(
        Item {
            id: 1,
            brand: "a",
            date: 10,
            code: Some("x1"),
        },
        0,
    );
    let brand = c.add_many(|i: &Item| i.brand);
    let date = c.add_range(|i: &Item| i.date);
    let code = c.add_unique_opt(|i: &Item| i.code);
    for it in [
        Item {
            id: 2,
            brand: "a",
            date: 20,
            code: None,
        },
        Item {
            id: 3,
            brand: "b",
            date: 30,
            code: Some("x3"),
        },
        Item {
            id: 4,
            brand: "b",
            date: 40,
            code: None,
        },
        Item {
            id: 5,
            brand: "c",
            date: 50,
            code: None,
        },
    ] {
        c.upsert(it, 0);
    }
    Fixture {
        c,
        brand,
        date,
        code,
    }
}

fn ids(items: &[Arc<Item>]) -> Vec<i32> {
    let mut out: Vec<i32> = items.iter().map(|i| i.id).collect();
    out.sort();
    out
}

#[test]
fn query_lanes() {
    let Fixture {
        c,
        brand,
        date,
        code,
    } = fixture();
    let cases: Vec<(&str, praguedb::Query<'_, i32, Item>, Vec<i32>)> = vec![
        ("all", c.query(), vec![1, 2, 3, 4, 5]),
        ("many eq", c.query().with(brand.eq("b")), vec![3, 4]),
        (
            "many any_of",
            c.query().with(brand.any_of(["a", "c"])),
            vec![1, 2, 5],
        ),
        (
            "range [20,40)",
            c.query().with(date.gte(20).lt(40)),
            vec![2, 3],
        ),
        (
            "range (20,40]",
            c.query().with(date.gt(20).lte(40)),
            vec![3, 4],
        ),
        ("range open high", c.query().with(date.gt(30)), vec![4, 5]),
        ("range inverted", c.query().with(date.gt(40).lt(20)), vec![]),
        (
            "range point open",
            c.query().with(date.gt(30).lt(30)),
            vec![],
        ),
        (
            "range point closed",
            c.query().with(date.gte(30).lte(30)),
            vec![3],
        ),
        (
            "intersect",
            c.query().with(brand.eq("b")).with(date.lt(35)),
            vec![3],
        ),
        (
            "empty lane",
            c.query().with(brand.eq("zzz")).with(date.gte(0)),
            vec![],
        ),
        ("unique", c.query().with(code.eq("x3")), vec![3]),
        (
            "or",
            c.query().with(or([brand.eq("c"), code.eq("x1")])),
            vec![1, 5],
        ),
        (
            "or overlapping",
            c.query().with(or([brand.eq("a"), date.lte(20).into()])),
            vec![1, 2],
        ),
        (
            "filter",
            c.query()
                .with(brand.any_of(["a", "b"]))
                .filter(|i| i.id % 2 == 0),
            vec![2, 4],
        ),
    ];
    for (name, q, want) in cases {
        let r = q.execute();
        assert_eq!(ids(&r.items), want, "{name}");
        assert_eq!(r.total_count, want.len(), "{name} total");
    }
}

#[test]
fn sort_page_count() {
    let Fixture { c, date, .. } = fixture();
    let r = c
        .query()
        .with(date.gte(0))
        .sort(|a, b| b.date.cmp(&a.date))
        .page(1, 2)
        .execute();
    assert_eq!(r.items.iter().map(|i| i.id).collect::<Vec<_>>(), [4, 3]);
    assert_eq!(r.total_count, 5);
    assert_eq!(c.query().with(date.lt(30)).count(), 2);
    assert_eq!(
        c.query()
            .sort(|a, b| b.date.cmp(&a.date))
            .first()
            .unwrap()
            .id,
        5
    );
    assert_eq!(date.min(), Some(10));
    assert_eq!(date.max(), Some(50));
    let unsorted = c.query().page(4, 10).execute();
    assert_eq!((unsorted.items.len(), unsorted.total_count), (1, 5));
    let past = c.query().sort(|a, b| a.id.cmp(&b.id)).page(9, 1).execute();
    assert_eq!((past.items.len(), past.total_count), (0, 5));
}

/// Pages, totals and counts agree with a brute-force answer for every lane
/// kind, sorted or not, including pages that cut through runs of equal scores.
#[test]
fn pages_and_counts_match_brute_force() {
    type Row = (i32, i32, i32); // id, group, score
    let c = Cache::with_key("rows", |r: &Row| r.0);
    for id in 0..500 {
        c.upsert((id, id % 7, (id * 37) % 50), 0);
    }
    let group = c.add_many(|r: &Row| r.1);
    let score = c.add_range(|r: &Row| r.2);
    let id = c.add_unique(|r: &Row| r.0);
    let all: Vec<Row> = (0..500).map(|id| (id, id % 7, (id * 37) % 50)).collect();
    // Total, as sort() asks of a paged query: scores tie often, ids break it.
    let by = |a: &Row, b: &Row| b.2.cmp(&a.2).then(a.0.cmp(&b.0));

    type Many = praguedb::ManyIndex<i32, Row, i32>;
    type Range = RangeIndex<i32, Row, i32>;
    type Unique = UniqueIndex<i32, Row, i32>;
    type Lane = fn(&Many, &Range, &Unique) -> praguedb::Lane<i32, Row>;
    type Case = (&'static str, Lane, fn(&Row) -> bool);
    let lanes: [Case; 4] = [
        ("many", |g, _, _| g.any_of([1, 3]), |r| r.1 == 1 || r.1 == 3),
        (
            "range",
            |_, s, _| s.gte(10).lt(30).into(),
            |r| (10..30).contains(&r.2),
        ),
        (
            "unique",
            |_, _, u| u.any_of([4, 40, 400, 4000]),
            |r| [4, 40, 400].contains(&r.0),
        ),
        (
            "or",
            |g, s, _| praguedb::or([g.eq(2), s.lt(5).into()]),
            |r| r.1 == 2 || r.2 < 5,
        ),
    ];
    for (name, lane, want) in lanes {
        let mut hits: Vec<Row> = all.iter().copied().filter(want).collect();
        assert_eq!(
            c.query().with(lane(&group, &score, &id)).count(),
            hits.len(),
            "{name} count"
        );
        for (skip, take) in [(0, 0), (0, 1), (0, 10), (7, 13), (50, 1000), (5000, 3)] {
            let r = c
                .query()
                .with(lane(&group, &score, &id))
                .page(skip, take)
                .execute();
            assert_eq!(r.total_count, hits.len(), "{name} unsorted total");
            assert_eq!(
                r.items.len(),
                hits.len().saturating_sub(skip).min(take),
                "{name} unsorted len"
            );
        }
        let full: Vec<Row> = c
            .query()
            .with(lane(&group, &score, &id))
            .sort(by)
            .execute()
            .items
            .iter()
            .map(|r| **r)
            .collect();
        hits.sort_by(by);
        assert_eq!(
            full.iter().map(|r| r.2).collect::<Vec<_>>(),
            hits.iter().map(|r| r.2).collect::<Vec<_>>(),
            "{name} sorted"
        );
        for (skip, take) in [(0, 1), (0, 10), (7, 13), (50, 1000), (5000, 3)] {
            let r = c
                .query()
                .with(lane(&group, &score, &id))
                .sort(by)
                .page(skip, take)
                .execute();
            let lo = skip.min(full.len());
            let hi = (skip + take).min(full.len());
            assert_eq!(r.total_count, full.len(), "{name} sorted total");
            assert_eq!(
                r.items.iter().map(|r| **r).collect::<Vec<_>>(),
                full[lo..hi],
                "{name} page {skip},{take}"
            );
        }
    }
}

/// Buckets grow past their inline size and shrink again; an update that keeps
/// an index key in place still serves the new value through every index.
#[test]
fn buckets_grow_shrink_and_update_in_place() {
    type Row = (i32, i32, &'static str); // id, group, label
    let c = Cache::with_key("rows", |r: &Row| r.0);
    let group = c.add_many(|r: &Row| r.1);
    let range = c.add_range(|r: &Row| r.1);
    let id = c.add_unique(|r: &Row| r.0);
    for i in 0..40 {
        c.upsert((i, i % 2, "v1"), 0); // two buckets of 20, past the inline size
    }
    assert_eq!(group.count(&0), 20);
    assert_eq!(c.query().with(range.lte(0)).count(), 20);
    // Same keys, same group: an in-place update in each index.
    for i in 0..40 {
        c.upsert((i, i % 2, "v2"), 0);
    }
    assert!(group.lookup(&1).iter().all(|r| r.2 == "v2"));
    assert!(
        c.query()
            .with(range.gte(0))
            .execute()
            .items
            .iter()
            .all(|r| r.2 == "v2")
    );
    assert_eq!(id.get(&7).unwrap().2, "v2");
    assert_eq!(group.count(&1), 20);
    // Move most of group 0 away, then delete what is left of it.
    for i in (0..40).step_by(2).skip(3) {
        c.upsert((i, 5, "moved"), 0);
    }
    assert_eq!(group.count(&0), 3);
    assert_eq!(group.count(&5), 17);
    assert_eq!(c.query().with(range.gt(1)).count(), 17);
    for i in [0, 2, 4] {
        c.remove(&i);
    }
    assert_eq!(group.count(&0), 0);
    assert!(range.min() == Some(1));
    assert_eq!(c.query().with(group.any_of([0, 1, 5])).count(), 37);
}

#[test]
fn updates_move_index_entries() {
    let Fixture {
        c,
        brand,
        date,
        code,
    } = fixture();
    assert_eq!(
        c.upsert(
            Item {
                id: 3,
                brand: "a",
                date: 5,
                code: None
            },
            0
        ),
        UpdateType::Update
    );
    assert_eq!(ids(&c.query().with(brand.eq("b")).execute().items), [4]);
    assert_eq!(ids(&c.query().with(date.lt(10)).execute().items), [3]);
    assert!(
        code.get(&"x3").is_none(),
        "unique value survived its removal"
    );
    assert!(c.remove(&4).is_some());
    assert_eq!(brand.count(&"b"), 0);
    assert_eq!(c.len(), 4);
    assert!(c.remove(&4).is_none());
}

#[test]
fn fingerprint_suppresses_same() {
    let c: Arc<Cache<i32, Item>> = Cache::new("x");
    assert_eq!(
        c.apply(
            1,
            Item {
                id: 1,
                ..Default::default()
            },
            77,
            1
        )
        .0,
        UpdateType::Add
    );
    assert_eq!(
        c.apply(
            1,
            Item {
                id: 1,
                ..Default::default()
            },
            77,
            2
        )
        .0,
        UpdateType::Same
    );
    assert_eq!(c.last_updated(&1), Some(1), "Same must not touch the entry");
    let (u, old) = c.apply(
        1,
        Item {
            id: 1,
            brand: "n",
            ..Default::default()
        },
        78,
        3,
    );
    assert_eq!(u, UpdateType::Update);
    assert_eq!(old.unwrap().brand, "");
    assert_eq!(c.fingerprint(&1), Some(78));
}

#[derive(Debug)]
struct Offer {
    id: i32,
    product_id: i32,
}

#[test]
fn joins() {
    let Fixture { c: products, .. } = fixture();
    let offers = Cache::with_key("offers", |o: &Offer| o.id);
    let by_product = offers.add_many(|o: &Offer| o.product_id);
    for (id, product_id) in [(10, 1), (11, 1), (12, 3), (13, 99)] {
        offers.upsert(Offer { id, product_id }, 0);
    }
    let all = offers.query().sort(|a, b| a.id.cmp(&b.id)).execute().items;
    let one = join_one(all.clone(), &products, |o| Some(o.product_id), false);
    assert_eq!(one.len(), 4);
    assert_eq!(one[0].right.as_ref().unwrap().id, 1);
    assert!(one[3].right.is_none());
    assert_eq!(
        join_one(all, &products, |o| Some(o.product_id), true).len(),
        3
    );

    let ps = products
        .query()
        .sort(|a, b| a.id.cmp(&b.id))
        .execute()
        .items;
    let many = join_many(ps, &by_product, |p| p.id, true);
    assert_eq!(many.len(), 2);
    assert_eq!(
        (many[0].left.id, many[0].right.len(), many[1].left.id),
        (1, 2, 3)
    );
}

#[test]
#[should_panic(expected = "another cache")]
fn a_lane_from_another_cache_is_refused() {
    let a = fixture();
    let b = fixture();
    let _ = a.c.query().with(b.brand.eq("a"));
}

#[test]
fn readers_run_beside_the_writer() {
    let Fixture { c, brand, .. } = fixture();
    let writer = {
        let c = c.clone();
        std::thread::spawn(move || {
            for n in 0..2000 {
                c.upsert(
                    Item {
                        id: 100 + n % 50,
                        brand: if n % 2 == 0 { "a" } else { "b" },
                        ..Default::default()
                    },
                    0,
                );
            }
        })
    };
    for _ in 0..200 {
        // A snapshot: every value a lane yields matches it.
        let r = c.query().with(brand.eq("a")).execute();
        assert!(r.items.iter().all(|i| i.brand == "a"));
    }
    writer.join().unwrap();
    assert_eq!(c.len(), 55);
}

#[test]
fn unfiltered_count_and_page_need_no_lane() {
    let f = fixture();
    assert_eq!(f.c.query().count(), 5);
    let r = f.c.query().page(1, 2).execute();
    assert_eq!((r.items.len(), r.total_count), (2, 5));
    let r = f.c.query().page(4, 10).execute();
    assert_eq!((r.items.len(), r.total_count), (1, 5));
    let r = f.c.query().execute();
    assert_eq!((ids(&r.items), r.total_count), (vec![1, 2, 3, 4, 5], 5));
    // A filter still counts by visiting.
    assert_eq!(f.c.query().filter(|i: &Item| i.brand == "b").count(), 2);
}

#[test]
fn an_empty_or_matches_nothing() {
    let f = fixture();
    let none: Lane<i32, Item> = or([]);
    assert_eq!(f.c.query().with(none).count(), 0);
    let none: Lane<i32, Item> = or([]);
    let r = f.c.query().with(none).page(0, 10).execute();
    assert_eq!((r.items.len(), r.total_count), (0, 0));
    // Inside another or, it adds nothing and names no cache.
    let r = f.c.query().with(or([or([]), f.brand.eq("a")])).execute();
    assert_eq!(ids(&r.items), [1, 2]);
}

#[test]
#[should_panic(expected = "different caches")]
fn or_over_two_caches_is_refused() {
    let (a, b) = (fixture(), fixture());
    let _ = or([a.brand.eq("a"), b.brand.eq("a")]);
}

#[test]
#[should_panic(expected = "another cache")]
fn a_lane_outliving_its_cache_is_refused() {
    let lane = {
        let c: Arc<Cache<i32, Item>> = Cache::new("gone");
        let brand = c.add_many(|i: &Item| i.brand);
        brand.eq("a")
    };
    // Same types, same index slot, possibly the same address: still another cache.
    let c: Arc<Cache<i32, Item>> = Cache::new("new");
    let _brand = c.add_many(|i: &Item| i.brand);
    let _ = c.query().with(lane).count();
}

#[test]
fn a_panicking_extractor_leaves_the_indexes_whole() {
    let Fixture {
        c,
        brand,
        date,
        code,
    } = fixture();
    let fail = Arc::new(AtomicBool::new(false));
    let f = fail.clone();
    // Registered last: every other index has changed by the time it panics.
    let _boom = c.add_many(move |i: &Item| {
        assert!(!f.load(Ordering::Relaxed), "an extractor bug");
        i.id
    });
    let state = || {
        (
            c.len(),
            ids(&brand.lookup(&"a")),
            ids(&brand.lookup(&"z")),
            c.query().with(date.gte(0)).count(),
            date.max(),
            code.get(&"x9").map(|i| i.id),
            code.get(&"x1").map(|i| i.id),
        )
    };
    let before = state();
    let bad = Item {
        id: 9,
        brand: "z",
        date: 99,
        code: Some("x9"),
    };
    fail.store(true, Ordering::Relaxed);

    // An add, an update and a remove, each panicking in the last index.
    let add = catch_unwind(AssertUnwindSafe(|| c.upsert(bad.clone(), 0)));
    assert!(add.is_err());
    assert!(c.get(&9).is_none());
    assert_eq!(state(), before, "a failed add is undone");

    let update = catch_unwind(AssertUnwindSafe(|| {
        c.upsert(
            Item {
                id: 1,
                ..bad.clone()
            },
            0,
        )
    }));
    assert!(update.is_err());
    assert_eq!(c.get(&1).unwrap().brand, "a");
    assert_eq!(state(), before, "a failed update is undone");

    let remove = catch_unwind(AssertUnwindSafe(|| c.remove(&1)));
    assert!(remove.is_err());
    assert!(c.get(&1).is_some());
    assert_eq!(state(), before, "a failed remove is undone");

    // The lock it poisoned still serves, and writes go on.
    fail.store(false, Ordering::Relaxed);
    assert_eq!(c.upsert(bad, 0), UpdateType::Add);
    assert_eq!(ids(&brand.lookup(&"z")), [9]);
    assert_eq!(code.get(&"x9").map(|i| i.id), Some(9));
    assert_eq!(date.max(), Some(99));
}

// A named index is built once: a second request gets the first index, whose
// extractor it keeps.
#[test]
fn a_named_index_is_built_once() {
    let c: Arc<Cache<i64, (i64, i64)>> = Cache::with_key("pairs", |v: &(i64, i64)| v.0);
    c.upsert((1, 10), 0);
    let a = c.many_index("by_second", |v: &(i64, i64)| v.1);
    let b = c.many_index("by_second", |_: &(i64, i64)| -> i64 {
        unreachable!("not run again")
    });
    c.upsert((2, 10), 0);
    assert_eq!(a.count(&10), 2);
    assert_eq!(b.count(&10), 2, "one index behind both handles");
    let opt = c.many_index_opt("by_odd", |v: &(i64, i64)| (v.0 % 2 == 1).then_some(v.1));
    assert_eq!(opt.count(&10), 1);
}

#[test]
#[should_panic(expected = "not a Many index of this value type")]
fn a_named_index_keeps_its_type() {
    let c: Arc<Cache<i64, (i64, i64)>> = Cache::with_key("pairs", |v: &(i64, i64)| v.0);
    let _ = c.many_index("by_second", |v: &(i64, i64)| v.1);
    let _ = c.many_index("by_second", |v: &(i64, i64)| v.1.to_string());
}
