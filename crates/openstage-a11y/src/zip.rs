//! Reads the entries of a ZIP archive (an EPUB, a Word or a PowerPoint file): stored and deflated entries, with
//! limits on how many there are and how large each grows when unpacked. ZIP64 and encrypted entries are not read.

use flate2::read::{DeflateDecoder, DeflateEncoder};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::Read;

pub const MAX_ENTRIES: usize = 20_000;
pub const MAX_ENTRY: u64 = 128 * 1024 * 1024;
pub const MAX_TOTAL: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone)]
struct Entry {
    method: u16,
    flags: u16,
    packed: u64,
    size: u64,
    offset: u64,
    /// Where its record in the archive's list starts.
    central: usize,
}

pub struct Zip<'a> {
    bytes: &'a [u8],
    entries: BTreeMap<String, Entry>,
    names: Vec<String>,
    repeated: bool,
    unpacked: Cell<u64>,
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

impl<'a> Zip<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Zip<'a>, String> {
        let min = bytes.len().saturating_sub(22 + 65_535);
        let end = (min..bytes.len().saturating_sub(21)).rev().find(|&i| u32_at(bytes, i) == Some(0x0605_4b50)).ok_or("it is not a ZIP file (no end record)")?;
        let count = u16_at(bytes, end + 10).ok_or("the end record is cut short")? as usize;
        let cd_offset = u32_at(bytes, end + 16).ok_or("the end record is cut short")? as usize;
        if count == 0xFFFF || cd_offset == 0xFFFF_FFFF {
            return Err("it is a ZIP64 archive, which this check does not read".into());
        }
        if count > MAX_ENTRIES {
            return Err(format!("it has {count} entries, more than {MAX_ENTRIES}"));
        }
        let mut entries = BTreeMap::new();
        let mut names = Vec::new();
        let mut repeated = false;
        let mut p = cd_offset;
        for _ in 0..count {
            if u32_at(bytes, p) != Some(0x0201_4b50) {
                return Err("its list of entries is damaged".into());
            }
            let flags = u16_at(bytes, p + 8).ok_or("cut short")?;
            let method = u16_at(bytes, p + 10).ok_or("cut short")?;
            let packed = u32_at(bytes, p + 20).ok_or("cut short")? as u64;
            let size = u32_at(bytes, p + 24).ok_or("cut short")? as u64;
            let name_len = u16_at(bytes, p + 28).ok_or("cut short")? as usize;
            let extra_len = u16_at(bytes, p + 30).ok_or("cut short")? as usize;
            let comment_len = u16_at(bytes, p + 32).ok_or("cut short")? as usize;
            let offset = u32_at(bytes, p + 42).ok_or("cut short")? as u64;
            let name_bytes = bytes.get(p + 46..p + 46 + name_len).ok_or("an entry's name is cut short")?;
            let name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
            if !entries.contains_key(&name) {
                names.push(name.clone());
                entries.insert(name, Entry { method, flags, packed, size, offset, central: p });
            } else {
                repeated = true;
            }
            p += 46 + name_len + extra_len + comment_len;
        }
        Ok(Zip { bytes, entries, names, repeated, unpacked: Cell::new(0) })
    }

    /// The entries' names, in the archive's order.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// The first entry's name, as stored (an EPUB's `mimetype` must come first).
    pub fn first(&self) -> Option<&str> {
        self.names.first().map(String::as_str)
    }

    /// The archive with the entries in `changed` replaced, or added at the end when it has none of that name. Every
    /// other entry's packed bytes, date and place in the order are as they were.
    pub fn with_changed(&self, changed: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
        if self.repeated {
            return Err("it has two parts with the same name".into());
        }
        let (mut out, mut list) = (Vec::with_capacity(self.bytes.len()), Vec::new());
        let new = changed.keys().filter(|n| !self.has(n));
        let mut count = 0u32;
        for name in self.names.iter().chain(new) {
            let old = self.entries.get(name);
            if old.map_or(false, |e| e.flags & 1 != 0) {
                return Err(format!("{name} is encrypted"));
            }
            // The record in the list: made by, needed, flags, method, time, date, checksum, sizes, and the rest.
            let c = old.map(|e| e.central);
            let field = |at: usize| c.and_then(|c| u16_at(self.bytes, c + at));
            let raw_name = match c {
                Some(c) => &self.bytes[c + 46..c + 46 + field(28).unwrap_or(0) as usize],
                None => name.as_bytes(),
            };
            let (method, crc, packed, size): (u16, u32, std::borrow::Cow<[u8]>, u64) = match (changed.get(name), old) {
                (Some(data), _) => {
                    let mut z = Vec::new();
                    DeflateEncoder::new(&data[..], flate2::Compression::default()).read_to_end(&mut z).map_err(|e| e.to_string())?;
                    let mut crc = flate2::Crc::new();
                    crc.update(data);
                    (8, crc.sum(), z.into(), data.len() as u64)
                }
                (None, Some(e)) => (e.method, u32_at(self.bytes, e.central + 16).unwrap_or(0), self.packed(name, e)?.into(), e.size),
                (None, None) => unreachable!("a name comes from one or the other"),
            };
            let offset = out.len() as u64;
            if offset + packed.len() as u64 > 0xFFFF_0000 || size >= 0xFFFF_FFFF {
                return Err("the new file would be too large".into());
            }
            // The sizes are written in front of the data, so nothing follows it (flag 8); a name we write is UTF-8.
            let flags = field(8).map_or(if name.is_ascii() { 0 } else { 0x800 }, |f| f & !8);
            let mut head = Vec::new();
            // A part we add is dated 1980-01-01, the first day an archive can hold: the same input gives the same file.
            for v in [20, flags, method, field(12).unwrap_or(0), field(14).unwrap_or(0x21)] {
                head.extend(v.to_le_bytes());
            }
            for v in [crc, packed.len() as u32, size as u32] {
                head.extend(v.to_le_bytes());
            }
            head.extend((raw_name.len() as u16).to_le_bytes());
            head.extend(0u16.to_le_bytes());
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend(&head);
            out.extend(raw_name);
            out.extend(packed.iter());
            list.extend(0x0201_4b50u32.to_le_bytes());
            list.extend(field(4).unwrap_or(20).to_le_bytes());
            list.extend(&head);
            // No comment, the first disk, and the attributes as they were.
            list.extend([0u8; 4]);
            list.extend(field(36).unwrap_or(0).to_le_bytes());
            list.extend(c.and_then(|c| u32_at(self.bytes, c + 38)).unwrap_or(0).to_le_bytes());
            list.extend((offset as u32).to_le_bytes());
            list.extend(raw_name);
            count += 1;
        }
        let start = out.len() as u32;
        out.extend(&list);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((count as u16).to_le_bytes());
        out.extend((count as u16).to_le_bytes());
        out.extend((list.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0u8; 2]);
        Ok(out)
    }

    /// An entry's bytes as they are packed.
    fn packed(&self, name: &str, e: &Entry) -> Result<&'a [u8], String> {
        let at = e.offset as usize;
        if u32_at(self.bytes, at) != Some(0x0403_4b50) {
            return Err(format!("{name}'s header is damaged"));
        }
        let name_len = u16_at(self.bytes, at + 26).ok_or("cut short")? as usize;
        let extra_len = u16_at(self.bytes, at + 28).ok_or("cut short")? as usize;
        let start = at + 30 + name_len + extra_len;
        self.bytes.get(start..start + e.packed as usize).ok_or_else(|| format!("{name} is cut short"))
    }

    /// An entry unpacked, or why it cannot be.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let e = self.entries.get(name).ok_or_else(|| format!("{name} is not in the archive"))?;
        if e.flags & 1 != 0 {
            return Err(format!("{name} is encrypted"));
        }
        if e.size > MAX_ENTRY {
            return Err(format!("{name} unpacks to more than {} MB", MAX_ENTRY / (1024 * 1024)));
        }
        if self.unpacked.get() + e.size > MAX_TOTAL {
            return Err(format!("the archive unpacks to more than {} MB in all", MAX_TOTAL / (1024 * 1024)));
        }
        self.unpacked.set(self.unpacked.get() + e.size);
        let data = self.packed(name, e)?;
        match e.method {
            0 => Ok(data.to_vec()),
            8 => {
                let mut out = Vec::with_capacity(e.size.min(MAX_ENTRY) as usize);
                let mut dec = DeflateDecoder::new(data).take(MAX_ENTRY + 1);
                dec.read_to_end(&mut out).map_err(|err| format!("{name} cannot be unpacked: {err}"))?;
                if out.len() as u64 > MAX_ENTRY {
                    return Err(format!("{name} unpacks to more than {} MB", MAX_ENTRY / (1024 * 1024)));
                }
                Ok(out)
            }
            m => Err(format!("{name} is packed in a way this check does not read (method {m})")),
        }
    }

    /// An entry as text (UTF-8, a byte order mark left out).
    pub fn text(&self, name: &str) -> Result<String, String> {
        let b = self.read(name)?;
        Ok(crate::text_of(&b))
    }
}
