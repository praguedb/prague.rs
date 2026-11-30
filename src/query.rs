use std::cmp::Ordering;
use std::hash::Hash;
use std::sync::Arc;

use crate::cache::{Cache, Inner};
use crate::index::Lane;

type Filter<V> = Box<dyn Fn(&V) -> bool>;
type Order<V> = Box<dyn Fn(&V, &V) -> Ordering>;

/// A one-shot read: index lanes AND together, `filter` keeps what survives,
/// `sort` orders, `page` slices. Build it with [`Cache::query`].
pub struct Query<'c, K, V> {
    c: &'c Cache<K, V>,
    lanes: Vec<Lane<K, V>>,
    filters: Vec<Filter<V>>,
    order: Option<Order<V>>,
    skip: usize,
    take: usize,
}

/// A query's page plus the number of matches before paging.
#[derive(Debug, Clone)]
pub struct Results<V> {
    pub items: Vec<Arc<V>>,
    pub total_count: usize,
}

impl<K, V> Cache<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    pub fn query(&self) -> Query<'_, K, V> {
        Query {
            c: self,
            lanes: Vec::new(),
            filters: Vec::new(),
            order: None,
            skip: 0,
            take: usize::MAX,
        }
    }
}

impl<'c, K, V> Query<'c, K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    /// Adds a lane. A value must match every lane.
    ///
    /// # Panics
    ///
    /// When the lane comes from an index on another cache.
    pub fn with(mut self, lane: impl Into<Lane<K, V>>) -> Self {
        let lane = lane.into();
        assert_eq!(
            lane.cache, self.c as *const _ as *const () as usize,
            "prague: a lane from another cache's index"
        );
        self.lanes.push(lane);
        self
    }

    /// Adds a residual filter, run on candidates after the lanes.
    pub fn filter(mut self, f: impl Fn(&V) -> bool + 'static) -> Self {
        self.filters.push(Box::new(f));
        self
    }

    /// Orders the result, stably. Make `cmp` total if pages must be stable.
    pub fn sort(mut self, cmp: impl Fn(&V, &V) -> Ordering + 'static) -> Self {
        self.order = Some(Box::new(cmp));
        self
    }

    /// Keeps `take` results after skipping `skip`.
    pub fn page(mut self, skip: usize, take: usize) -> Self {
        self.skip = skip;
        self.take = take;
        self
    }

    /// Runs the query.
    pub fn execute(self) -> Results<V> {
        let inner = self.c.read();
        let end = self.skip.saturating_add(self.take);
        let Some(order) = &self.order else {
            // Unsorted: collect only the page. The total comes from the index
            // when it knows it, so the scan stops once the page is full;
            // otherwise the scan runs on to count.
            // Without a page there is nothing to stop early for.
            let known = if end == usize::MAX {
                None
            } else {
                self.exact(&inner)
            };
            let mut items = Vec::new();
            let mut n = 0usize;
            self.scan(&inner, &mut |v| {
                if n >= self.skip && n < end {
                    items.push(v.clone());
                }
                n += 1;
                known.is_none() || n < end
            });
            return Results {
                items,
                total_count: known.unwrap_or(n),
            };
        };
        // Sorted: order references, not Arcs, and clone only the page. Ties
        // keep scan order, so the result is what a stable sort gives.
        let mut all: Vec<(usize, &Arc<V>)> = Vec::new();
        self.scan(&inner, &mut |v| {
            all.push((all.len(), v));
            true
        });
        let total = all.len();
        let cmp = |a: &(usize, &Arc<V>), b: &(usize, &Arc<V>)| order(a.1, b.1).then(a.0.cmp(&b.0));
        let lo = self.skip.min(total);
        let hi = end.min(total);
        if hi < total {
            // Only the first `hi` matter: select them in linear time.
            if hi > 0 {
                all.select_nth_unstable_by(hi - 1, cmp);
            }
            all.truncate(hi);
        }
        // The comparison is total (position breaks ties), so unstable is exact.
        all.sort_unstable_by(cmp);
        Results {
            items: all[lo..].iter().map(|(_, v)| Arc::clone(v)).collect(),
            total_count: total,
        }
    }

    /// The number of matches, without materializing them.
    pub fn count(self) -> usize {
        let inner = self.c.read();
        if let Some(n) = self.exact(&inner) {
            return n;
        }
        let mut n = 0;
        self.scan(&inner, &mut |_| {
            n += 1;
            true
        });
        n
    }

    /// The match count when one lane decides the query on its own and its
    /// index knows the count without a scan.
    fn exact(&self, inner: &Inner<K, V>) -> Option<usize> {
        match self.lanes.as_slice() {
            [one] if self.filters.is_empty() => one.imp.exact(inner),
            _ => None,
        }
    }

    /// One match, or the first by sort order when set.
    pub fn first(self) -> Option<Arc<V>> {
        self.page(0, 1).execute().items.pop()
    }

    /// Yields every match. The plan: drive from the lane with the fewest
    /// candidates and check the others by value; no lanes means a full scan.
    /// An empty driving lane ends the query before anything is fetched.
    fn scan<'i>(&self, inner: &'i Inner<K, V>, f: &mut dyn FnMut(&'i Arc<V>) -> bool) {
        let keep = |v: &V| self.filters.iter().all(|p| p(v));
        if self.lanes.is_empty() {
            for e in inner.items.values() {
                if keep(&e.v) && !f(&e.v) {
                    return;
                }
            }
            return;
        }
        let (mut drive, mut best) = (0, usize::MAX);
        for (i, l) in self.lanes.iter().enumerate() {
            let n = l.imp.estimate(inner, best);
            if n < best {
                (drive, best) = (i, n);
            }
            if best == 0 {
                return;
            }
        }
        self.lanes[drive].imp.each(inner, &mut |_, v| {
            for (i, l) in self.lanes.iter().enumerate() {
                if i != drive && !l.imp.matches(v) {
                    return true;
                }
            }
            if !keep(v) {
                return true;
            }
            f(v)
        });
    }
}
