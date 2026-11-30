//! Interned strings: equal strings decoded anywhere in the process (on one
//! thread) share one allocation. A field with few distinct values (a
//! currency, a region, a status, a tag) then costs a pointer per row instead
//! of a string, and decoding a value already seen allocates nothing.

use std::borrow::Borrow;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, LazyLock};

use super::{Decode, Error, HeaderValue, Reader};
use crate::cache::Set;

/// An immutable, shared string. Clone is a reference-count increment; it
/// derefs to `str` and hashes, compares and orders as one.
#[derive(Clone)]
pub struct IStr(Arc<str>);

/// Longer strings are rarely repeated: they are shared by clones but not
/// looked up in the pool.
const MAX_INTERNED: usize = 128;

/// The pool's floor: it is not pruned while smaller.
const MIN_PRUNE: usize = 1024;

struct Pool {
    set: Set<Arc<str>>,
    /// Prune when the pool reaches this size.
    prune_at: usize,
}

impl Pool {
    fn get(&mut self, s: &str) -> IStr {
        if let Some(a) = self.set.get(s) {
            return IStr(a.clone());
        }
        let a: Arc<str> = Arc::from(s);
        self.set.insert(a.clone());
        if self.set.len() >= self.prune_at {
            // Drop the strings nothing outside the pool holds any more, then
            // let the pool double before the next pass: amortized O(1).
            self.set.retain(|a| Arc::strong_count(a) > 1);
            self.prune_at = (2 * self.set.len()).max(MIN_PRUNE);
        }
        IStr(a)
    }
}

thread_local! {
    // Per thread, so a lookup takes no lock. A cache is fed by one consume
    // task, so one pool sees nearly every value it decodes.
    static POOL: RefCell<Pool> = RefCell::new(Pool {
        set: Set::default(),
        prune_at: MIN_PRUNE,
    });
}

static EMPTY: LazyLock<IStr> = LazyLock::new(|| IStr(Arc::from("")));

/// The pooled copy of `s`, allocating it on first sight.
pub fn intern(s: &str) -> IStr {
    if s.is_empty() {
        return EMPTY.clone();
    }
    if s.len() > MAX_INTERNED {
        return IStr(Arc::from(s));
    }
    POOL.with_borrow_mut(|p| p.get(s))
}

impl IStr {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether two handles share one allocation, which interned equal
    /// strings do.
    pub fn ptr_eq(&self, other: &IStr) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Default for IStr {
    fn default() -> Self {
        EMPTY.clone()
    }
}

impl Deref for IStr {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for IStr {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Borrow<str> for IStr {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl PartialEq for IStr {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl Eq for IStr {}

impl PartialEq<str> for IStr {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other
    }
}

impl PartialEq<&str> for IStr {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == *other
    }
}

impl PartialEq<String> for IStr {
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}

impl PartialOrd for IStr {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for IStr {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

/// As `str` hashes, so a map keyed by IStr can be queried with a `&str`.
impl Hash for IStr {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (*self.0).hash(h)
    }
}

impl fmt::Display for IStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for IStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl From<&str> for IStr {
    fn from(s: &str) -> Self {
        intern(s)
    }
}

impl From<String> for IStr {
    fn from(s: String) -> Self {
        intern(&s)
    }
}

/// A MessagePack string, interned; nil is the empty string, as for String.
impl Decode for IStr {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        if r.try_nil()? {
            return Ok(IStr::default());
        }
        r.read_str().map(intern)
    }
}

/// A string header is raw UTF-8, interned: a header stamped on every
/// message (a region, a tenant) is the case interning is for.
impl HeaderValue for IStr {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        std::str::from_utf8(b)
            .map(intern)
            .map_err(|e| Error::new(format!("header is not UTF-8: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_strings_share_one_allocation() {
        let a = intern("EUR");
        let b: IStr = crate::wire::decode(&[0xa3, b'E', b'U', b'R']).unwrap();
        assert!(a.ptr_eq(&b));
        assert_eq!(b, "EUR");
        assert_eq!(IStr::default(), "");
        let nil: IStr = crate::wire::decode(&[0xc0]).unwrap();
        assert_eq!(nil, "");
    }

    #[test]
    fn long_strings_are_not_pooled() {
        let long = "x".repeat(MAX_INTERNED + 1);
        assert!(!intern(&long).ptr_eq(&intern(&long)));
        assert_eq!(intern(&long), intern(&long));
    }

    #[test]
    fn unused_strings_are_pruned() {
        // Fill past the floor with strings nobody keeps, keep one.
        let kept = intern("kept-across-prune");
        for i in 0..(4 * MIN_PRUNE) {
            drop(intern(&format!("transient-{i}")));
        }
        let size = POOL.with_borrow(|p| p.set.len());
        assert!(size < 2 * MIN_PRUNE, "pool grew to {size}");
        assert!(kept.ptr_eq(&intern("kept-across-prune")));
    }

    #[test]
    fn a_map_keyed_by_istr_takes_a_str() {
        let mut m: std::collections::HashMap<IStr, i32> = Default::default();
        m.insert(intern("GBP"), 1);
        assert_eq!(m.get("GBP"), Some(&1));
    }
}
