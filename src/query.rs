use std::cmp::Ordering;
use std::hash::Hash;
use std::sync::Arc;

use crate::cache::{Cache, Inner};
use crate::index::Lane;

/// Pages ending at most this deep are sorted with a bounded heap during the
/// scan; deeper ones collect every match and select.
const TOP_K_HEAP: usize = 1024;

/// Restores the max-heap after a push at the end.
fn sift_up<T>(h: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    let mut i = h.len() - 1;
    while i > 0 {
        let p = (i - 1) / 2;
        if cmp(&h[i], &h[p]).is_le() {
            break;
        }
        h.swap(i, p);
        i = p;
    }
}

/// Restores the max-heap after the root was replaced.
fn sift_down<T>(h: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    let mut i = 0;
    loop {
        let (l, r) = (2 * i + 1, 2 * i + 2);
        let mut top = i;
        if l < h.len() && cmp(&h[l], &h[top]).is_gt() {
            top = l;
        }
        if r < h.len() && cmp(&h[r], &h[top]).is_gt() {
            top = r;
        }
        if top == i {
            return;
        }
        h.swap(i, top);
        i = top;
    }
}

type Filter<V> = Box<dyn Fn(&V) -> bool>;
type Order<V> = Box<dyn Fn(&V, &V) -> Ordering>;

/// A one-shot read: index lanes AND together, `filter` keeps what survives,
/// `sort` orders, `page` slices. Build it with [`Cache::query`].
pub struct Query<'c, K, V> {
    c: &'c Cache<K, V>,
    /// Inline up to two: most queries have one or two lanes.
    lanes: smallvec::SmallVec<[Lane<K, V>; 2]>,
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
            lanes: smallvec::SmallVec::new(),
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
            // Sized for the page when the total is known, else for a short one.
            let mut items = Vec::with_capacity(
                known
                    .map_or(16, |n| n.saturating_sub(self.skip))
                    .min(self.take),
            );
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
        let cmp = |a: &(usize, &Arc<V>), b: &(usize, &Arc<V>)| order(a.1, b.1).then(a.0.cmp(&b.0));
        let mut total = 0usize;
        let mut best: Vec<(usize, &Arc<V>)>;
        if end <= TOP_K_HEAP {
            // A small page: keep only the best `end` in a bounded max-heap
            // while scanning, so memory is O(page), not O(matches).
            best = Vec::with_capacity(end);
            self.scan(&inner, &mut |v| {
                let e = (total, v);
                total += 1;
                if best.len() < end {
                    best.push(e);
                    sift_up(&mut best, &cmp);
                } else if end > 0 && cmp(&e, &best[0]).is_lt() {
                    best[0] = e;
                    sift_down(&mut best, &cmp);
                }
                true
            });
        } else {
            best = Vec::new();
            self.scan(&inner, &mut |v| {
                best.push((total, v));
                total += 1;
                true
            });
            let hi = end.min(total);
            if hi < total {
                // Only the first `hi` matter: select them in linear time.
                if hi > 0 {
                    best.select_nth_unstable_by(hi - 1, cmp);
                }
                best.truncate(hi);
            }
        }
        // The comparison is total (position breaks ties), so unstable is exact.
        best.sort_unstable_by(cmp);
        let lo = self.skip.min(best.len());
        Results {
            items: best[lo..].iter().map(|(_, v)| Arc::clone(v)).collect(),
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
