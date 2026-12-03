//! The consume path against Confluent's MockConsumer: load, live changes,
//! tombstones, filters, enrichment and the loaded signal.
#![cfg(feature = "kafka")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use confluent_kafka::common::header::{RecordHeader, RecordHeaders};
use confluent_kafka::common::{PartitionInfo, TopicPartition};
use confluent_kafka::consumer::{ConsumerRecord, ConsumerRecordOptionsBuilder, MockConsumer};
use praguedb::kafka::{Config, Consumer, HeaderFilter, Options};
use praguedb::wire::{self, Decode, Enrichment, Meta, Reader};
use praguedb::{Cache, Keyed, UpdateType};

const TOPIC: &str = "Cache.7.Item";

/// `[id, name]`, with a region from the `x-region` header and the message
/// timestamp, as a praguec-emitted enriched table would be.
#[derive(Debug, Clone, Default, PartialEq)]
struct Item {
    id: i64,
    name: String,
    region: String,
    stamped: i64,
}

impl Keyed for Item {
    type Key = i64;
    fn cache_key(&self) -> i64 {
        self.id
    }
}

impl Decode for Item {
    const ENRICHMENT: Enrichment = Enrichment {
        headers: &["x-region"],
        timestamp: true,
    };

    fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
        let mut x = Self::default();
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r)?,
                1 => x.name = Decode::decode(r)?,
                _ => r.skip()?,
            }
        }
        Ok(x)
    }

    fn enrich(&mut self, m: &dyn Meta) {
        wire::header(m, "x-region", &mut self.region);
        self.stamped = m.timestamp();
    }
}

fn value(id: u8, name: &str) -> Vec<u8> {
    assert!(id < 128 && name.len() < 32);
    let mut b = vec![0x92, id, 0xa0 | name.len() as u8];
    b.extend_from_slice(name.as_bytes());
    b
}

struct Msg {
    key: u8,
    value: Option<Vec<u8>>,
    headers: Vec<(&'static str, &'static [u8])>,
    ts: i64,
}

fn put(key: u8, name: &str) -> Msg {
    Msg {
        key,
        value: Some(value(key, name)),
        headers: vec![("x-region", b"eu")],
        ts: 1,
    }
}

fn tombstone(key: u8) -> Msg {
    Msg {
        key,
        value: None,
        headers: vec![],
        ts: 1,
    }
}

fn record(offset: i64, m: Msg) -> ConsumerRecord<Vec<u8>, Vec<u8>> {
    let headers = RecordHeaders::with_header_iter(
        m.headers
            .into_iter()
            .map(|(k, v)| RecordHeader::new(k.to_string(), Some(v.to_vec()))),
    );
    let opts = ConsumerRecordOptionsBuilder::new()
        .set_topic(TOPIC)
        .set_partition(0)
        .set_offset(offset)
        .set_timestamp(m.ts)
        .set_key(Some(vec![m.key]))
        .set_value(m.value)
        .set_headers(headers)
        .build()
        .unwrap();
    ConsumerRecord::with_options(opts)
}

fn tp() -> TopicPartition {
    TopicPartition::new(TOPIC, 0)
}

/// A mock with the topic's one partition, which ends at `end`. Each batch is
/// added on its own poll, in order, numbered from offset 0.
fn mock(end: i64, batches: Vec<Vec<Msg>>) -> MockConsumer<Vec<u8>, Vec<u8>> {
    let mut m = MockConsumer::new("earliest").unwrap();
    m.update_partitions(
        TOPIC,
        vec![PartitionInfo::new(TOPIC.into(), 0, None, vec![], vec![])],
    )
    .unwrap();
    m.update_beginning_offsets(HashMap::from([(tp(), 0)]));
    m.update_end_offsets(HashMap::from([(tp(), end)]));
    let mut offset = 0;
    for batch in batches {
        let recs: Vec<_> = batch
            .into_iter()
            .map(|msg| {
                offset += 1;
                record(offset - 1, msg)
            })
            .collect();
        m.schedule_poll_task(Box::new(move |c: &mut MockConsumer<Vec<u8>, Vec<u8>>| {
            for r in recs {
                c.add_record(r).unwrap();
            }
        }));
    }
    m
}

fn consumer(errors: &Arc<Mutex<Vec<String>>>) -> Consumer {
    let errors = errors.clone();
    Consumer::new(Config {
        vars: HashMap::from([("brandId".into(), "7".into())]),
        on_error: Some(Arc::new(move |e| errors.lock().unwrap().push(e))),
        ..Default::default()
    })
}

type Events = Arc<Mutex<Vec<(UpdateType, i64, Option<String>)>>>;

/// Runs until `done` holds, or fails after two seconds.
async fn run_until(c: Consumer, m: MockConsumer<Vec<u8>, Vec<u8>>, done: impl Fn() -> bool + Send) {
    let shutdown = async move {
        while !done() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(2), c.run_with(m, shutdown))
        .await
        .expect("the consumer did not reach the expected state")
        .unwrap();
}

#[tokio::test]
async fn loads_then_goes_live() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let events: Events = Arc::default();
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let mut c = consumer(&errors);
    let ev = events.clone();
    c.register(
        "Cache.[v:brandId].Item",
        cache.clone(),
        Options::new().after(move |u, k, _cur, old: Option<&Arc<Item>>| {
            ev.lock()
                .unwrap()
                .push((u, *k, old.map(|o| o.name.clone())))
        }),
    )
    .unwrap();
    let loaded = c.loaded();
    assert!(!loaded.is_loaded());
    assert_eq!(loaded.pending(), [TOPIC]);

    // The replay: offsets 0..4, ending at 4.
    let replay = vec![put(1, "a"), put(2, "b"), put(1, "a2"), tombstone(2)];
    let live = vec![
        put(1, "a3"), // Update
        put(1, "a3"), // Same bytes, same headers: skipped undecoded
        put(3, "c"),  // Add
        Msg {
            headers: vec![("x-region", b"us")],
            ..put(3, "c")
        }, // Same bytes, new header: Update
        tombstone(3), // Delete
        tombstone(9), // a delete of nothing: no event
    ];
    let m = mock(4, vec![replay, live]);

    let ev = events.clone();
    run_until(c, m, move || ev.lock().unwrap().len() >= 4).await;

    assert!(loaded.is_loaded());
    assert!(loaded.pending().is_empty());
    assert_eq!(
        *events.lock().unwrap(),
        [
            (UpdateType::Update, 1, Some("a2".into())),
            (UpdateType::Add, 3, None),
            (UpdateType::Update, 3, Some("c".into())),
            (UpdateType::Delete, 3, Some("c".into())),
        ],
        "the replay fires nothing; live changes fire once each"
    );
    let one = cache.get(&1).unwrap();
    assert_eq!(
        (one.name.as_str(), one.region.as_str(), one.stamped),
        ("a3", "eu", 1)
    );
    assert!(cache.get(&2).is_none() && cache.get(&3).is_none());
    assert_eq!(cache.len(), 1);
    assert!(
        errors.lock().unwrap().is_empty(),
        "{:?}",
        errors.lock().unwrap()
    );
}

#[tokio::test]
async fn filters_and_bad_messages() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let mut c = consumer(&errors);
    c.register(
        TOPIC,
        cache.clone(),
        Options::new()
            .header_filter(HeaderFilter::exists("x-region"))
            .header_filter(HeaderFilter::equals("x-region", ["eu".to_string()]))
            .key_filter(|k| *k != 13)
            .key_filter(|k| {
                if *k == 66 {
                    panic!("a filter bug")
                } else {
                    true
                }
            })
            .value_filter(|v: &Item| !v.name.starts_with("drop"), true),
    )
    .unwrap();

    let batch = vec![
        put(1, "a"),
        put(2, "b"),
        Msg {
            headers: vec![("x-region", b"us")],
            ..put(4, "us")
        }, // header rejects
        Msg {
            headers: vec![],
            ..put(5, "none")
        }, // a required header missing
        put(13, "k"),      // key filter rejects
        put(66, "p"),      // a panicking filter rejects
        put(2, "drop me"), // value filter rejects and deletes
        Msg {
            value: Some(vec![0xc1]),
            ..put(7, "x")
        }, // undecodable: reported, skipped
        tombstone(1),      // no header, still deletes
    ];
    let n = batch.len() as i64;
    let loaded = c.loaded();
    let probe = loaded.clone();
    run_until(c, mock(n, vec![batch]), move || probe.is_loaded()).await;

    assert!(loaded.is_loaded());
    assert_eq!(cache.len(), 0, "{:?}", cache.query().execute().items);
    let errors = errors.lock().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("@7: value"), "{errors:?}");
}

#[tokio::test]
async fn rejections_can_evict() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let events: Events = Arc::default();
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let mut c = consumer(&errors);
    let ev = events.clone();
    c.register(
        TOPIC,
        cache.clone(),
        Options::new()
            .header_filter(HeaderFilter::equals("schema-version", [1i32]).delete_on_reject())
            .delete_on_decode_error()
            .after(move |u, k, _cur, old: Option<&Arc<Item>>| {
                ev.lock()
                    .unwrap()
                    .push((u, *k, old.map(|o| o.name.clone())))
            }),
    )
    .unwrap();

    let v = |version: &'static [u8], m: Msg| Msg {
        headers: vec![("x-region", b"eu"), ("schema-version", version)],
        ..m
    };
    // The replay: offsets 0..3, ending at 3.
    let replay = vec![
        v(b"\x01", put(1, "a")),
        v(b"\x01", put(2, "b")),
        v(b"\x01", put(3, "c")),
    ];
    let live = vec![
        put(4, "no version"),       // an absent header passes: Add
        v(b"\x02", put(1, "a v2")), // rejected: evicts 1
        v(b"\x02", tombstone(2)),   // rejected, and still deletes 2
        Msg {
            value: Some(vec![0xc1]),
            ..v(b"\x01", put(3, "x"))
        }, // undecodable: reported, evicts 3
        v(b"\x02", put(9, "never")), // rejected, nothing to evict: no event
    ];
    let ev = events.clone();
    run_until(c, mock(3, vec![replay, live]), move || {
        ev.lock().unwrap().len() >= 4
    })
    .await;

    assert_eq!(
        *events.lock().unwrap(),
        [
            (UpdateType::Add, 4, None),
            (UpdateType::Delete, 1, Some("a".into())),
            (UpdateType::Delete, 2, Some("b".into())),
            (UpdateType::Delete, 3, Some("c".into())),
        ]
    );
    let mut keys: Vec<i64> = cache.query().execute().items.iter().map(|i| i.id).collect();
    keys.sort();
    assert_eq!(keys, vec![4]);
    let errors = errors.lock().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("@6: value"), "{errors:?}");
}

#[tokio::test]
async fn a_batch_compares_against_its_own_earlier_records() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let mut c = consumer(&errors);
    c.register(TOPIC, cache.clone(), Options::new()).unwrap();
    // The first poll stores 1 = a and 2 = x. In the second, 1 changes and
    // changes back, and 2 is deleted and comes back: each last record matches
    // what the cache held before the poll, but not what the poll staged.
    let first = vec![put(1, "a"), put(2, "x")];
    let second = vec![put(1, "b"), put(1, "a"), tombstone(2), put(2, "x")];
    let n = (first.len() + second.len()) as i64;
    let loaded = c.loaded();
    let probe = loaded.clone();
    run_until(c, mock(n, vec![first, second]), move || probe.is_loaded()).await;
    assert_eq!(cache.get(&1).unwrap().name, "a");
    assert_eq!(cache.get(&2).unwrap().name, "x");
    assert!(errors.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_panicking_handler_is_reported_and_the_rest_still_run() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::new(Mutex::new(0));
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let mut c = consumer(&errors);
    let s = seen.clone();
    c.register(
        TOPIC,
        cache.clone(),
        Options::new()
            .after(|_, _, _, _| panic!("handler bug"))
            .after(move |_, _, _, _| *s.lock().unwrap() += 1),
    )
    .unwrap();
    let s = seen.clone();
    run_until(
        c,
        mock(0, vec![vec![put(1, "a"), put(2, "b")]]),
        move || *s.lock().unwrap() >= 2,
    )
    .await;
    assert_eq!(cache.len(), 2);
    assert_eq!(
        errors.lock().unwrap().len(),
        2,
        "{:?}",
        errors.lock().unwrap()
    );
}

#[tokio::test]
async fn a_stalled_load_names_what_it_waits_on() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    let mut c = consumer(&errors);
    c.register(TOPIC, cache, Options::new()).unwrap();
    let mut loaded = c.loaded();
    // The partition ends at 5 and nothing arrives.
    let run = tokio::spawn(c.run_with(
        mock(5, vec![]),
        tokio::time::sleep(Duration::from_millis(200)),
    ));
    let err = loaded
        .wait_timeout(Duration::from_millis(50))
        .await
        .unwrap_err();
    assert!(err.to_string().contains(TOPIC), "{err}");
    run.await.unwrap().unwrap();
    assert!(!loaded.wait().await, "the consumer stopped before loading");
}

#[tokio::test]
async fn a_missing_topic_fails_fast() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let mut c = consumer(&errors);
    c.register(
        "Cache.Elsewhere",
        Cache::<i64, Item>::new("x"),
        Options::new(),
    )
    .unwrap();
    let err = c
        .run_with(mock(0, vec![]), std::future::pending())
        .await
        .unwrap_err();
    assert!(err.to_string().contains("does not exist"), "{err}");
}

/// `[id, name]` with the name a shared string, as an `[intern]` member is.
#[derive(Debug, Default)]
struct Tagged {
    id: i64,
    name: wire::IStr,
}

impl Keyed for Tagged {
    type Key = i64;
    fn cache_key(&self) -> i64 {
        self.id
    }
}

impl Decode for Tagged {
    fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
        let mut x = Self::default();
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r)?,
                1 => x.name = Decode::decode(r)?,
                _ => r.skip()?,
            }
        }
        Ok(x)
    }
}

#[tokio::test]
async fn the_feed_shares_equal_strings() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let cache: Arc<Cache<i64, Tagged>> = Cache::new("tagged");
    let mut c = consumer(&errors);
    c.register(TOPIC, cache.clone(), Options::new()).unwrap();
    let m = mock(3, vec![vec![put(1, "eu"), put(2, "eu"), put(3, "us")]]);
    let probe = cache.clone();
    run_until(c, m, move || probe.len() == 3).await;

    let (a, b, us) = (
        cache.get(&1).unwrap(),
        cache.get(&2).unwrap(),
        cache.get(&3).unwrap(),
    );
    assert!(
        a.name.ptr_eq(&b.name),
        "two records' equal strings share one allocation through the feed's interner"
    );
    assert_eq!((&*a.name, &*us.name), ("eu", "us"));
    assert!(
        errors.lock().unwrap().is_empty(),
        "{:?}",
        errors.lock().unwrap()
    );
}

impl praguedb::Topic for Item {
    const TOPIC: &'static str = "Cache.[v:brandId].Item";
}

/// A second row type over the same topic, as a view of `Item` would be.
#[derive(Debug, Clone, Default, PartialEq)]
struct SlimItem {
    id: i64,
}

impl Keyed for SlimItem {
    type Key = i64;
    fn cache_key(&self) -> i64 {
        self.id
    }
}

impl Decode for SlimItem {
    fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
        let mut x = Self::default();
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r)?,
                _ => r.skip()?,
            }
        }
        Ok(x)
    }
}

// Two clients that list one member share its cache: the second registration
// gets the first one's cache, and its filters and handlers stack on it.
#[tokio::test]
async fn a_cache_two_registrations_share_is_one_cache() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let mut c = consumer(&errors);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (s1, s2) = (seen.clone(), seen.clone());
    let first = c
        .cache_of::<Item>(
            Options::new()
                .value_filter(|i: &Item| i.name != "drop-a", false)
                .after(move |_, k, _, _| s1.lock().unwrap().push(("first", *k))),
        )
        .unwrap();
    let second = c
        .cache::<Item>(
            "Cache.[v:brandId].Item",
            Options::new()
                .value_filter(|i: &Item| i.name != "drop-b", false)
                .after(move |_, k, _, _| s2.lock().unwrap().push(("second", *k))),
        )
        .unwrap();
    assert!(Arc::ptr_eq(&first, &second), "one topic, one cache");
    assert_eq!(
        first.name(),
        TOPIC,
        "a cache is named after its resolved topic"
    );
    assert_eq!(c.loaded().pending(), [TOPIC], "and one binding");

    let m = mock(
        1,
        vec![
            vec![put(1, "a")],
            vec![put(2, "drop-a"), put(3, "drop-b"), put(4, "d")],
        ],
    );
    let s = seen.clone();
    run_until(c, m, move || s.lock().unwrap().len() >= 2).await;

    assert_eq!(
        *seen.lock().unwrap(),
        [("first", 4), ("second", 4)],
        "both handlers run, in registration order"
    );
    assert!(first.get(&1).is_some() && first.get(&4).is_some());
    assert!(
        first.get(&2).is_none() && first.get(&3).is_none(),
        "every registration's filters must pass"
    );
}

#[test]
fn a_topic_feeds_one_type() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let mut c = consumer(&errors);
    c.cache_of::<Item>(Options::new()).unwrap();
    let err = c.cache::<SlimItem>(TOPIC, Options::new()).unwrap_err();
    assert!(err.to_string().contains("another type"), "{err}");
}

#[test]
fn registering_a_cache_again_adds_to_it() {
    let errors = Arc::new(Mutex::new(Vec::new()));
    let mut c = consumer(&errors);
    let cache: Arc<Cache<i64, Item>> = Cache::new("items");
    c.register(TOPIC, cache.clone(), Options::new()).unwrap();
    c.register(TOPIC, cache.clone(), Options::new()).unwrap();
    assert!(Arc::ptr_eq(
        &c.cache::<Item>(TOPIC, Options::new()).unwrap(),
        &cache
    ));
    let other: Arc<Cache<i64, Item>> = Cache::new("other");
    let err = c.register(TOPIC, other, Options::new()).unwrap_err();
    assert!(err.to_string().contains("registered twice"), "{err}");
}
