//! The interning rows, shared by the read and allocs benches.

use praguedb::wire::{self, Decode, Reader};

/// A row whose string fields mostly repeat, as reference data does.
macro_rules! row {
    ($name:ident, $s:ty) => {
        #[derive(Debug, Clone, Default)]
        #[allow(dead_code)]
        pub struct $name {
            id: i64,
            region: $s,
            currency: $s,
            status: $s,
            tags: Vec<$s>,
            name: String,
        }

        impl Decode for $name {
            fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
                let mut x = Self::default();
                let n = r.read_array_len()?;
                for i in 0..n {
                    match i {
                        0 => x.id = Decode::decode(r)?,
                        1 => x.region = Decode::decode(r)?,
                        2 => x.currency = Decode::decode(r)?,
                        3 => x.status = Decode::decode(r)?,
                        4 => x.tags = Decode::decode(r)?,
                        5 => x.name = Decode::decode(r)?,
                        _ => r.skip()?,
                    }
                }
                Ok(x)
            }
        }
    };
}
row!(RowString, String);
row!(RowIStr, wire::IStr);

/// Interned fields, an interned tag list and an inline name.
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct RowCompact {
    id: i64,
    region: wire::IStr,
    currency: wire::IStr,
    status: wire::IStr,
    tags: wire::IList,
    name: wire::InlineStr,
}

impl Decode for RowCompact {
    fn decode(r: &mut Reader<'_>) -> Result<Self, wire::Error> {
        let mut x = Self::default();
        let n = r.read_array_len()?;
        for i in 0..n {
            match i {
                0 => x.id = Decode::decode(r)?,
                1 => x.region = Decode::decode(r)?,
                2 => x.currency = Decode::decode(r)?,
                3 => x.status = Decode::decode(r)?,
                4 => x.tags = Decode::decode(r)?,
                5 => x.name = Decode::decode(r)?,
                _ => r.skip()?,
            }
        }
        Ok(x)
    }
}

pub fn encoded_row(id: i64) -> Vec<u8> {
    fn str(b: &mut Vec<u8>, s: &str) {
        b.push(0xd9);
        b.push(s.len() as u8);
        b.extend_from_slice(s.as_bytes());
    }
    let mut b = vec![0x96, 0xd3];
    b.extend(id.to_be_bytes());
    str(&mut b, &format!("region-{:02}", id % 20));
    str(
        &mut b,
        ["EUR", "USD", "GBP", "BGN", "CZK"][(id % 5) as usize],
    );
    str(&mut b, ["active", "suspended", "closed"][(id % 3) as usize]);
    b.push(0x92);
    str(&mut b, &format!("tag-{}", id % 10));
    str(&mut b, &format!("tag-{}", (id + 3) % 10));
    str(&mut b, &format!("Customer number {id}"));
    b
}
