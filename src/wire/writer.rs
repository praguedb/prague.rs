//! A MessagePack writer into a growable buffer: the writing counterpart of the
//! [`Reader`](super::Reader), encoding integers in their smallest form the way
//! MessagePack-CSharp does.

/// Writes MessagePack values one after another into a growable buffer. Every
/// method is infallible: growing the buffer aborts on allocation failure, so
/// there is nothing to report, and a malformed length cannot arise because the
/// caller supplies the value, not the length.
#[derive(Debug, Clone, Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(n: usize) -> Self {
        Self {
            buf: Vec::with_capacity(n),
        }
    }

    /// The bytes written so far.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Discards what has been written, keeping the capacity.
    pub fn clear(&mut self) {
        self.buf.clear();
    }

    pub(crate) fn put(&mut self, b: u8) {
        self.buf.push(b);
    }

    pub(crate) fn put_slice(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    fn put_len(&mut self, n: usize) {
        match n {
            0..=0xff => self.put(n as u8),
            0x100..=0xff_ff => self.put_slice(&(n as u16).to_be_bytes()),
            n => self.put_slice(&(n as u32).to_be_bytes()),
        }
    }

    pub fn write_nil(&mut self) {
        self.put(0xc0);
    }

    pub fn write_bool(&mut self, v: bool) {
        self.put(if v { 0xc3 } else { 0xc2 });
    }

    /// The smallest integer form that holds `v`, MessagePack-CSharp's choice:
    /// a positive-fixnum or negative-fixnum byte when it fits, then the
    /// unsigned or signed family's narrowest width.
    pub fn write_i64(&mut self, v: i64) {
        match v {
            -32..=127 => self.put(v as u8),
            128..=255 => {
                self.put(0xcc);
                self.put(v as u8);
            }
            -128..=-33 => {
                self.put(0xd0);
                self.put(v as u8);
            }
            256..=0xff_ff => {
                self.put(0xcd);
                self.put_slice(&(v as u16).to_be_bytes());
            }
            -0x80_00..=-129 => {
                self.put(0xd1);
                self.put_slice(&(v as i16).to_be_bytes());
            }
            0x1_00_00..=0xff_ff_ff_ff => {
                self.put(0xce);
                self.put_slice(&(v as u32).to_be_bytes());
            }
            -0x80_00_00_00..=-0x80_01 => {
                self.put(0xd2);
                self.put_slice(&(v as i32).to_be_bytes());
            }
            v if v >= 0 => {
                self.put(0xcf);
                self.put_slice(&(v as u64).to_be_bytes());
            }
            v => {
                self.put(0xd3);
                self.put_slice(&v.to_be_bytes());
            }
        }
    }

    /// The integers at their full width, whatever the value: the form Prague
    /// (.NET) writes where MessagePack-CSharp's resolver reaches a primitive,
    /// which is a Kafka key, a key tuple's part and a `Nullable<T>`'s value.
    pub fn write_i8_fixed(&mut self, v: i8) {
        self.put(0xd0);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_i16_fixed(&mut self, v: i16) {
        self.put(0xd1);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_i32_fixed(&mut self, v: i32) {
        self.put(0xd2);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_i64_fixed(&mut self, v: i64) {
        self.put(0xd3);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_u8_fixed(&mut self, v: u8) {
        self.put(0xcc);
        self.put(v);
    }

    pub fn write_u16_fixed(&mut self, v: u16) {
        self.put(0xcd);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_u32_fixed(&mut self, v: u32) {
        self.put(0xce);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_u64_fixed(&mut self, v: u64) {
        self.put(0xcf);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_i32(&mut self, v: i32) {
        self.write_i64(i64::from(v));
    }

    /// The smallest unsigned form that holds `v`, reaching past `i64`'s range.
    pub fn write_u64(&mut self, v: u64) {
        match v {
            0..=127 => self.put(v as u8),
            128..=255 => {
                self.put(0xcc);
                self.put(v as u8);
            }
            256..=0xff_ff => {
                self.put(0xcd);
                self.put_slice(&(v as u16).to_be_bytes());
            }
            0x1_00_00..=0xff_ff_ff_ff => {
                self.put(0xce);
                self.put_slice(&(v as u32).to_be_bytes());
            }
            v => {
                self.put(0xcf);
                self.put_slice(&v.to_be_bytes());
            }
        }
    }

    /// A float64, always in the float64 form: doubles are not widened to
    /// integers, so a reader that accepts integers for floats still sees a
    /// double.
    pub fn write_f64(&mut self, v: f64) {
        self.put(0xcb);
        self.put_slice(&v.to_be_bytes());
    }

    /// A float32, in the float32 form.
    pub fn write_f32(&mut self, v: f32) {
        self.put(0xca);
        self.put_slice(&v.to_be_bytes());
    }

    pub fn write_str(&mut self, s: &str) {
        self.write_str_len(s.len());
        self.put_slice(s.as_bytes());
    }

    /// A string header for `n` bytes; the caller writes them next.
    pub fn write_str_len(&mut self, n: usize) {
        match n {
            0..=31 => self.put(0xa0 | n as u8),
            n => {
                self.put(0xd9 + width_of(n));
                self.put_len(n);
            }
        }
    }

    pub fn write_bin(&mut self, b: &[u8]) {
        self.write_bin_len(b.len());
        self.put_slice(b);
    }

    /// A bin header for `n` bytes; the caller writes them next.
    pub fn write_bin_len(&mut self, n: usize) {
        self.put(0xc4 + width_of(n));
        self.put_len(n);
    }

    /// An extension: its type byte, then the payload.
    pub fn write_ext(&mut self, ty: i8, payload: &[u8]) {
        match payload.len() {
            n @ (1 | 2 | 4 | 8 | 16) => self.put(
                0xd4u8
                    + match n {
                        1 => 0,
                        2 => 1,
                        4 => 2,
                        8 => 3,
                        _ => 4,
                    },
            ),
            n => {
                self.put(0xc7 + width_of(n));
                self.put_len(n);
            }
        }
        self.put(ty as u8);
        self.put_slice(payload);
    }

    /// An array header for `n` elements.
    pub fn write_array_len(&mut self, n: u32) {
        match n {
            0..=15 => self.put(0x90 | n as u8),
            16..=0xff_ff => {
                self.put(0xdc);
                self.put_slice(&(n as u16).to_be_bytes());
            }
            n => {
                self.put(0xdd);
                self.put_slice(&n.to_be_bytes());
            }
        }
    }

    /// A map header for `n` key-value pairs.
    pub fn write_map_len(&mut self, n: u32) {
        match n {
            0..=15 => self.put(0x80 | n as u8),
            16..=0xff_ff => {
                self.put(0xde);
                self.put_slice(&(n as u16).to_be_bytes());
            }
            n => {
                self.put(0xdf);
                self.put_slice(&n.to_be_bytes());
            }
        }
    }

    /// One already-encoded MessagePack value, copied as written.
    pub fn write_raw(&mut self, raw: &[u8]) {
        self.put_slice(raw);
    }
}

/// Which length-family header a byte count needs: 0 for the len8 form
/// (fixstr's 31 is handled by its caller), 1 for len16, 2 for len32.
fn width_of(n: usize) -> u8 {
    match n {
        0..=0xff => 0,
        0x100..=0xff_ff => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut w = Writer::new();
        f(&mut w);
        w.into_bytes()
    }

    #[test]
    fn marker_forms() {
        assert_eq!(bytes(|w| w.write_nil()), [0xc0]);
        assert_eq!(bytes(|w| w.write_bool(true)), [0xc3]);
        assert_eq!(bytes(|w| w.write_bool(false)), [0xc2]);
        // The fixnum range and one rung of every wider form.
        assert_eq!(bytes(|w| w.write_i64(42)), [42]);
        assert_eq!(bytes(|w| w.write_i64(-1)), [0xff]);
        assert_eq!(bytes(|w| w.write_i64(130)), [0xcc, 0x82]);
        assert_eq!(bytes(|w| w.write_i64(-33)), [0xd0, 0xdf]);
        assert_eq!(bytes(|w| w.write_i64(-129)), [0xd1, 0xff, 0x7f]);
        assert_eq!(
            bytes(|w| w.write_i64(65_536)),
            [0xce, 0x00, 0x01, 0x00, 0x00]
        );
        assert_eq!(
            bytes(|w| w.write_i64(-65_537)),
            [0xd2, 0xff, 0xfe, 0xff, 0xff]
        );
        assert_eq!(
            bytes(|w| w.write_i64(i64::MAX)),
            [0xcf, 0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]
        );
        assert_eq!(
            bytes(|w| w.write_i64(i64::MIN)),
            [0xd3, 0x80, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(bytes(|w| w.write_u64(u64::MAX))[0], 0xcf);
        assert_eq!(
            bytes(|w| w.write_f64(1.5)),
            [0xcb, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(bytes(|w| w.write_f32(1.0)), [0xca, 0x3f, 0x80, 0, 0]);
    }

    #[test]
    fn string_forms() {
        assert_eq!(
            bytes(|w| w.write_str("hello")),
            [0xa5, b'h', b'e', b'l', b'l', b'o']
        );
        // 40 bytes: past fixstr's 31, so str8.
        let s = "x".repeat(40);
        assert_eq!(
            bytes(|w| w.write_str(&s)),
            [0xd9, 40]
                .into_iter()
                .chain(vec![b'x'; 40])
                .collect::<Vec<u8>>()
        );
        // 300 bytes: past str8, so str16.
        let s = "y".repeat(300);
        assert_eq!(&bytes(|w| w.write_str(&s))[..4], &[0xda, 0x01, 0x2c, b'y']);
        assert_eq!(bytes(|w| w.write_bin(&[1, 2, 3])), [0xc4, 3, 1, 2, 3]);
        assert_eq!(
            bytes(|w| w.write_ext(-1, &[0, 0, 0, 0])),
            [0xd6, 0xff, 0, 0, 0, 0]
        );
    }

    #[test]
    fn aggregate_forms() {
        assert_eq!(bytes(|w| w.write_array_len(3)), [0x93]);
        assert_eq!(bytes(|w| w.write_array_len(16)), [0xdc, 0, 16]);
        assert_eq!(bytes(|w| w.write_map_len(2)), [0x82]);
        // One already-encoded value, byte for byte.
        assert_eq!(
            bytes(|w| w.write_raw(&[0xa5, 1, 2, 3, 4, 5])),
            [0xa5, 1, 2, 3, 4, 5]
        );
    }
}
