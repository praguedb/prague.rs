//! Shared, read-only strings and lists for decoded values.
//!
//! Cached values are never changed, so their strings and lists need no spare
//! capacity and can be shared: [`IStr`] (an `Arc<str>`) and `Arc<[T]>` are 16
//! bytes and a clone copies a pointer. An [`Interner`] makes equal values share one
//! allocation. It is a plain value with an owner, not a global: each cache's
//! Kafka feed owns one and lends it to the decoder through the [`Reader`], so
//! a lookup takes no lock and the strings go when the cache does.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

use compact_str::CompactString;

use super::{Decode, Error, HeaderValue, Reader};
use crate::cache::Set;

/// A shared, read-only string: what a generated `string` member decodes to.
///
/// An `Arc<str>` in a transparent wrapper: same 16 bytes, same layout, and
/// every method inlines to the `Arc`'s own, so it costs nothing over the bare
/// `Arc`. The wrapper exists so it can compare with literals
/// (`row.name == "EUR"`), which Rust does not let this crate add to `Arc<str>`.
/// It derefs to `str`, and hashes, compares and orders as one.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct IStr(Arc<str>);

const _: () = assert!(size_of::<IStr>() == size_of::<Arc<str>>());

impl IStr {
    /// The string, borrowed.
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The shared allocation.
    #[inline]
    pub fn as_arc(&self) -> &Arc<str> {
        &self.0
    }

    /// Whether two handles share one allocation, as interned equal strings do.
    #[inline]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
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
    #[inline]
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Lets a map keyed by `IStr` be queried with a `&str`. `Arc<str>` hashes and
/// compares as its `str`, so the derived impls agree with this.
impl Borrow<str> for IStr {
    #[inline]
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for IStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.0, f)
    }
}

impl fmt::Debug for IStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl PartialEq<str> for IStr {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        *self.0 == *other
    }
}

impl PartialEq<&str> for IStr {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        *self.0 == **other
    }
}

impl PartialEq<String> for IStr {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}

impl PartialEq<IStr> for str {
    #[inline]
    fn eq(&self, other: &IStr) -> bool {
        *self == *other.0
    }
}

impl PartialEq<IStr> for &str {
    #[inline]
    fn eq(&self, other: &IStr) -> bool {
        **self == *other.0
    }
}

impl From<&str> for IStr {
    #[inline]
    fn from(s: &str) -> Self {
        Self(Arc::from(s))
    }
}

impl From<String> for IStr {
    #[inline]
    fn from(s: String) -> Self {
        Self(Arc::from(s))
    }
}

impl From<Arc<str>> for IStr {
    #[inline]
    fn from(s: Arc<str>) -> Self {
        Self(s)
    }
}

impl From<IStr> for Arc<str> {
    #[inline]
    fn from(s: IStr) -> Self {
        s.0
    }
}

/// A shared, read-only list of strings.
pub type IList = Arc<[IStr]>;

/// A string that does not repeat (a name, an id), kept inside the value that
/// holds it when it is 24 bytes or shorter: no allocation. As large as a
/// `String`. It reads as a `str`, and compares and hashes as one.
#[derive(Clone, Default)]
pub struct InlineStr(CompactString);

impl InlineStr {
    /// The string, borrowed.
    #[inline]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    #[cfg(test)]
    fn is_heap_allocated(&self) -> bool {
        self.0.is_heap_allocated()
    }
}

impl Deref for InlineStr {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for InlineStr {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for InlineStr {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for InlineStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl fmt::Debug for InlineStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl PartialEq for InlineStr {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for InlineStr {}

impl PartialOrd for InlineStr {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for InlineStr {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

/// As `str` hashes, which [`Borrow<str>`] requires.
impl Hash for InlineStr {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl PartialEq<str> for InlineStr {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for InlineStr {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl From<&str> for InlineStr {
    #[inline]
    fn from(s: &str) -> Self {
        Self(CompactString::new(s))
    }
}

impl From<String> for InlineStr {
    #[inline]
    fn from(s: String) -> Self {
        Self(CompactString::from(s))
    }
}

/// Longer strings and lists rarely repeat: they are shared by clones but not
/// looked up.
const MAX_STR: usize = 256;
const MAX_LIST: usize = 32;

/// A table is not pruned while smaller than this.
const MIN_PRUNE: usize = 1024;

/// Equal strings and lists, decoded through it, share one allocation. One
/// decoder at a time uses it, through `&mut`; clones it hands out are
/// `Send + Sync` and outlive it.
///
/// It holds an entry only while something else does: when a table doubles it
/// drops what only it still references, so values that stop occurring are
/// freed, amortized O(1).
#[derive(Default)]
pub struct Interner {
    strs: Table<str>,
    lists: Table<[IStr]>,
}

/// The shared copies of one kind of value.
struct Table<T: ?Sized> {
    set: Set<Arc<T>>,
    prune_at: usize,
}

impl<T: ?Sized> Default for Table<T> {
    fn default() -> Self {
        Self {
            set: Set::default(),
            prune_at: MIN_PRUNE,
        }
    }
}

impl<T: ?Sized + Hash + Eq> Table<T> {
    /// The shared copy of `q`, made by `make` on a miss.
    fn get(&mut self, q: &T, make: impl FnOnce(&T) -> Arc<T>) -> Arc<T> {
        if let Some(t) = self.set.get(q) {
            return t.clone();
        }
        let t = make(q);
        self.set.insert(t.clone());
        t
    }

    /// Whether the table has doubled since it was last pruned.
    fn due(&self) -> bool {
        self.set.len() >= self.prune_at
    }

    /// Drops what only the table still references. A table that lost more
    /// than half its entries gives back the capacity it no longer needs.
    fn prune(&mut self) {
        let before = self.set.len();
        self.set.retain(|t| Arc::strong_count(t) > 1);
        self.prune_at = (2 * self.set.len()).max(MIN_PRUNE);
        if self.set.len() < before / 2 {
            self.set.shrink_to(self.prune_at);
        }
    }
}

impl fmt::Debug for Interner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (strs, lists) = self.counts();
        f.debug_struct("Interner")
            .field("strs", &strs)
            .field("lists", &lists)
            .finish()
    }
}

impl Interner {
    pub fn new() -> Self {
        Self::default()
    }

    /// The shared copy of `s`.
    pub fn str(&mut self, s: &str) -> IStr {
        if s.len() > MAX_STR {
            return IStr::from(s);
        }
        let t = self.strs.get(s, |s| Arc::from(s));
        if self.strs.due() {
            // Lists first: a dead list still holds its strings.
            self.lists.prune();
            self.strs.prune();
        }
        IStr(t)
    }

    /// The shared copy of a list of strings.
    pub fn list(&mut self, items: &[IStr]) -> IList {
        if items.len() > MAX_LIST {
            return Arc::from(items);
        }
        let t = self.lists.get(items, |l| Arc::from(l));
        if self.lists.due() {
            self.lists.prune();
        }
        t
    }

    /// Distinct strings and lists held.
    pub fn counts(&self) -> (usize, usize) {
        (self.strs.set.len(), self.lists.set.len())
    }
}

/// A MessagePack string; nil is "". Shared through the reader's interner,
/// when it has one.
impl Decode for IStr {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        let s = if r.try_nil()? { "" } else { r.read_str()? };
        Ok(match r.interner() {
            Some(i) => i.str(s),
            None => IStr::from(s),
        })
    }
}

/// As [`IStr`], for a hand-written type that holds the bare `Arc`.
impl Decode for Arc<str> {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        IStr::decode(r).map(|s| s.0)
    }
}

/// A MessagePack array of strings; nil is the empty list. Shared through the
/// reader's interner, when it has one, item by item and as a whole.
impl Decode for Arc<[IStr]> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        if r.try_nil()? {
            return Ok(Arc::from([]));
        }
        let n = r.read_array_len()?;
        let mut items: smallvec::SmallVec<[IStr; 8]> =
            smallvec::SmallVec::with_capacity(n.min(1024));
        for i in 0..n {
            items.push(IStr::decode(r).map_err(|e| e.at("list", i))?);
        }
        Ok(match r.interner() {
            Some(i) => i.list(&items),
            None => Arc::from(&items[..]),
        })
    }
}

/// A read-only list: exact length, no spare capacity, 16 bytes.
impl<T: Decode> Decode for Box<[T]> {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        Vec::<T>::decode(r).map(Vec::into_boxed_slice)
    }
}

/// A MessagePack string, inline when it fits; nil is "".
impl Decode for InlineStr {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        if r.try_nil()? {
            return Ok(Self::default());
        }
        r.read_str().map(Self::from)
    }
}

/// A string header is raw UTF-8.
impl HeaderValue for IStr {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        std::str::from_utf8(b)
            .map(IStr::from)
            .map_err(|e| Error::new(format!("header is not UTF-8: {e}")))
    }
}

impl HeaderValue for Arc<str> {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        IStr::from_header(b).map(|s| s.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{decode, decode_with};

    #[test]
    fn an_interner_shares_equal_strings() {
        let mut i = Interner::new();
        let a: IStr = decode_with(&[0xa3, b'E', b'U', b'R'], &mut i).unwrap();
        let b: IStr = decode_with(&[0xa3, b'E', b'U', b'R'], &mut i).unwrap();
        assert!(a.ptr_eq(&b));
        assert_eq!(a, "EUR");
        assert_eq!(size_of::<IStr>(), 16);
        // Without one, a string is still an IStr, just not shared.
        let c: IStr = decode(&[0xa3, b'E', b'U', b'R']).unwrap();
        assert!(!a.ptr_eq(&c));
        let nil: IStr = decode(&[0xc0]).unwrap();
        assert_eq!(nil, "");
    }

    #[test]
    fn long_strings_are_not_looked_up() {
        let mut i = Interner::new();
        let long = "x".repeat(MAX_STR + 1);
        assert!(!i.str(&long).ptr_eq(&i.str(&long)));
    }

    #[test]
    fn unused_strings_are_dropped() {
        let mut i = Interner::new();
        let kept = i.str("kept");
        for n in 0..(8 * MIN_PRUNE) {
            drop(i.str(&format!("transient-{n}")));
        }
        assert!(i.counts().0 < 2 * MIN_PRUNE, "holds {}", i.counts().0);
        assert!(kept.ptr_eq(&i.str("kept")));
    }

    #[test]
    fn an_interner_shares_equal_lists() {
        let mut i = Interner::new();
        let b = [0x92, 0xa1, b'a', 0xa1, b'b'];
        let x: IList = decode_with(&b, &mut i).unwrap();
        let y: IList = decode_with(&b, &mut i).unwrap();
        assert!(Arc::ptr_eq(&x, &y));
        assert_eq!(x.iter().map(|s| &**s).collect::<Vec<_>>(), ["a", "b"]);
        let other: IList = decode_with(&[0x91, 0xa1, b'a'], &mut i).unwrap();
        assert!(!Arc::ptr_eq(&x, &other));
        let nil: IList = decode(&[0xc0]).unwrap();
        assert!(nil.is_empty());
    }

    #[test]
    fn short_strings_stay_inline() {
        let s: InlineStr = decode(&[0xa5, b'h', b'e', b'l', b'l', b'o']).unwrap();
        assert_eq!(s, "hello");
        assert!(!s.is_heap_allocated());
    }

    #[test]
    fn boxed_slices_decode() {
        let v: Box<[i32]> = decode(&[0x93, 1, 2, 3]).unwrap();
        assert_eq!(&*v, [1, 2, 3]);
    }
}
