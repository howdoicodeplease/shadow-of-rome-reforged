//! Reader for the DWARF version 1 `.debug` section.
//!
//! The section is a flat list of entries. Each starts with a 4-byte length
//! (which includes itself) and a 2-byte tag, followed by attributes. An
//! attribute is a 2-byte code (`name << 4 | form`) and a value whose
//! encoding depends on the form. Entries shorter than 8 bytes are null
//! entries that end a list of children. Parent/child structure comes from
//! the `AT_sibling` attribute: an entry's children are the entries between
//! it and its sibling.

use std::collections::{BTreeMap, HashMap};

pub const TAG_ARRAY_TYPE: u16 = 0x01;
pub const TAG_CLASS_TYPE: u16 = 0x02;
pub const TAG_ENUMERATION_TYPE: u16 = 0x04;
pub const TAG_FORMAL_PARAMETER: u16 = 0x05;
pub const TAG_MEMBER: u16 = 0x0d;
pub const TAG_STRUCTURE_TYPE: u16 = 0x13;
pub const TAG_SUBROUTINE_TYPE: u16 = 0x15;
pub const TAG_UNION_TYPE: u16 = 0x17;
pub const TAG_INHERITANCE: u16 = 0x1c;

pub const AT_SIBLING: u16 = 0x001;
pub const AT_LOCATION: u16 = 0x002;
pub const AT_NAME: u16 = 0x003;
pub const AT_FUND_TYPE: u16 = 0x005;
pub const AT_MOD_FUND_TYPE: u16 = 0x006;
pub const AT_USER_DEF_TYPE: u16 = 0x007;
pub const AT_MOD_U_D_TYPE: u16 = 0x008;
pub const AT_SUBSCR_DATA: u16 = 0x00a;
pub const AT_BYTE_SIZE: u16 = 0x00b;
pub const AT_BIT_OFFSET: u16 = 0x00c;
pub const AT_BIT_SIZE: u16 = 0x00d;
pub const AT_ELEMENT_LIST: u16 = 0x00f;

const FORM_ADDR: u16 = 0x1;
const FORM_REF: u16 = 0x2;
const FORM_BLOCK2: u16 = 0x3;
const FORM_BLOCK4: u16 = 0x4;
const FORM_DATA2: u16 = 0x5;
const FORM_DATA4: u16 = 0x6;
const FORM_DATA8: u16 = 0x7;
const FORM_STRING: u16 = 0x8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value<'a> {
    Addr(u32),
    Ref(u32),
    Block(&'a [u8]),
    Data2(u16),
    Data4(u32),
    Data8(u64),
    /// The string bytes without the terminating NUL.
    Str(&'a [u8]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attr<'a> {
    pub name: u16,
    pub value: Value<'a>,
}

/// Little-endian reads that fail instead of panicking.
pub fn read_u16(buf: &[u8], at: usize) -> Option<u16> {
    let b = buf.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

pub fn read_u32(buf: &[u8], at: usize) -> Option<u32> {
    let b = buf.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Reads one attribute at `*pos` and advances `*pos` past it.
pub fn read_attr<'a>(buf: &'a [u8], pos: &mut usize) -> Result<Attr<'a>, String> {
    let truncated = || "truncated attribute".to_string();
    let code = read_u16(buf, *pos).ok_or_else(truncated)?;
    let mut at = *pos + 2;
    let take = |at: &mut usize, len: usize| -> Result<&'a [u8], String> {
        let end = at.checked_add(len).ok_or_else(truncated)?;
        let bytes = buf.get(*at..end).ok_or_else(truncated)?;
        *at = end;
        Ok(bytes)
    };
    let value = match code & 0xf {
        FORM_ADDR => {
            let b = take(&mut at, 4)?;
            Value::Addr(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }
        FORM_REF => {
            let b = take(&mut at, 4)?;
            Value::Ref(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }
        FORM_BLOCK2 => {
            let b = take(&mut at, 2)?;
            Value::Block(take(
                &mut at,
                usize::from(u16::from_le_bytes([b[0], b[1]])),
            )?)
        }
        FORM_BLOCK4 => {
            let b = take(&mut at, 4)?;
            Value::Block(take(
                &mut at,
                u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize,
            )?)
        }
        FORM_DATA2 => {
            let b = take(&mut at, 2)?;
            Value::Data2(u16::from_le_bytes([b[0], b[1]]))
        }
        FORM_DATA4 => {
            let b = take(&mut at, 4)?;
            Value::Data4(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }
        FORM_DATA8 => {
            let b = take(&mut at, 8)?;
            Value::Data8(u64::from_le_bytes([
                b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
            ]))
        }
        FORM_STRING => {
            let rest = buf.get(at..).ok_or_else(truncated)?;
            let len = rest
                .iter()
                .position(|&b| b == 0)
                .ok_or("unterminated string attribute")?;
            at += len + 1;
            Value::Str(&rest[..len])
        }
        form => return Err(format!("unknown attribute form {form:#x}")),
    };
    *pos = at;
    Ok(Attr {
        name: code >> 4,
        value,
    })
}

/// One debugging information entry.
#[derive(Clone, Copy, Debug)]
pub struct Die<'a> {
    /// Offset of the entry in the section; references use this.
    pub offset: u32,
    /// `None` for a null entry.
    pub tag: Option<u16>,
    body: &'a [u8],
}

impl<'a> Die<'a> {
    /// The attributes in file order. The section parser has already checked
    /// that they decode, so iteration simply stops at the end of the entry.
    pub fn attrs(&self) -> impl Iterator<Item = Attr<'a>> + 'a {
        let body = self.body;
        let mut pos = 0usize;
        std::iter::from_fn(move || {
            if pos >= body.len() {
                return None;
            }
            read_attr(body, &mut pos).ok()
        })
    }

    pub fn attr(&self, name: u16) -> Option<Value<'a>> {
        self.attrs().find(|a| a.name == name).map(|a| a.value)
    }

    pub fn name(&self) -> Option<String> {
        match self.attr(AT_NAME) {
            Some(Value::Str(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        }
    }

    pub fn sibling(&self) -> Option<u32> {
        match self.attr(AT_SIBLING) {
            Some(Value::Ref(offset)) => Some(offset),
            _ => None,
        }
    }
}

/// The parsed `.debug` section.
#[derive(Debug)]
pub struct DebugInfo<'a> {
    pub dies: Vec<Die<'a>>,
    index: HashMap<u32, usize>,
}

impl<'a> DebugInfo<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self, String> {
        if u32::try_from(data.len()).is_err() {
            return Err(".debug section is larger than 4 GiB".into());
        }
        let mut dies = Vec::new();
        let mut index = HashMap::new();
        let mut pos = 0usize;
        while pos < data.len() {
            let length = read_u32(data, pos)
                .ok_or_else(|| format!("truncated entry length at {pos:#x}"))?
                as usize;
            let offset = pos as u32;
            if length < 8 {
                // Null entry. Its length field is normally 4.
                index.insert(offset, dies.len());
                dies.push(Die {
                    offset,
                    tag: None,
                    body: &[],
                });
                pos += length.max(4);
                continue;
            }
            let end = pos
                .checked_add(length)
                .filter(|&end| end <= data.len())
                .ok_or_else(|| format!("entry at {pos:#x} runs past the end of the section"))?;
            let tag = read_u16(data, pos + 4);
            let body = &data[pos + 6..end];
            let mut at = 0usize;
            while at < body.len() {
                read_attr(body, &mut at).map_err(|e| format!("entry at {pos:#x}: {e}"))?;
            }
            index.insert(offset, dies.len());
            dies.push(Die { offset, tag, body });
            pos = end;
        }
        Ok(DebugInfo { dies, index })
    }

    /// Index into `dies` of the entry at section offset `offset`.
    pub fn index_of(&self, offset: u32) -> Option<usize> {
        self.index.get(&offset).copied()
    }

    pub fn get(&self, offset: u32) -> Option<&Die<'a>> {
        self.index_of(offset).map(|i| &self.dies[i])
    }

    /// Indices of the direct children of `dies[parent]`, in file order.
    pub fn children(&self, parent: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let die = &self.dies[parent];
        let Some(end) = die.sibling().filter(|&s| s > die.offset) else {
            return out;
        };
        let mut i = parent + 1;
        while let Some(child) = self.dies.get(i) {
            if child.offset >= end || child.tag.is_none() {
                break;
            }
            out.push(i);
            // Skip the child's own children by following its sibling link.
            i = match child.sibling().and_then(|s| self.index_of(s)) {
                Some(next) if next > i => next,
                _ => i + 1,
            };
        }
        out
    }

    /// Number of entries per tag (null entries excluded).
    pub fn tag_counts(&self) -> BTreeMap<u16, u64> {
        let mut counts = BTreeMap::new();
        for tag in self.dies.iter().filter_map(|die| die.tag) {
            *counts.entry(tag).or_insert(0) += 1;
        }
        counts
    }
}

#[cfg(test)]
pub mod testutil {
    //! Builders for hand-made `.debug` sections used by the unit tests.

    /// Accumulates entries; references are plain section offsets.
    #[derive(Default)]
    pub struct Section {
        pub bytes: Vec<u8>,
    }

    pub fn attr_ref(name: u16, target: u32) -> Vec<u8> {
        let mut v = ((name << 4) | 0x2).to_le_bytes().to_vec();
        v.extend_from_slice(&target.to_le_bytes());
        v
    }

    pub fn attr_data2(name: u16, value: u16) -> Vec<u8> {
        let mut v = ((name << 4) | 0x5).to_le_bytes().to_vec();
        v.extend_from_slice(&value.to_le_bytes());
        v
    }

    pub fn attr_data4(name: u16, value: u32) -> Vec<u8> {
        let mut v = ((name << 4) | 0x6).to_le_bytes().to_vec();
        v.extend_from_slice(&value.to_le_bytes());
        v
    }

    pub fn attr_str(name: u16, value: &str) -> Vec<u8> {
        let mut v = ((name << 4) | 0x8).to_le_bytes().to_vec();
        v.extend_from_slice(value.as_bytes());
        v.push(0);
        v
    }

    pub fn attr_block2(name: u16, block: &[u8]) -> Vec<u8> {
        let mut v = ((name << 4) | 0x3).to_le_bytes().to_vec();
        v.extend_from_slice(&(block.len() as u16).to_le_bytes());
        v.extend_from_slice(block);
        v
    }

    pub fn attr_block4(name: u16, block: &[u8]) -> Vec<u8> {
        let mut v = ((name << 4) | 0x4).to_le_bytes().to_vec();
        v.extend_from_slice(&(block.len() as u32).to_le_bytes());
        v.extend_from_slice(block);
        v
    }

    /// `AT_location` for a member at `offset`: `OP_CONST(offset) OP_ADD`.
    pub fn member_location(offset: u32) -> Vec<u8> {
        let mut block = vec![0x04];
        block.extend_from_slice(&offset.to_le_bytes());
        block.push(0x07);
        attr_block2(super::AT_LOCATION, &block)
    }

    impl Section {
        pub fn here(&self) -> u32 {
            self.bytes.len() as u32
        }

        /// Appends an entry whose sibling is the next entry appended, and
        /// returns its offset.
        pub fn leaf(&mut self, tag: u16, attrs: &[Vec<u8>]) -> u32 {
            let body: usize = attrs.iter().map(Vec::len).sum();
            let offset = self.here();
            let next = offset + 4 + 2 + 6 + body as u32;
            self.entry(tag, next, attrs)
        }

        /// Appends an entry with an explicit sibling offset.
        pub fn entry(&mut self, tag: u16, sibling: u32, attrs: &[Vec<u8>]) -> u32 {
            let offset = self.here();
            let body: usize = attrs.iter().map(Vec::len).sum();
            let length = 4 + 2 + 6 + body as u32;
            self.bytes.extend_from_slice(&length.to_le_bytes());
            self.bytes.extend_from_slice(&tag.to_le_bytes());
            self.bytes
                .extend_from_slice(&attr_ref(super::AT_SIBLING, sibling));
            for attr in attrs {
                self.bytes.extend_from_slice(attr);
            }
            offset
        }

        /// Appends a parent entry followed by its children and a null
        /// entry. `children` builds the child entries.
        pub fn parent(
            &mut self,
            tag: u16,
            attrs: &[Vec<u8>],
            children: impl FnOnce(&mut Section),
        ) -> u32 {
            let offset = self.entry(tag, 0, attrs);
            children(self);
            self.null();
            let sibling = self.here();
            let at = offset as usize + 8;
            self.bytes[at..at + 4].copy_from_slice(&sibling.to_le_bytes());
            offset
        }

        pub fn null(&mut self) {
            self.bytes.extend_from_slice(&4u32.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testutil::*;
    use super::*;

    #[test]
    fn reads_every_form() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&[0x11, 0x01, 0x78, 0x56, 0x34, 0x12]); // name 0x11, addr
        buf.extend_from_slice(&attr_ref(AT_SIBLING, 0x99));
        buf.extend_from_slice(&attr_block2(AT_LOCATION, &[1, 2, 3]));
        buf.extend_from_slice(&attr_block4(AT_ELEMENT_LIST, &[9]));
        buf.extend_from_slice(&attr_data2(AT_FUND_TYPE, 0xa510));
        buf.extend_from_slice(&attr_data4(AT_BYTE_SIZE, 48));
        buf.extend_from_slice(&[0x77, 0x00, 1, 0, 0, 0, 0, 0, 0, 0x80]); // name 7, data8
        buf.extend_from_slice(&attr_str(AT_NAME, "QWORD"));
        let mut pos = 0;
        let mut next = || read_attr(&buf, &mut pos).unwrap();
        assert_eq!(
            next(),
            Attr {
                name: 0x11,
                value: Value::Addr(0x1234_5678)
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: AT_SIBLING,
                value: Value::Ref(0x99)
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: AT_LOCATION,
                value: Value::Block(&[1, 2, 3])
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: AT_ELEMENT_LIST,
                value: Value::Block(&[9])
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: AT_FUND_TYPE,
                value: Value::Data2(0xa510)
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: AT_BYTE_SIZE,
                value: Value::Data4(48)
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: 7,
                value: Value::Data8(0x8000_0000_0000_0001)
            }
        );
        assert_eq!(
            next(),
            Attr {
                name: AT_NAME,
                value: Value::Str(b"QWORD")
            }
        );
        assert_eq!(pos, buf.len());
    }

    #[test]
    fn rejects_bad_attributes() {
        let mut pos = 0;
        assert!(read_attr(&[0x39, 0x00], &mut pos)
            .unwrap_err()
            .contains("form"));
        assert!(read_attr(&[0x36, 0x00, 1, 2], &mut pos).is_err());
        assert!(read_attr(&[0x38, 0x00, b'a'], &mut pos).is_err());
        assert!(read_attr(&[0x33, 0x00, 5, 0, 1], &mut pos).is_err());
        assert_eq!(pos, 0);
    }

    #[test]
    fn children_follow_sibling_links() {
        let mut s = Section::default();
        let outer = s.parent(
            TAG_CLASS_TYPE,
            &[attr_str(AT_NAME, "Outer"), attr_data4(AT_BYTE_SIZE, 8)],
            |s| {
                s.leaf(TAG_MEMBER, &[attr_str(AT_NAME, "a")]);
                // A nested entry with its own child must be skipped as a unit.
                s.parent(TAG_SUBROUTINE_TYPE, &[], |s| {
                    s.leaf(TAG_FORMAL_PARAMETER, &[]);
                });
                s.leaf(TAG_MEMBER, &[attr_str(AT_NAME, "b")]);
            },
        );
        let after = s.leaf(TAG_CLASS_TYPE, &[attr_str(AT_NAME, "After")]);
        let info = DebugInfo::parse(&s.bytes).unwrap();
        let outer_index = info.index_of(outer).unwrap();
        let kids = info.children(outer_index);
        let tags: Vec<_> = kids.iter().map(|&i| info.dies[i].tag.unwrap()).collect();
        assert_eq!(tags, [TAG_MEMBER, TAG_SUBROUTINE_TYPE, TAG_MEMBER]);
        assert_eq!(info.dies[kids[2]].name().as_deref(), Some("b"));
        assert_eq!(info.children(kids[1]).len(), 1);
        assert_eq!(info.get(after).unwrap().name().as_deref(), Some("After"));
        assert!(info.children(info.index_of(after).unwrap()).is_empty());
        let counts = info.tag_counts();
        assert_eq!(counts[&TAG_CLASS_TYPE], 2);
        assert_eq!(counts[&TAG_MEMBER], 2);
        assert_eq!(counts.values().sum::<u64>(), 6);
    }

    #[test]
    fn rejects_truncated_sections() {
        let mut s = Section::default();
        s.leaf(TAG_CLASS_TYPE, &[attr_str(AT_NAME, "X")]);
        let cut = &s.bytes[..s.bytes.len() - 1];
        assert!(DebugInfo::parse(cut).unwrap_err().contains("past the end"));
        assert!(DebugInfo::parse(&[1, 2]).is_err());
    }
}
