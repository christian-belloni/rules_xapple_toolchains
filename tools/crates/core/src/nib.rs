//! UIKit `NIBArchive` container: the compiled form of storyboards and xibs.
//!
//! Layout (little endian):
//!
//! ```text
//! magic "NIBArchive" (10 bytes)
//! u32 format version (1)
//! u32 coder version (9 or 10 observed)
//! u32 object count,      u32 object offset
//! u32 key count,         u32 key offset
//! u32 coder value count, u32 coder value offset
//! u32 class name count,  u32 class name offset
//! ```
//!
//! followed by the four tables in the order the offsets describe. Integers
//! are "VInt32": 7-bit groups, least significant first, with the high bit set
//! on the *last* byte (the opposite of LEB128). iOS nibs end with the
//! `LNE\0` trailer.

use std::fmt::Write as _;

const MAGIC: &[u8] = b"NIBArchive";
const HEADER_LEN: usize = 50;
const TRAILER: &[u8] = b"LNE\0";

/// A value stored in the coder value table.
#[derive(Clone, Debug, PartialEq)]
pub enum CoderValueKind {
    Int8(i8),
    Int16(i16),
    Int32(i32),
    Int64(i64),
    True,
    False,
    Float(f32),
    Double(f64),
    Data(Vec<u8>),
    Nil,
    ObjectRef(u32),
}

impl CoderValueKind {
    fn type_byte(&self) -> u8 {
        match self {
            Self::Int8(_) => 0,
            Self::Int16(_) => 1,
            Self::Int32(_) => 2,
            Self::Int64(_) => 3,
            Self::True => 4,
            Self::False => 5,
            Self::Float(_) => 6,
            Self::Double(_) => 7,
            Self::Data(_) => 8,
            Self::Nil => 9,
            Self::ObjectRef(_) => 10,
        }
    }
}

/// One key/value pair in the coder value table.
#[derive(Clone, Debug, PartialEq)]
pub struct CoderValue {
    pub key: u32,
    pub value: CoderValueKind,
}

/// One entry in the object table. The object's key/value pairs are the
/// coder values `[value_start, value_start + value_count)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub class: u32,
    pub value_start: u32,
    pub value_count: u32,
}

/// One entry in the class name table.
#[derive(Clone, Debug, PartialEq)]
pub struct ClassName {
    pub extras: Vec<u32>,
    pub name: String,
}

/// A parsed `NIBArchive`.
#[derive(Clone, Debug, PartialEq)]
pub struct NibArchive {
    pub coder_version: u32,
    pub objects: Vec<Object>,
    pub keys: Vec<String>,
    pub values: Vec<CoderValue>,
    pub classes: Vec<ClassName>,
    /// `true` when the archive ends with the iOS `LNE\0` trailer.
    pub has_trailer: bool,
}

fn read_vint(bytes: &[u8], pos: &mut usize) -> Result<u32, String> {
    let mut value: u32 = 0;
    let mut shift = 0;
    loop {
        let byte = *bytes
            .get(*pos)
            .ok_or_else(|| "truncated VInt32".to_string())?;
        *pos += 1;
        if shift > 28 {
            return Err("VInt32 is too large".to_string());
        }
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 != 0 {
            return Ok(value);
        }
        shift += 7;
    }
}

fn write_vint(out: &mut Vec<u8>, mut value: u32) {
    loop {
        let chunk = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(chunk | 0x80);
            return;
        }
        out.push(chunk);
    }
}

fn read_u32(bytes: &[u8], pos: &mut usize) -> Result<u32, String> {
    let slice = bytes
        .get(*pos..*pos + 4)
        .ok_or_else(|| "truncated u32".to_string())?;
    *pos += 4;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}

fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

impl NibArchive {
    /// Parses a compiled nib.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER_LEN || !bytes.starts_with(MAGIC) {
            return Err("not a NIBArchive".to_string());
        }
        let mut pos = MAGIC.len();
        let version = read_u32(bytes, &mut pos)?;
        if version != 1 {
            return Err(format!("unsupported NIBArchive format version {version}"));
        }
        let coder_version = read_u32(bytes, &mut pos)?;
        let object_count = read_u32(bytes, &mut pos)?;
        let object_offset = read_u32(bytes, &mut pos)?;
        let key_count = read_u32(bytes, &mut pos)?;
        let key_offset = read_u32(bytes, &mut pos)?;
        let value_count = read_u32(bytes, &mut pos)?;
        let value_offset = read_u32(bytes, &mut pos)?;
        let class_count = read_u32(bytes, &mut pos)?;
        let class_offset = read_u32(bytes, &mut pos)?;

        let mut objects = Vec::with_capacity(object_count as usize);
        pos = object_offset as usize;
        for _ in 0..object_count {
            objects.push(Object {
                class: read_vint(bytes, &mut pos)?,
                value_start: read_vint(bytes, &mut pos)?,
                value_count: read_vint(bytes, &mut pos)?,
            });
        }

        let mut keys = Vec::with_capacity(key_count as usize);
        pos = key_offset as usize;
        for _ in 0..key_count {
            let len = read_vint(bytes, &mut pos)? as usize;
            let name = bytes
                .get(pos..pos + len)
                .ok_or_else(|| "truncated key string".to_string())?;
            pos += len;
            keys.push(String::from_utf8_lossy(name).into_owned());
        }

        let mut values = Vec::with_capacity(value_count as usize);
        pos = value_offset as usize;
        for _ in 0..value_count {
            let key = read_vint(bytes, &mut pos)?;
            let type_byte = *bytes
                .get(pos)
                .ok_or_else(|| "truncated coder value".to_string())?;
            pos += 1;
            let value = match type_byte {
                0 => CoderValueKind::Int8(read_u8(bytes, &mut pos)? as i8),
                1 => CoderValueKind::Int16(read_u16(bytes, &mut pos)? as i16),
                2 => CoderValueKind::Int32(read_u32(bytes, &mut pos)? as i32),
                3 => CoderValueKind::Int64(read_u64(bytes, &mut pos)? as i64),
                4 => CoderValueKind::True,
                5 => CoderValueKind::False,
                6 => CoderValueKind::Float(f32::from_bits(read_u32(bytes, &mut pos)?)),
                7 => CoderValueKind::Double(f64::from_bits(read_u64(bytes, &mut pos)?)),
                8 => {
                    let len = read_vint(bytes, &mut pos)? as usize;
                    let data = bytes
                        .get(pos..pos + len)
                        .ok_or_else(|| "truncated data value".to_string())?;
                    pos += len;
                    CoderValueKind::Data(data.to_vec())
                }
                9 => CoderValueKind::Nil,
                10 => CoderValueKind::ObjectRef(read_u32(bytes, &mut pos)?),
                other => return Err(format!("unknown coder value type {other}")),
            };
            values.push(CoderValue { key, value });
        }

        let mut classes = Vec::with_capacity(class_count as usize);
        pos = class_offset as usize;
        for _ in 0..class_count {
            let name_len = read_vint(bytes, &mut pos)? as usize;
            let extra_count = read_vint(bytes, &mut pos)?;
            let mut extras = Vec::with_capacity(extra_count as usize);
            for _ in 0..extra_count {
                extras.push(read_u32(bytes, &mut pos)?);
            }
            let raw = bytes
                .get(pos..pos + name_len)
                .ok_or_else(|| "truncated class name".to_string())?;
            pos += name_len;
            // The recorded length includes the NUL terminator.
            let name = raw.strip_suffix(&[0]).unwrap_or(raw);
            classes.push(ClassName {
                extras,
                name: String::from_utf8_lossy(name).into_owned(),
            });
        }

        for (index, object) in objects.iter().enumerate() {
            if object.class as usize >= classes.len() {
                return Err(format!("object {index}: class index out of range"));
            }
            if object.value_start + object.value_count > values.len() as u32 {
                return Err(format!("object {index}: coder value range out of bounds"));
            }
        }
        for value in &values {
            if value.key as usize >= keys.len() {
                return Err("coder value: key index out of range".to_string());
            }
            if let CoderValueKind::ObjectRef(target) = value.value {
                if target as usize >= objects.len() {
                    return Err("coder value: object reference out of range".to_string());
                }
            }
        }

        let has_trailer = bytes.ends_with(TRAILER);
        Ok(Self {
            coder_version,
            objects,
            keys,
            values,
            classes,
            has_trailer,
        })
    }

    /// Serializes the archive. Byte-identical to `ibtool` for an unmodified
    /// archive (tables in header order, `LNE\0` trailer for iOS nibs).
    pub fn encode(&self) -> Vec<u8> {
        let mut objects = Vec::new();
        for object in &self.objects {
            write_vint(&mut objects, object.class);
            write_vint(&mut objects, object.value_start);
            write_vint(&mut objects, object.value_count);
        }
        let mut keys = Vec::new();
        for key in &self.keys {
            write_vint(&mut keys, key.len() as u32);
            keys.extend_from_slice(key.as_bytes());
        }
        let mut values = Vec::new();
        for value in &self.values {
            write_vint(&mut values, value.key);
            values.push(value.value.type_byte());
            match &value.value {
                CoderValueKind::Int8(v) => values.push(*v as u8),
                CoderValueKind::Int16(v) => values.extend_from_slice(&v.to_le_bytes()),
                CoderValueKind::Int32(v) => values.extend_from_slice(&v.to_le_bytes()),
                CoderValueKind::Int64(v) => values.extend_from_slice(&v.to_le_bytes()),
                CoderValueKind::True | CoderValueKind::False | CoderValueKind::Nil => {}
                CoderValueKind::Float(v) => values.extend_from_slice(&v.to_bits().to_le_bytes()),
                CoderValueKind::Double(v) => values.extend_from_slice(&v.to_bits().to_le_bytes()),
                CoderValueKind::Data(data) => {
                    write_vint(&mut values, data.len() as u32);
                    values.extend_from_slice(data);
                }
                CoderValueKind::ObjectRef(target) => write_u32(&mut values, *target),
            }
        }
        let mut classes = Vec::new();
        for class in &self.classes {
            write_vint(&mut classes, class.name.len() as u32 + 1);
            write_vint(&mut classes, class.extras.len() as u32);
            for extra in &class.extras {
                write_u32(&mut classes, *extra);
            }
            classes.extend_from_slice(class.name.as_bytes());
            classes.push(0);
        }

        let object_offset = HEADER_LEN as u32;
        let key_offset = object_offset + objects.len() as u32;
        let value_offset = key_offset + keys.len() as u32;
        let class_offset = value_offset + values.len() as u32;

        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        write_u32(&mut out, 1);
        write_u32(&mut out, self.coder_version);
        write_u32(&mut out, self.objects.len() as u32);
        write_u32(&mut out, object_offset);
        write_u32(&mut out, self.keys.len() as u32);
        write_u32(&mut out, key_offset);
        write_u32(&mut out, self.values.len() as u32);
        write_u32(&mut out, value_offset);
        write_u32(&mut out, self.classes.len() as u32);
        write_u32(&mut out, class_offset);
        out.extend_from_slice(&objects);
        out.extend_from_slice(&keys);
        out.extend_from_slice(&values);
        out.extend_from_slice(&classes);
        if self.has_trailer {
            out.extend_from_slice(TRAILER);
        }
        out
    }

    /// Human-readable dump used for parity comparisons with `ibtool`.
    pub fn canonical_dump(&self) -> String {        let mut out = String::new();
        let _ = writeln!(out, "NIBArchive coder-version {}", self.coder_version);
        let _ = writeln!(out, "CLASSES");
        for (index, class) in self.classes.iter().enumerate() {
            let _ = writeln!(out, "  [{index}] {} extras={:?}", class.name, class.extras);
        }
        let _ = writeln!(out, "KEYS");
        for (index, key) in self.keys.iter().enumerate() {
            let _ = writeln!(out, "  [{index}] {key}");
        }
        let _ = writeln!(out, "OBJECTS");
        for (index, object) in self.objects.iter().enumerate() {
            let class = &self.classes[object.class as usize].name;
            let _ = writeln!(out, "  [{index}] {class}");
            for value in &self.values[object.value_start as usize
                ..(object.value_start + object.value_count) as usize]
            {
                let key = &self.keys[value.key as usize];
                match &value.value {
                    CoderValueKind::ObjectRef(target) => {
                        let target_class = self
                            .objects
                            .get(*target as usize)
                            .map(|o| self.classes[o.class as usize].name.as_str())
                            .unwrap_or("?");
                        let _ = writeln!(out, "    {key} = <object {target} {target_class}>");
                    }
                    CoderValueKind::Data(data) => {
                        let _ = writeln!(out, "    {key} = data {}", hex(data));
                    }
                    other => {
                        let _ = writeln!(out, "    {key} = {other:?}");
                    }
                }
            }
        }
        out
    }

    /// Order-independent dump: walks the object graph from the archive root,
    /// printing each object's class and properties sorted by key name, with
    /// references as stable visit ids. Two archives with the same object graph
    /// dump identically even if their tables are ordered differently.
    pub fn canonical_graph_dump(&self) -> String {
        let mut out = String::new();
        let mut visit: Vec<Option<usize>> = vec![None; self.objects.len()];
        let mut queue = std::collections::VecDeque::new();
        let mut next = 0;
        let assign = |target: usize, visit: &mut Vec<Option<usize>>, queue: &mut std::collections::VecDeque<usize>, next: &mut usize| {
            if visit[target].is_none() {
                visit[target] = Some(*next);
                *next += 1;
                queue.push_back(target);
            }
            visit[target].unwrap()
        };
        if !self.objects.is_empty() {
            visit[0] = Some(0);
            next = 1;
            queue.push_back(0);
        }
        while let Some(object_index) = queue.pop_front() {
            let id = visit[object_index].unwrap();
            let object = &self.objects[object_index];
            let class = &self.classes[object.class as usize];
            let fallbacks: Vec<&str> = class
                .extras
                .iter()
                .map(|extra| self.classes[*extra as usize].name.as_str())
                .collect();
            let _ = writeln!(
                out,
                "#{id} {}{}",
                class.name,
                if fallbacks.is_empty() {
                    String::new()
                } else {
                    format!(" fallbacks={fallbacks:?}")
                },
            );
            let mut properties = Vec::new();
            for value in &self.values[object.value_start as usize
                ..(object.value_start + object.value_count) as usize]
            {
                let key = &self.keys[value.key as usize];
                let rendered = match &value.value {
                    CoderValueKind::ObjectRef(target) => {
                        let target_id = assign(
                            *target as usize,
                            &mut visit,
                            &mut queue,
                            &mut next,
                        );
                        format!("#{target_id}")
                    }
                    CoderValueKind::Data(data) => format!("data {}", hex(data)),
                    other => format!("{other:?}"),
                };
                properties.push((key.clone(), rendered));
            }
            properties.sort();
            for (key, rendered) in properties {
                let _ = writeln!(out, "  {key} = {rendered}");
            }
        }
        out
    }
}

fn read_u8(bytes: &[u8], pos: &mut usize) -> Result<u8, String> {
    let byte = *bytes
        .get(*pos)
        .ok_or_else(|| "truncated u8".to_string())?;
    *pos += 1;
    Ok(byte)
}

fn read_u16(bytes: &[u8], pos: &mut usize) -> Result<u16, String> {
    let slice = bytes
        .get(*pos..*pos + 2)
        .ok_or_else(|| "truncated u16".to_string())?;
    *pos += 2;
    Ok(u16::from_le_bytes(slice.try_into().unwrap()))
}

fn read_u64(bytes: &[u8], pos: &mut usize) -> Result<u64, String> {
    let slice = bytes
        .get(*pos..*pos + 8)
        .ok_or_else(|| "truncated u64".to_string())?;
    *pos += 8;
    Ok(u64::from_le_bytes(slice.try_into().unwrap()))
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> NibArchive {
        NibArchive {
            coder_version: 10,
            objects: vec![
                Object {
                    class: 0,
                    value_start: 0,
                    value_count: 2,
                },
                Object {
                    class: 1,
                    value_start: 2,
                    value_count: 1,
                },
            ],
            keys: vec!["UINibObjectsKey".to_string(), "UIBounds".to_string()],
            values: vec![
                CoderValue {
                    key: 0,
                    value: CoderValueKind::ObjectRef(1),
                },
                CoderValue {
                    key: 1,
                    value: CoderValueKind::Data(vec![0, 0, 0, 0, 0, 0, 89, 64]),
                },
                CoderValue {
                    key: 0,
                    value: CoderValueKind::True,
                },
            ],
            classes: vec![
                ClassName {
                    extras: vec![],
                    name: "NSObject".to_string(),
                },
                ClassName {
                    extras: vec![7],
                    name: "UIView".to_string(),
                },
            ],
            has_trailer: true,
        }
    }

    #[test]
    fn round_trips_through_encode_and_parse() {
        let archive = sample();
        let encoded = archive.encode();
        let parsed = NibArchive::parse(&encoded).expect("parse");
        assert_eq!(parsed, archive);
        assert_eq!(parsed.encode(), encoded);
    }

    #[test]
    fn encodes_header_offsets() {
        let encoded = sample().encode();
        assert!(encoded.starts_with(b"NIBArchive"));
        assert!(encoded.ends_with(b"LNE\0"));
        let mut pos = 10;
        assert_eq!(read_u32(&encoded, &mut pos).unwrap(), 1);
        assert_eq!(read_u32(&encoded, &mut pos).unwrap(), 10);
        assert_eq!(read_u32(&encoded, &mut pos).unwrap(), 2); // objects
        assert_eq!(read_u32(&encoded, &mut pos).unwrap(), 50); // object offset
    }

    #[test]
    fn vint_round_trips() {
        for value in [0u32, 1, 127, 128, 300, 16383, 16384, 1 << 21, u32::MAX] {
            let mut bytes = Vec::new();
            write_vint(&mut bytes, value);
            let mut pos = 0;
            assert_eq!(read_vint(&bytes, &mut pos).unwrap(), value);
            assert_eq!(pos, bytes.len());
        }
    }

    #[test]
    fn vint_matches_observed_encoding() {
        // 0x88 0x80 == 8: low chunk first, stop bit on the last byte.
        let mut bytes = Vec::new();
        write_vint(&mut bytes, 8);
        assert_eq!(bytes, vec![0x88]);
        let mut bytes = Vec::new();
        write_vint(&mut bytes, 300);
        assert_eq!(bytes, vec![0x2c, 0x82]);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(NibArchive::parse(b"nope").is_err());
        assert!(NibArchive::parse(b"not an archive at all, definitely not").is_err());
    }

    #[test]
    fn dumps_object_graph() {
        let dump = sample().canonical_dump();
        assert!(dump.contains("UINibObjectsKey = <object 1 UIView>"));
        assert!(dump.contains("UIBounds = data 0000000000005940"));
    }
}
