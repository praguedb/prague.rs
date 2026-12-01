# Changelog

All notable changes to this crate. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

First release.

- `Cache<K, V>`: the latest value per key, with unique, many and range indexes declared in code; queries that intersect index lanes, filter, sort and page against one consistent snapshot; `join_one` and `join_many` across caches.
- `kafka` (default feature): feeds caches from compacted topics written by Prague (.NET) producers, with header, key and value filters, `after` handlers, and opt-in eviction on rejection or decode failure. Compression codecs and TLS are features.
- `wire`: a MessagePack reader and the `Decode` impls the code praguec generates relies on, including .NET `decimal`, `Guid`, `DateTime` and `DateOnly`.
- Interned strings, as in Prague (.NET): generated `string` members are `wire::IStr` and `list<string>` is `wire::IList`, shared through each feed's `wire::Interner`. `wire::InlineStr` keeps short strings that don't repeat inside the row.
