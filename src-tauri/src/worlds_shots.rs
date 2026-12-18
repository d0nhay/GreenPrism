use chrono::{DateTime, Local};
use regex::Regex;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::state::AppState;
use crate::utils::{
    copy_image_to_clipboard, image_bytes_to_data_uri, image_file_to_data_uri, safe_join,
    strip_mc_motd,
};

pub fn get_instance_worlds(state: &AppState, inst_id: &str) -> Value {
    let saves_dir = state.instances_dir.join(inst_id).join("saves");
    if !saves_dir.is_dir() {
        return json!([]);
    }
    let mut entries: Vec<(f64, Value)> = Vec::new();
    let Ok(rd) = fs::read_dir(&saves_dir) else {
        return json!([]);
    };
    for de in rd.flatten() {
        let full = de.path();
        if !full.is_dir() {
            continue;
        }
        let folder = de.file_name().to_string_lossy().to_string();
        let mut total_bytes: u64 = 0;
        let mut latest_mtime = fs::metadata(&full)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        for w_entry in WalkDir::new(&full).into_iter().flatten() {
            if w_entry.file_type().is_file() {
                if let Ok(st) = w_entry.metadata() {
                    total_bytes += st.len();
                    if let Ok(mt) = st.modified() {
                        if mt > latest_mtime {
                            latest_mtime = mt;
                        }
                    }
                }
            }
        }
        let icon_uri = image_file_to_data_uri(&full.join("icon.png"), 700 * 1024);
        let dt: DateTime<Local> = DateTime::from(latest_mtime);
        let mtime_f = latest_mtime
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let size_mb = ((total_bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0;
        entries.push((
            mtime_f,
            json!({
                "folder": folder,
                "size_mb": size_mb,
                "modified": dt.format("%d.%m.%Y %H:%M").to_string(),
                "mtime": mtime_f,
                "icon": icon_uri
            }),
        ));
    }
    entries.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    Value::Array(entries.into_iter().map(|(_, v)| v).collect())
}

pub async fn backup_world(state: &AppState, inst_id: &str, world_folder: &str) -> Value {
    let saves_dir = state.instances_dir.join(inst_id).join("saves");
    let world_path = match safe_join(&saves_dir, world_folder, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if !world_path.is_dir() {
        return json!({ "ok": false, "error": "Папка мира не найдена" });
    }
    let backups_dir = state.instances_dir.join(inst_id).join("backups");
    let _ = fs::create_dir_all(&backups_dir);
    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    static RE_SAFE: OnceLock<Regex> = OnceLock::new();
    let re_safe = RE_SAFE.get_or_init(|| Regex::new(r"[^a-zA-Z0-9а-яА-ЯёЁ._-]").unwrap());
    let safe_name = re_safe.replace_all(world_folder, "_");
    let zip_name = format!("{}_{}.zip", safe_name, stamp);
    let zip_path = backups_dir.join(&zip_name);

    state.set_status(&format!("Архивация мира «{}»...", world_folder), Some(0.5), Some(true));

    let z_path = zip_path.clone();
    let s_dir = saves_dir.clone();
    let w_path = world_path.clone();
    let res = tokio::task::spawn_blocking(move || -> Result<u64, String> {
        let file = File::create(&z_path).map_err(|e| e.to_string())?;
        let mut zf = ZipWriter::new(file);
        let opts = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut buf = Vec::new();
        for entry in WalkDir::new(&w_path).into_iter().flatten() {
            if !entry.file_type().is_file() {
                continue;
            }
            let fp = entry.path();
            let Ok(rel) = fp.strip_prefix(&s_dir) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if let Ok(mut inf) = File::open(fp) {
                buf.clear();
                if inf.read_to_end(&mut buf).is_ok() {
                    if zf.start_file(rel_str, opts).is_ok() {
                        let _ = zf.write_all(&buf);
                    }
                }
            }
        }
        zf.finish().map_err(|e| e.to_string())?;
        Ok(fs::metadata(&z_path).map(|m| m.len()).unwrap_or(0))
    })
    .await;

    match res {
        Ok(Ok(bytes)) => {
            let size_mb = ((bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0;
            state.set_status(
                &format!("Бэкап создан: {} ({} МБ)", zip_name, size_mb),
                Some(1.0),
                Some(false),
            );
            json!({ "ok": true, "filename": zip_name, "size_mb": size_mb })
        }
        Ok(Err(e)) => {
            state.set_status("Ошибка создания бэкапа", Some(0.0), Some(false));
            json!({ "ok": false, "error": e })
        }
        Err(e) => {
            state.set_status("Ошибка создания бэкапа", Some(0.0), Some(false));
            json!({ "ok": false, "error": e.to_string() })
        }
    }
}

pub fn delete_world(state: &AppState, inst_id: &str, world_folder: &str) -> Value {
    let inst_dir = match safe_join(&state.instances_dir, inst_id, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let world_path = match safe_join(&inst_dir.join("saves"), world_folder, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if world_path.is_dir() {
        if let Err(e) = fs::remove_dir_all(world_path) {
            return json!({ "ok": false, "error": e.to_string() });
        }
    }
    json!({ "ok": true })
}

pub fn get_instance_screenshots(state: &AppState, inst_id: &str, offset: usize, limit: usize) -> Value {
    let shot_dir = state.instances_dir.join(inst_id).join("screenshots");
    if !shot_dir.is_dir() {
        return json!({ "items": [], "total": 0, "has_more": false });
    }
    let mut entries = Vec::new();
    if let Ok(rd) = fs::read_dir(&shot_dir) {
        for de in rd.flatten() {
            let p = de.path();
            if !p.is_file() {
                continue;
            }
            let fn_s = de.file_name().to_string_lossy().to_string();
            let low = fn_s.to_lowercase();
            if !(low.ends_with(".png")
                || low.ends_with(".jpg")
                || low.ends_with(".jpeg")
                || low.ends_with(".webp"))
            {
                continue;
            }
            if let Ok(st) = de.metadata() {
                let mt = st.modified().unwrap_or(UNIX_EPOCH);
                entries.push((mt, st.len(), fn_s, p));
            }
        }
    }
    entries.sort_by(|a, b| b.0.cmp(&a.0));
    let total = entries.len();
    let lim = limit.clamp(1, 48);
    let end = (offset + lim).min(total);
    let mut items = Vec::new();
    if offset < total {
        for (mt, size, fn_s, fp) in &entries[offset..end] {
            if let Ok(bytes) = fs::read(fp) {
                let uri = image_bytes_to_data_uri(&bytes, 8 * 1024 * 1024);
                if !uri.is_empty() {
                    let dt: DateTime<Local> = DateTime::from(*mt);
                    items.push(json!({
                        "filename": fn_s,
                        "date": dt.format("%d.%m.%Y %H:%M").to_string(),
                        "size_kb": (*size as f64 / 1024.0).round() as u64,
                        "uri": uri
                    }));
                }
            }
        }
    }
    json!({
        "items": items,
        "total": total,
        "next_offset": end,
        "has_more": end < total
    })
}

pub fn delete_screenshot(state: &AppState, inst_id: &str, filename: &str) -> Value {
    let shot_dir = state.instances_dir.join(inst_id).join("screenshots");
    let fp = match safe_join(&shot_dir, filename, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if fp.is_file() {
        if let Err(e) = fs::remove_file(fp) {
            return json!({ "ok": false, "error": e.to_string() });
        }
    }
    json!({ "ok": true })
}

pub async fn copy_screenshot_to_clipboard(state: &AppState, inst_id: &str, filename: &str) -> Value {
    let shot_dir = state.instances_dir.join(inst_id).join("screenshots");
    let fp = match safe_join(&shot_dir, filename, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if !fp.is_file() {
        return json!({ "ok": false, "error": "Файл скриншота не найден" });
    }
    let ok = tokio::task::spawn_blocking(move || copy_image_to_clipboard(&fp))
        .await
        .unwrap_or(false);
    if ok {
        json!({ "ok": true })
    } else {
        json!({ "ok": false, "error": "Не удалось поместить изображение в буфер обмена" })
    }
}

fn pack_varint(mut val: u32) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut b = (val & 0x7F) as u8;
        val >>= 7;
        if val != 0 {
            b |= 0x80;
            out.push(b);
        } else {
            out.push(b);
            break;
        }
    }
    out
}

async fn read_varint(stream: &mut TcpStream) -> Result<u32, String> {
    let mut num_read = 0;
    let mut result: u32 = 0;
    loop {
        let mut b = [0u8; 1];
        stream
            .read_exact(&mut b)
            .await
            .map_err(|e| e.to_string())?;
        let byte = b[0];
        result |= ((byte & 0x7F) as u32) << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            return Err("Некорректный VarInt".to_string());
        }
        if (byte & 0x80) == 0 {
            return Ok(result);
        }
    }
}

pub async fn ping_mc_server(address: &str) -> Value {
    let raw = address.trim();
    if raw.is_empty() {
        return json!({ "ok": false, "error": "Адрес не указан" });
    }
    let mut host = raw.to_string();
    let mut port: u16 = 25565;
    if !raw.starts_with('[') {
        if let Some((h, p)) = raw.rsplit_once(':') {
            if let Ok(parsed) = p.parse::<u16>() {
                host = h.trim().to_string();
                port = parsed;
            }
        }
    }

    let addr = format!("{}:{}", host, port);
    let res = tokio::time::timeout(Duration::from_secs(5), async {
        let t0 = Instant::now();
        let mut stream = TcpStream::connect(&addr)
            .await
            .map_err(|e| e.to_string())?;
        let connect_ms = t0.elapsed().as_millis() as i64;

        let host_bytes = host.as_bytes();
        let mut hs = Vec::new();
        hs.push(0x00);
        hs.extend_from_slice(&pack_varint(767));
        hs.extend_from_slice(&pack_varint(host_bytes.len() as u32));
        hs.extend_from_slice(host_bytes);
        hs.extend_from_slice(&port.to_be_bytes());
        hs.extend_from_slice(&pack_varint(1));

        let mut pkt = pack_varint(hs.len() as u32);
        pkt.extend_from_slice(&hs);
        stream.write_all(&pkt).await.map_err(|e| e.to_string())?;
        stream
            .write_all(&[0x01, 0x00])
            .await
            .map_err(|e| e.to_string())?;

        let _pkt_len = read_varint(&mut stream).await?;
        let pkt_id = read_varint(&mut stream).await?;
        if pkt_id != 0 {
            return Err("Сервер вернул нестандартный ответ".to_string());
        }
        let str_len = read_varint(&mut stream).await? as usize;
        if str_len > 2 * 1024 * 1024 {
            return Err("Ответ сервера слишком велик".to_string());
        }
        let mut json_buf = vec![0u8; str_len];
        stream
            .read_exact(&mut json_buf)
            .await
            .map_err(|e| e.to_string())?;
        let payload: Value =
            serde_json::from_slice(&json_buf).map_err(|e| e.to_string())?;

        let mut ping_ms = connect_ms;
        let t_ping = Instant::now();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let mut ping_pkt = vec![0x09, 0x01];
        ping_pkt.extend_from_slice(&now_ms.to_be_bytes());
        if stream.write_all(&ping_pkt).await.is_ok() {
            if read_varint(&mut stream).await.is_ok() && read_varint(&mut stream).await.is_ok() {
                let mut pong = [0u8; 8];
                if stream.read_exact(&mut pong).await.is_ok() {
                    ping_ms = (t_ping.elapsed().as_millis() as i64).max(1);
                }
            }
        }

        static RE_FMT: OnceLock<Regex> = OnceLock::new();
        let re_fmt = RE_FMT.get_or_init(|| Regex::new(r"§.").unwrap());
        let online = payload
            .pointer("/players/online")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let max = payload
            .pointer("/players/max")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let ver_raw = payload
            .pointer("/version/name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let ver: String = re_fmt
            .replace_all(ver_raw, "")
            .trim()
            .chars()
            .take(40)
            .collect();
        let motd_raw = payload
            .get("description")
            .map(strip_mc_motd)
            .unwrap_or_default();
        let motd: String = motd_raw
            .replace('\n', " ")
            .trim()
            .chars()
            .take(140)
            .collect();
        let favicon = payload
            .get("favicon")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("data:image/"))
            .unwrap_or("")
            .to_string();

        Ok::<Value, String>(json!({
            "ok": true,
            "online": online,
            "max": max,
            "ping_ms": ping_ms,
            "version": ver,
            "motd": motd,
            "favicon": favicon
        }))
    })
    .await;

    match res {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => json!({ "ok": false, "error": e }),
        Err(_) => json!({ "ok": false, "error": "Таймаут подключения" }),
    }
}
