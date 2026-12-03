//! Plain generated types against the bytes Prague (.NET) writes. Every pair
//! in testdata/net (tools/fixtures: the fixtures in testdata read by Prague
//! and written back through its CacheSerde) decodes, and encodes back to the
//! same bytes: the value with `wire::encode`, the key with `wire::encode_key`.
//! Kafka compacts by key bytes, so a key is held to them exactly. These need
//! only the wire, so they run with default features off too.

mod contracts;

use praguedb::wire::{self, Decode, Encode};

fn fixture(dir: &str, name: &str) -> Vec<u8> {
    let path = format!("{}/testdata/net/{dir}/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Decodes `file` as a `T`, checks that it decodes back from its own
/// encoding, and returns a mismatch against Prague's bytes, if any.
fn round<T: Decode + Encode + PartialEq + std::fmt::Debug>(
    dir: &str,
    file: &str,
    enc: fn(&T) -> Vec<u8>,
) -> Option<String> {
    let net = fixture(dir, file);
    let v: T = wire::decode(&net).unwrap_or_else(|e| panic!("{dir}/{file}: {e}"));
    let rust = enc(&v);
    let back: T = wire::decode(&rust).unwrap_or_else(|e| panic!("{dir}/{file} re-encoded: {e}"));
    assert_eq!(back, v, "{dir}/{file}: decode(encode(x)) != x");
    (rust != net).then(|| format!("{dir}/{file}\n  net  {}\n  rust {}", hex(&net), hex(&rust)))
}

macro_rules! pair {
    ($k:ty, $v:ty, $dir:literal, $name:literal) => {
        [
            round::<$k>($dir, concat!($name, ".key"), |k| wire::encode_key(k)),
            round::<$v>($dir, concat!($name, ".value"), |v| wire::encode(v)),
        ]
    };
}

#[test]
fn every_pair_encodes_as_prague_writes_it() {
    let results = [
        pair!(i64, contracts::catalog::ActInfo, "catalog", "act-full"),
        pair!(i64, contracts::catalog::ActInfo, "catalog", "act-sparse"),
        pair!(
            contracts::catalog::MappingKey,
            contracts::catalog::ActMappingInfo,
            "catalog",
            "act-mapping"
        ),
        pair!(
            i32,
            contracts::catalog::CountryInfo,
            "catalog",
            "country-grouping"
        ),
        pair!(i32, contracts::catalog::CountryInfo, "catalog", "country"),
        pair!(
            wire::Uuid,
            contracts::catalog::EditionInfo,
            "catalog",
            "edition"
        ),
        pair!(
            contracts::catalog::MappingKey,
            contracts::catalog::EditionMappingInfo,
            "catalog",
            "edition-mapping"
        ),
        pair!(i32, contracts::catalog::GenreInfo, "catalog", "genre"),
        pair!(
            contracts::catalog::MappingKey,
            contracts::catalog::GenreMappingInfo,
            "catalog",
            "genre-mapping"
        ),
        pair!(
            String,
            contracts::catalog::MappingRequest,
            "catalog",
            "mapping-request"
        ),
        pair!(
            i64,
            contracts::catalog::PerformerInfo,
            "catalog",
            "performer"
        ),
        pair!(
            contracts::catalog::SetKey,
            contracts::catalog::SetInfo,
            "catalog",
            "set"
        ),
        pair!(i64, contracts::catalog::ShowInfo, "catalog", "show"),
        pair!(
            contracts::catalog::MappingKey,
            contracts::catalog::ShowMappingInfo,
            "catalog",
            "show-mapping"
        ),
        pair!(i32, contracts::catalog::SourceInfo, "catalog", "source"),
        pair!(
            i64,
            contracts::catalog::TicketTypeInfo,
            "catalog",
            "ticket-type-picks"
        ),
        pair!(
            i64,
            contracts::catalog::TicketTypeInfo,
            "catalog",
            "ticket-type"
        ),
        pair!(
            i32,
            contracts::catalog::TierFamilyInfo,
            "catalog",
            "tier-family"
        ),
        pair!(wire::Uuid, contracts::catalog::TourInfo, "catalog", "tour"),
        pair!(i64, contracts::catalog::VenueInfo, "catalog", "venue"),
        pair!(
            contracts::shop::OfferKey,
            contracts::shop::Offer,
            "interop",
            "offer"
        ),
        pair!(i64, contracts::shop::Product, "interop", "product-full"),
        pair!(i64, contracts::shop::Product, "interop", "product-sparse"),
        pair!(i64, contracts::shop::Product, "interop", "product-writer"),
        pair!(
            contracts::showfeed::ShowKey,
            contracts::showfeed::SourceLiveShowInfo,
            "showfeed",
            "live-health"
        ),
        pair!(
            contracts::showfeed::ShowKey,
            contracts::showfeed::SourceLiveShowInfo,
            "showfeed",
            "live-show"
        ),
        pair!(
            contracts::showfeed::ShowKey,
            contracts::showfeed::SourceShowInfo,
            "showfeed",
            "show"
        ),
        pair!(
            contracts::showfeed::TicketTypeKey,
            contracts::showfeed::SourceTicketTypeInfo,
            "showfeed",
            "ticket-type"
        ),
        pair!(
            wire::Uuid,
            contracts::tenant::BrandInfo,
            "tenant",
            "brand-alpha"
        ),
        pair!(
            i32,
            contracts::tenant::CurrencyInfo,
            "tenant",
            "currency-EUR"
        ),
        pair!(
            i32,
            contracts::tenant::CurrencyInfo,
            "tenant",
            "currency-USD"
        ),
        pair!(
            i64,
            contracts::tenant::ExchangeRate,
            "tenant",
            "exchange-rate"
        ),
        pair!(
            wire::Uuid,
            contracts::tenant::OperatorInfo,
            "tenant",
            "operator-acme"
        ),
        pair!(
            wire::Uuid,
            contracts::tenant::OperatorInfo,
            "tenant",
            "operator-zeta"
        ),
        pair!(
            contracts::tenant::PlatformSettingKey,
            contracts::tenant::PlatformSetting,
            "tenant",
            "platform-setting-acme"
        ),
        pair!(
            contracts::tenant::PlatformSettingKey,
            contracts::tenant::PlatformSetting,
            "tenant",
            "platform-setting-platform"
        ),
        pair!(
            String,
            contracts::tenant::RateProviderStatus,
            "tenant",
            "rate-provider"
        ),
        pair!(
            wire::Uuid,
            contracts::tenant::SiteInfo,
            "tenant",
            "site-alpha-com"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-bool"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-bytes"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-guid"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-int"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-json"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-nil"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-object"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-real"
        ),
        pair!(
            contracts::tenant::SettingKey,
            contracts::tenant::Setting,
            "tenant",
            "setting-string"
        ),
        pair!(
            contracts::wide::EveryKey,
            contracts::wide::Every,
            "wide",
            "every-small"
        ),
        pair!(
            contracts::wide::EveryKey,
            contracts::wide::Every,
            "wide",
            "every-max"
        ),
        pair!(
            contracts::wide::EveryKey,
            contracts::wide::Every,
            "wide",
            "every-min"
        ),
        pair!(
            contracts::wide::EveryKey,
            contracts::wide::Every,
            "wide",
            "every-default"
        ),
        pair!(i8, contracts::wide::ByI8, "wide", "by-i8-0"),
        pair!(i8, contracts::wide::ByI8, "wide", "by-i8-1"),
        pair!(i8, contracts::wide::ByI8, "wide", "by-i8-2"),
        pair!(i16, contracts::wide::ByI16, "wide", "by-i16-0"),
        pair!(i16, contracts::wide::ByI16, "wide", "by-i16-1"),
        pair!(i16, contracts::wide::ByI16, "wide", "by-i16-2"),
        pair!(i32, contracts::wide::ByI32, "wide", "by-i32-0"),
        pair!(i32, contracts::wide::ByI32, "wide", "by-i32-1"),
        pair!(i32, contracts::wide::ByI32, "wide", "by-i32-2"),
        pair!(i64, contracts::wide::ByI64, "wide", "by-i64-0"),
        pair!(i64, contracts::wide::ByI64, "wide", "by-i64-1"),
        pair!(i64, contracts::wide::ByI64, "wide", "by-i64-2"),
        pair!(u8, contracts::wide::ByU8, "wide", "by-u8-0"),
        pair!(u8, contracts::wide::ByU8, "wide", "by-u8-1"),
        pair!(u16, contracts::wide::ByU16, "wide", "by-u16-0"),
        pair!(u16, contracts::wide::ByU16, "wide", "by-u16-1"),
        pair!(u32, contracts::wide::ByU32, "wide", "by-u32-0"),
        pair!(u32, contracts::wide::ByU32, "wide", "by-u32-1"),
        pair!(u64, contracts::wide::ByU64, "wide", "by-u64-0"),
        pair!(u64, contracts::wide::ByU64, "wide", "by-u64-1"),
        pair!(
            contracts::wide::Color,
            contracts::wide::ByColor,
            "wide",
            "by-color-0"
        ),
        pair!(
            contracts::wide::Color,
            contracts::wide::ByColor,
            "wide",
            "by-color-1"
        ),
        pair!(wire::Uuid, contracts::wide::ByUuid, "wide", "by-uuid-0"),
        pair!(String, contracts::wide::ByName, "wide", "by-name-0"),
        pair!(String, contracts::wide::ByName, "wide", "by-name-1"),
        pair!(
            wire::Timestamp,
            contracts::wide::ByTime,
            "wide",
            "by-time-0"
        ),
        pair!(
            wire::Timestamp,
            contracts::wide::ByTime,
            "wide",
            "by-time-1"
        ),
        pair!(wire::Date, contracts::wide::ByDay, "wide", "by-day-0"),
        pair!(wire::Date, contracts::wide::ByDay, "wide", "by-day-1"),
    ];
    let differ: Vec<String> = results.into_iter().flatten().flatten().collect();
    assert!(
        differ.is_empty(),
        "{} encodings differ from Prague's:\n{}",
        differ.len(),
        differ.join("\n")
    );
}

#[test]
fn a_view_decodes_and_has_no_encode() {
    // A view is read, never written: it takes a table's bytes and has no
    // Encode, which the compiler holds it to.
    let p: contracts::shop::SlimProduct =
        wire::decode(&fixture("interop", "product-full.value")).unwrap();
    assert_eq!(p.id, 42);
}
