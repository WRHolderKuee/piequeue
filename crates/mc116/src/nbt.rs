//! Pure Rust Vanilla Minecraft 1.16.1 binary NBT reader.
//!
//! Matches `net.minecraft.nbt.NbtIo` and `net.minecraft.nbt.TagReaders`
//! (big-endian, all 13 tag types including `LongArray`, Java Modified UTF-8
//! string decoding, and gzip decompression).

use std::collections::BTreeMap;
use std::io::Read;
use std::ops::{Deref, DerefMut};

use flate2::read::GzDecoder;

/// Maximum nesting depth matching Vanilla's `CompoundTag` / `ListTag` limit.
pub const MAX_NBT_DEPTH: usize = 512;

/// An NBT compound map preserving deterministic key order, with ergonomic typed getters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NbtCompound {
    pub entries: BTreeMap<String, Tag>,
}

impl NbtCompound {
    #[inline]
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    #[inline]
    pub fn insert(&mut self, key: impl Into<String>, value: Tag) -> Option<Tag> {
        self.entries.insert(key.into(), value)
    }

    #[inline]
    pub fn get_tag(&self, key: &str) -> Option<&Tag> {
        self.entries.get(key)
    }

    #[inline]
    pub fn get_byte(&self, key: &str) -> Option<i8> {
        self.entries.get(key)?.as_byte()
    }

    #[inline]
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get_byte(key).map(|b| b != 0)
    }

    #[inline]
    pub fn get_short(&self, key: &str) -> Option<i16> {
        self.entries.get(key)?.as_short()
    }

    #[inline]
    pub fn get_int(&self, key: &str) -> Option<i32> {
        self.entries.get(key)?.as_int()
    }

    #[inline]
    pub fn get_long(&self, key: &str) -> Option<i64> {
        self.entries.get(key)?.as_long()
    }

    #[inline]
    pub fn get_float(&self, key: &str) -> Option<f32> {
        self.entries.get(key)?.as_float()
    }

    #[inline]
    pub fn get_double(&self, key: &str) -> Option<f64> {
        self.entries.get(key)?.as_double()
    }

    #[inline]
    pub fn get_byte_array(&self, key: &str) -> Option<&[i8]> {
        self.entries.get(key)?.as_byte_array()
    }

    #[inline]
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.entries.get(key)?.as_str()
    }

    #[inline]
    pub fn get_list(&self, key: &str) -> Option<&[Tag]> {
        self.entries.get(key)?.as_list()
    }

    #[inline]
    pub fn get_compound(&self, key: &str) -> Option<&NbtCompound> {
        self.entries.get(key)?.as_compound()
    }

    #[inline]
    pub fn get_int_array(&self, key: &str) -> Option<&[i32]> {
        self.entries.get(key)?.as_int_array()
    }

    #[inline]
    pub fn get_long_array(&self, key: &str) -> Option<&[i64]> {
        self.entries.get(key)?.as_long_array()
    }
}

impl Deref for NbtCompound {
    type Target = BTreeMap<String, Tag>;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

impl DerefMut for NbtCompound {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.entries
    }
}

/// All 13 Vanilla Minecraft 1.16.1 NBT tag variants.
#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    End,
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(Vec<Tag>),
    Compound(NbtCompound),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Tag {
    #[inline]
    pub fn type_id(&self) -> u8 {
        match self {
            Tag::End => 0,
            Tag::Byte(_) => 1,
            Tag::Short(_) => 2,
            Tag::Int(_) => 3,
            Tag::Long(_) => 4,
            Tag::Float(_) => 5,
            Tag::Double(_) => 6,
            Tag::ByteArray(_) => 7,
            Tag::String(_) => 8,
            Tag::List(_) => 9,
            Tag::Compound(_) => 10,
            Tag::IntArray(_) => 11,
            Tag::LongArray(_) => 12,
        }
    }

    #[inline]
    pub fn as_byte(&self) -> Option<i8> {
        match self {
            Tag::Byte(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_short(&self) -> Option<i16> {
        match self {
            Tag::Short(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_int(&self) -> Option<i32> {
        match self {
            Tag::Int(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_long(&self) -> Option<i64> {
        match self {
            Tag::Long(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_float(&self) -> Option<f32> {
        match self {
            Tag::Float(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_double(&self) -> Option<f64> {
        match self {
            Tag::Double(v) => Some(*v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_byte_array(&self) -> Option<&[i8]> {
        match self {
            Tag::ByteArray(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Tag::String(v) => Some(v.as_str()),
            _ => None,
        }
    }

    #[inline]
    pub fn as_list(&self) -> Option<&[Tag]> {
        match self {
            Tag::List(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline]
    pub fn as_compound(&self) -> Option<&NbtCompound> {
        match self {
            Tag::Compound(v) => Some(v),
            _ => None,
        }
    }

    #[inline]
    pub fn as_int_array(&self) -> Option<&[i32]> {
        match self {
            Tag::IntArray(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    #[inline]
    pub fn as_long_array(&self) -> Option<&[i64]> {
        match self {
            Tag::LongArray(v) => Some(v.as_slice()),
            _ => None,
        }
    }
}

/// Decompress gzip-encoded NBT bytes and parse the root compound tag.
pub fn read_gzipped_nbt(bytes: &[u8]) -> Result<NbtCompound, String> {
    let mut decoder = GzDecoder::new(bytes);
    let mut decoded = Vec::new();
    decoder
        .read_to_end(&mut decoded)
        .map_err(|e| format!("gzip decompress failed: {e}"))?;
    read_nbt(&decoded)
}

/// Parse uncompressed binary NBT bytes, automatically decompressing if gzip magic is present.
pub fn read_nbt_auto(bytes: &[u8]) -> Result<NbtCompound, String> {
    if bytes.len() >= 2 && bytes[0] == 0x1F && bytes[1] == 0x8B {
        read_gzipped_nbt(bytes)
    } else {
        read_nbt(bytes)
    }
}

/// Parse uncompressed big-endian NBT bytes, returning only the root compound tag.
pub fn read_nbt(bytes: &[u8]) -> Result<NbtCompound, String> {
    let (_name, root) = read_nbt_named(bytes)?;
    Ok(root)
}

/// Parse uncompressed big-endian NBT bytes, returning `(root_name, root_compound)`.
pub fn read_nbt_named(bytes: &[u8]) -> Result<(String, NbtCompound), String> {
    let mut cursor = NbtCursor::new(bytes);
    let tag_id = cursor.read_u8()?;
    if tag_id != 10 {
        return Err(format!("Root tag must be a named compound tag (10), got {tag_id}"));
    }
    let name = cursor.read_string()?;
    let root = cursor.read_compound(0)?;
    Ok((name, root))
}

struct NbtCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> NbtCursor<'a> {
    #[inline]
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    #[inline]
    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| "NBT offset overflow".to_string())?;
        if end > self.data.len() {
            return Err(format!(
                "Unexpected EOF reading {len} bytes at offset {} (len {})",
                self.pos,
                self.data.len()
            ));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    #[inline]
    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read_bytes(1)?[0])
    }

    #[inline]
    fn read_i8(&mut self) -> Result<i8, String> {
        Ok(self.read_u8()? as i8)
    }

    #[inline]
    fn read_u16(&mut self) -> Result<u16, String> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    #[inline]
    fn read_i16(&mut self) -> Result<i16, String> {
        let b = self.read_bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    #[inline]
    fn read_i32(&mut self) -> Result<i32, String> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    fn read_i64(&mut self) -> Result<i64, String> {
        let b = self.read_bytes(8)?;
        Ok(i64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    #[inline]
    fn read_f32(&mut self) -> Result<f32, String> {
        let b = self.read_bytes(4)?;
        Ok(f32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    fn read_f64(&mut self) -> Result<f64, String> {
        let b = self.read_bytes(8)?;
        Ok(f64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_string(&mut self) -> Result<String, String> {
        let len = self.read_u16()? as usize;
        let bytes = self.read_bytes(len)?;
        decode_modified_utf8(bytes)
    }

    fn read_payload(&mut self, tag_id: u8, depth: usize) -> Result<Tag, String> {
        if depth > MAX_NBT_DEPTH {
            return Err("Tried to read NBT tag with too high complexity, depth > 512".to_string());
        }
        match tag_id {
            0 => Ok(Tag::End),
            1 => Ok(Tag::Byte(self.read_i8()?)),
            2 => Ok(Tag::Short(self.read_i16()?)),
            3 => Ok(Tag::Int(self.read_i32()?)),
            4 => Ok(Tag::Long(self.read_i64()?)),
            5 => Ok(Tag::Float(self.read_f32()?)),
            6 => Ok(Tag::Double(self.read_f64()?)),
            7 => {
                let len = self.read_i32()?;
                if len < 0 {
                    return Err(format!("Negative ByteArray length: {len}"));
                }
                let raw = self.read_bytes(len as usize)?;
                Ok(Tag::ByteArray(raw.iter().map(|&b| b as i8).collect()))
            }
            8 => Ok(Tag::String(self.read_string()?)),
            9 => {
                let elem_type = self.read_u8()?;
                let len = self.read_i32()?;
                if len < 0 {
                    return Err(format!("Negative List length: {len}"));
                }
                if len > 0 && elem_type == 0 {
                    return Err("Missing type on non-empty NBT ListTag".to_string());
                }
                let mut items = Vec::with_capacity((len as usize).min(65536));
                for _ in 0..len {
                    items.push(self.read_payload(elem_type, depth + 1)?);
                }
                Ok(Tag::List(items))
            }
            10 => Ok(Tag::Compound(self.read_compound(depth + 1)?)),
            11 => {
                let len = self.read_i32()?;
                if len < 0 {
                    return Err(format!("Negative IntArray length: {len}"));
                }
                let byte_len = (len as usize)
                    .checked_mul(4)
                    .ok_or_else(|| "IntArray size overflow".to_string())?;
                let raw = self.read_bytes(byte_len)?;
                let mut out = Vec::with_capacity(len as usize);
                for chunk in raw.chunks_exact(4) {
                    out.push(i32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                }
                Ok(Tag::IntArray(out))
            }
            12 => {
                let len = self.read_i32()?;
                if len < 0 {
                    return Err(format!("Negative LongArray length: {len}"));
                }
                let byte_len = (len as usize)
                    .checked_mul(8)
                    .ok_or_else(|| "LongArray size overflow".to_string())?;
                let raw = self.read_bytes(byte_len)?;
                let mut out = Vec::with_capacity(len as usize);
                for chunk in raw.chunks_exact(8) {
                    out.push(i64::from_be_bytes([
                        chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6],
                        chunk[7],
                    ]));
                }
                Ok(Tag::LongArray(out))
            }
            other => Err(format!("Unknown NBT tag type id: {other}")),
        }
    }

    fn read_compound(&mut self, depth: usize) -> Result<NbtCompound, String> {
        if depth > MAX_NBT_DEPTH {
            return Err("Tried to read NBT compound with too high complexity, depth > 512".to_string());
        }
        let mut compound = NbtCompound::new();
        loop {
            let tag_id = self.read_u8()?;
            if tag_id == 0 {
                break;
            }
            let key = self.read_string()?;
            let value = self.read_payload(tag_id, depth)?;
            compound.insert(key, value);
        }
        Ok(compound)
    }
}

/// Decode Java Modified UTF-8 (`DataInput.readUTF`) into a Rust `String`.
/// Fast-paths valid standard UTF-8 (the common case for Vanilla structure templates).
pub fn decode_modified_utf8(bytes: &[u8]) -> Result<String, String> {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return Ok(s.to_string());
    }
    let mut utf16 = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        match b0 >> 4 {
            0..=7 => {
                // 0xxxxxxx (single byte ASCII)
                utf16.push(b0 as u16);
                i += 1;
            }
            12 | 13 => {
                // 110xxxxx 10xxxxxx (includes MUTF-8 0xC0 0x80 => U+0000)
                if i + 1 >= bytes.len() {
                    return Err("Malformed modified UTF-8: truncated 2-byte sequence".to_string());
                }
                let b1 = bytes[i + 1];
                if (b1 & 0xC0) != 0x80 {
                    return Err("Malformed modified UTF-8: invalid 2-byte continuation".to_string());
                }
                let unit = (((b0 & 0x1F) as u16) << 6) | ((b1 & 0x3F) as u16);
                utf16.push(unit);
                i += 2;
            }
            14 => {
                // 1110xxxx 10xxxxxx 10xxxxxx (includes CESU-8 surrogate code units)
                if i + 2 >= bytes.len() {
                    return Err("Malformed modified UTF-8: truncated 3-byte sequence".to_string());
                }
                let b1 = bytes[i + 1];
                let b2 = bytes[i + 2];
                if (b1 & 0xC0) != 0x80 || (b2 & 0xC0) != 0x80 {
                    return Err("Malformed modified UTF-8: invalid 3-byte continuation".to_string());
                }
                let unit = (((b0 & 0x0F) as u16) << 12)
                    | (((b1 & 0x3F) as u16) << 6)
                    | ((b2 & 0x3F) as u16);
                utf16.push(unit);
                i += 3;
            }
            _ => {
                return Err(format!("Malformed modified UTF-8: unexpected lead byte 0x{b0:02X}"));
            }
        }
    }
    Ok(String::from_utf16_lossy(&utf16))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    #[test]
    fn parses_all_tag_types_and_mutf8() {
        let mut buf = Vec::new();
        // Root compound named "root"
        buf.push(10);
        buf.extend_from_slice(&4u16.to_be_bytes());
        buf.extend_from_slice(b"root");

        // Byte
        buf.push(1);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(b"b");
        buf.push(0xFE); // -2

        // Short
        buf.push(2);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(b"s");
        buf.extend_from_slice(&(-1234i16).to_be_bytes());

        // Int
        buf.push(3);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(b"i");
        buf.extend_from_slice(&42i32.to_be_bytes());

        // Long
        buf.push(4);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(b"l");
        buf.extend_from_slice(&(-99999999999i64).to_be_bytes());

        // Float
        buf.push(5);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(b"f");
        buf.extend_from_slice(&1.5f32.to_be_bytes());

        // Double
        buf.push(6);
        buf.extend_from_slice(&1u16.to_be_bytes());
        buf.extend_from_slice(b"d");
        buf.extend_from_slice(&2.25f64.to_be_bytes());

        // ByteArray
        buf.push(7);
        buf.extend_from_slice(&2u16.to_be_bytes());
        buf.extend_from_slice(b"ba");
        buf.extend_from_slice(&2i32.to_be_bytes());
        buf.extend_from_slice(&[1, 0xFF]);

        // String with MUTF-8 null + ASCII
        buf.push(8);
        buf.extend_from_slice(&3u16.to_be_bytes());
        buf.extend_from_slice(b"str");
        buf.extend_from_slice(&4u16.to_be_bytes());
        buf.extend_from_slice(&[b'a', 0xC0, 0x80, b'b']);

        // List of Ints
        buf.push(9);
        buf.extend_from_slice(&4u16.to_be_bytes());
        buf.extend_from_slice(b"list");
        buf.push(3);
        buf.extend_from_slice(&3i32.to_be_bytes());
        for v in [10i32, 20, 30] {
            buf.extend_from_slice(&v.to_be_bytes());
        }

        // IntArray
        buf.push(11);
        buf.extend_from_slice(&2u16.to_be_bytes());
        buf.extend_from_slice(b"ia");
        buf.extend_from_slice(&2i32.to_be_bytes());
        buf.extend_from_slice(&7i32.to_be_bytes());
        buf.extend_from_slice(&(-8i32).to_be_bytes());

        // LongArray
        buf.push(12);
        buf.extend_from_slice(&2u16.to_be_bytes());
        buf.extend_from_slice(b"la");
        buf.extend_from_slice(&1i32.to_be_bytes());
        buf.extend_from_slice(&0x0102030405060708i64.to_be_bytes());

        // End root
        buf.push(0);

        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&buf).unwrap();
        let gz = enc.finish().unwrap();

        let (name, root) = read_nbt_named(&buf).unwrap();
        assert_eq!(name, "root");
        let root_gz = read_gzipped_nbt(&gz).unwrap();
        assert_eq!(root, root_gz);
        assert_eq!(root.get_byte("b"), Some(-2));
        assert_eq!(root.get_short("s"), Some(-1234));
        assert_eq!(root.get_int("i"), Some(42));
        assert_eq!(root.get_long("l"), Some(-99999999999));
        assert_eq!(root.get_float("f"), Some(1.5));
        assert_eq!(root.get_double("d"), Some(2.25));
        assert_eq!(root.get_byte_array("ba"), Some(&[1i8, -1][..]));
        assert_eq!(root.get_str("str"), Some("a\0b"));
        assert_eq!(
            root.get_list("list").unwrap(),
            &[Tag::Int(10), Tag::Int(20), Tag::Int(30)]
        );
        assert_eq!(root.get_int_array("ia"), Some(&[7i32, -8][..]));
        assert_eq!(root.get_long_array("la"), Some(&[0x0102030405060708i64][..]));
    }
}
