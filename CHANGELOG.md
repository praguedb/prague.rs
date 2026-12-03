# Changelog

All notable changes to this crate. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

- `wire::Encode` and `wire::Writer`: the writing side of the wire, with `wire::encode` and `wire::union_write`. praguec's plain mode (`--emit plain`) implements `Encode` for every type it generates, and now emits against this crate; the separate prague-serde crate is folded in here.
- The `cache` feature: `Cache`, its indexes, queries, joins, `Topic` and the interned strings. `kafka` turns it on, so the defaults are unchanged. With default features off the crate is the wire alone and depends only on `rust_decimal`.
- The encoder writes Prague's (.NET) bytes exactly, held to `testdata/net` (written by Prague itself, see `tools/fixtures`): `Encode::encode_wide` and `wire::encode_key` write an integer at full width where Prague's resolver does (keys, a composite key's parts, a nullable's value, a union payload), with `Writer::write_*_fixed` beneath them, and a `Timestamp` encodes as full-width `ToBinary()` with the UTC kind.
- A composite key past seven parts reads its nested rest, as C# writes an eight-or-more tuple. Generated code before this failed to decode such a key.
- A `date` outside 0001-01-01..9999-12-31 is a decode error, as it is in .NET, instead of a value that overflows when turned into a timestamp.
- `Topic`: the topic a row type arrives on. praguec implements it for every table with a topic and each view of one.
- `Consumer::cache` and `Consumer::cache_of`: the cache bound to a topic, created on the first call. A later call for the same topic returns that cache and stacks its options on the first ones, as Prague.Kafka does for a cache two registrations share. `register` with a cache already bound to its topic now does the same instead of failing. praguec's generated clients register through `cache_of`.
- `HeaderValue` for `i8`, `i16` and `u8`, as MessagePack like `u16`: code praguec generates for an enum backed by one of them reads its header through it, and did not compile.
- `Cache::many_index` and `many_index_opt`: a Many index looked up by name, added on first use, so code reaching one cache from several places builds it once.

## [0.1.0]

First release.

- `Cache<K, V>`: the latest value per key, with unique, many and range indexes declared in code; queries that intersect index lanes, filter, sort and page against one consistent snapshot; `join_one` and `join_many` across caches.
- `kafka` (default feature): feeds caches from compacted topics written by Prague (.NET) producers, with header, key and value filters, `after` handlers, and opt-in eviction on rejection or decode failure. Compression codecs and TLS are features.
- `wire`: a MessagePack reader and the `Decode` impls the code praguec generates relies on, including .NET `decimal`, `Guid`, `DateTime` and `DateOnly`.
- Interned strings, as in Prague (.NET): generated `string` members are `wire::IStr` and `list<string>` is `wire::IList`, shared through each feed's `wire::Interner`. `wire::InlineStr` keeps short strings that don't repeat inside the row.
