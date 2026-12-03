use std::any::Any;
use std::collections::BTreeMap;
use std::fmt;
use std::hash::Hash;
use std::marker::PhantomData;
use std::ops::{Bound, RangeBounds};
use std::sync::Arc;

use foldhash::fast::RandomState;
use smallvec::SmallVec;

use crate::cache::{Cache, IndexData, Inner, Map, Set};

type Of<V, I> = Arc<dyn Fn(&V) -> Option<I> + Send + Sync>;

/// Narrows a query's candidates. Lanes come from an index (`eq`, `any_of`,
/// `gte`, …) and AND together in a query; [`or`] unions them.
#[must_use = "a lane does nothing until a query takes it"]
pub struct Lane<K, V> {
    /// The id of the cache the lane reads: a lane only plans a query on it.
    /// None for a lane that matches nothing (`or([])`), which fits any cache.
    pub(crate) cache: Option<u64>,
    pub(crate) imp: Box<dyn LaneImpl<K, V>>,
}

impl<K, V> fmt::Debug for Lane<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lane")
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

/// The lane operations, all run under the owning cache's read lock.
pub(crate) trait LaneImpl<K, V>: Send + Sync {
    /// Counts candidates, stopping once the count exceeds `limit`.
    fn estimate(&self, inner: &Inner<K, V>, limit: usize) -> usize;
    /// Yields candidates until `f` returns false; reports whether it ran to the end.
    fn each<'i>(
        &self,
        inner: &'i Inner<K, V>,
        f: &mut dyn FnMut(&'i K, &'i Arc<V>) -> bool,
    ) -> bool;
    /// Whether `v` belongs to the lane.
    fn matches(&self, v: &V) -> bool;
    /// The exact number of candidates, when the index knows it without
    /// visiting them.
    fn exact(&self, _inner: &Inner<K, V>) -> Option<usize> {
        None
    }
}

/// The union of lanes over one cache. `or([])` is a lane that matches
/// nothing, and any cache's query takes it.
///
/// # Panics
///
/// When the lanes come from indexes on different caches.
pub fn or<K, V>(lanes: impl IntoIterator<Item = Lane<K, V>>) -> Lane<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    let lanes: Vec<Lane<K, V>> = lanes.into_iter().collect();
    let cache = lanes.iter().find_map(|l| l.cache);
    assert!(
        lanes.iter().all(|l| l.cache.is_none() || l.cache == cache),
        "prague: or() of lanes over different caches"
    );
    Lane {
        cache,
        imp: Box::new(OrLane(lanes.into_iter().map(|l| l.imp).collect())),
    }
}

struct OrLane<K, V>(Vec<Box<dyn LaneImpl<K, V>>>);

impl<K, V> LaneImpl<K, V> for OrLane<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    fn estimate(&self, inner: &Inner<K, V>, limit: usize) -> usize {
        let mut n = 0;
        for l in &self.0 {
            n += l.estimate(inner, limit.saturating_sub(n));
            if n > limit {
                break;
            }
        }
        n
    }

    fn each<'i>(
        &self,
        inner: &'i Inner<K, V>,
        f: &mut dyn FnMut(&'i K, &'i Arc<V>) -> bool,
    ) -> bool {
        if let [one] = self.0.as_slice() {
            return one.each(inner, f);
        }
        // The keys live as long as the lock: dedup by reference, no clones.
        let mut seen: Set<&'i K> =
            Set::with_capacity_and_hasher(self.estimate(inner, usize::MAX), RandomState::default());
        for l in &self.0 {
            let done = l.each(inner, &mut |k, v| {
                if seen.insert(k) { f(k, v) } else { true }
            });
            if !done {
                return false;
            }
        }
        true
    }

    fn matches(&self, v: &V) -> bool {
        self.0.iter().any(|l| l.matches(v))
    }

    fn exact(&self, inner: &Inner<K, V>) -> Option<usize> {
        match self.0.as_slice() {
            [one] => one.exact(inner),
            _ => None,
        }
    }
}

// ---- Lane values ----------------------------------------------------------

/// The indexed values a lane asks for. `eq` is the common case: one value,
/// held inline, so building the lane allocates nothing for it.
pub(crate) enum Values<I> {
    One(I),
    Set(Set<I>),
}

impl<I: Eq + Hash> Values<I> {
    fn of(is: impl IntoIterator<Item = I>) -> Self {
        let mut it = is.into_iter();
        match (it.next(), it.next()) {
            (Some(a), None) => Values::One(a),
            (a, b) => Values::Set(a.into_iter().chain(b).chain(it).collect()),
        }
    }

    #[inline]
    fn contains(&self, i: &I) -> bool {
        match self {
            Values::One(a) => a == i,
            Values::Set(s) => s.contains(i),
        }
    }

    fn len(&self) -> usize {
        match self {
            Values::One(_) => 1,
            Values::Set(s) => s.len(),
        }
    }

    /// Calls `f` on every value until it returns false; reports whether it
    /// ran to the end.
    #[inline]
    fn all(&self, mut f: impl FnMut(&I) -> bool) -> bool {
        match self {
            Values::One(a) => f(a),
            Values::Set(s) => s.iter().all(f),
        }
    }
}

// ---- Buckets ---------------------------------------------------------------

/// The keys (and values) sharing one indexed value. Most buckets of a range
/// index on a near-unique field hold one or two entries, so a small bucket is
/// a vector, scanned linearly, that holds one entry inline, and only a large
/// one pays for a hash map.
pub(crate) enum Bucket<K, V> {
    Few(SmallVec<[(K, Arc<V>); 1]>),
    Many(Map<K, Arc<V>>),
}

// One inline entry costs no more than the map variant already does.
const _: () = assert!(size_of::<Bucket<u64, ()>>() <= 40);

/// Past this many entries a bucket becomes a map.
const FEW: usize = 8;

impl<K, V> Default for Bucket<K, V> {
    fn default() -> Self {
        Bucket::Few(SmallVec::new())
    }
}

impl<K: Eq + Hash, V> Bucket<K, V> {
    /// Stores `v` under `k`, replacing what `k` held.
    fn insert(&mut self, k: K, v: Arc<V>) {
        match self {
            Bucket::Few(es) => {
                if let Some(e) = es.iter_mut().find(|e| e.0 == k) {
                    e.1 = v;
                } else if es.len() < FEW {
                    es.push((k, v));
                } else {
                    let mut m: Map<K, Arc<V>> = es.drain(..).collect();
                    m.insert(k, v);
                    *self = Bucket::Many(m);
                }
            }
            Bucket::Many(m) => {
                m.insert(k, v);
            }
        }
    }

    /// Sets the value `k` holds, when `k` is in the bucket; reports whether
    /// it was. Unlike [`insert`](Self::insert), it needs no owned key.
    fn replace(&mut self, k: &K, v: &Arc<V>) -> bool {
        let slot = match self {
            Bucket::Few(es) => es.iter_mut().find(|e| e.0 == *k).map(|e| &mut e.1),
            Bucket::Many(m) => m.get_mut(k),
        };
        match slot {
            Some(s) => {
                s.clone_from(v);
                true
            }
            None => false,
        }
    }

    fn remove(&mut self, k: &K) {
        match self {
            Bucket::Few(es) => {
                if let Some(i) = es.iter().position(|e| e.0 == *k) {
                    es.swap_remove(i);
                }
            }
            Bucket::Many(m) => {
                m.remove(k);
            }
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            Bucket::Few(es) => es.len(),
            Bucket::Many(m) => m.len(),
        }
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Calls `f` on every entry until it returns false; reports whether it
    /// ran to the end.
    #[inline]
    fn each<'a>(&'a self, f: &mut dyn FnMut(&'a K, &'a Arc<V>) -> bool) -> bool {
        match self {
            Bucket::Few(es) => es.iter().all(|(k, v)| f(k, v)),
            Bucket::Many(m) => m.iter().all(|(k, v)| f(k, v)),
        }
    }

    fn values(&self) -> Vec<Arc<V>> {
        match self {
            Bucket::Few(es) => es.iter().map(|e| e.1.clone()).collect(),
            Bucket::Many(m) => m.values().cloned().collect(),
        }
    }
}

// ---- Unique ----------------------------------------------------------------

/// Each indexed value with its key and the value itself, so a lookup does not
/// go back to the cache's map.
struct UniqueData<K, V, I> {
    of: Of<V, I>,
    m: Map<I, (K, Arc<V>)>,
}

impl<K, V, I> IndexData<K, V> for UniqueData<K, V, I>
where
    K: Eq + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Eq + Hash + Send + Sync + 'static,
{
    fn add(&mut self, k: &K, v: &Arc<V>) {
        if let Some(i) = (self.of)(v) {
            self.m.insert(i, (k.clone(), v.clone()));
        }
    }

    fn remove(&mut self, k: &K, v: &V) {
        if let Some(i) = (self.of)(v)
            && self.m.get(&i).is_some_and(|(owner, _)| owner == k)
        {
            self.m.remove(&i);
        }
    }

    fn update(&mut self, k: &K, old: &V, new: &Arc<V>) {
        let (io, inew) = ((self.of)(old), (self.of)(new));
        if io != inew {
            self.remove(k, old);
            return self.add(k, new);
        }
        // Same indexed value: the latest write owns it, as add() would make it.
        if let Some(i) = inew {
            match self.m.get_mut(&i) {
                Some(e) if e.0 == *k => e.1.clone_from(new),
                Some(e) => *e = (k.clone(), new.clone()),
                None => {
                    self.m.insert(i, (k.clone(), new.clone()));
                }
            }
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Maps one indexed value to one key. If two keys share a value, the latest
/// write owns it.
pub struct UniqueIndex<K, V, I> {
    c: Arc<Cache<K, V>>,
    slot: usize,
    of: Of<V, I>,
}

impl<K, V, I> Clone for UniqueIndex<K, V, I> {
    fn clone(&self) -> Self {
        Self {
            c: self.c.clone(),
            slot: self.slot,
            of: self.of.clone(),
        }
    }
}

impl<K, V, I> fmt::Debug for UniqueIndex<K, V, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UniqueIndex")
            .field("cache", &self.c)
            .field("slot", &self.slot)
            .finish_non_exhaustive()
    }
}

impl<K, V> Cache<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    /// Indexes `of(v)`, which must be unique across the cache.
    ///
    /// `of` runs under the cache's lock, on every write and on query
    /// candidates: it must not touch this cache at all, to read or to write,
    /// and it must not panic. A panic in a write undoes the write in every
    /// index and resumes in the writer, so the cache never holds half of it;
    /// on the Kafka feed it stops the consumer.
    pub fn add_unique<I>(
        self: &Arc<Self>,
        of: impl Fn(&V) -> I + Send + Sync + 'static,
    ) -> UniqueIndex<K, V, I>
    where
        I: Eq + Hash + Clone + Send + Sync + 'static,
    {
        self.add_unique_opt(move |v| Some(of(v)))
    }

    /// Indexes `of(v)` when it is `Some`; values without one are not indexed.
    /// `of` must not touch this cache, nor panic, as in [`add_unique`](Self::add_unique).
    pub fn add_unique_opt<I>(
        self: &Arc<Self>,
        of: impl Fn(&V) -> Option<I> + Send + Sync + 'static,
    ) -> UniqueIndex<K, V, I>
    where
        I: Eq + Hash + Clone + Send + Sync + 'static,
    {
        let of: Of<V, I> = Arc::new(of);
        let slot = self.register(Box::new(UniqueData {
            of: of.clone(),
            m: Map::default(),
        }));
        UniqueIndex {
            c: self.clone(),
            slot,
            of,
        }
    }

    /// Indexes `of(v)`; many keys may share a value. `of` must not touch
    /// this cache, nor panic, as in [`add_unique`](Self::add_unique).
    pub fn add_many<I>(
        self: &Arc<Self>,
        of: impl Fn(&V) -> I + Send + Sync + 'static,
    ) -> ManyIndex<K, V, I>
    where
        I: Eq + Hash + Clone + Send + Sync + 'static,
    {
        self.add_many_opt(move |v| Some(of(v)))
    }

    /// Indexes `of(v)` when it is `Some`. `of` must not touch this cache,
    /// nor panic, as in [`add_unique`](Self::add_unique).
    pub fn add_many_opt<I>(
        self: &Arc<Self>,
        of: impl Fn(&V) -> Option<I> + Send + Sync + 'static,
    ) -> ManyIndex<K, V, I>
    where
        I: Eq + Hash + Clone + Send + Sync + 'static,
    {
        let of: Of<V, I> = Arc::new(of);
        let slot = self.register(Box::new(ManyData {
            of: of.clone(),
            m: Map::default(),
        }));
        ManyIndex {
            c: self.clone(),
            slot,
            of,
        }
    }

    /// The Many index named `name`, added with `of` the first time the name is
    /// asked for. A later call returns that index and does not run its own
    /// `of`, so code that reaches one cache from several places (two clients
    /// that share it) indexes it once. praguec's clients name a join's
    /// reverse index after its foreign key. `of` must not touch this cache,
    /// nor panic, as in [`add_unique`](Self::add_unique).
    ///
    /// # Panics
    ///
    /// If `name` was given to a Many index of another value type.
    pub fn many_index<I>(
        self: &Arc<Self>,
        name: &str,
        of: impl Fn(&V) -> I + Send + Sync + 'static,
    ) -> ManyIndex<K, V, I>
    where
        I: Eq + Hash + Clone + Send + Sync + 'static,
    {
        self.many_index_opt(name, move |v| Some(of(v)))
    }

    /// The Many index named `name`, as [`many_index`](Self::many_index), over
    /// `of(v)` when it is `Some`.
    ///
    /// # Panics
    ///
    /// If `name` was given to a Many index of another value type.
    pub fn many_index_opt<I>(
        self: &Arc<Self>,
        name: &str,
        of: impl Fn(&V) -> Option<I> + Send + Sync + 'static,
    ) -> ManyIndex<K, V, I>
    where
        I: Eq + Hash + Clone + Send + Sync + 'static,
    {
        // One write lock for the lookup and the add, so two threads asking for
        // the same name get one index.
        let mut inner = self.write();
        if let Some(&slot) = inner.named.get(name) {
            let Some(data) = inner.indexes[slot]
                .as_any()
                .downcast_ref::<ManyData<K, V, I>>()
            else {
                panic!(
                    "{}: index {name:?} is not a Many index of this value type",
                    self.name()
                );
            };
            return ManyIndex {
                c: self.clone(),
                slot,
                of: data.of.clone(),
            };
        }
        let of: Of<V, I> = Arc::new(of);
        let mut data = ManyData {
            of: of.clone(),
            m: Map::default(),
        };
        for (k, e) in &inner.items {
            data.add(k, &e.v);
        }
        inner.indexes.push(Box::new(data));
        let slot = inner.indexes.len() - 1;
        inner.named.insert(name.to_owned(), slot);
        drop(inner);
        ManyIndex {
            c: self.clone(),
            slot,
            of,
        }
    }

    /// Indexes `of(v)` in order, for range lanes and min/max. `of` must not
    /// touch this cache, nor panic, as in [`add_unique`](Self::add_unique).
    pub fn add_range<I>(
        self: &Arc<Self>,
        of: impl Fn(&V) -> I + Send + Sync + 'static,
    ) -> RangeIndex<K, V, I>
    where
        I: Ord + Clone + Send + Sync + 'static,
    {
        self.add_range_opt(move |v| Some(of(v)))
    }

    /// Indexes `of(v)` in order when it is `Some`. `of` must not touch this
    /// cache, nor panic, as in [`add_unique`](Self::add_unique).
    pub fn add_range_opt<I>(
        self: &Arc<Self>,
        of: impl Fn(&V) -> Option<I> + Send + Sync + 'static,
    ) -> RangeIndex<K, V, I>
    where
        I: Ord + Clone + Send + Sync + 'static,
    {
        let of: Of<V, I> = Arc::new(of);
        let slot = self.register(Box::new(RangeData {
            of: of.clone(),
            t: BTreeMap::new(),
        }));
        RangeIndex {
            c: self.clone(),
            slot,
            of,
        }
    }
}

impl<K, V, I> UniqueIndex<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Eq + Hash + Clone + Send + Sync + 'static,
{
    /// The value whose indexed field equals `i`.
    pub fn get(&self, i: &I) -> Option<Arc<V>> {
        let inner = self.c.read();
        let (_, v) = inner.index::<UniqueData<K, V, I>>(self.slot).m.get(i)?;
        Some(v.clone())
    }

    /// The lane of the value whose indexed field equals `i`.
    pub fn eq(&self, i: I) -> Lane<K, V> {
        self.any_of([i])
    }

    /// The lane of values whose indexed field is any of `is`.
    pub fn any_of(&self, is: impl IntoIterator<Item = I>) -> Lane<K, V> {
        let set = Values::of(is);
        Lane {
            cache: Some(self.c.id()),
            imp: Box::new(UniqueLane::<K, V, I> {
                slot: self.slot,
                of: self.of.clone(),
                set,
                k: PhantomData,
            }),
        }
    }
}

struct UniqueLane<K, V, I> {
    slot: usize,
    of: Of<V, I>,
    set: Values<I>,
    k: PhantomData<fn() -> K>,
}

impl<K, V, I> LaneImpl<K, V> for UniqueLane<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Eq + Hash + Clone + Send + Sync + 'static,
{
    fn estimate(&self, _: &Inner<K, V>, _: usize) -> usize {
        self.set.len()
    }

    fn each<'i>(
        &self,
        inner: &'i Inner<K, V>,
        f: &mut dyn FnMut(&'i K, &'i Arc<V>) -> bool,
    ) -> bool {
        let m = &inner.index::<UniqueData<K, V, I>>(self.slot).m;
        self.set.all(|i| m.get(i).is_none_or(|(k, v)| f(k, v)))
    }

    fn matches(&self, v: &V) -> bool {
        (self.of)(v).is_some_and(|i| self.set.contains(&i))
    }

    fn exact(&self, inner: &Inner<K, V>) -> Option<usize> {
        let m = &inner.index::<UniqueData<K, V, I>>(self.slot).m;
        let mut n = 0;
        self.set.all(|i| {
            n += usize::from(m.contains_key(i));
            true
        });
        Some(n)
    }
}

// ---- Many ------------------------------------------------------------------

/// Each indexed value with the keys holding it and their values.
struct ManyData<K, V, I> {
    of: Of<V, I>,
    m: Map<I, Bucket<K, V>>,
}

impl<K, V, I> IndexData<K, V> for ManyData<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Eq + Hash + Send + Sync + 'static,
{
    fn add(&mut self, k: &K, v: &Arc<V>) {
        if let Some(i) = (self.of)(v) {
            self.m.entry(i).or_default().insert(k.clone(), v.clone());
        }
    }

    fn remove(&mut self, k: &K, v: &V) {
        if let Some(i) = (self.of)(v)
            && let Some(b) = self.m.get_mut(&i)
        {
            b.remove(k);
            if b.is_empty() {
                self.m.remove(&i);
            }
        }
    }

    fn update(&mut self, k: &K, old: &V, new: &Arc<V>) {
        let (io, inew) = ((self.of)(old), (self.of)(new));
        if io != inew {
            self.remove(k, old);
            return self.add(k, new);
        }
        // Same indexed value: the key is most likely in its bucket already.
        if let Some(i) = inew {
            match self.m.get_mut(&i) {
                Some(b) => {
                    if !b.replace(k, new) {
                        b.insert(k.clone(), new.clone());
                    }
                }
                None => self.m.entry(i).or_default().insert(k.clone(), new.clone()),
            }
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Maps an indexed value to every key holding it.
pub struct ManyIndex<K, V, I> {
    pub(crate) c: Arc<Cache<K, V>>,
    slot: usize,
    of: Of<V, I>,
}

impl<K, V, I> Clone for ManyIndex<K, V, I> {
    fn clone(&self) -> Self {
        Self {
            c: self.c.clone(),
            slot: self.slot,
            of: self.of.clone(),
        }
    }
}

impl<K, V, I> fmt::Debug for ManyIndex<K, V, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ManyIndex")
            .field("cache", &self.c)
            .field("slot", &self.slot)
            .finish_non_exhaustive()
    }
}

impl<K, V, I> ManyIndex<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Eq + Hash + Clone + Send + Sync + 'static,
{
    /// Every value whose indexed field equals `i`, in no fixed order.
    pub fn lookup(&self, i: &I) -> Vec<Arc<V>> {
        self.lookup_locked(&self.c.read(), i)
    }

    pub(crate) fn lookup_locked(&self, inner: &Inner<K, V>, i: &I) -> Vec<Arc<V>> {
        match inner.index::<ManyData<K, V, I>>(self.slot).m.get(i) {
            Some(b) => b.values(),
            None => Vec::new(),
        }
    }

    /// How many values hold `i`.
    pub fn count(&self, i: &I) -> usize {
        let inner = self.c.read();
        inner
            .index::<ManyData<K, V, I>>(self.slot)
            .m
            .get(i)
            .map_or(0, Bucket::len)
    }

    /// The lane of values whose indexed field equals `i`.
    pub fn eq(&self, i: I) -> Lane<K, V> {
        self.any_of([i])
    }

    /// The lane of values whose indexed field is any of `is`.
    pub fn any_of(&self, is: impl IntoIterator<Item = I>) -> Lane<K, V> {
        let set = Values::of(is);
        Lane {
            cache: Some(self.c.id()),
            imp: Box::new(ManyLane::<K, V, I> {
                slot: self.slot,
                of: self.of.clone(),
                set,
                k: PhantomData,
            }),
        }
    }
}

struct ManyLane<K, V, I> {
    slot: usize,
    of: Of<V, I>,
    set: Values<I>,
    k: PhantomData<fn() -> K>,
}

impl<K, V, I> LaneImpl<K, V> for ManyLane<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Eq + Hash + Clone + Send + Sync + 'static,
{
    fn estimate(&self, inner: &Inner<K, V>, limit: usize) -> usize {
        let m = &inner.index::<ManyData<K, V, I>>(self.slot).m;
        let mut n = 0;
        self.set.all(|i| {
            n += m.get(i).map_or(0, Bucket::len);
            n <= limit
        });
        n
    }

    fn each<'i>(
        &self,
        inner: &'i Inner<K, V>,
        f: &mut dyn FnMut(&'i K, &'i Arc<V>) -> bool,
    ) -> bool {
        let m = &inner.index::<ManyData<K, V, I>>(self.slot).m;
        self.set.all(|i| m.get(i).is_none_or(|b| b.each(f)))
    }

    fn matches(&self, v: &V) -> bool {
        (self.of)(v).is_some_and(|i| self.set.contains(&i))
    }

    /// The buckets of distinct values are disjoint, so their sizes add up.
    fn exact(&self, inner: &Inner<K, V>) -> Option<usize> {
        Some(self.estimate(inner, usize::MAX))
    }
}

// ---- Range -----------------------------------------------------------------

/// Each indexed value, in order, with the keys holding it and their values.
struct RangeData<K, V, I> {
    of: Of<V, I>,
    t: BTreeMap<I, Bucket<K, V>>,
}

impl<K, V, I> IndexData<K, V> for RangeData<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Ord + Send + Sync + 'static,
{
    fn add(&mut self, k: &K, v: &Arc<V>) {
        if let Some(i) = (self.of)(v) {
            self.t.entry(i).or_default().insert(k.clone(), v.clone());
        }
    }

    fn remove(&mut self, k: &K, v: &V) {
        if let Some(i) = (self.of)(v)
            && let Some(b) = self.t.get_mut(&i)
        {
            b.remove(k);
            if b.is_empty() {
                self.t.remove(&i);
            }
        }
    }

    fn update(&mut self, k: &K, old: &V, new: &Arc<V>) {
        let (io, inew) = ((self.of)(old), (self.of)(new));
        if io != inew {
            self.remove(k, old);
            return self.add(k, new);
        }
        if let Some(i) = inew {
            match self.t.get_mut(&i) {
                Some(b) => {
                    if !b.replace(k, new) {
                        b.insert(k.clone(), new.clone());
                    }
                }
                None => self.t.entry(i).or_default().insert(k.clone(), new.clone()),
            }
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Orders values by an indexed field, for range lanes and min/max.
pub struct RangeIndex<K, V, I> {
    c: Arc<Cache<K, V>>,
    slot: usize,
    of: Of<V, I>,
}

impl<K, V, I> Clone for RangeIndex<K, V, I> {
    fn clone(&self) -> Self {
        Self {
            c: self.c.clone(),
            slot: self.slot,
            of: self.of.clone(),
        }
    }
}

impl<K, V, I> fmt::Debug for RangeIndex<K, V, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RangeIndex")
            .field("cache", &self.c)
            .field("slot", &self.slot)
            .finish_non_exhaustive()
    }
}

impl<K, V, I> RangeIndex<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Ord + Clone + Send + Sync + 'static,
{
    /// The smallest indexed value.
    pub fn min(&self) -> Option<I> {
        let inner = self.c.read();
        let t = &inner.index::<RangeData<K, V, I>>(self.slot).t;
        t.first_key_value().map(|(i, _)| i.clone())
    }

    /// The largest indexed value.
    pub fn max(&self) -> Option<I> {
        let inner = self.c.read();
        let t = &inner.index::<RangeData<K, V, I>>(self.slot).t;
        t.last_key_value().map(|(i, _)| i.clone())
    }

    fn lane(&self) -> RangeLane<K, V, I> {
        RangeLane {
            cache: self.c.id(),
            slot: self.slot,
            of: self.of.clone(),
            lo: Bound::Unbounded,
            hi: Bound::Unbounded,
            k: PhantomData,
        }
    }

    pub fn gt(&self, i: I) -> RangeLane<K, V, I> {
        self.lane().gt(i)
    }
    pub fn gte(&self, i: I) -> RangeLane<K, V, I> {
        self.lane().gte(i)
    }
    pub fn lt(&self, i: I) -> RangeLane<K, V, I> {
        self.lane().lt(i)
    }
    pub fn lte(&self, i: I) -> RangeLane<K, V, I> {
        self.lane().lte(i)
    }
}

/// A bounded interval over a [`RangeIndex`]; chain the other side:
/// `ix.gte(a).lt(b)` is `[a, b)`. A query takes it as a lane.
#[must_use = "a lane does nothing until a query takes it"]
pub struct RangeLane<K, V, I> {
    cache: u64,
    slot: usize,
    of: Of<V, I>,
    lo: Bound<I>,
    hi: Bound<I>,
    k: PhantomData<fn() -> K>,
}

impl<K, V, I: fmt::Debug> fmt::Debug for RangeLane<K, V, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RangeLane")
            .field("cache", &self.cache)
            .field("lo", &self.lo)
            .field("hi", &self.hi)
            .finish_non_exhaustive()
    }
}

impl<K, V, I: Ord> RangeLane<K, V, I> {
    pub fn gt(mut self, i: I) -> Self {
        self.lo = Bound::Excluded(i);
        self
    }
    pub fn gte(mut self, i: I) -> Self {
        self.lo = Bound::Included(i);
        self
    }
    pub fn lt(mut self, i: I) -> Self {
        self.hi = Bound::Excluded(i);
        self
    }
    pub fn lte(mut self, i: I) -> Self {
        self.hi = Bound::Included(i);
        self
    }

    fn contains(&self, i: &I) -> bool {
        (self.lo.as_ref(), self.hi.as_ref()).contains(i)
    }

    /// Whether the interval holds nothing: inverted, or one point with an
    /// open side.
    fn is_empty_interval(&self) -> bool {
        match (&self.lo, &self.hi) {
            (Bound::Included(a) | Bound::Excluded(a), Bound::Included(b) | Bound::Excluded(b)) => {
                a > b
                    || (a == b
                        && !(matches!(self.lo, Bound::Included(_))
                            && matches!(self.hi, Bound::Included(_))))
            }
            _ => false,
        }
    }

    /// The buckets inside the interval, ascending. An empty or inverted
    /// interval has none (BTreeMap::range would panic on it).
    fn buckets<'a>(
        &self,
        t: &'a BTreeMap<I, Bucket<K, V>>,
    ) -> impl Iterator<Item = &'a Bucket<K, V>> + use<'a, K, V, I> {
        (!self.is_empty_interval())
            .then(|| t.range((self.lo.as_ref(), self.hi.as_ref())))
            .into_iter()
            .flatten()
            .map(|(_, b)| b)
    }
}

impl<K, V, I> LaneImpl<K, V> for RangeLane<K, V, I>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Ord + Clone + Send + Sync + 'static,
{
    fn estimate(&self, inner: &Inner<K, V>, limit: usize) -> usize {
        let t = &inner.index::<RangeData<K, V, I>>(self.slot).t;
        let mut n = 0;
        for b in self.buckets(t) {
            n += b.len();
            if n > limit {
                break;
            }
        }
        n
    }

    fn each<'i>(
        &self,
        inner: &'i Inner<K, V>,
        f: &mut dyn FnMut(&'i K, &'i Arc<V>) -> bool,
    ) -> bool {
        let t = &inner.index::<RangeData<K, V, I>>(self.slot).t;
        for b in self.buckets(t) {
            if !b.each(f) {
                return false;
            }
        }
        true
    }

    fn matches(&self, v: &V) -> bool {
        (self.of)(v).is_some_and(|i| self.contains(&i))
    }

    fn exact(&self, inner: &Inner<K, V>) -> Option<usize> {
        Some(self.estimate(inner, usize::MAX))
    }
}

impl<K, V, I> From<RangeLane<K, V, I>> for Lane<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
    I: Ord + Clone + Send + Sync + 'static,
{
    fn from(l: RangeLane<K, V, I>) -> Self {
        Lane {
            cache: Some(l.cache),
            imp: Box::new(l),
        }
    }
}
