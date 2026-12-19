//! Snapshot encoding for platform state.
//!
//! Every piece of platform state implements [`Snapshot`], so a save state is
//! guest RAM plus the platform's bytes plus the sim's own state. The format is
//! deliberately dumb: little-endian fixed-width integers and length-prefixed
//! byte strings, in field order, with a version word per section. There is
//! no reflection and no external crate. Host-side handles (the disc image,
//! open host files) are not state: they are re-attached after loading.

/// Error while decoding a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapError {
    /// Ran out of bytes.
    Truncated,
    /// A section had an unexpected tag or version.
    Section { expected: u32, found: u32 },
    /// A value was out of range for its field.
    Invalid(&'static str),
}

impl std::fmt::Display for SnapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SnapError::Truncated => write!(f, "snapshot truncated"),
            SnapError::Section { expected, found } => {
                write!(
                    f,
                    "snapshot section {expected:#010x} expected, found {found:#010x}"
                )
            }
            SnapError::Invalid(what) => write!(f, "snapshot: invalid {what}"),
        }
    }
}

impl std::error::Error for SnapError {}

/// Appends values to a snapshot.
#[derive(Default, Debug, Clone)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }
    /// Starts a section: a tag that names it (and its layout version).
    pub fn section(&mut self, tag: u32) {
        self.u32(tag);
    }
    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }
    pub fn bool(&mut self, v: bool) {
        self.u8(v as u8);
    }
    pub fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.u32(v as u32);
    }
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn bytes(&mut self, v: &[u8]) {
        self.u32(v.len() as u32);
        self.buf.extend_from_slice(v);
    }
    pub fn len(&mut self, n: usize) {
        self.u32(n as u32);
    }
}

/// Reads values back in the order they were written.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], SnapError> {
        let end = self.pos.checked_add(n).ok_or(SnapError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(SnapError::Truncated)?;
        self.pos = end;
        Ok(s)
    }
    pub fn section(&mut self, tag: u32) -> Result<(), SnapError> {
        let found = self.u32()?;
        if found == tag {
            Ok(())
        } else {
            Err(SnapError::Section {
                expected: tag,
                found,
            })
        }
    }
    pub fn u8(&mut self) -> Result<u8, SnapError> {
        Ok(self.take(1)?[0])
    }
    pub fn bool(&mut self) -> Result<bool, SnapError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(SnapError::Invalid("bool")),
        }
    }
    pub fn u16(&mut self) -> Result<u16, SnapError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn u32(&mut self) -> Result<u32, SnapError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn i32(&mut self) -> Result<i32, SnapError> {
        Ok(self.u32()? as i32)
    }
    pub fn u64(&mut self) -> Result<u64, SnapError> {
        let mut a = [0; 8];
        a.copy_from_slice(self.take(8)?);
        Ok(u64::from_le_bytes(a))
    }
    /// The next `n` raw bytes (no length prefix).
    pub fn slice(&mut self, n: usize) -> Result<&'a [u8], SnapError> {
        self.take(n)
    }
    pub fn bytes(&mut self) -> Result<Vec<u8>, SnapError> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }
    /// A collection length, bounded so a corrupt snapshot cannot ask for a
    /// huge allocation.
    pub fn len(&mut self, max: usize) -> Result<usize, SnapError> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(SnapError::Invalid("length"));
        }
        Ok(n)
    }
    pub fn is_empty(&self) -> bool {
        self.pos == self.data.len()
    }
}

/// State that can be saved and restored exactly.
pub trait Snapshot: Sized {
    fn save(&self, w: &mut Writer);
    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError>;

    /// Encodes `self` on its own.
    fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.save(&mut w);
        w.buf
    }
    /// Decodes a value that was encoded on its own; trailing bytes are an
    /// error.
    fn from_bytes(data: &[u8]) -> Result<Self, SnapError> {
        let mut r = Reader::new(data);
        let v = Self::load(&mut r)?;
        if r.is_empty() {
            Ok(v)
        } else {
            Err(SnapError::Invalid("trailing bytes"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitives_round_trip() {
        let mut w = Writer::new();
        w.section(0x5345_4354);
        w.u8(7);
        w.bool(true);
        w.u16(0xbeef);
        w.i32(-5);
        w.u64(u64::MAX - 1);
        w.bytes(b"abc");
        let mut r = Reader::new(&w.buf);
        r.section(0x5345_4354).unwrap();
        assert_eq!(r.u8().unwrap(), 7);
        assert!(r.bool().unwrap());
        assert_eq!(r.u16().unwrap(), 0xbeef);
        assert_eq!(r.i32().unwrap(), -5);
        assert_eq!(r.u64().unwrap(), u64::MAX - 1);
        assert_eq!(r.bytes().unwrap(), b"abc");
        assert!(r.is_empty());
        assert_eq!(r.u8(), Err(SnapError::Truncated));
    }

    #[test]
    fn wrong_section_is_reported() {
        let mut w = Writer::new();
        w.section(1);
        assert_eq!(
            Reader::new(&w.buf).section(2),
            Err(SnapError::Section {
                expected: 2,
                found: 1
            })
        );
    }

    #[test]
    fn huge_length_rejected() {
        let mut w = Writer::new();
        w.u32(u32::MAX);
        assert_eq!(
            Reader::new(&w.buf).len(1000),
            Err(SnapError::Invalid("length"))
        );
    }
}
