use serde_json::{json, Value};
use std::fs;
use std::path::Path;

use crate::state::AppState;
use crate::utils::{safe_join, write_atomic_bytes};

const MAX_SERVERS_DAT_BYTES: usize = 16 * 1024 * 1024;
const MAX_NBT_DEPTH: usize = 32;
const MAX_LIST_LEN: usize = 100_000;

#[derive(Debug, Clone, PartialEq)]
enum NbtValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<i8>),
    String(String),
    List(u8, Vec<NbtValue>),
    Compound(Vec<(String, NbtValue)>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl NbtValue {
    fn tag_id(&self) -> u8 {
        match self {
            NbtValue::Byte(_) => 1,
            NbtValue::Short(_) => 2,
            NbtValue::Int(_) => 3,
            NbtValue::Long(_) => 4,
            NbtValue::Float(_) => 5,
            NbtValue::Double(_) => 6,
            NbtValue::ByteArray(_) => 7,
            NbtValue::String(_) => 8,
            NbtValue::List(_, _) => 9,
            NbtValue::Compound(_) => 10,
            NbtValue::IntArray(_) => 11,
            NbtValue::LongArray(_) => 12,
        }
    }
}

struct NbtReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> NbtReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| "NBT overflow".to_string())?;
        if end > self.data.len() {
            return Err("Неожиданный конец файла servers.dat".to_string());
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_i8(&mut self) -> Result<i8, String> {
        Ok(self.read_u8()? as i8)
    }

    fn read_i16(&mut self) -> Result<i16, String> {
        let b = self.read_bytes(2)?;
        Ok(i16::from_be_bytes([b[0], b[1]]))
    }

    fn read_u16(&mut self) -> Result<u16, String> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn read_i32(&mut self) -> Result<i32, String> {
        let b = self.read_bytes(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_i64(&mut self) -> Result<i64, String> {
        let b = self.read_bytes(8)?;
        Ok(i64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_f32(&mut self) -> Result<f32, String> {
        let b = self.read_bytes(4)?;
        Ok(f32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_f64(&mut self) -> Result<f64, String> {
        let b = self.read_bytes(8)?;
        Ok(f64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_string(&mut self) -> Result<String, String> {
        let len = self.read_u16()? as usize;
        let bytes = self.read_bytes(len)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn read_payload(&mut self, tag: u8, depth: usize) -> Result<NbtValue, String> {
        if depth > MAX_NBT_DEPTH {
            return Err("Превышена глубина вложенности NBT".to_string());
        }
        match tag {
            1 => Ok(NbtValue::Byte(self.read_i8()?)),
            2 => Ok(NbtValue::Short(self.read_i16()?)),
            3 => Ok(NbtValue::Int(self.read_i32()?)),
            4 => Ok(NbtValue::Long(self.read_i64()?)),
            5 => Ok(NbtValue::Float(self.read_f32()?)),
            6 => Ok(NbtValue::Double(self.read_f64()?)),
            7 => {
                let len = self.read_i32()?;
                if len < 0 || (len as usize) > MAX_SERVERS_DAT_BYTES {
                    return Err("Некорректная длина ByteArray".to_string());
                }
                let raw = self.read_bytes(len as usize)?;
                Ok(NbtValue::ByteArray(raw.iter().map(|b| *b as i8).collect()))
            }
            8 => Ok(NbtValue::String(self.read_string()?)),
            9 => {
                let elem_tag = self.read_u8()?;
                let len = self.read_i32()?;
                if len <= 0 {
                    return Ok(NbtValue::List(elem_tag, Vec::new()));
                }
                let len_u = len as usize;
                if len_u > MAX_LIST_LEN {
                    return Err("Слишком длинный список NBT".to_string());
                }
                let mut items = Vec::with_capacity(len_u.min(256));
                for _ in 0..len_u {
                    items.push(self.read_payload(elem_tag, depth + 1)?);
                }
                Ok(NbtValue::List(elem_tag, items))
            }
            10 => {
                let mut entries = Vec::new();
                loop {
                    let t = self.read_u8()?;
                    if t == 0 {
                        break;
                    }
                    let name = self.read_string()?;
                    let val = self.read_payload(t, depth + 1)?;
                    entries.push((name, val));
                }
                Ok(NbtValue::Compound(entries))
            }
            11 => {
                let len = self.read_i32()?;
                if len < 0 || (len as usize) > MAX_LIST_LEN {
                    return Err("Некорректная длина IntArray".to_string());
                }
                let mut items = Vec::with_capacity((len as usize).min(256));
                for _ in 0..len {
                    items.push(self.read_i32()?);
                }
                Ok(NbtValue::IntArray(items))
            }
            12 => {
                let len = self.read_i32()?;
                if len < 0 || (len as usize) > MAX_LIST_LEN {
                    return Err("Некорректная длина LongArray".to_string());
                }
                let mut items = Vec::with_capacity((len as usize).min(256));
                for _ in 0..len {
                    items.push(self.read_i64()?);
                }
                Ok(NbtValue::LongArray(items))
            }
            other => Err(format!("Неизвестный тег NBT: {}", other)),
        }
    }
}

fn write_string(out: &mut Vec<u8>, s: &str) -> Result<(), String> {
    let bytes = s.as_bytes();
    if bytes.len() > u16::MAX as usize {
        return Err("Строка NBT слишком длинная".to_string());
    }
    out.extend_from_slice(&(bytes.len() as u16).to_be_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn write_payload(out: &mut Vec<u8>, val: &NbtValue) -> Result<(), String> {
    match val {
        NbtValue::Byte(v) => out.push(*v as u8),
        NbtValue::Short(v) => out.extend_from_slice(&v.to_be_bytes()),
        NbtValue::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        NbtValue::Long(v) => out.extend_from_slice(&v.to_be_bytes()),
        NbtValue::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
        NbtValue::Double(v) => out.extend_from_slice(&v.to_be_bytes()),
        NbtValue::ByteArray(arr) => {
            out.extend_from_slice(&(arr.len() as i32).to_be_bytes());
            for b in arr {
                out.push(*b as u8);
            }
        }
        NbtValue::String(s) => write_string(out, s)?,
        NbtValue::List(elem_tag, items) => {
            let tag_to_write = if items.is_empty() && *elem_tag == 0 {
                10
            } else {
                *elem_tag
            };
            out.push(tag_to_write);
            out.extend_from_slice(&(items.len() as i32).to_be_bytes());
            for item in items {
                write_payload(out, item)?;
            }
        }
        NbtValue::Compound(entries) => {
            for (k, v) in entries {
                out.push(v.tag_id());
                write_string(out, k)?;
                write_payload(out, v)?;
            }
            out.push(0);
        }
        NbtValue::IntArray(arr) => {
            out.extend_from_slice(&(arr.len() as i32).to_be_bytes());
            for x in arr {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
        NbtValue::LongArray(arr) => {
            out.extend_from_slice(&(arr.len() as i32).to_be_bytes());
            for x in arr {
                out.extend_from_slice(&x.to_be_bytes());
            }
        }
    }
    Ok(())
}

fn read_servers_nbt(path: &Path) -> Result<(String, Vec<(String, NbtValue)>), String> {
    if !path.is_file() {
        return Ok((
            String::new(),
            vec![("servers".to_string(), NbtValue::List(10, Vec::new()))],
        ));
    }
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() as usize > MAX_SERVERS_DAT_BYTES {
        return Err("Файл servers.dat слишком большой".to_string());
    }
    let data = fs::read(path).map_err(|e| e.to_string())?;
    if data.is_empty() {
        return Ok((
            String::new(),
            vec![("servers".to_string(), NbtValue::List(10, Vec::new()))],
        ));
    }
    let mut reader = NbtReader::new(&data);
    let root_tag = reader.read_u8()?;
    if root_tag != 10 {
        return Err("Некорректный формат servers.dat".to_string());
    }
    let root_name = reader.read_string()?;
    match reader.read_payload(10, 0)? {
        NbtValue::Compound(entries) => Ok((root_name, entries)),
        _ => Err("Некорректный корень servers.dat".to_string()),
    }
}

fn write_servers_nbt(path: &Path, root_name: &str, entries: &[(String, NbtValue)]) -> Result<(), String> {
    let mut out = Vec::new();
    out.push(10);
    write_string(&mut out, root_name)?;
    write_payload(&mut out, &NbtValue::Compound(entries.to_vec()))?;
    write_atomic_bytes(path, &out)
}

fn compound_get_str<'a>(fields: &'a [(String, NbtValue)], key: &str) -> &'a str {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| match v {
            NbtValue::String(s) => Some(s.as_str()),
            _ => None,
        })
        .unwrap_or("")
}

fn compound_get_byte(fields: &[(String, NbtValue)], key: &str) -> i8 {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| match v {
            NbtValue::Byte(b) => Some(*b),
            _ => None,
        })
        .unwrap_or(0)
}

fn parse_servers_json(entries: &[(String, NbtValue)]) -> Value {
    let mut out = Vec::new();
    if let Some((_, NbtValue::List(_, items))) = entries.iter().find(|(k, _)| k == "servers") {
        for (raw_idx, item) in items.iter().enumerate() {
            let NbtValue::Compound(fields) = item else {
                continue;
            };
            if compound_get_byte(fields, "hidden") != 0 {
                continue;
            }
            let ip = compound_get_str(fields, "ip").trim();
            if ip.is_empty() {
                continue;
            }
            let name = compound_get_str(fields, "name").trim();
            let icon_raw = compound_get_str(fields, "icon").trim();
            let icon = if icon_raw.is_empty() {
                String::new()
            } else if icon_raw.starts_with("data:image/") {
                icon_raw.to_string()
            } else {
                format!("data:image/png;base64,{}", icon_raw)
            };
            out.push(json!({
                "index": raw_idx,
                "name": if name.is_empty() { ip } else { name },
                "ip": ip,
                "icon": icon
            }));
        }
    }
    Value::Array(out)
}

pub fn get_instance_servers(state: &AppState, inst_id: &str) -> Value {
    let Ok(inst_dir) = safe_join(&state.instances_dir, inst_id, false) else {
        return json!([]);
    };
    let path = inst_dir.join("servers.dat");
    match read_servers_nbt(&path) {
        Ok((_, entries)) => parse_servers_json(&entries),
        Err(_) => json!([]),
    }
}

pub fn add_instance_server(state: &AppState, inst_id: &str, name: &str, ip: &str) -> Value {
    let clean_ip = ip.trim();
    if clean_ip.is_empty() {
        return json!({ "ok": false, "error": "Укажите адрес сервера" });
    }
    let clean_name = if name.trim().is_empty() {
        clean_ip
    } else {
        name.trim()
    };
    let Ok(inst_dir) = safe_join(&state.instances_dir, inst_id, false) else {
        return json!({ "ok": false, "error": "Некорректная сборка" });
    };
    let path = inst_dir.join("servers.dat");
    let (root_name, mut entries) = match read_servers_nbt(&path) {
        Ok(r) => r,
        Err(e) => return json!({ "ok": false, "error": e }),
    };

    let new_srv = NbtValue::Compound(vec![
        ("ip".to_string(), NbtValue::String(clean_ip.to_string())),
        ("name".to_string(), NbtValue::String(clean_name.to_string())),
    ]);

    if let Some((_, NbtValue::List(elem_tag, list))) =
        entries.iter_mut().find(|(k, _)| k == "servers")
    {
        *elem_tag = 10;
        list.push(new_srv);
    } else {
        entries.push(("servers".to_string(), NbtValue::List(10, vec![new_srv])));
    }

    if let Err(e) = write_servers_nbt(&path, &root_name, &entries) {
        return json!({ "ok": false, "error": e });
    }
    json!({
        "ok": true,
        "servers": parse_servers_json(&entries)
    })
}

pub fn delete_instance_server(state: &AppState, inst_id: &str, index: usize) -> Value {
    let Ok(inst_dir) = safe_join(&state.instances_dir, inst_id, false) else {
        return json!({ "ok": false, "error": "Некорректная сборка" });
    };
    let path = inst_dir.join("servers.dat");
    if !path.is_file() {
        return json!({ "ok": true, "servers": [] });
    }
    let (root_name, mut entries) = match read_servers_nbt(&path) {
        Ok(r) => r,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if let Some((_, NbtValue::List(_, list))) = entries.iter_mut().find(|(k, _)| k == "servers") {
        if index < list.len() {
            list.remove(index);
        } else {
            return json!({ "ok": false, "error": "Сервер не найден" });
        }
    }
    if let Err(e) = write_servers_nbt(&path, &root_name, &entries) {
        return json!({ "ok": false, "error": e });
    }
    json!({
        "ok": true,
        "servers": parse_servers_json(&entries)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nbt_roundtrip_preserves_extra_tags_and_hidden() {
        let tmp = std::env::temp_dir().join(format!("gp_srv_test_{}.dat", uuid::Uuid::new_v4().simple()));
        let entries = vec![(
            "servers".to_string(),
            NbtValue::List(
                10,
                vec![
                    NbtValue::Compound(vec![
                        ("name".to_string(), NbtValue::String("HiddenSrv".to_string())),
                        ("ip".to_string(), NbtValue::String("hidden.local".to_string())),
                        ("hidden".to_string(), NbtValue::Byte(1)),
                    ]),
                    NbtValue::Compound(vec![
                        ("name".to_string(), NbtValue::String("Main".to_string())),
                        ("ip".to_string(), NbtValue::String("play.example.com".to_string())),
                        ("acceptTextures".to_string(), NbtValue::Byte(1)),
                        ("customInt".to_string(), NbtValue::Int(42)),
                    ]),
                ],
            ),
        )];
        write_servers_nbt(&tmp, "", &entries).expect("write failed");
        let (rname, mut loaded) = read_servers_nbt(&tmp).expect("read failed");
        assert_eq!(rname, "");
        let parsed = parse_servers_json(&loaded);
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["index"], 1);
        assert_eq!(arr[0]["name"], "Main");
        assert_eq!(arr[0]["ip"], "play.example.com");

        // Append and verify preservation of extra tags
        if let Some((_, NbtValue::List(_, list))) = loaded.iter_mut().find(|(k, _)| k == "servers") {
            list.push(NbtValue::Compound(vec![
                ("name".to_string(), NbtValue::String("Second".to_string())),
                ("ip".to_string(), NbtValue::String("127.0.0.1:25565".to_string())),
            ]));
        }
        write_servers_nbt(&tmp, &rname, &loaded).expect("rewrite failed");
        let (_, reloaded) = read_servers_nbt(&tmp).expect("reread failed");
        let parsed2 = parse_servers_json(&reloaded);
        assert_eq!(parsed2.as_array().unwrap().len(), 2);
        if let Some((_, NbtValue::List(_, list))) = reloaded.iter().find(|(k, _)| k == "servers") {
            if let NbtValue::Compound(fields) = &list[1] {
                assert!(fields.iter().any(|(k, v)| k == "customInt" && *v == NbtValue::Int(42)));
                assert!(fields.iter().any(|(k, v)| k == "acceptTextures" && *v == NbtValue::Byte(1)));
            } else {
                panic!("expected compound");
            }
        }
        let _ = fs::remove_file(&tmp);
    }
}
