use chrono::{DateTime, Local};
use regex::Regex;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::state::AppState;
use crate::utils::{
    copy_image_to_clipboard, image_bytes_to_data_uri, image_file_to_data_uri, is_safe_single_name,
    safe_join, strip_mc_motd, supports_quick_play,
};

pub fn get_instance_worlds(state: &AppState, inst_id: &str) -> Value {
    let saves_dir = state.instances_dir.join(inst_id).join("saves");
    if !saves_dir.is_dir() {
        return json!([]);
    }
    let can_quick_play = state
        .find_instance(inst_id)
        .and_then(|i| i.get("version").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .map(|v| supports_quick_play(&v))
        .unwrap_or(false);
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
                "icon": icon_uri,
                "can_quick_play": can_quick_play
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
    if state.running_inst_id.read().unwrap().as_deref() == Some(inst_id) {
        return json!({ "ok": false, "error": "Сначала закройте запущенную игру этой сборки" });
    }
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

fn strip_backup_timestamp(filename: &str) -> String {
    let stem = filename
        .strip_suffix(".zip")
        .or_else(|| filename.strip_suffix(".ZIP"))
        .unwrap_or(filename);
    static RE_STAMP: OnceLock<Regex> = OnceLock::new();
    let re_stamp = RE_STAMP.get_or_init(|| Regex::new(r"_\d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}$").unwrap());
    let cleaned = re_stamp.replace(stem, "").trim().to_string();
    static RE_BAD: OnceLock<Regex> = OnceLock::new();
    let re_bad = RE_BAD.get_or_init(|| Regex::new(r#"[<>:"/\\|?*]"#).unwrap());
    let safe = re_bad.replace_all(&cleaned, "_").trim_matches('.').trim().to_string();
    if safe.is_empty() || !is_safe_single_name(&safe) {
        "RestoredWorld".to_string()
    } else {
        safe
    }
}

fn infer_world_name_from_zip(zip_path: &Path, fallback_filename: &str) -> String {
    if let Ok(file) = File::open(zip_path) {
        if let Ok(mut archive) = ZipArchive::new(file) {
            let limit = archive.len().min(64);
            for idx in 0..limit {
                if let Ok(entry) = archive.by_index(idx) {
                    let norm = entry.name().replace('\\', "/");
                    let trimmed = norm.trim_start_matches('/');
                    if trimmed.is_empty() || trimmed.starts_with("__MACOSX/") {
                        continue;
                    }
                    if let Some((first, _rest)) = trimmed.split_once('/') {
                        if !first.is_empty() && is_safe_single_name(first) {
                            return first.to_string();
                        }
                    }
                }
            }
        }
    }
    strip_backup_timestamp(fallback_filename)
}

pub fn get_world_backups(state: &AppState, inst_id: &str) -> Value {
    let backups_dir = state.instances_dir.join(inst_id).join("backups");
    if !backups_dir.is_dir() {
        return json!([]);
    }
    let mut entries: Vec<(f64, Value)> = Vec::new();
    let Ok(rd) = fs::read_dir(&backups_dir) else {
        return json!([]);
    };
    for de in rd.flatten() {
        let p = de.path();
        if !p.is_file() {
            continue;
        }
        let filename = de.file_name().to_string_lossy().to_string();
        if !filename.to_lowercase().ends_with(".zip") {
            continue;
        }
        let Ok(st) = de.metadata() else {
            continue;
        };
        let mt = st.modified().unwrap_or(UNIX_EPOCH);
        let dt: DateTime<Local> = DateTime::from(mt);
        let mtime_f = mt
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        let size_mb = ((st.len() as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0;
        let world_folder = infer_world_name_from_zip(&p, &filename);
        entries.push((
            mtime_f,
            json!({
                "filename": filename,
                "world_folder": world_folder,
                "size_mb": size_mb,
                "modified": dt.format("%d.%m.%Y %H:%M").to_string(),
                "mtime": mtime_f
            }),
        ));
    }
    entries.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    Value::Array(entries.into_iter().map(|(_, v)| v).collect())
}

pub async fn restore_world_backup(state: &AppState, inst_id: &str, filename: &str) -> Value {
    if state.running_inst_id.read().unwrap().as_deref() == Some(inst_id) {
        return json!({ "ok": false, "error": "Сначала закройте запущенную игру этой сборки" });
    }
    if !is_safe_single_name(filename) || !filename.to_lowercase().ends_with(".zip") {
        return json!({ "ok": false, "error": "Некорректное имя файла бэкапа" });
    }
    let inst_dir = match safe_join(&state.instances_dir, inst_id, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let backups_dir = inst_dir.join("backups");
    let zip_path = match safe_join(&backups_dir, filename, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if !zip_path.is_file() {
        return json!({ "ok": false, "error": "Файл бэкапа не найден" });
    }
    let saves_dir = inst_dir.join("saves");
    let _ = fs::create_dir_all(&saves_dir);

    state.set_status(&format!("Восстановление бэкапа «{}»...", filename), Some(0.5), Some(true));

    let fname_owned = filename.to_string();
    let res = tokio::task::spawn_blocking(move || -> Result<String, String> {
        let file = File::open(&zip_path).map_err(|e| format!("Не удалось открыть архив: {}", e))?;
        let mut archive = ZipArchive::new(file).map_err(|e| format!("Повреждённый архив бэкапа: {}", e))?;

        let mut single_top: Option<String> = None;
        let mut has_nested_under_top = false;
        let mut mixed_or_root = false;

        for idx in 0..archive.len() {
            let entry = archive.by_index(idx).map_err(|e| e.to_string())?;
            let norm = entry.name().replace('\\', "/");
            let trimmed = norm.trim_start_matches('/');
            if trimmed.is_empty() || trimmed.starts_with("__MACOSX/") {
                continue;
            }
            if let Some((first, rest)) = trimmed.split_once('/') {
                if first.is_empty() || !is_safe_single_name(first) {
                    mixed_or_root = true;
                    break;
                }
                match &single_top {
                    None => single_top = Some(first.to_string()),
                    Some(existing) if existing != first => {
                        mixed_or_root = true;
                        break;
                    }
                    _ => {}
                }
                if !rest.is_empty() {
                    has_nested_under_top = true;
                }
            } else {
                mixed_or_root = true;
                break;
            }
        }

        let (target_folder, strip_top) = match single_top {
            Some(top) if !mixed_or_root && has_nested_under_top => (top, false),
            _ => (strip_backup_timestamp(&fname_owned), true),
        };

        let staging_dir = saves_dir.join(format!(".gp_restore_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&staging_dir).map_err(|e| e.to_string())?;
        let extract_root = if strip_top {
            let sub = staging_dir.join(&target_folder);
            fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
            sub
        } else {
            staging_dir.clone()
        };

        let mut extracted_files = 0usize;
        for idx in 0..archive.len() {
            let mut entry = match archive.by_index(idx) {
                Ok(e) => e,
                Err(e) => {
                    let _ = fs::remove_dir_all(&staging_dir);
                    return Err(format!("Ошибка чтения записи архива: {}", e));
                }
            };
            let norm = entry.name().replace('\\', "/");
            let trimmed = norm.trim_start_matches('/');
            if trimmed.is_empty() || trimmed.starts_with("__MACOSX/") {
                continue;
            }
            let out_path = match safe_join(&extract_root, trimmed, false) {
                Ok(p) => p,
                Err(_) => continue,
            };
            if entry.is_dir() || trimmed.ends_with('/') {
                let _ = fs::create_dir_all(&out_path);
                continue;
            }
            if let Some(parent) = out_path.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    let _ = fs::remove_dir_all(&staging_dir);
                    return Err(e.to_string());
                }
            }
            let mut out_file = match File::create(&out_path) {
                Ok(f) => f,
                Err(e) => {
                    let _ = fs::remove_dir_all(&staging_dir);
                    return Err(e.to_string());
                }
            };
            if let Err(e) = std::io::copy(&mut entry, &mut out_file) {
                let _ = fs::remove_dir_all(&staging_dir);
                return Err(format!("Ошибка распаковки файла: {}", e));
            }
            extracted_files += 1;
        }

        let staged_world = staging_dir.join(&target_folder);
        if extracted_files == 0 || !staged_world.is_dir() {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err("Архив бэкапа пуст или повреждён".to_string());
        }

        let final_world = saves_dir.join(&target_folder);
        let old_backup = saves_dir.join(format!(".gp_old_{}", uuid::Uuid::new_v4().simple()));
        let mut moved_old = false;
        if final_world.exists() {
            if let Err(e) = fs::rename(&final_world, &old_backup) {
                let _ = fs::remove_dir_all(&staging_dir);
                return Err(format!("Не удалось заменить текущий мир: {}", e));
            }
            moved_old = true;
        }

        if let Err(e) = fs::rename(&staged_world, &final_world) {
            if moved_old {
                let _ = fs::rename(&old_backup, &final_world);
            }
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(format!("Не удалось поместить восстановленный мир: {}", e));
        }

        if moved_old {
            let _ = fs::remove_dir_all(&old_backup);
        }
        let _ = fs::remove_dir_all(&staging_dir);
        Ok(target_folder)
    })
    .await;

    match res {
        Ok(Ok(folder)) => {
            state.set_status(
                &format!("Мир «{}» восстановлен", folder),
                Some(1.0),
                Some(false),
            );
            json!({ "ok": true, "world_folder": folder })
        }
        Ok(Err(e)) => {
            state.set_status("Ошибка восстановления бэкапа", Some(0.0), Some(false));
            json!({ "ok": false, "error": e })
        }
        Err(e) => {
            state.set_status("Ошибка восстановления бэкапа", Some(0.0), Some(false));
            json!({ "ok": false, "error": e.to_string() })
        }
    }
}

pub fn delete_world_backup(state: &AppState, inst_id: &str, filename: &str) -> Value {
    if !is_safe_single_name(filename) || !filename.to_lowercase().ends_with(".zip") {
        return json!({ "ok": false, "error": "Некорректное имя файла бэкапа" });
    }
    let inst_dir = match safe_join(&state.instances_dir, inst_id, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    let zip_path = match safe_join(&inst_dir.join("backups"), filename, false) {
        Ok(p) => p,
        Err(e) => return json!({ "ok": false, "error": e }),
    };
    if zip_path.is_file() {
        if let Err(e) = fs::remove_file(zip_path) {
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
