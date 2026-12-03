use std::any::Any;
use std::fmt;
use std::hash::Hash;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError};

use crossbeam_utils::sync::{ShardedLock, ShardedLockReadGuard, ShardedLockWriteGuard};

/// What a write did. The numbering matches Prague (.NET).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum UpdateType {
    /// Rejected by a filter, nothing stored. This crate never reports it: a
    /// filtered record is dropped before it reaches the cache. It is kept so
    /// the numbering matches Prague (.NET).
    Filtered = 0,
    /// The incoming value equals the stored one.
    Same = 1,
    Add = 2,
    Update = 3,
    Delete = 4,
}

impl fmt::Display for UpdateType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// A value that names its own identity. praguec-generated tables and views
/// implement it.
pub trait Keyed {
    type Key: Eq + Hash + Clone + Send + Sync + 'static;
    fn cache_key(&self) -> Self::Key;
}

/// The maps behind a cache and its indexes. foldhash is several times faster
/// than SipHash on the short keys caches use; it is seeded per process, and its
/// input is data a producer wrote, not a request a client controls.
pub(crate) type Map<K, V> = std::collections::HashMap<K, V, foldhash::fast::RandomState>;
pub(crate) type Set<K> = std::collections::HashSet<K, foldhash::fast::RandomState>;

pub(crate) struct Entry<V> {
    pub(crate) v: Arc<V>,
    /// Fingerprint of the encoded value; 0 = unknown.
    fp: u64,
    /// Unix ms of the write.
    ts: i64,
}

/// An index's state, kept inside the cache's lock so a write updates the
/// value and every index at once, and a read sees them agree.
pub(crate) trait IndexData<K, V>: Send + Sync {
    fn add(&mut self, k: &K, v: &Arc<V>);
    fn remove(&mut self, k: &K, v: &V);
    /// `k` changes from `old` to `new`. An index overrides it to update in
    /// place when its key is the same for both.
    fn update(&mut self, k: &K, old: &V, new: &Arc<V>) {
        self.remove(k, old);
        self.add(k, new);
    }
    fn as_any(&self) -> &dyn Any;
}

pub(crate) struct Inner<K, V> {
    pub(crate) items: Map<K, Entry<V>>,
    pub(crate) indexes: Vec<Box<dyn IndexData<K, V>>>,
    /// The slot of each index added by name, so a second request for it
    /// gets the first one rather than a copy.
    pub(crate) named: Map<String, usize>,
}

/// Runs `step` on every index in order. If one panics (a user's extractor,
/// most likely), `undo` reverts the indexes already stepped, so the indexes
/// and the items still agree, and the panic resumes. The index that panicked is
/// not undone: an extractor panics before its index changes.
fn each_index<K, V>(
    indexes: &mut [Box<dyn IndexData<K, V>>],
    mut step: impl FnMut(&mut dyn IndexData<K, V>),
    mut undo: impl FnMut(&mut dyn IndexData<K, V>),
) {
    let mut done = 0;
    let run = catch_unwind(AssertUnwindSafe(|| {
        for ix in indexes.iter_mut() {
            step(&mut **ix);
            done += 1;
        }
    }));
    if let Err(panic) = run {
        for ix in &mut indexes[..done] {
            undo(&mut **ix);
        }
        resume_unwind(panic);
    }
}

impl<K: Eq + Hash, V> Inner<K, V> {
    /// [`Cache::apply`] under a write lock the caller holds.
    pub(crate) fn apply(
        &mut self,
        k: K,
        v: Arc<V>,
        fp: u64,
        ts: i64,
    ) -> (UpdateType, Option<Arc<V>>) {
        let Inner { items, indexes, .. } = self;
        if let Some(e) = items.get_mut(&k) {
            if fp != 0 && e.fp == fp {
                return (UpdateType::Same, Some(e.v.clone()));
            }
            each_index(
                indexes,
                |ix| ix.update(&k, &e.v, &v),
                |ix| ix.update(&k, &v, &e.v),
            );
            let old = std::mem::replace(&mut e.v, v);
            e.fp = fp;
            e.ts = ts;
            return (UpdateType::Update, Some(old));
        }
        each_index(indexes, |ix| ix.add(&k, &v), |ix| ix.remove(&k, &v));
        items.insert(k, Entry { v, fp, ts });
        (UpdateType::Add, None)
    }

    /// [`Cache::remove`] under a write lock the caller holds.
    pub(crate) fn remove(&mut self, k: &K) -> Option<Arc<V>> {
        let Inner { items, indexes, .. } = self;
        // The indexes first: the entry stays until every index let go of it,
        // so a panic leaves both as they were.
        let e = items.get(k)?;
        each_index(indexes, |ix| ix.remove(k, &e.v), |ix| ix.add(k, &e.v));
        items.remove(k).map(|e| e.v)
    }
}

impl<K, V> Inner<K, V> {
    /// The state of the index at `slot`, as the type its handle created.
    pub(crate) fn index<T: 'static>(&self, slot: usize) -> &T {
        self.indexes[slot]
            .as_any()
            .downcast_ref::<T>()
            .expect("an index handle names its own state")
    }
}

/// Hands every cache its id, so a lane can tell its cache from any other,
/// including one allocated later at the same address.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The latest value per key, plus its secondary indexes. Clone the `Arc` to
/// share it between the consumer feeding it and the code reading it.
///
/// Every closure this crate runs while it holds the cache's lock (an `each`
/// callback, a query's `filter` and `sort`, an index extractor, a join's key
/// function) must not touch the same cache at all, to read or to write: a
/// read waits behind a queued writer, which waits behind the read the closure
/// runs under, and the thread deadlocks.
pub struct Cache<K, V> {
    id: u64,
    name: String,
    key_of: Box<dyn Fn(&V) -> K + Send + Sync>,
    /// Sharded: a reader takes one shard's lock, picked by its thread, so readers
    /// on different cores do not contend on one cache line; a writer takes all.
    pub(crate) inner: ShardedLock<Inner<K, V>>,
}

impl<K, V> Cache<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    /// A cache for a type that knows its key.
    pub fn new(name: impl Into<String>) -> Arc<Self>
    where
        V: Keyed<Key = K>,
    {
        Self::with_key(name, |v: &V| v.cache_key())
    }

    /// A cache whose key is extracted by `key_of`.
    pub fn with_key(
        name: impl Into<String>,
        key_of: impl Fn(&V) -> K + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            name: name.into(),
            key_of: Box::new(key_of),
            inner: ShardedLock::new(Inner {
                items: Map::default(),
                indexes: Vec::new(),
                named: Map::default(),
            }),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// This cache's process-unique id.
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn read(&self) -> ShardedLockReadGuard<'_, Inner<K, V>> {
        // Only a panic under the write guard poisons the lock, and the write
        // paths roll their indexes back before such a panic leaves them
        // (`each_index`), so the data a poisoned lock guards is still whole.
        self.inner.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn write(&self) -> ShardedLockWriteGuard<'_, Inner<K, V>> {
        self.inner.write().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn len(&self) -> usize {
        self.read().items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The value stored under `k`.
    pub fn get(&self, k: &K) -> Option<Arc<V>> {
        self.read().items.get(k).map(|e| e.v.clone())
    }

    /// The values found for `keys`, in key order, skipping misses.
    pub fn get_many<'a>(&self, keys: impl IntoIterator<Item = &'a K>) -> Vec<Arc<V>> {
        let inner = self.read();
        let keys = keys.into_iter();
        // Sized for every key hitting: one allocation instead of a doubling run.
        let mut out = Vec::with_capacity(keys.size_hint().0);
        out.extend(keys.filter_map(|k| inner.items.get(k).map(|e| e.v.clone())));
        out
    }

    /// The Unix-ms timestamp of `k`'s last write.
    pub fn last_updated(&self, k: &K) -> Option<i64> {
        self.read().items.get(k).map(|e| e.ts)
    }

    /// Calls `f` for every entry under the shared lock until it returns false.
    /// `f` must not touch this cache at all, to read or to write: it runs
    /// under the cache's lock, and a read from it deadlocks once a writer
    /// waits.
    pub fn each(&self, mut f: impl FnMut(&K, &Arc<V>) -> bool) {
        for (k, e) in &self.read().items {
            if !f(k, &e.v) {
                return;
            }
        }
    }

    /// Stores `v` under its own key. Without a fingerprint every write of an
    /// existing key counts as an Update.
    pub fn upsert(&self, v: V, ts: i64) -> UpdateType {
        let k = (self.key_of)(&v);
        self.apply(k, v, 0, ts).0
    }

    /// Stores `v` under `k`. `fp` is a fingerprint of the encoded value: when it
    /// is non-zero and equals the stored one, nothing changes and the result is
    /// Same. It is how a feeder suppresses re-published, unchanged records.
    /// Returns what the write did and the value it replaced.
    pub fn apply(&self, k: K, v: V, fp: u64, ts: i64) -> (UpdateType, Option<Arc<V>>) {
        let v = Arc::new(v);
        self.write().apply(k, v, fp, ts)
    }

    /// The fingerprint stored for `k`, so a feeder can skip decoding a value it
    /// already holds.
    pub fn fingerprint(&self, k: &K) -> Option<u64> {
        self.read().items.get(k).map(|e| e.fp)
    }

    /// Deletes `k` and returns what was stored.
    pub fn remove(&self, k: &K) -> Option<Arc<V>> {
        // A miss, common for evictions of keys never held, takes no write lock.
        if !self.read().items.contains_key(k) {
            return None;
        }
        self.write().remove(k)
    }

    /// Adds an index, backfilled from what is already stored, and returns its slot.
    pub(crate) fn register(&self, mut ix: Box<dyn IndexData<K, V>>) -> usize {
        let mut inner = self.write();
        for (k, e) in &inner.items {
            ix.add(k, &e.v);
        }
        inner.indexes.push(ix);
        inner.indexes.len() - 1
    }
}

impl<K, V> fmt::Debug for Cache<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cache")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}
