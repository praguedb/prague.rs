//! Prague's MessagePack wire, both ways, and what praguec's Rust backend emits
//! code against: the [`Decode`] and [`Encode`] traits, the MessagePack
//! [`Reader`] and [`Writer`] they move bytes with, and the types with no
//! direct Rust equivalent on Prague's wire ([`Uuid`], [`Decimal`],
//! [`Timestamp`], [`Date`], [`Bytes`], [`Raw`]). Application code rarely
//! needs more than [`decode`] and [`encode`].
//!
//! This module is all the crate is without its `cache` and `kafka` features,
//! and all that plain generated types (`praguec --emit plain`) need.

#[cfg(feature = "cache")]
mod intern;
mod reader;
mod time;
mod types;
mod writer;

#[cfg(feature = "cache")]
pub use intern::{IList, IStr, InlineStr, Interner};
pub use reader::{Kind, Reader};
pub use rust_decimal::Decimal;
pub use time::{Date, Timestamp};
pub use types::{Bytes, Raw, Uuid};
pub use writer::Writer;

use std::fmt;

/// A value that does not decode, with where it failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    msg: String,
}

impl Error {
    #[cold]
    pub fn new(msg: impl Into<String>) -> Self {
        Self { msg: msg.into() }
    }

    #[cold]
    #[inline(never)]
    pub(crate) fn unexpected(want: &str, marker: u8) -> Self {
        Self::new(format!("expected {want}, found marker {marker:#04x}"))
    }

    /// The same error, located at slot `i` of `ty`: `Show[4]: …`.
    #[cold]
    #[inline(never)]
    #[must_use]
    pub fn at(self, ty: &str, i: usize) -> Self {
        Self::new(format!("{ty}[{i}]: {}", self.msg))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.msg)
    }
}

impl std::error::Error for Error {}

/// What a type's [`Decode::enrich`] reads from the Kafka message. A consumer
/// folds it into change detection: the same value under a new header is a
/// change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enrichment {
    pub headers: &'static [&'static str],
    pub timestamp: bool,
}

impl Enrichment {
    pub const NONE: Enrichment = Enrichment {
        headers: &[],
        timestamp: false,
    };

    pub fn is_none(&self) -> bool {
        self.headers.is_empty() && !self.timestamp
    }
}

/// What a Kafka message carries besides its key and value.
pub trait Meta {
    /// Calls `f` for every header in order, repeats included.
    fn each_header(&self, f: &mut dyn FnMut(&str, &[u8]));
    /// The message timestamp in Unix milliseconds.
    fn timestamp(&self) -> i64;
}

/// A value read from MessagePack. praguec emits it for every declaration; the
/// scalars, `Option` and `Vec` have it here.
///
/// Nil decodes as the default value for every type but `Option`, where it is
/// `None`: a C# producer writes nil for a null reference whatever the member's
/// declared presence.
pub trait Decode: Sized {
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error>;

    /// What [`enrich`](Decode::enrich) reads from the message; none unless the
    /// type has `[header]` or `[from_timestamp]` members.
    const ENRICHMENT: Enrichment = Enrichment::NONE;

    /// Writes the members Prague writes from the Kafka message. A consumer
    /// calls it after the value decodes and its value filters pass, which is
    /// Prague's order.
    fn enrich(&mut self, _m: &dyn Meta) {}
}

/// The writing counterpart of [`Decode`]. Infallible: the writer grows its
/// buffer, allocation failure aborts, and there is no malformed input on this
/// side, so there is nothing to report. `praguec` emits it for every
/// declaration in plain mode; the scalars, `Option` and `Vec` have it here.
///
/// Encoding writes what the value holds: `Option::None` is nil, every other
/// value encodes its value even when it is the default. Decode is lenient
/// where encode is literal — that is the one asymmetry between the two, and
/// both directions of it are what the producers on the other side of the wire
/// expect.
pub trait Encode {
    fn encode(&self, w: &mut Writer);

    /// Writes the value as Prague (.NET) does where MessagePack-CSharp's
    /// resolver reaches it: a Kafka key, a key tuple's part, a `Nullable<T>`'s
    /// value. Prague's resolver writes a primitive integer there at its full
    /// width (`42L` is `d3 00…2a`, not `2a`); a member written straight from
    /// its class, a list item and an enum stay compact. Everything but the
    /// integers writes as [`encode`](Encode::encode).
    fn encode_wide(&self, w: &mut Writer) {
        self.encode(w);
    }
}

/// Encoding through a reference, so `encode(&value)` needs no deref dance.
impl<T: Encode + ?Sized> Encode for &T {
    fn encode(&self, w: &mut Writer) {
        (**self).encode(w);
    }

    fn encode_wide(&self, w: &mut Writer) {
        (**self).encode_wide(w);
    }
}

/// Decodes one value from the start of `b`. Bytes after it are ignored, as
/// MessagePack-CSharp ignores them.
#[inline]
pub fn decode<T: Decode>(b: &[u8]) -> Result<T, Error> {
    T::decode(&mut Reader::new(b))
}

/// Encodes one value as the whole of the output.
pub fn encode<T: Encode + ?Sized>(v: &T) -> Vec<u8> {
    let mut w = Writer::new();
    v.encode(&mut w);
    w.into_bytes()
}

/// Encodes a Kafka message key as Prague (.NET) does: an integer key at its
/// full width (see [`Encode::encode_wide`]). Kafka compacts a topic by key
/// bytes, so a key written any other way is a different key to the topic.
pub fn encode_key<T: Encode + ?Sized>(k: &T) -> Vec<u8> {
    let mut w = Writer::new();
    k.encode_wide(&mut w);
    w.into_bytes()
}

/// [`decode`], sharing equal strings and lists through `interner`.
#[cfg(feature = "cache")]
pub fn decode_with<T: Decode>(b: &[u8], interner: &mut Interner) -> Result<T, Error> {
    T::decode(&mut Reader::with_interner(b, interner))
}

macro_rules! nil_default {
    ($r:ident) => {
        if $r.try_nil()? {
            return Ok(Default::default());
        }
    };
}

impl Decode for bool {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_bool()
    }
}

impl Decode for i32 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_i32()
    }
}

// The rest of the integer ladder, #32's widening. Same discipline as the
// widths above: nil is the default, and a value the member's width cannot
// hold is an error, not a truncation.
impl Decode for i8 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_i8()
    }
}

impl Decode for i16 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_i16()
    }
}

impl Decode for u8 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_u8()
    }
}

impl Decode for u16 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_u16()
    }
}

impl Decode for u32 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_u32()
    }
}

impl Decode for u64 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_u64()
    }
}

impl Decode for i64 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_i64()
    }
}

impl Decode for f64 {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_f64()
    }
}

impl Decode for String {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        r.read_str().map(str::to_owned)
    }
}

impl<T: Decode> Decode for Option<T> {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        if r.try_nil()? {
            return Ok(None);
        }
        T::decode(r).map(Some)
    }
}

impl<T: Decode> Decode for Vec<T> {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        let n = r.read_array_len()?;
        // A hostile length cannot reserve more than the input could hold.
        let mut out = Vec::with_capacity(n.min(r.remaining().len()));
        for i in 0..n {
            out.push(T::decode(r).map_err(|e| e.at("list", i))?);
        }
        Ok(out)
    }
}

/// MessagePack-CSharp writes System.Decimal as its invariant-culture string
/// ("12.3400"), so that is the form read and written; numeric forms are taken
/// on decode too.
impl Decode for Decimal {
    #[inline]
    fn decode(r: &mut Reader<'_>) -> Result<Self, Error> {
        nil_default!(r);
        match r.peek_kind()? {
            Kind::Str => {
                let s = r.read_str()?;
                s.parse()
                    .map_err(|e| Error::new(format!("decimal {s:?}: {e}")))
            }
            Kind::Float => {
                let f = r.read_f64()?;
                Decimal::try_from(f).map_err(|e| Error::new(format!("decimal {f}: {e}")))
            }
            _ => r.read_i64().map(Decimal::from),
        }
    }
}

impl Encode for bool {
    fn encode(&self, w: &mut Writer) {
        w.write_bool(*self);
    }
}

impl Encode for i32 {
    fn encode(&self, w: &mut Writer) {
        w.write_i32(*self);
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_i32_fixed(*self);
    }
}

impl Encode for i16 {
    fn encode(&self, w: &mut Writer) {
        w.write_i64(i64::from(*self));
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_i16_fixed(*self);
    }
}

impl Encode for i8 {
    fn encode(&self, w: &mut Writer) {
        w.write_i64(i64::from(*self));
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_i8_fixed(*self);
    }
}

// The unsigned family takes write_u64, whose smallest-form choice for these
// values is the same bytes write_i64 would give: magnitude, not width.
impl Encode for u8 {
    fn encode(&self, w: &mut Writer) {
        w.write_u64(u64::from(*self));
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_u8_fixed(*self);
    }
}

impl Encode for u16 {
    fn encode(&self, w: &mut Writer) {
        w.write_u64(u64::from(*self));
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_u16_fixed(*self);
    }
}

impl Encode for u32 {
    fn encode(&self, w: &mut Writer) {
        w.write_u64(u64::from(*self));
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_u32_fixed(*self);
    }
}

impl Encode for u64 {
    fn encode(&self, w: &mut Writer) {
        w.write_u64(*self);
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_u64_fixed(*self);
    }
}

impl Encode for i64 {
    fn encode(&self, w: &mut Writer) {
        w.write_i64(*self);
    }

    fn encode_wide(&self, w: &mut Writer) {
        w.write_i64_fixed(*self);
    }
}

impl Encode for f64 {
    fn encode(&self, w: &mut Writer) {
        w.write_f64(*self);
    }
}

impl Encode for String {
    fn encode(&self, w: &mut Writer) {
        w.write_str(self);
    }
}

impl Encode for str {
    fn encode(&self, w: &mut Writer) {
        w.write_str(self);
    }
}

impl<T: Encode> Encode for Option<T> {
    fn encode(&self, w: &mut Writer) {
        match self {
            None => w.write_nil(),
            // A Nullable<T>'s value goes through the resolver.
            Some(v) => v.encode_wide(w),
        }
    }
}

impl<T: Encode> Encode for Vec<T> {
    fn encode(&self, w: &mut Writer) {
        w.write_array_len(self.len() as u32);
        for v in self {
            v.encode(w);
        }
    }
}

impl Encode for Decimal {
    fn encode(&self, w: &mut Writer) {
        // The invariant-culture string, scale included: "12.3400" stays
        // "12.3400". One small String, not a hot-path type.
        w.write_str(&self.to_string());
    }
}

/// A Kafka header value, as Prague's `HeadersSerDe` writes it.
pub trait HeaderValue: Sized {
    fn from_header(b: &[u8]) -> Result<Self, Error>;
}

/// A string header is raw UTF-8.
impl HeaderValue for String {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        String::from_utf8(b.to_vec()).map_err(|e| Error::new(format!("header is not UTF-8: {e}")))
    }
}

/// An int32 header is 4 raw little-endian bytes (which no MessagePack integer
/// is) or exactly one MessagePack integer.
impl HeaderValue for i32 {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        if let Ok(le) = <[u8; 4]>::try_from(b) {
            return Ok(i32::from_le_bytes(le));
        }
        exact(b)
    }
}

/// An int64 header is 8 raw little-endian bytes or exactly one MessagePack
/// integer.
impl HeaderValue for i64 {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        if let Ok(le) = <[u8; 8]>::try_from(b) {
            return Ok(i64::from_le_bytes(le));
        }
        exact(b)
    }
}

/// A uint32 header follows int32's rule: 4 raw little-endian bytes (which no
/// MessagePack integer is) or exactly one MessagePack integer.
impl HeaderValue for u32 {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        if let Ok(le) = <[u8; 4]>::try_from(b) {
            return Ok(u32::from_le_bytes(le));
        }
        exact(b)
    }
}

/// A uint64 header follows int64's rule: 8 raw little-endian bytes or exactly
/// one MessagePack integer.
impl HeaderValue for u64 {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        if let Ok(le) = <[u8; 8]>::try_from(b) {
            return Ok(u64::from_le_bytes(le));
        }
        exact(b)
    }
}

/// A uint16 header is exactly one MessagePack integer, with no raw form: the
/// 4-byte and 8-byte rules rest on no MessagePack integer being 4 or 8 bytes
/// long, and the uint8 form is exactly 2, so a 2-byte header is ambiguous.
/// MessagePack only, then.
impl HeaderValue for u16 {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        exact(b)
    }
}

/// A Guid header is Guid.ToByteArray()'s 16 bytes.
impl HeaderValue for Uuid {
    fn from_header(b: &[u8]) -> Result<Self, Error> {
        Uuid::from_dotnet(b)
    }
}

macro_rules! header_by_msgpack {
    ($($t:ty),*) => {$(
        impl HeaderValue for $t {
            fn from_header(b: &[u8]) -> Result<Self, Error> {
                exact(b)
            }
        }
    )*};
}
header_by_msgpack!(bool, f64, Decimal, Timestamp, Date);
// The narrow integers are MessagePack only, as u16 is: a raw form of 1 or 2
// bytes is as long as a MessagePack integer can be, so it would be ambiguous.
// They are also the backings of narrow enums, whose header reads delegate here.
header_by_msgpack!(i8, i16, u8);

/// Decodes one MessagePack value that must be the whole of `b`.
pub fn exact<T: Decode>(b: &[u8]) -> Result<T, Error> {
    let mut r = Reader::new(b);
    let v = T::decode(&mut r)?;
    if !r.is_empty() {
        return Err(Error::new("trailing bytes after header value"));
    }
    Ok(v)
}

/// Whether a header value is MessagePack nil, which Prague's predicate filters
/// answer with their `pass_on_null`.
pub fn is_nil(b: &[u8]) -> bool {
    b == [0xc0]
}

/// Writes every occurrence of `key` that decodes into `dst`, in order, so the
/// last decodable one wins and an undecodable one is skipped: Prague's
/// enricher. A message without the header leaves `dst` as the value had it.
pub fn header<T: HeaderValue>(m: &dyn Meta, key: &str, dst: &mut T) {
    m.each_header(&mut |k, b| {
        if k == key
            && let Ok(v) = T::from_header(b)
        {
            *dst = v;
        }
    });
}

/// [`header`] for an optional member.
pub fn header_opt<T: HeaderValue>(m: &dyn Meta, key: &str, dst: &mut Option<T>) {
    m.each_header(&mut |k, b| {
        if k == key
            && let Ok(v) = T::from_header(b)
        {
            *dst = Some(v);
        }
    });
}

/// The arm of a union whose wire is `[arm, payload]`: reads the array header
/// and the arm. The caller decodes the payload and then calls [`union_end`].
pub fn union_begin(r: &mut Reader<'_>, ty: &str) -> Result<(i32, usize), Error> {
    let n = r.read_array_len()?;
    if n < 2 {
        return Err(Error::new(format!(
            "{ty} is [arm, payload]; this array has {n} elements"
        )));
    }
    Ok((r.read_i32()?, n))
}

/// Skips what a union's array holds after its payload, for a later shape.
pub fn union_end(r: &mut Reader<'_>, n: usize) -> Result<(), Error> {
    for _ in 2..n {
        r.skip()?;
    }
    Ok(())
}

/// The arm of a union on the way out: the `[arm, payload]` array header and
/// the arm. The caller writes the payload next.
pub fn union_write(w: &mut Writer, arm: i32) {
    w.write_array_len(2);
    w.write_i32(arm);
}
