//! Feeds prague caches from compacted topics written by Prague (.NET)
//! producers, on Confluent's native Rust client.
//!
//! The wire contract is Prague's: the message key is the MessagePack encoding
//! of the cache key, the value is the MessagePack encoding of the item, and an
//! empty value is a tombstone. Every topic is read from the beginning, with no
//! consumer group and no committed offsets, so every process holds the whole
//! topic and a restart is a full reload.
//!
//! A topic is loaded once the consumer's position on every partition has
//! reached the end offset observed at startup. After-handlers fire only once a
//! topic is loaded, so they see live changes and not the replay.

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::hash::{BuildHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Duration;

use confluent_kafka::common::TopicPartition;
use confluent_kafka::common::header::Header;
use confluent_kafka::common::serialization::ByteArrayDeserializer;
use confluent_kafka::consumer::{
    Consumer as KafkaApi, ConsumerConfig, ConsumerRecord, KafkaConsumer,
};
use tokio::sync::watch;

use crate::topic::Topic;
use crate::wire::{self, Decode, HeaderValue, Meta};
use crate::{Cache, Keyed, UpdateType, resolve_topic};

/// The records this feeder reads: raw key and value bytes.
pub type Record = ConsumerRecord<Vec<u8>, Vec<u8>>;

/// A feeder failure: a topic that cannot be bound or read, or the client's own.
#[derive(Debug)]
pub enum Error {
    Config(String),
    Kafka(confluent_kafka::common::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Config(s) => write!(f, "prague/kafka: {s}"),
            Error::Kafka(e) => write!(f, "prague/kafka: {e}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Config(_) => None,
            Error::Kafka(e) => Some(e),
        }
    }
}

impl From<confluent_kafka::common::Error> for Error {
    fn from(e: confluent_kafka::common::Error) -> Self {
        Error::Kafka(e)
    }
}

/// Configures a [`Consumer`].
#[derive(Clone, Default)]
pub struct Config {
    pub brokers: Vec<String>,
    /// Resolve `[v:name]` placeholders in topic templates.
    pub vars: HashMap<String, String>,
    /// Client properties applied after Prague's own: TLS, SASL, client.id, ….
    pub properties: HashMap<String, String>,
    /// Receives undecodable records and fetch errors. Default: stderr.
    pub on_error: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

/// Shows the property names only: their values can be credentials.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("brokers", &self.brokers)
            .field("vars", &self.vars)
            .field("properties", &self.properties.keys().collect::<Vec<_>>())
            .field("on_error", &self.on_error.as_ref().map(|_| "Fn"))
            .finish()
    }
}

/// What a binding does with one record.
trait Binding: Send {
    /// Filters and decodes `r` into a pending write, outside the cache's lock.
    fn stage(&mut self, r: &Record, live: bool);
    /// Applies the pending writes under one write lock, then runs the after
    /// handlers on what changed.
    fn flush(&mut self, live: bool);
    /// The binding as its concrete type, for a repeat registration to find
    /// the cache and options it adds to.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Resolves when every registered topic is loaded. Clone it freely.
#[derive(Debug, Clone)]
pub struct Loaded(watch::Receiver<Vec<String>>);

impl Loaded {
    pub fn is_loaded(&self) -> bool {
        self.0.borrow().is_empty()
    }

    /// The topics not yet loaded: what a stalled start is waiting on.
    pub fn pending(&self) -> Vec<String> {
        self.0.borrow().clone()
    }

    /// Waits until every topic is loaded. Returns early, false, if the
    /// consumer stopped first.
    pub async fn wait(&mut self) -> bool {
        self.0.wait_for(Vec::is_empty).await.is_ok()
    }

    /// [`wait`](Self::wait), bounded: on timeout the error names the topics
    /// still loading, so a stalled start says what it is stuck on.
    pub async fn wait_timeout(&mut self, d: Duration) -> Result<(), Error> {
        match tokio::time::timeout(d, self.wait()).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(Error::Config(
                "the consumer stopped before every topic loaded".into(),
            )),
            Err(_) => Err(Error::Config(format!(
                "initial load did not complete after {:.1}s; topics still loading: {:?}",
                d.as_secs_f64(),
                self.pending()
            ))),
        }
    }
}

/// Owns one Kafka client and feeds every registered cache.
pub struct Consumer {
    cfg: Config,
    on_error: Arc<dyn Fn(String) + Send + Sync>,
    /// Looked up per record: foldhash, not SipHash.
    bindings: crate::cache::Map<String, Slot>,
    /// The topics not yet loaded.
    loaded: watch::Sender<Vec<String>>,
}

/// A topic's binding, with whether the topic is loaded, so a record's one
/// lookup finds both.
struct Slot {
    live: bool,
    binding: Box<dyn Binding>,
}

/// What a topic is bound to, for a registration that may add to it.
enum Bound<'a, K, V> {
    Free,
    /// A cache of the asked key and value types.
    Same(&'a mut CacheBinding<K, V>),
    /// A cache of other types.
    Other,
}

impl fmt::Debug for Consumer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Consumer")
            .field("cfg", &self.cfg)
            .field("topics", &self.bindings.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Consumer {
    pub fn new(cfg: Config) -> Self {
        let on_error = cfg
            .on_error
            .clone()
            .unwrap_or_else(|| Arc::new(|e| eprintln!("prague/kafka: {e}")));
        Self {
            cfg,
            on_error,
            bindings: crate::cache::Map::default(),
            loaded: watch::Sender::new(Vec::new()),
        }
    }

    /// Binds `cache` to the topic named by `template`. Binding the same cache
    /// to its topic again adds `opts` to the ones it has, as
    /// [`cache`](Self::cache) does; binding another cache to a bound topic is
    /// an error.
    pub fn register<K, V>(
        &mut self,
        template: &str,
        cache: Arc<Cache<K, V>>,
        opts: Options<K, V>,
    ) -> Result<(), Error>
    where
        K: Decode + Eq + Hash + Clone + Send + Sync + 'static,
        V: Decode + Send + Sync + 'static,
    {
        let topic = resolve_topic(template, &self.cfg.vars).map_err(Error::Config)?;
        match self.bound::<K, V>(&topic) {
            Bound::Free => {
                self.bind(topic, cache, opts);
                Ok(())
            }
            Bound::Same(b) if Arc::ptr_eq(&b.cache, &cache) => {
                b.opts.stack(opts);
                Ok(())
            }
            _ => Err(Error::Config(format!("topic {topic:?} registered twice"))),
        }
    }

    /// The cache fed by the topic named by `template`, created and bound on
    /// the first call. A later call for the same topic, from this code or
    /// another client sharing the consumer, returns the same cache and adds
    /// `opts` to its options: filters must all pass, and every after handler
    /// runs. That is Prague (.NET)'s rule for a cache two registrations share.
    /// A cache created here is named after its topic.
    ///
    /// It fails if the topic already feeds a cache of another key or value type.
    pub fn cache<V>(
        &mut self,
        template: &str,
        opts: Options<V::Key, V>,
    ) -> Result<Arc<Cache<V::Key, V>>, Error>
    where
        V: Keyed + Decode + Send + Sync + 'static,
        V::Key: Decode,
    {
        let topic = resolve_topic(template, &self.cfg.vars).map_err(Error::Config)?;
        match self.bound::<V::Key, V>(&topic) {
            Bound::Same(b) => {
                b.opts.stack(opts);
                Ok(b.cache.clone())
            }
            Bound::Other => Err(Error::Config(format!(
                "topic {topic:?} already feeds a cache of another type than {}",
                std::any::type_name::<V>()
            ))),
            Bound::Free => {
                let cache = Cache::new(topic.clone());
                self.bind(topic, cache.clone(), opts);
                Ok(cache)
            }
        }
    }

    /// The cache of `V`'s rows, fed by the topic `V` names: [`cache`](Self::cache)
    /// with [`Topic::TOPIC`]. praguec's clients register through it.
    pub fn cache_of<V>(&mut self, opts: Options<V::Key, V>) -> Result<Arc<Cache<V::Key, V>>, Error>
    where
        V: Keyed + Topic + Decode + Send + Sync + 'static,
        V::Key: Decode,
    {
        self.cache(V::TOPIC, opts)
    }

    /// What `topic` is bound to, seen as a binding of `K` and `V`.
    fn bound<K, V>(&mut self, topic: &str) -> Bound<'_, K, V>
    where
        K: 'static,
        V: 'static,
    {
        match self.bindings.get_mut(topic) {
            None => Bound::Free,
            Some(s) => match s.binding.as_any_mut().downcast_mut::<CacheBinding<K, V>>() {
                Some(b) => Bound::Same(b),
                None => Bound::Other,
            },
        }
    }

    fn bind<K, V>(&mut self, topic: String, cache: Arc<Cache<K, V>>, opts: Options<K, V>)
    where
        K: Decode + Eq + Hash + Clone + Send + Sync + 'static,
        V: Decode + Send + Sync + 'static,
    {
        let b = CacheBinding {
            cache,
            opts,
            pending: Vec::new(),
            staged: crate::cache::Map::default(),
            seed: foldhash::quality::RandomState::default(),
            interner: wire::Interner::new(),
            dead: Vec::new(),
            changes: Vec::new(),
            on_error: self.on_error.clone(),
        };
        self.loaded.send_modify(|p| p.push(topic.clone()));
        self.bindings.insert(
            topic,
            Slot {
                live: false,
                binding: Box::new(b),
            },
        );
    }

    /// A handle that resolves once every topic is loaded.
    pub fn loaded(&self) -> Loaded {
        Loaded(self.loaded.subscribe())
    }

    /// Consumes until `shutdown` resolves, with a client built from the config.
    /// It fails fast if a topic does not exist: Prague topics are provisioned,
    /// never auto-created.
    pub async fn run(self, shutdown: impl Future<Output = ()> + Send) -> Result<(), Error> {
        let mut props: HashMap<String, String> = HashMap::from([
            ("bootstrap.servers".into(), self.cfg.brokers.join(",")),
            // The only protocol this client implements; no group is joined.
            ("group.protocol".into(), "consumer".into()),
            ("enable.auto.commit".into(), "false".into()),
            ("auto.offset.reset".into(), "earliest".into()),
            // Prague (.NET) reads committed: an aborted transaction's records
            // never reach a cache, and end_offsets is the last stable offset.
            ("isolation.level".into(), "read_committed".into()),
            ("allow.auto.create.topics".into(), "false".into()),
        ]);
        props.extend(self.cfg.properties.clone());
        let client = KafkaConsumer::new(
            ConsumerConfig::new(&props)?,
            ByteArrayDeserializer::new(),
            ByteArrayDeserializer::new(),
        )?;
        self.run_with(client, shutdown).await
    }

    /// Consumes with `client` until `shutdown` resolves: the seam for a
    /// [`MockConsumer`](confluent_kafka::consumer::MockConsumer) or a client
    /// built elsewhere. The client is assigned every partition of every
    /// registered topic and closed on return.
    pub async fn run_with<C: KafkaApi<Vec<u8>, Vec<u8>>>(
        mut self,
        mut client: C,
        shutdown: impl Future<Output = ()> + Send,
    ) -> Result<(), Error> {
        let result = self.consume(&mut client, shutdown).await;
        let closed = client.close().await;
        result?;
        closed.map_err(Error::from)
    }

    async fn consume<C: KafkaApi<Vec<u8>, Vec<u8>>>(
        &mut self,
        client: &mut C,
        shutdown: impl Future<Output = ()> + Send,
    ) -> Result<(), Error> {
        if self.bindings.is_empty() {
            return Err(Error::Config("no caches registered".into()));
        }
        let mut all = Vec::new();
        // Collected first: an iterator held across the awaits would make the
        // future need the bindings to be Sync.
        let topics: Vec<String> = self.bindings.keys().cloned().collect();
        for topic in &topics {
            let parts = client.partitions_for(topic).await?;
            if parts.is_empty() {
                return Err(Error::Config(format!("topic {topic:?} does not exist")));
            }
            all.extend(
                parts
                    .iter()
                    .map(|p| TopicPartition::new(p.topic().to_string(), p.partition())),
            );
        }
        client.assign(all.clone()).await?;
        client.seek_to_beginning(&all).await?;

        // What a topic must be read up to before it counts as loaded.
        let ends = client.end_offsets(&all).await?;
        let mut pending: HashMap<String, HashMap<TopicPartition, i64>> = HashMap::new();
        for tp in &all {
            let end = ends.get(tp).copied().unwrap_or(0);
            let parts = pending.entry(tp.topic().to_string()).or_default();
            if end > 0 {
                parts.insert(tp.clone(), end);
            }
        }
        let mut all_live =
            Self::settle(&self.loaded, client, &mut pending, &mut self.bindings).await?;

        let mut shutdown = std::pin::pin!(shutdown);
        loop {
            let records = tokio::select! {
                biased;
                () = &mut shutdown => return Ok(()),
                r = client.poll(Duration::from_millis(100)) => r,
            };
            let records = match records {
                Ok(r) => r,
                Err(e) if e.is_wakeup_error() => continue,
                Err(e) => {
                    (self.on_error)(format!("poll: {e}"));
                    tokio::select! {
                        biased;
                        () = &mut shutdown => return Ok(()),
                        () = tokio::time::sleep(Duration::from_millis(100)) => {}
                    }
                    continue;
                }
            };
            if records.is_empty() {
                // A client whose poll returns at once (a mock, a closed
                // fetch) would otherwise starve the shutdown branch and every
                // other task on this thread.
                tokio::task::yield_now().await;
            }
            for r in &records {
                if let Some(s) = self.bindings.get_mut(r.topic()) {
                    s.binding.stage(r, s.live);
                }
            }
            for s in self.bindings.values_mut() {
                s.binding.flush(s.live);
            }
            if !all_live {
                all_live =
                    Self::settle(&self.loaded, client, &mut pending, &mut self.bindings).await?;
            }
        }
    }

    /// Marks topics loaded whose every partition's position has reached its
    /// end offset. Position, not the last record seen: control records and
    /// deleted segments advance it without a record to see. Reports whether
    /// every topic is loaded.
    ///
    /// It borrows the signal and the bindings, not `self`: a `&self` held
    /// across the awaits would need the bindings to be `Sync`, and the
    /// consumer's future could not be spawned. A `&mut` needs only `Send`.
    async fn settle<C: KafkaApi<Vec<u8>, Vec<u8>>>(
        loaded: &watch::Sender<Vec<String>>,
        client: &mut C,
        pending: &mut HashMap<String, HashMap<TopicPartition, i64>>,
        bindings: &mut crate::cache::Map<String, Slot>,
    ) -> Result<bool, Error> {
        for (topic, parts) in pending.iter_mut() {
            let Some(slot) = bindings.get_mut(topic) else {
                continue;
            };
            if slot.live {
                continue;
            }
            let mut reached = Vec::new();
            for (tp, &end) in parts.iter() {
                if client.position(tp).await? >= end {
                    reached.push(tp.clone());
                }
            }
            for tp in reached {
                parts.remove(&tp);
            }
            if parts.is_empty() {
                slot.live = true;
            }
        }
        loaded.send_if_modified(|p| {
            let before = p.len();
            p.retain(|t| !bindings.get(t).is_some_and(|s| s.live));
            p.len() != before
        });
        Ok(bindings.values().all(|s| s.live))
    }
}

type Predicate<T> = Box<dyn Fn(&T) -> bool + Send>;

/// Observes a live change: the key, the value now stored (on Delete, the value
/// removed) and the value it replaced. It runs on the consume task and must not
/// block.
pub type AfterHandler<K, V> = Box<dyn FnMut(UpdateType, &K, &Arc<V>, Option<&Arc<V>>) + Send>;

/// How one cache is fed from its topic.
#[must_use = "options do nothing until registered"]
pub struct Options<K, V> {
    key_filters: Vec<Predicate<K>>,
    /// Each with whether a rejection deletes the key.
    value_filters: Vec<(Predicate<V>, bool)>,
    header_filters: Vec<HeaderFilter>,
    delete_on_decode_error: bool,
    after: Vec<AfterHandler<K, V>>,
}

impl<K, V> Default for Options<K, V> {
    fn default() -> Self {
        Self {
            key_filters: Vec::new(),
            value_filters: Vec::new(),
            header_filters: Vec::new(),
            delete_on_decode_error: false,
            after: Vec::new(),
        }
    }
}

impl<K, V> fmt::Debug for Options<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("key_filters", &self.key_filters.len())
            .field("value_filters", &self.value_filters.len())
            .field("header_filters", &self.header_filters)
            .field("delete_on_decode_error", &self.delete_on_decode_error)
            .field("after", &self.after.len())
            .finish()
    }
}

impl<K, V> Options<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `more`'s filters and handlers to these: a registration of a cache
    /// that is already bound.
    fn stack(&mut self, more: Self) {
        self.key_filters.extend(more.key_filters);
        self.value_filters.extend(more.value_filters);
        self.header_filters.extend(more.header_filters);
        self.delete_on_decode_error |= more.delete_on_decode_error;
        self.after.extend(more.after);
    }

    /// Drops records whose key fails `keep`. Tombstones are not filtered: a
    /// delete always applies.
    pub fn key_filter(mut self, keep: impl Fn(&K) -> bool + Send + 'static) -> Self {
        self.key_filters.push(Box::new(keep));
        self
    }

    /// Drops records whose decoded value fails `keep`. With `delete_on_reject`
    /// a rejected value also removes what the cache holds under its key, so an
    /// item that stops matching leaves the cache.
    pub fn value_filter(
        mut self,
        keep: impl Fn(&V) -> bool + Send + 'static,
        delete_on_reject: bool,
    ) -> Self {
        self.value_filters.push((Box::new(keep), delete_on_reject));
        self
    }

    /// Adds a header filter.
    pub fn header_filter(mut self, f: HeaderFilter) -> Self {
        self.header_filters.push(f);
        self
    }

    /// A value that does not decode also removes what the cache holds under
    /// its key, instead of leaving the last value that did. The error is still
    /// reported.
    pub fn delete_on_decode_error(mut self) -> Self {
        self.delete_on_decode_error = true;
        self
    }

    /// Registers `h` for changes once the topic is loaded. Same and Filtered
    /// are not reported. Changes are written a poll batch at a time, and `h`
    /// runs once its batch is in the cache, in record order, outside the lock.
    pub fn after(
        mut self,
        h: impl FnMut(UpdateType, &K, &Arc<V>, Option<&Arc<V>>) + Send + 'static,
    ) -> Self {
        self.after.push(Box::new(h));
        self
    }
}

/// Keeps or drops a record by one of its headers, before its key or value is
/// decoded. Filters on one binding all have to pass. A filter runs on every
/// occurrence of its header and passes when the header is absent, except
/// [`HeaderFilter::exists`], which is the way to require one.
///
/// A tombstone is filtered too: a rejected header drops the delete, so a
/// consumer filtering out another tenant does not act on that tenant's
/// removals. A tombstone missing a required header still applies, because
/// producers do not stamp headers on a delete.
#[must_use = "a header filter does nothing until added to options"]
pub struct HeaderFilter {
    key: String,
    required: bool,
    delete_on_reject: bool,
    pass: Predicate<[u8]>,
}

impl fmt::Debug for HeaderFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeaderFilter")
            .field("key", &self.key)
            .field("required", &self.required)
            .field("delete_on_reject", &self.delete_on_reject)
            .finish_non_exhaustive()
    }
}

impl HeaderFilter {
    /// Keeps records whose header `key` equals one of `values`. `T` is any
    /// type a header decodes to: String, i32, i64, Uuid, an enum, ….
    pub fn equals<T: HeaderValue + PartialEq + Send + 'static>(
        key: &str,
        values: impl IntoIterator<Item = T>,
    ) -> Self {
        let values: Vec<T> = values.into_iter().collect();
        Self {
            key: key.into(),
            required: false,
            delete_on_reject: false,
            pass: Box::new(move |b| T::from_header(b).is_ok_and(|v| values.contains(&v))),
        }
    }

    /// Keeps records whose header `key` equals none of `values`.
    pub fn not_equals<T: HeaderValue + PartialEq + Send + 'static>(
        key: &str,
        values: impl IntoIterator<Item = T>,
    ) -> Self {
        let values: Vec<T> = values.into_iter().collect();
        Self {
            key: key.into(),
            required: false,
            delete_on_reject: false,
            pass: Box::new(move |b| !T::from_header(b).is_ok_and(|v| values.contains(&v))),
        }
    }

    /// Keeps only records that carry the header `key`.
    pub fn exists(key: &str) -> Self {
        Self {
            key: key.into(),
            required: true,
            delete_on_reject: false,
            pass: Box::new(|_| true),
        }
    }

    /// Keeps records whose header decodes to a value `keep` accepts. A
    /// MessagePack nil passes when `pass_on_null`; a value that does not
    /// decode, or a `keep` that panics, rejects.
    pub fn predicate<T: HeaderValue>(
        key: &str,
        keep: impl Fn(T) -> bool + Send + 'static,
        pass_on_null: bool,
    ) -> Self {
        Self {
            key: key.into(),
            required: false,
            delete_on_reject: false,
            pass: Box::new(move |b| {
                if wire::is_nil(b) {
                    return pass_on_null;
                }
                let Ok(v) = T::from_header(b) else {
                    return false;
                };
                catch_unwind(AssertUnwindSafe(|| keep(v))).unwrap_or(false)
            }),
        }
    }

    /// A record this filter rejects also removes what the cache holds under
    /// its key, so a key whose record stops matching, such as one now
    /// stamped with a schema version this consumer does not read, leaves the
    /// cache instead of serving its last accepted value. A tombstone this
    /// filter rejects deletes too, as it would have had it passed.
    pub fn delete_on_reject(mut self) -> Self {
        self.delete_on_reject = true;
        self
    }
}

fn header_value(h: &impl Header) -> &[u8] {
    h.value().unwrap_or(&[])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Pass,
    Drop,
    Delete,
}

/// Every occurrence of a filtered header must pass, and every required header
/// must be present unless the record is a tombstone. A rejection deletes when
/// any rejecting filter asks for it.
fn header_verdict(filters: &[HeaderFilter], r: &Record) -> Verdict {
    let tombstone = is_tombstone(r);
    let mut verdict = Verdict::Pass;
    for f in filters {
        // Once dropped, only a filter that can still delete is worth running.
        if verdict == Verdict::Drop && !f.delete_on_reject {
            continue;
        }
        let mut seen = false;
        let mut pass = true;
        for h in r.headers() {
            if h.key() == f.key {
                seen = true;
                if !(f.pass)(header_value(h)) {
                    pass = false;
                    break;
                }
            }
        }
        if pass && (seen || !f.required || tombstone) {
            continue;
        }
        if f.delete_on_reject {
            return Verdict::Delete;
        }
        verdict = Verdict::Drop;
    }
    verdict
}

fn is_tombstone(r: &Record) -> bool {
    r.value().is_none_or(Vec::is_empty)
}

/// A record as [`Meta`], without copying its headers.
struct RecordMeta<'a>(&'a Record);

impl Meta for RecordMeta<'_> {
    fn each_header(&self, f: &mut dyn FnMut(&str, &[u8])) {
        for h in self.0.headers() {
            f(h.key(), header_value(h));
        }
    }

    fn timestamp(&self) -> i64 {
        self.0.timestamp()
    }
}

/// A write staged by [`Binding::stage`].
enum Op<K, V> {
    Put(K, Arc<V>, u64, i64),
    Remove(K),
}

/// Writes staged per flush, at most: the write lock is held for one flush, so
/// this bounds how long a reader can wait behind it.
const FLUSH_EVERY: usize = 128;

struct CacheBinding<K, V> {
    cache: Arc<Cache<K, V>>,
    opts: Options<K, V>,
    pending: Vec<Op<K, V>>,
    /// The fingerprint each staged key will hold once flushed (None: removed),
    /// so a later record in the same batch compares against it, not against
    /// what the cache holds now.
    staged: crate::cache::Map<K, Option<u64>>,
    /// Seeds the change fingerprint. foldhash's quality variant: 64 bits whose
    /// collisions are as rare as SipHash's on producer data, several times faster.
    seed: foldhash::quality::RandomState,
    /// Shares equal strings and lists across this cache's values.
    interner: wire::Interner,
    /// Values a flush replaced or removed, dropped once the write lock is
    /// released so a value graph is not freed while readers wait. Reused.
    dead: Vec<Arc<V>>,
    /// The changes a flush hands to the after handlers. Reused.
    changes: Vec<Change<K, V>>,
    on_error: Arc<dyn Fn(String) + Send + Sync>,
}

/// What an after handler is told: the update, the key, the value now stored
/// and the value replaced.
type Change<K, V> = (UpdateType, K, Arc<V>, Option<Arc<V>>);

impl<K, V> CacheBinding<K, V>
where
    K: Decode + Eq + Hash + Clone + Send + Sync + 'static,
    V: Decode + Send + Sync + 'static,
{
    /// Identifies what a record writes into the cache: its value, and for an
    /// enriched type the headers and timestamp `enrich` reads. A re-publish
    /// that changes only a stamped header is then a change, not Same.
    fn fingerprint(&self, r: &Record, value: &[u8]) -> u64 {
        let mut h = self.seed.build_hasher();
        h.write(value);
        let en = V::ENRICHMENT;
        for key in en.headers {
            for rh in r.headers() {
                if rh.key() == *key {
                    // Length-prefixed, so no two header sets hash the same bytes.
                    h.write_usize(key.len());
                    h.write(key.as_bytes());
                    let v = header_value(rh);
                    h.write_usize(v.len());
                    h.write(v);
                }
            }
        }
        if en.timestamp {
            h.write_i64(r.timestamp());
        }
        h.finish() | 1
    }

    fn notify(&mut self, u: UpdateType, k: &K, cur: &Arc<V>, old: Option<&Arc<V>>) {
        // One handler's panic is reported and does not stop the others, nor
        // the consumer: the cache already holds the change.
        for h in &mut self.opts.after {
            if catch_unwind(AssertUnwindSafe(|| h(u, k, cur, old))).is_err() {
                (self.on_error)(format!(
                    "{}: an after handler panicked on {u:?}",
                    self.cache.name()
                ));
            }
        }
    }

    fn remove(&mut self, live: bool, k: K) {
        self.staged.insert(k.clone(), None);
        self.push(live, Op::Remove(k));
    }

    fn push(&mut self, live: bool, op: Op<K, V>) {
        self.pending.push(op);
        if self.pending.len() >= FLUSH_EVERY {
            self.flush(live);
        }
    }
}

impl<K, V> Binding for CacheBinding<K, V>
where
    K: Decode + Eq + Hash + Clone + Send + Sync + 'static,
    V: Decode + Send + Sync + 'static,
{
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn stage(&mut self, r: &Record, live: bool) {
        let at = || format!("{}[{}]@{}", r.topic(), r.partition(), r.offset());
        let verdict = header_verdict(&self.opts.header_filters, r);
        if verdict == Verdict::Drop {
            return;
        }
        let k = match wire::decode::<K>(r.key().map_or(&[][..], Vec::as_slice)) {
            Ok(k) => k,
            Err(e) => return (self.on_error)(format!("{}: key: {e}", at())),
        };
        let value = match r.value() {
            Some(v) if !v.is_empty() => v.as_slice(),
            // A delete of a key neither staged nor held changes nothing: it
            // need not take the write lock.
            _ if !self.staged.contains_key(&k) && self.cache.fingerprint(&k).is_none() => {
                return;
            }
            _ => return self.remove(live, k),
        };
        // A filter that panics rejects, as one that returns false does.
        if !self
            .opts
            .key_filters
            .iter()
            .all(|keep| catch_unwind(AssertUnwindSafe(|| keep(&k))).unwrap_or(false))
        {
            return;
        }
        if verdict == Verdict::Delete {
            return self.remove(live, k);
        }
        // Prague producers re-publish unchanged state; skip the decode outright.
        let fp = self.fingerprint(r, value);
        let held = match self.staged.get(&k) {
            Some(staged) => *staged,
            None => self.cache.fingerprint(&k),
        };
        if held == Some(fp) {
            return;
        }
        let mut v = match wire::decode_with::<V>(value, &mut self.interner) {
            Ok(v) => v,
            Err(e) => {
                (self.on_error)(format!("{}: value: {e}", at()));
                if self.opts.delete_on_decode_error {
                    self.remove(live, k);
                }
                return;
            }
        };
        let rejected = self
            .opts
            .value_filters
            .iter()
            .find(|(keep, _)| !catch_unwind(AssertUnwindSafe(|| keep(&v))).unwrap_or(false));
        if let Some((_, delete_on_reject)) = rejected {
            if *delete_on_reject {
                self.remove(live, k);
            }
            return;
        }
        // After the value filters, which is Prague's order: a value filter sees
        // what the value carried, never what the message stamped over it.
        v.enrich(&RecordMeta(r));
        self.staged.insert(k.clone(), Some(fp));
        self.push(live, Op::Put(k, Arc::new(v), fp, r.timestamp()));
    }

    fn flush(&mut self, live: bool) {
        if self.pending.is_empty() {
            return;
        }
        self.staged.clear();
        let notify = live && !self.opts.after.is_empty();
        {
            let mut inner = self.cache.write();
            for op in self.pending.drain(..) {
                match op {
                    Op::Put(k, v, fp, ts) if notify => {
                        let (u, old) = inner.apply(k.clone(), v.clone(), fp, ts);
                        if u == UpdateType::Same {
                            self.dead.push(v);
                            self.dead.extend(old);
                        } else {
                            self.changes.push((u, k, v, old));
                        }
                    }
                    // Nothing to report: the key and value move in.
                    Op::Put(k, v, fp, ts) => {
                        let (_, old) = inner.apply(k, v, fp, ts);
                        self.dead.extend(old);
                    }
                    Op::Remove(k) => {
                        if let Some(old) = inner.remove(&k) {
                            if notify {
                                self.changes
                                    .push((UpdateType::Delete, k, old.clone(), Some(old)));
                            } else {
                                self.dead.push(old);
                            }
                        }
                    }
                }
            }
        }
        // The lock is released: free what the batch replaced.
        self.dead.clear();
        // Outside the lock: a handler may read the cache.
        let mut changes = std::mem::take(&mut self.changes);
        for (u, k, cur, old) in changes.drain(..) {
            self.notify(u, &k, &cur, old.as_ref());
        }
        self.changes = changes;
    }
}
