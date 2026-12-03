//! A MessagePack reader over a byte slice: just what decoding Prague's wire
//! needs, borrowing strings and binaries from the input.

use super::Error;
#[cfg(feature = "cache")]
use super::Interner;

/// Reads MessagePack values one after another from a slice.
#[derive(Debug)]
pub struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
    #[cfg(feature = "cache")]
    interner: Option<&'a mut Interner>,
}

/// What kind of value comes next, as far as a decoder that dispatches on it
/// cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Nil,
    Bool,
    Int,
    Float,
    Str,
    Bin,
    Array,
    Map,
    Ext,
}

impl<'a> Reader<'a> {
    #[inline]
    pub fn new(buf: &'a [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            #[cfg(feature = "cache")]
            interner: None,
        }
    }

    #[cfg(feature = "cache")]
    /// A reader whose shared-string decoders ([`crate::wire::IStr`],
    /// [`crate::wire::IList`]) share equal values through `interner`.
    #[inline]
    pub fn with_interner(buf: &'a [u8], interner: &'a mut Interner) -> Self {
        Self {
            buf,
            pos: 0,
            interner: Some(interner),
        }
    }

    #[cfg(feature = "cache")]
    /// The interner this reader shares strings through, if any.
    #[inline]
    pub fn interner(&mut self) -> Option<&mut Interner> {
        self.interner.as_deref_mut()
    }

    /// The bytes not read yet.
    #[inline]
    pub fn remaining(&self) -> &'a [u8] {
        &self.buf[self.pos..]
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.pos >= self.buf.len()
    }

    #[cold]
    #[inline(never)]
    fn eof() -> Error {
        Error::new("unexpected end of input")
    }

    #[cold]
    #[inline(never)]
    fn overflow(v: i128, ty: &'static str) -> Error {
        Error::new(format!("integer {v} overflows {ty}"))
    }

    #[cold]
    #[inline(never)]
    fn negative(v: i64) -> Error {
        Error::new(format!("integer {v} is negative, and u64 holds none"))
    }

    #[cold]
    #[inline(never)]
    fn bad_marker(c: u8) -> Error {
        Error::new(format!("invalid MessagePack marker {c:#04x}"))
    }

    #[cold]
    #[inline(never)]
    fn not_utf8(e: std::str::Utf8Error) -> Error {
        Error::new(format!("string is not UTF-8: {e}"))
    }

    /// `a + b`, or the end-of-input error a length that large means.
    #[inline]
    fn add(a: usize, b: usize) -> Result<usize, Error> {
        a.checked_add(b).ok_or_else(Self::eof)
    }

    #[inline]
    pub fn peek(&self) -> Result<u8, Error> {
        self.buf.get(self.pos).copied().ok_or_else(Self::eof)
    }

    /// The kind of the next value.
    #[inline]
    pub fn peek_kind(&self) -> Result<Kind, Error> {
        Ok(match self.peek()? {
            0xc0 => Kind::Nil,
            0xc2 | 0xc3 => Kind::Bool,
            0x00..=0x7f | 0xe0..=0xff | 0xcc..=0xd3 => Kind::Int,
            0xca | 0xcb => Kind::Float,
            0xa0..=0xbf | 0xd9..=0xdb => Kind::Str,
            0xc4..=0xc6 => Kind::Bin,
            0x90..=0x9f | 0xdc | 0xdd => Kind::Array,
            0x80..=0x8f | 0xde | 0xdf => Kind::Map,
            0xc7..=0xc9 | 0xd4..=0xd8 => Kind::Ext,
            c => return Err(Self::bad_marker(c)),
        })
    }

    #[inline]
    fn byte(&mut self) -> Result<u8, Error> {
        let b = self.peek()?;
        self.pos += 1;
        Ok(b)
    }

    #[inline]
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.buf.len())
            .ok_or_else(Self::eof)?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    #[inline]
    fn be<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        Ok(self.take(N)?.try_into().expect("take returns N bytes"))
    }

    #[inline]
    fn len8(&mut self) -> Result<usize, Error> {
        Ok(self.byte()? as usize)
    }
    #[inline]
    fn len16(&mut self) -> Result<usize, Error> {
        Ok(u16::from_be_bytes(self.be()?) as usize)
    }
    #[inline]
    fn len32(&mut self) -> Result<usize, Error> {
        Ok(u32::from_be_bytes(self.be()?) as usize)
    }

    /// Consumes a nil and reports true, or leaves anything else unread.
    #[inline]
    pub fn try_nil(&mut self) -> Result<bool, Error> {
        if self.peek()? == 0xc0 {
            self.pos += 1;
            return Ok(true);
        }
        Ok(false)
    }

    #[inline]
    pub fn read_bool(&mut self) -> Result<bool, Error> {
        match self.byte()? {
            0xc2 => Ok(false),
            0xc3 => Ok(true),
            c => Err(Error::unexpected("a bool", c)),
        }
    }

    /// Any MessagePack integer that fits an i64.
    #[inline]
    pub fn read_i64(&mut self) -> Result<i64, Error> {
        let c = self.byte()?;
        Ok(match c {
            0x00..=0x7f => i64::from(c),
            0xe0..=0xff => i64::from(c as i8),
            0xcc => i64::from(self.byte()?),
            0xcd => i64::from(u16::from_be_bytes(self.be()?)),
            0xce => i64::from(u32::from_be_bytes(self.be()?)),
            0xcf => {
                let v = u64::from_be_bytes(self.be()?);
                i64::try_from(v).map_err(|_| Self::overflow(v.into(), "i64"))?
            }
            0xd0 => i64::from(self.byte()? as i8),
            0xd1 => i64::from(i16::from_be_bytes(self.be()?)),
            0xd2 => i64::from(i32::from_be_bytes(self.be()?)),
            0xd3 => i64::from_be_bytes(self.be()?),
            c => return Err(Error::unexpected("an integer", c)),
        })
    }

    /// Any MessagePack integer that fits an i32.
    #[inline]
    pub fn read_i32(&mut self) -> Result<i32, Error> {
        let v = self.read_i64()?;
        i32::try_from(v).map_err(|_| Self::overflow(v.into(), "i32"))
    }

    /// Any MessagePack integer that fits an i16 or an i8.
    #[inline]
    pub fn read_i16(&mut self) -> Result<i16, Error> {
        let v = self.read_i64()?;
        i16::try_from(v).map_err(|_| Self::overflow(v.into(), "i16"))
    }

    #[inline]
    pub fn read_i8(&mut self) -> Result<i8, Error> {
        let v = self.read_i64()?;
        i8::try_from(v).map_err(|_| Self::overflow(v.into(), "i8"))
    }

    /// Any MessagePack integer, however wide: the one reader a `uint64`
    /// member has, since a value past `i64::MAX` is a legal wire value. A
    /// negative form is refused, not truncated.
    #[inline]
    pub fn read_u64(&mut self) -> Result<u64, Error> {
        let c = self.byte()?;
        Ok(match c {
            0x00..=0x7f => u64::from(c),
            0xcc => u64::from(self.byte()?),
            0xcd => u64::from(u16::from_be_bytes(self.be()?)),
            0xce => u64::from(u32::from_be_bytes(self.be()?)),
            0xcf => u64::from_be_bytes(self.be()?),
            0xd0..=0xd3 | 0xe0..=0xff => {
                let v = match c {
                    0xe0..=0xff => i64::from(c as i8),
                    0xd0 => i64::from(self.byte()? as i8),
                    0xd1 => i64::from(i16::from_be_bytes(self.be()?)),
                    0xd2 => i64::from(i32::from_be_bytes(self.be()?)),
                    _ => i64::from_be_bytes(self.be()?),
                };
                u64::try_from(v).map_err(|_| Self::negative(v))?
            }
            c => return Err(Error::unexpected("an integer", c)),
        })
    }

    /// Any MessagePack integer that fits a u32, a u16 or a u8.
    #[inline]
    pub fn read_u32(&mut self) -> Result<u32, Error> {
        let v = self.read_u64()?;
        u32::try_from(v).map_err(|_| Self::overflow(v.into(), "u32"))
    }

    #[inline]
    pub fn read_u16(&mut self) -> Result<u16, Error> {
        let v = self.read_u64()?;
        u16::try_from(v).map_err(|_| Self::overflow(v.into(), "u16"))
    }

    #[inline]
    pub fn read_u8(&mut self) -> Result<u8, Error> {
        let v = self.read_u64()?;
        u8::try_from(v).map_err(|_| Self::overflow(v.into(), "u8"))
    }

    /// A float32, a float64, or an integer.
    #[inline]
    pub fn read_f64(&mut self) -> Result<f64, Error> {
        match self.peek()? {
            0xca => {
                self.pos += 1;
                Ok(f64::from(f32::from_be_bytes(self.be()?)))
            }
            0xcb => {
                self.pos += 1;
                Ok(f64::from_be_bytes(self.be()?))
            }
            _ => self.read_i64().map(|v| v as f64),
        }
    }

    #[inline]
    pub fn read_str(&mut self) -> Result<&'a str, Error> {
        let c = self.byte()?;
        let n = match c {
            0xa0..=0xbf => (c & 0x1f) as usize,
            0xd9 => self.len8()?,
            0xda => self.len16()?,
            0xdb => self.len32()?,
            c => return Err(Error::unexpected("a string", c)),
        };
        std::str::from_utf8(self.take(n)?).map_err(Self::not_utf8)
    }

    #[inline]
    pub fn read_bin(&mut self) -> Result<&'a [u8], Error> {
        let c = self.byte()?;
        let n = match c {
            0xc4 => self.len8()?,
            0xc5 => self.len16()?,
            0xc6 => self.len32()?,
            c => return Err(Error::unexpected("binary", c)),
        };
        self.take(n)
    }

    /// An extension's type and payload.
    #[inline]
    pub fn read_ext(&mut self) -> Result<(i8, &'a [u8]), Error> {
        let c = self.byte()?;
        let n = match c {
            0xd4 => 1,
            0xd5 => 2,
            0xd6 => 4,
            0xd7 => 8,
            0xd8 => 16,
            0xc7 => self.len8()?,
            0xc8 => self.len16()?,
            0xc9 => self.len32()?,
            c => return Err(Error::unexpected("an extension", c)),
        };
        let ty = self.byte()? as i8;
        Ok((ty, self.take(n)?))
    }

    #[inline]
    pub fn read_array_len(&mut self) -> Result<usize, Error> {
        let c = self.byte()?;
        match c {
            0x90..=0x9f => Ok((c & 0x0f) as usize),
            0xdc => self.len16(),
            0xdd => self.len32(),
            c => Err(Error::unexpected("an array", c)),
        }
    }

    #[inline]
    pub fn read_map_len(&mut self) -> Result<usize, Error> {
        let c = self.byte()?;
        match c {
            0x80..=0x8f => Ok((c & 0x0f) as usize),
            0xde => self.len16(),
            0xdf => self.len32(),
            c => Err(Error::unexpected("a map", c)),
        }
    }

    /// Skips one value, whatever it is, nested values included.
    pub fn skip(&mut self) -> Result<(), Error> {
        // Values still to skip; iterative, so hostile nesting cannot overflow
        // the stack.
        let mut pending: usize = 1;
        while pending > 0 {
            pending -= 1;
            let c = self.byte()?;
            let skip = match c {
                0x00..=0x7f | 0xe0..=0xff | 0xc0 | 0xc2 | 0xc3 => 0,
                0xcc | 0xd0 => 1,
                0xcd | 0xd1 => 2,
                0xce | 0xd2 | 0xca => 4,
                0xcf | 0xd3 | 0xcb => 8,
                0xa0..=0xbf => (c & 0x1f) as usize,
                0xd9 | 0xc4 => self.len8()?,
                0xda | 0xc5 => self.len16()?,
                0xdb | 0xc6 => self.len32()?,
                0xd4 => 2,
                0xd5 => 3,
                0xd6 => 5,
                0xd7 => 9,
                0xd8 => 17,
                // Checked: on a 32-bit target a hostile length overflows.
                0xc7 => self.len8()? + 1,
                0xc8 => self.len16()? + 1,
                0xc9 => Self::add(self.len32()?, 1)?,
                0x90..=0x9f => {
                    pending = Self::add(pending, (c & 0x0f) as usize)?;
                    0
                }
                0xdc => {
                    pending = Self::add(pending, self.len16()?)?;
                    0
                }
                0xdd => {
                    pending = Self::add(pending, self.len32()?)?;
                    0
                }
                0x80..=0x8f => {
                    pending = Self::add(pending, 2 * (c & 0x0f) as usize)?;
                    0
                }
                0xde => {
                    pending = Self::add(pending, 2 * self.len16()?)?;
                    0
                }
                0xdf => {
                    let n = self.len32()?.checked_mul(2).ok_or_else(Self::eof)?;
                    pending = Self::add(pending, n)?;
                    0
                }
                c => return Err(Self::bad_marker(c)),
            };
            self.take(skip)?;
        }
        Ok(())
    }

    /// The next value's bytes, undecoded.
    pub fn read_raw(&mut self) -> Result<&'a [u8], Error> {
        let start = self.pos;
        self.skip()?;
        Ok(&self.buf[start..self.pos])
    }
}
