//! Prague's MessagePack wire for Rust, and a read-side, in-memory event cache
//! fed by compacted Kafka topics written by Prague (.NET) producers: the Rust
//! sibling of prague.go.
//!
//! The crate comes in layers, each a feature:
//!
//! - [`wire`], always: the [`wire::Decode`] and [`wire::Encode`] traits and
//!   the MessagePack reader and writer behind them. With default features off
//!   it is the whole crate, on `rust_decimal` alone: what plain generated
//!   types (`praguec generate --lang rust --emit plain`) need to be read and
//!   written anywhere, Kafka or not.
//! - `cache`: the `Cache`, its secondary indexes, queries and joins.
//!   Secondary indexes are declared in code because which lookups a consumer
//!   needs is a property of the consumer, not of the data. One writer, any
//!   number of readers; a query holds a shared lock for its whole run, so a
//!   result is a consistent snapshot. Values are handed out as `Arc<V>`.
//! - `kafka` (default, with `cache`): the consumer that feeds caches from
//!   compacted topics, and what generated clients register against.
//!
//! Contracts are not hand-written: praguec compiles the producer's `.prague`
//! schema to Rust (`praguec generate --lang rust`), and the generated types
//! implement [`wire::Decode`], and `Keyed` for caches or [`wire::Encode`] in
//! plain mode.

#![forbid(unsafe_code)]

#[cfg(feature = "cache")]
mod cache;
#[cfg(feature = "cache")]
mod index;
#[cfg(feature = "cache")]
mod join;
#[cfg(feature = "cache")]
mod query;
#[cfg(feature = "cache")]
mod topic;
pub mod wire;

#[cfg(feature = "kafka")]
pub mod kafka;

#[cfg(feature = "cache")]
pub use cache::{Cache, Keyed, UpdateType};
#[cfg(feature = "cache")]
pub use index::{Lane, ManyIndex, RangeIndex, RangeLane, UniqueIndex, or};
#[cfg(feature = "cache")]
pub use join::{Many, One, join_many, join_one};
#[cfg(feature = "cache")]
pub use query::{Query, Results};
#[cfg(feature = "cache")]
pub use topic::{Topic, resolve_topic};

// The types a service shares across threads keep their auto traits: a change
// that loses one fails the build here, not in a caller.
const _: () = {
    const fn send_sync<T: Send + Sync>() {}
    send_sync::<wire::Reader<'static>>();
    #[cfg(feature = "cache")]
    send_sync::<wire::Interner>();
    #[cfg(feature = "cache")]
    send_sync::<Cache<i64, i64>>();
};

#[cfg(feature = "kafka")]
const _: () = {
    const fn send<T: Send>() {}
    send::<kafka::Consumer>();
};
