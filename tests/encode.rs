//! The wire's three properties, over the whole praguedb::wire surface:
//! the bytes are MessagePack-CSharp's, round-trips hold, and hostile input
//! errors instead of panicking or overflowing the stack.

use praguedb::wire::Encode;
use praguedb::wire::{
    self, Bytes, Decimal, Decode, Raw, Timestamp, Uuid, Writer, decode, encode, exact,
};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

/// An open newtype enum member, the shape praguec emits.
#[derive(Debug, PartialEq)]
struct Status(i32);
impl Decode for Status {
    fn decode(r: &mut wire::Reader<'_>) -> Result<Self, wire::Error> {
        i32::decode(r).map(Status)
    }
}
impl Encode for Status {
    fn encode(&self, w: &mut Writer) {
        self.0.encode(w);
    }
}

/// A table row, the array-of-slots shape praguec emits: two members with one
/// reserved slot between them.
#[derive(Debug, Default, PartialEq)]
struct Row {
    name: String,
    n: i64,
}
impl Decode for Row {
    fn decode(r: &mut wire::Reader<'_>) -> Result<Self, wire::Error> {
        if r.try_nil()? {
            return Ok(Row::default());
        }
        let n = r.read_array_len()?;
        let mut x = Row::default();
        for i in 0..n {
            match i {
                0 => x.name = Decode::decode(r).map_err(|e| e.at("Row", i))?,
                2 => x.n = Decode::decode(r).map_err(|e| e.at("Row", i))?,
                _ => r.skip().map_err(|e| e.at("Row", i))?,
            }
        }
        Ok(x)
    }
}
impl Encode for Row {
    fn encode(&self, w: &mut Writer) {
        // Every slot is written: the reserved one as nil, so a reader sees a
        // value where it expects one.
        w.write_array_len(3);
        self.name.encode(w);
        w.write_nil();
        self.n.encode(w);
    }
}

#[test]
fn canonical_bytes_match_messagepack_csharp() {
    // Integers: fixnum and the narrowest wider form, one per rung.
    assert_eq!(encode(&42_i64), hex("2a"));
    assert_eq!(encode(&(-1_i64)), hex("ff"));
    assert_eq!(encode(&130_i64), hex("cc82"));
    assert_eq!(encode(&(-129_i64)), hex("d1ff7f"));
    assert_eq!(encode(&(5_000_000_000_i64)), hex("cf000000012a05f200"));
    // Doubles are always float64.
    assert_eq!(encode(&1.5_f64), hex("cb3ff8000000000000"));
    // A string is fixstr when short.
    assert_eq!(encode("hello"), hex("a568656c6c6f"));
    // true / false / nil.
    assert_eq!(encode(&true), hex("c3"));
    assert_eq!(encode(&false), hex("c2"));
    assert_eq!(encode(&Option::<i64>::None), hex("c0"));
    // Decimal is the invariant-culture string, scale included.
    let d: Decimal = "12.3400".parse().unwrap();
    assert_eq!(encode(&d), hex("a731322e33343030"));
    // A date is its day number; 1994-05-17 is day 728064, a uint32 on the wire.
    let d = praguedb::wire::Date::new(1994, 5, 17);
    assert_eq!(encode(&d), hex("ce000b1c00"));
    assert_eq!(
        decode::<praguedb::wire::Date>(&hex("ce000b1c00")).unwrap(),
        d
    );
    // A timestamp is ToBinary() at full width, with the UTC kind:
    // 2026-01-01T00:00:00Z. Tick 0 is default(DateTime), which has no kind.
    let t = Timestamp::from_civil(2026, 1, 1, 0, 0, 0);
    let b = encode(&t);
    let mut want = vec![0xd3];
    want.extend_from_slice(&(t.0 | 0x4000_0000_0000_0000).to_be_bytes());
    assert_eq!(b, want);
    assert_eq!(decode::<Timestamp>(&b).unwrap(), t);
    assert_eq!(encode(&Timestamp::default()), hex("d30000000000000000"));
    // Where Prague's resolver reaches an integer it is full width: a key, a
    // nullable's value.
    assert_eq!(wire::encode_key(&42_i64), hex("d3000000000000002a"));
    assert_eq!(wire::encode_key(&44_i32), hex("d20000002c"));
    assert_eq!(wire::encode_key(&2_u16), hex("cd0002"));
    assert_eq!(encode(&Some(7_i32)), hex("d200000007"));
    assert_eq!(encode(&vec![Some(1_i16)]), hex("91d10001"));
    assert_eq!(encode(&vec![1_i32]), hex("9101"));

    // A uuid is its 36-character string, d9 24 prefix.
    let u = Uuid::parse("123e4567-e89b-12d3-a456-426614174000").unwrap();
    let mut want = vec![0xd9, 36];
    want.extend(u.to_string().as_bytes());
    assert_eq!(encode(&u), want);
    assert_eq!(decode::<Uuid>(&want).unwrap(), u);

    // A uuid [bin] member: bin 16 in Guid.ToByteArray() order reads to the
    // same Uuid the string form names, and a bin that is not 16 bytes errors.
    let mut bin = vec![0xc4, 16];
    bin.extend(u.to_dotnet());
    assert_eq!(decode::<Uuid>(&bin).unwrap(), u);
    let mut bin = vec![0xc4, 15];
    bin.extend(&u.to_dotnet()[..15]);
    assert!(decode::<Uuid>(&bin).is_err());

    // bytes is bin.
    assert_eq!(encode(&Bytes(vec![1, 2, 3])), hex("c403010203"));

    // A union is [kind, payload]: the frame written, the payload next.
    let mut w = Writer::new();
    wire::union_write(&mut w, 1);
    300_i64.encode(&mut w);
    let frame = w.into_bytes();
    assert_eq!(&frame[..3], &hex("9201cd012c")[..3]);
    let mut r = wire::Reader::new(&frame);
    let (kind, n) = wire::union_begin(&mut r, "Value").unwrap();
    assert_eq!((kind, n), (1, 2));
    assert_eq!(i64::decode(&mut r).unwrap(), 300);
    wire::union_end(&mut r, n).unwrap();
    assert!(r.is_empty());
}

#[test]
fn array_slots_skip_reserved_and_unknown() {
    // Slot 1 is reserved: whatever sits there decodes as a skip, not an error.
    let b = hex("9301c3c2"); // [1, true, false] to a reader wanting slots 0 and 2
    let mut r = wire::Reader::new(&b);
    assert_eq!(r.read_array_len().unwrap(), 3);
    r.skip().unwrap();
    r.skip().unwrap();
    assert!(!bool::decode(&mut r).unwrap());

    // The Row shape over a producer that filled slot 1 and wrote an extra
    // slot 3: [name, nil, n, extra].
    let b = hex("94a467756c61c0ce000002262a");
    let row = decode::<Row>(&b).unwrap();
    assert_eq!(row.name, "gula");
    assert_eq!(row.n, 550);
    // The same shape over a kind-flagged nil whole value is the default.
    assert_eq!(decode::<Row>(&[0xc0]).unwrap(), Row::default());
}

#[test]
fn round_trips() {
    assert_eq!(decode::<i64>(&encode(&42_i64)).unwrap(), 42);
    assert_eq!(decode::<i64>(&encode(&i64::MIN)).unwrap(), i64::MIN);
    assert_eq!(decode::<String>(&encode(&"hi".to_string())).unwrap(), "hi");
    assert_eq!(
        decode::<Vec<Vec<i32>>>(&encode(&vec![vec![1_i32], vec![2, 3]])).unwrap(),
        vec![vec![1], vec![2, 3]]
    );
    assert_eq!(
        decode::<Vec<Option<String>>>(&encode(&vec![Some("a".to_string()), None])).unwrap(),
        vec![Some("a".into()), None]
    );
    let ts = Timestamp::from_civil(2026, 1, 1, 12, 30, 0);
    assert_eq!(
        decode::<Option<Vec<Timestamp>>>(&encode(&Some(vec![ts]))).unwrap(),
        Some(vec![ts])
    );
    assert_eq!(decode::<Status>(&encode(&Status(1))).unwrap(), Status(1));
    assert_eq!(decode::<Vec<i64>>(&[0xc0]).unwrap(), Vec::<i64>::new());

    // Raw keeps bytes as written, nested arrays included, and encodes them
    // back byte for byte.
    let b = hex("92cd010001"); // [256, 1] as one value
    let raw = decode::<Raw>(&b).unwrap();
    assert_eq!(raw.0, b);
    assert_eq!(encode(&raw), b);

    // Raw as a union's fallback payload: kind in, kind and bytes out.
    let mut b = vec![0x92];
    b.extend(encode(&7_i32));
    b.extend(hex("a161")); // "a"
    let mut r = wire::Reader::new(&b);
    let (kind, n) = wire::union_begin(&mut r, "V").unwrap();
    assert_eq!(kind, 7);
    let payload = Raw::decode(&mut r).unwrap();
    wire::union_end(&mut r, n).unwrap();
    assert!(r.is_empty());
    assert_eq!(payload.0, hex("a161"));

    // Decimals keep their scale across a round-trip.
    for s in ["12.3400", "0.0001", "-0.5", "7", "0"] {
        let d: Decimal = s.parse().unwrap();
        let rt = decode::<Decimal>(&encode(&d)).unwrap();
        assert_eq!(rt, d, "decimal {s}");
        assert_eq!(rt.to_string(), d.to_string(), "scale of {s}");
    }
}

#[test]
fn the_integer_ladder() {
    // Magnitude, not width: every encoding of 300 reads as 300 at every
    // width that holds it, and a width that does not hold it errors rather
    // than truncates.
    let b = [0xcd, 0x01, 0x2c]; // uint16 form of 300
    assert_eq!(decode::<u32>(&b).unwrap(), 300);
    assert_eq!(decode::<i64>(&b).unwrap(), 300);
    assert_eq!(decode::<u16>(&b).unwrap(), 300);
    assert_eq!(decode::<i16>(&b).unwrap(), 300);
    assert_eq!(encode(&300_u16), b);
    assert_eq!(encode(&300_i16), b);

    // 100_000 fits a u32 and nothing narrower.
    let b = [0xce, 0x00, 0x01, 0x86, 0xa0];
    assert_eq!(decode::<u32>(&b).unwrap(), 100_000);
    assert!(decode::<u16>(&b).is_err());
    assert!(decode::<i16>(&b).is_err());

    // Past i64::MAX: the uint64 forms are why read_u64 exists.
    let big: u64 = (1u64 << 63) + 1;
    let mut b = vec![0xcf];
    b.extend(big.to_be_bytes());
    assert_eq!(decode::<u64>(&b).unwrap(), big);
    assert!(decode::<i64>(&b).is_err());
    assert_eq!(encode(&big), b);

    // A negative form under an unsigned member is refused, not wrapped.
    assert!(decode::<u8>(&[0xe3]).is_err());
    assert!(decode::<u16>(&[0xd1, 0xff, 0xff]).is_err());

    // Nil is the default, same as every scalar.
    assert_eq!(decode::<u16>(&[0xc0]).unwrap(), 0);
    assert_eq!(decode::<i8>(&[0x7f]).unwrap(), 127);
    assert_eq!(encode(&0_u16), [0x00]);
    assert_eq!(encode(&(-1_i8)), [0xff]);
}

#[test]
fn hostile_input_errors_never_panics() {
    let good = encode(&"hello".to_string());
    // Truncated at every prefix: an error, not a panic.
    for n in 0..good.len() {
        assert!(
            decode::<String>(&good[..n]).is_err(),
            "prefix of {} bytes decoded",
            n
        );
    }

    // Oversized lengths against short buffers.
    assert!(decode::<String>(&[0xd9, 0xff]).is_err());
    assert!(decode::<Bytes>(&[0xc6, 0xff, 0xff, 0xff, 0xff]).is_err());
    assert!(decode::<Vec<i64>>(&hex("dd00100000")).is_err());

    // A day number outside DateTime's range is an error, not a Date whose
    // to_timestamp overflows.
    assert!(decode::<praguedb::wire::Date>(&hex("ce7fffffff")).is_err());
    assert!(decode::<praguedb::wire::Date>(&hex("d0ff")).is_err());

    // 0xc1 is MessagePack's reserved marker; nothing accepts it.
    assert!(decode::<i64>(&[0xc1]).is_err());
    assert!(decode::<Vec<i64>>(&[0x91, 0xc1]).is_err());

    // exact rejects trailing bytes where plain decode ignores them.
    assert!(decode::<i64>(&hex("2a2b")).is_ok());
    assert!(exact::<i64>(&hex("2a2b")).is_err());

    // A hundred thousand nested arrays skip without overflowing the stack:
    // skip's pending counter is iterative.
    let mut w = Writer::new();
    for _ in 0..100_000 {
        w.write_array_len(1);
    }
    w.write_nil();
    let b = w.into_bytes();
    let mut r = wire::Reader::new(&b);
    r.skip().unwrap();
    assert!(r.is_empty());
}
