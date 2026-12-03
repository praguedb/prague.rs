//! The wide schema read by a cache consumer: a composite key past seven parts,
//! which C# writes as a nested tuple.

use praguedb::Keyed;
use praguedb::wire::Uuid;

use crate::contracts::wide::{Color, Every, EveryKey};

fn decode<T: praguedb::wire::Decode>(name: &str) -> T {
    crate::decode("net/wide", name)
}

#[test]
fn a_key_past_seven_parts_reads_its_nested_rest() {
    let k: EveryKey = decode("every-small.key");
    assert_eq!((k.i64, k.i32, k.i16, k.i8), (4, 3, 2, 1));
    assert_eq!((k.u64, k.u32, k.u16), (8, 7, 6));
    // Past the seventh part: the tuple's rest.
    assert_eq!(k.u8, 5);
    assert_eq!(k.color, Color::GREEN);
    assert_eq!(&*k.name, "small");
    assert_eq!(
        k.id,
        "0b6f2a1e-5c3d-4e7f-8a9b-0c1d2e3f4a5b"
            .parse::<Uuid>()
            .unwrap()
    );

    let e: Every = decode("every-small.value");
    assert_eq!(e.cache_key(), k);
}
