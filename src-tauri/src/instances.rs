use futures_util::StreamExt;
use regex::Regex;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::AppHandle;

use crate::dialogs;
use crate::mc_install;
use crate::mc_versions;
use crate::state::AppState;
use crate::utils::{
    copy_dir_recursive, image_bytes_to_data_uri, is_safe_single_name, mc_to_neoforge_prefixes,
    neoforge_ver_to_mc, parse_ver_tuple, replace_file, safe_join,
};

pub fn set_theme(state: &AppState, theme_name: &str, ambient_glow: Option<bool>) -> Value {
    let mut clean = if theme_name.is_empty() {
        "emerald"
    } else {
        theme_name
    };
    if matches!(clean, "nord" | "gold" | "nord_frost" | "royal_gold") {
        clean = "emerald";
    }
    {
        let mut cfg = state.config.write().unwrap();
        cfg["theme"] = json!(clean);
        if let Some(g) = ambient_glow {
            cfg["ambient_glow"] = json!(g);
        }
    }
    state.save_config();
    state.get_state_json()
}

pub fn set_sidebar_collapsed(state: &AppState, collapsed: bool) -> Value {
    {
        let mut cfg = state.config.write().unwrap();
        cfg["sidebar_collapsed"] = json!(collapsed);
    }
    state.save_config();
    json!(collapsed)
}

pub fn set_discord_rpc_enabled(state: &AppState, enabled: bool) -> Value {
    {
        let mut cfg = state.config.write().unwrap();
        cfg["discord_rpc"] = json!(enabled);
    }
    state.save_config();
    state.discord.set_enabled(enabled);
    json!(enabled)
}

#[allow(clippy::too_many_arguments)]
pub fn save_settings(
    state: &AppState,
    username: &str,
    ram_val: f64,
    cf_api_key: &str,
    java_path: &str,
    mc_dir: &str,
    theme: &str,
    ambient_glow: bool,
    frameless: bool,
    auto_install_deps: bool,
    hide_on_launch: bool,
    discord_rpc: bool,
) -> Value {
    let old_mc_dir = state
        .get_mc_dir()
        .to_string_lossy()
        .to_lowercase();
    let new_mc_clean = mc_dir.trim();
    let new_mc_path = if new_mc_clean.is_empty() {
        state.default_mc_dir.clone()
    } else {
        std::path::PathBuf::from(new_mc_clean)
    };
    let new_mc_str = new_mc_path.to_string_lossy().to_string();

    {
        let mut cfg = state.config.write().unwrap();
        let has_msa = AppState::has_msa_account_cfg(&cfg);
        let active_id = cfg
            .get("active_account_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut accs = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let active_opt = accs
            .iter()
            .position(|a| a.get("id").and_then(|v| v.as_str()) == Some(active_id.as_str()));
        let is_offline_active = active_opt
            .and_then(|pos| accs.get(pos))
            .and_then(|a| a.get("type").and_then(|v| v.as_str()))
            == Some("offline");

        if has_msa && is_offline_active {
            let active_uname = active_opt
                .and_then(|pos| accs.get(pos))
                .and_then(|a| a.get("username").and_then(|v| v.as_str()))
                .unwrap_or("Player")
                .to_string();
            let clean_user = if username.trim().is_empty() {
                active_uname
            } else {
                username.trim().to_string()
            };
            let aid = format!("offline:{}", clean_user.to_lowercase());
            if let Some(ex_pos) = accs
                .iter()
                .position(|a| a.get("id").and_then(|v| v.as_str()) == Some(aid.as_str()))
            {
                accs[ex_pos]["username"] = json!(clean_user);
                cfg["active_account_id"] = json!(aid);
            } else {
                accs.insert(
                    0,
                    json!({
                        "id": aid,
                        "type": "offline",
                        "username": clean_user,
                        "uuid": ""
                    }),
                );
                cfg["active_account_id"] = json!(aid);
            }
            cfg["accounts"] = Value::Array(accs);
            AppState::sync_profiles_legacy(&mut cfg);
        }

        let raw_mb = if ram_val <= 64.0 {
            ram_val * 1024.0
        } else {
            ram_val
        };
        let ram_mb = (((raw_mb / 128.0).round() * 128.0) as i64).clamp(1024, 16384);
        cfg["ram_mb"] = json!(ram_mb);
        cfg["ram_gb"] = json!(((ram_mb as f64 / 1024.0) * 100.0).round() / 100.0);
        cfg["cf_api_key"] = json!(cf_api_key.trim());
        cfg["java_path"] = json!(java_path.trim());
        cfg["mc_dir"] = json!(new_mc_str);

        if new_mc_str.to_lowercase() != old_mc_dir {
            *state.installed_cache.write().unwrap() = (None, Vec::new());
            if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
                for inst in insts {
                    if let Some(obj) = inst.as_object_mut() {
                        obj.insert("installed_version_id".to_string(), json!(""));
                    }
                }
            }
        }

        let mut clean_theme = if theme.is_empty() { "emerald" } else { theme };
        if matches!(clean_theme, "nord" | "gold" | "nord_frost" | "royal_gold") {
            clean_theme = "emerald";
        }
        cfg["theme"] = json!(clean_theme);
        cfg["ambient_glow"] = json!(ambient_glow);
        cfg["frameless"] = json!(frameless);
        cfg["auto_install_deps"] = json!(auto_install_deps);
        cfg["hide_on_launch"] = json!(hide_on_launch);
        cfg["discord_rpc"] = json!(discord_rpc);
    }

    state.discord.set_enabled(discord_rpc);
    let _ = fs::create_dir_all(&new_mc_path);
    state.save_config();
    state.set_status("Настройки сохранены", Some(0.0), Some(false));
    state.get_state_json()
}

pub async fn choose_java_file() -> Value {
    match dialogs::pick_open_file("Выберите Java (javaw.exe)", "Java Executable", &["exe"]).await {
        Some(p) => json!(p.to_string_lossy().to_string()),
        None => Value::Null,
    }
}

pub async fn choose_mc_dir(state: &AppState) -> Value {
    let initial = state.get_mc_dir();
    match dialogs::pick_folder("Папка данных Minecraft", Some(initial)).await {
        Some(p) => json!(p.to_string_lossy().to_string()),
        None => Value::Null,
    }
}

pub async fn choose_instance_cover(state: &AppState, inst_id: &str) -> Value {
    if state.find_instance(inst_id).is_none() {
        return json!({ "ok": false });
    }
    let Some(src) = dialogs::pick_open_file(
        "Выберите обложку сборки",
        "Изображения",
        &["png", "jpg", "jpeg", "webp"],
    )
    .await
    else {
        return json!({ "ok": false });
    };
    let Ok(meta) = fs::metadata(&src) else {
        return json!({ "ok": false, "error": "Файл не найден" });
    };
    if meta.len() > 4 * 1024 * 1024 {
        return json!({ "ok": false, "error": "Файл слишком большой (макс. 4 МБ)" });
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_else(|| ".png".to_string());
    let inst_dir = state.instances_dir.join(inst_id);
    let _ = fs::create_dir_all(&inst_dir);
    let dst_name = format!("greenprism_cover{}", ext);
    let dst = inst_dir.join(&dst_name);
    if let Err(e) = fs::copy(&src, &dst) {
        return json!({ "ok": false, "error": e.to_string() });
    }
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(inst) = insts
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                let old = inst
                    .get("cover_file")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !old.is_empty() && old != dst_name {
                    let _ = fs::remove_file(inst_dir.join(old));
                }
                inst["cover_file"] = json!(dst_name);
            }
        }
    }
    state.save_config();
    json!({ "ok": true, "state": state.get_state_json() })
}

pub fn clear_instance_cover(state: &AppState, inst_id: &str) -> Value {
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(inst) = insts
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                let old = inst
                    .get("cover_file")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !old.is_empty() {
                    let _ = fs::remove_file(state.instances_dir.join(inst_id).join(old));
                }
                inst["cover_file"] = json!("");
            }
        }
    }
    state.save_config();
    state.get_state_json()
}

pub async fn pick_custom_icon_file() -> Value {
    let Some(src) = dialogs::pick_open_file(
        "Выберите иконку сборки",
        "Изображения",
        &["png", "jpg", "jpeg", "webp", "gif"],
    )
    .await
    else {
        return json!({ "ok": false });
    };
    let Ok(meta) = fs::metadata(&src) else {
        return json!({ "ok": false, "error": "Файл не найден" });
    };
    if meta.len() > 2 * 1024 * 1024 {
        return json!({ "ok": false, "error": "Иконка слишком большая (макс. 2 МБ)" });
    }
    let Ok(bytes) = fs::read(&src) else {
        return json!({ "ok": false, "error": "Не удалось прочитать файл" });
    };
    let uri = image_bytes_to_data_uri(&bytes, 2 * 1024 * 1024);
    if uri.is_empty() {
        return json!({ "ok": false, "error": "Неподдерживаемый формат изображения" });
    }
    json!({
        "ok": true,
        "path": src.to_string_lossy().to_string(),
        "data_uri": uri
    })
}

pub async fn choose_instance_icon(state: &AppState, inst_id: &str) -> Value {
    if state.find_instance(inst_id).is_none() {
        return json!({ "ok": false });
    }
    let Some(src) = dialogs::pick_open_file(
        "Выберите иконку сборки",
        "Изображения",
        &["png", "jpg", "jpeg", "webp", "gif"],
    )
    .await
    else {
        return json!({ "ok": false });
    };
    let Ok(meta) = fs::metadata(&src) else {
        return json!({ "ok": false, "error": "Файл не найден" });
    };
    if meta.len() > 2 * 1024 * 1024 {
        return json!({ "ok": false, "error": "Иконка слишком большая (макс. 2 МБ)" });
    }
    let Ok(bytes) = fs::read(&src) else {
        return json!({ "ok": false, "error": "Не удалось прочитать файл" });
    };
    let uri = image_bytes_to_data_uri(&bytes, 2 * 1024 * 1024);
    if uri.is_empty() {
        return json!({ "ok": false, "error": "Неподдерживаемый формат изображения" });
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_else(|| ".png".to_string());
    let inst_dir = state.instances_dir.join(inst_id);
    let _ = fs::create_dir_all(&inst_dir);
    let dst_name = format!("greenprism_icon{}", ext);
    if let Err(e) = fs::copy(&src, inst_dir.join(&dst_name)) {
        return json!({ "ok": false, "error": e.to_string() });
    }
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(inst) = insts
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                let old = inst
                    .get("custom_icon_file")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !old.is_empty() && old != dst_name {
                    let _ = fs::remove_file(inst_dir.join(old));
                }
                inst["custom_icon_file"] = json!(dst_name);
            }
        }
    }
    state.save_config();
    json!({ "ok": true, "state": state.get_state_json(), "data_uri": uri })
}

pub fn clear_instance_icon(state: &AppState, inst_id: &str) -> Value {
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(inst) = insts
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                let old = inst
                    .get("custom_icon_file")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !old.is_empty() {
                    let _ = fs::remove_file(state.instances_dir.join(inst_id).join(old));
                }
                inst["custom_icon_file"] = json!("");
            }
        }
    }
    state.save_config();
    state.get_state_json()
}

pub async fn select_background_image(state: &AppState) -> Value {
    let Some(src) = dialogs::pick_open_file(
        "Выберите фон лаунчера",
        "Изображения",
        &["png", "jpg", "jpeg", "webp", "gif"],
    )
    .await
    else {
        return json!({ "ok": false });
    };
    let Ok(meta) = fs::metadata(&src) else {
        return json!({ "ok": false, "error": "Файл не найден" });
    };
    if meta.len() > 30 * 1024 * 1024 {
        return json!({ "ok": false, "error": "Файл слишком большой (макс. 30 МБ)" });
    }
    let raw_ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| format!(".{}", s.to_lowercase()))
        .unwrap_or_else(|| ".png".to_string());
    let ext = if matches!(raw_ext.as_str(), ".png" | ".jpg" | ".jpeg" | ".webp" | ".gif") {
        raw_ext
    } else {
        ".png".to_string()
    };
    let dst_name = format!("custom_bg{}", ext);
    let dst_path = state.base_dir.join(&dst_name);
    let tmp_path = state
        .base_dir
        .join(format!("custom_bg_tmp_{}.tmp", uuid::Uuid::new_v4().simple()));
    if let Err(e) = fs::copy(&src, &tmp_path) {
        return json!({ "ok": false, "error": e.to_string() });
    }
    if let Err(e) = replace_file(&tmp_path, &dst_path) {
        let _ = fs::remove_file(&tmp_path);
        return json!({ "ok": false, "error": e });
    }
    if let Ok(rd) = fs::read_dir(&state.base_dir) {
        for entry in rd.flatten() {
            let fn_s = entry.file_name().to_string_lossy().to_string();
            if fn_s.starts_with("custom_bg.") && fn_s != dst_name {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let (dim, blur) = {
        let mut cfg = state.config.write().unwrap();
        cfg["custom_bg_file"] = json!(dst_name);
        cfg["custom_bg_pos_x"] = json!(50.0);
        cfg["custom_bg_pos_y"] = json!(50.0);
        cfg["custom_bg_scale"] = json!(100.0);
        (
            cfg.get("custom_bg_dim").and_then(|v| v.as_i64()).unwrap_or(55),
            cfg.get("custom_bg_blur").and_then(|v| v.as_f64()).unwrap_or(4.0),
        )
    };
    state.save_config();
    *state.custom_bg_cache.write().unwrap() = None;
    let uri = state.get_custom_bg_uri();
    json!({
        "ok": true,
        "bg_uri": uri,
        "dim": dim,
        "blur": blur,
        "pos_x": 50.0,
        "pos_y": 50.0,
        "scale": 100.0,
        "state": state.get_state_json()
    })
}

pub fn reset_background_image(state: &AppState) -> Value {
    if let Ok(rd) = fs::read_dir(&state.base_dir) {
        for entry in rd.flatten() {
            let fn_s = entry.file_name().to_string_lossy().to_string();
            if fn_s.starts_with("custom_bg.") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    {
        let mut cfg = state.config.write().unwrap();
        cfg["custom_bg_file"] = json!("");
    }
    state.save_config();
    *state.custom_bg_cache.write().unwrap() = None;
    json!({ "ok": true, "bg_uri": "", "state": state.get_state_json() })
}

pub fn save_background_settings(
    state: &AppState,
    dim: f64,
    blur: f64,
    pos_x: f64,
    pos_y: f64,
    scale: f64,
) -> Value {
    let dim_val = (dim.round() as i64).clamp(0, 90);
    let blur_val = (blur.clamp(0.0, 20.0) * 100.0).round() / 100.0;
    let pos_x_val = (pos_x.clamp(0.0, 100.0) * 10.0).round() / 10.0;
    let pos_y_val = (pos_y.clamp(0.0, 100.0) * 10.0).round() / 10.0;
    let scale_val = (scale.clamp(100.0, 250.0) * 10.0).round() / 10.0;
    {
        let mut cfg = state.config.write().unwrap();
        cfg["custom_bg_dim"] = json!(dim_val);
        cfg["custom_bg_blur"] = json!(blur_val);
        cfg["custom_bg_pos_x"] = json!(pos_x_val);
        cfg["custom_bg_pos_y"] = json!(pos_y_val);
        cfg["custom_bg_scale"] = json!(scale_val);
    }
    state.save_config();
    json!({
        "ok": true,
        "dim": dim_val,
        "blur": blur_val,
        "pos_x": pos_x_val,
        "pos_y": pos_y_val,
        "scale": scale_val
    })
}

pub fn sanitize_id_part(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"[^a-zA-Z0-9._-]").unwrap());
    re.replace_all(s, "_").to_string()
}

#[allow(clippy::too_many_arguments)]
pub fn create_instance(
    state: &AppState,
    name: &str,
    loader: &str,
    version: &str,
    icon: &str,
    color: &str,
    custom_icon_path: &str,
    copy_settings_from: &str,
) -> Value {
    let clean_name = if name.trim().is_empty() {
        format!("{} {}", loader, version)
    } else {
        name.trim().to_string()
    };
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let inst_id = format!(
        "{}_{}_{}",
        loader.to_lowercase(),
        sanitize_id_part(version),
        short_id
    );
    let inst_dir = state.instances_dir.join(&inst_id);
    for sub in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
        let _ = fs::create_dir_all(inst_dir.join(sub));
    }
    let copy_from_id = copy_settings_from.trim();
    if !copy_from_id.is_empty() && state.find_instance(copy_from_id).is_some() {
        if let Ok(src_dir) = safe_join(&state.instances_dir, copy_from_id, false) {
            for fname in ["options.txt", "servers.dat", "optionsof.txt", "optionsshaders.txt"] {
                let src_file = src_dir.join(fname);
                if src_file.is_file() {
                    let _ = fs::copy(&src_file, inst_dir.join(fname));
                }
            }
        }
    }
    let mut custom_icon_file = String::new();
    if !custom_icon_path.trim().is_empty() {
        let src = Path::new(custom_icon_path.trim());
        if let Ok(meta) = fs::metadata(src) {
            if meta.is_file() && meta.len() <= 2 * 1024 * 1024 {
                let ext = src
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| format!(".{}", s.to_lowercase()))
                    .unwrap_or_else(|| ".png".to_string());
                let dst_name = format!("greenprism_icon{}", ext);
                if fs::copy(src, inst_dir.join(&dst_name)).is_ok() {
                    custom_icon_file = dst_name;
                }
            }
        }
    }
    let new_inst = json!({
        "id": inst_id,
        "name": clean_name,
        "loader": loader,
        "version": version,
        "icon": if icon.is_empty() { "grass" } else { icon },
        "color": if color.is_empty() { "#1bd96a" } else { color },
        "playtime_sec": 0,
        "last_played": "",
        "cover_file": "",
        "custom_icon_file": custom_icon_file,
        "installed_projects": Map::new(),
        "server_address": "",
        "ram_mb": 0,
        "java_path": "",
        "jvm_args": "",
        "win_width": 0,
        "win_height": 0
    });
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            arr.push(new_inst);
        } else {
            cfg["instances"] = json!([new_inst]);
        }
    }
    state.save_config();
    state.get_state_json()
}

#[allow(clippy::too_many_arguments)]
pub fn update_instance_appearance(
    state: &AppState,
    inst_id: &str,
    name: &str,
    icon: &str,
    color: &str,
    server_address: Option<String>,
    ram_mb: Option<i64>,
    java_path: Option<String>,
    jvm_args: Option<String>,
    win_width: Option<i64>,
    win_height: Option<i64>,
) -> Value {
    let mut changed = false;
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(inst) = insts
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                if !name.trim().is_empty() {
                    inst["name"] = json!(name.trim());
                }
                if !icon.is_empty() {
                    inst["icon"] = json!(icon);
                }
                if !color.is_empty() {
                    inst["color"] = json!(color);
                }
                if let Some(s) = server_address {
                    inst["server_address"] = json!(s.trim());
                }
                if let Some(r) = ram_mb {
                    let clamped = if r <= 0 {
                        0
                    } else {
                        (((r as f64 / 128.0).round() * 128.0) as i64).clamp(1024, 16384)
                    };
                    inst["ram_mb"] = json!(clamped);
                }
                if let Some(j) = java_path {
                    inst["java_path"] = json!(j.trim().trim_matches('"'));
                }
                if let Some(a) = jvm_args {
                    inst["jvm_args"] = json!(a.trim());
                }
                if let Some(w) = win_width {
                    inst["win_width"] = json!(w.clamp(0, 7680));
                }
                if let Some(h) = win_height {
                    inst["win_height"] = json!(h.clamp(0, 4320));
                }
                changed = true;
            }
        }
    }
    if changed {
        state.save_config();
    }
    state.get_state_json()
}

pub fn duplicate_instance(state: &AppState, inst_id: &str) -> Value {
    let Some(src) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let loader = src
        .get("loader")
        .and_then(|v| v.as_str())
        .unwrap_or("Vanilla");
    let version = src
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1");
    let name = src
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Сборка");
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let new_id = format!(
        "{}_{}_{}",
        loader.to_lowercase(),
        sanitize_id_part(version),
        short_id
    );
    let src_dir = state.instances_dir.join(inst_id);
    let dst_dir = state.instances_dir.join(&new_id);
    state.set_status(&format!("Клонирование «{}»...", name), Some(0.4), Some(true));
    if src_dir.is_dir() {
        if let Err(e) = copy_dir_recursive(&src_dir, &dst_dir, &["backups", "logs", "crash-reports"])
        {
            state.set_status("Ошибка клонирования", Some(0.0), Some(false));
            return json!({ "ok": false, "error": e });
        }
    } else {
        for sub in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
            let _ = fs::create_dir_all(dst_dir.join(sub));
        }
    }

    let mut clone = src.clone();
    clone["id"] = json!(new_id);
    let clone_name = format!("{} (копия)", name);
    clone["name"] = json!(clone_name);
    clone["playtime_sec"] = json!(0);
    clone["last_played"] = json!("");
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            arr.push(clone);
        }
    }
    state.save_config();
    state.set_status(&format!("Создана копия: {}", clone_name), Some(1.0), Some(false));
    json!({ "ok": true, "new_id": new_id, "state": state.get_state_json() })
}

pub fn delete_instance(state: &AppState, inst_id: &str) -> Value {
    let sid = inst_id.trim();
    if !is_safe_single_name(sid) {
        return state.get_state_json();
    }
    let Ok(inst_dir) = safe_join(&state.instances_dir, sid, false) else {
        return state.get_state_json();
    };
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            arr.retain(|i| i.get("id").and_then(|v| v.as_str()) != Some(sid));
        }
    }
    state.save_config();
    if inst_dir.is_dir() {
        let _ = fs::remove_dir_all(inst_dir);
    }
    state.get_state_json()
}

pub fn open_instance_folder(state: &AppState, inst_id: &str, subfolder: &str) -> Value {
    let sid = inst_id.trim();
    if !is_safe_single_name(sid) {
        return json!(false);
    }
    let Ok(inst_dir) = safe_join(&state.instances_dir, sid, false) else {
        return json!(false);
    };
    let target = if subfolder.trim().is_empty() {
        inst_dir
    } else {
        match safe_join(&inst_dir, subfolder, true) {
            Ok(p) => p,
            Err(_) => return json!(false),
        }
    };
    let _ = fs::create_dir_all(&target);
    let _ = open::that(&target);
    json!(true)
}

pub fn open_url(url: &str) -> Value {
    let s = url.trim();
    if !(s.starts_with("http://") || s.starts_with("https://")) {
        return json!(false);
    }
    let _ = open::that(s);
    json!(true)
}

pub async fn get_loader_versions(state: &AppState, loader: &str, mc_ver: &str) -> Value {
    let ldr = loader.trim();
    let ver = mc_ver.trim();
    if ldr == "Vanilla" || ver.is_empty() {
        return json!({ "ok": true, "versions": [] });
    }
    if !matches!(ldr, "Fabric" | "Quilt" | "Forge" | "NeoForge") {
        return json!({ "ok": false, "error": format!("Неизвестный загрузчик: {}", ldr), "versions": [] });
    }

    let cache_key = (ldr.to_string(), ver.to_string());
    if let Some(cached) = state
        .loader_versions_cache
        .read()
        .unwrap()
        .get(&cache_key)
        .cloned()
    {
        return json!({ "ok": true, "versions": cached });
    }

    let mut items: Vec<(String, bool)> = Vec::new();
    let mut seen = HashSet::new();

    let res: Result<(), String> = async {
        match ldr {
            "Fabric" => {
                let url = format!("https://meta.fabricmc.net/v2/versions/loader/{}", ver);
                let r = state
                    .http
                    .get(&url)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if r.status().is_success() {
                    let arr: Vec<Value> = r.json().await.map_err(|e| e.to_string())?;
                    for entry in arr {
                        let lv = entry
                            .pointer("/loader/version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim();
                        let stable = entry
                            .pointer("/loader/stable")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        if !lv.is_empty() && seen.insert(lv.to_string()) {
                            items.push((lv.to_string(), stable));
                        }
                    }
                }
            }
            "Quilt" => {
                let url = format!("https://meta.quiltmc.org/v3/versions/loader/{}", ver);
                let r = state
                    .http
                    .get(&url)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if r.status().is_success() {
                    let arr: Vec<Value> = r.json().await.map_err(|e| e.to_string())?;
                    static RE_PRE: OnceLock<Regex> = OnceLock::new();
                    let re_pre =
                        RE_PRE.get_or_init(|| Regex::new(r"(?i)(beta|alpha|pre|rc)").unwrap());
                    for entry in arr {
                        let lv = entry
                            .pointer("/loader/version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim();
                        if !lv.is_empty() && seen.insert(lv.to_string()) {
                            items.push((lv.to_string(), !re_pre.is_match(lv)));
                        }
                    }
                }
            }
            "Forge" => {
                let all_builds = mc_versions::list_forge_builds(state, false).await;
                for fv in all_builds {
                    if fv.split('-').next() == Some(ver) {
                        let b = fv.split_once('-').map(|x| x.1).unwrap_or(&fv);
                        if !b.is_empty() && seen.insert(b.to_string()) {
                            items.push((b.to_string(), true));
                        }
                    }
                }
            }
            "NeoForge" => {
                let mut builds = mc_versions::list_neoforge_builds(state, false).await;
                if builds.is_empty() {
                    builds = mc_versions::list_neoforge_builds(state, true).await;
                }
                let mut matching: Vec<String> = builds
                    .iter()
                    .filter(|b| neoforge_ver_to_mc(b) == ver)
                    .cloned()
                    .collect();
                if matching.is_empty() {
                    let prefixes = mc_to_neoforge_prefixes(ver);
                    matching = builds
                        .into_iter()
                        .filter(|b| prefixes.iter().any(|p| b.starts_with(p)))
                        .collect();
                }
                for b in matching {
                    if !b.is_empty() && seen.insert(b.clone()) {
                        let low = b.to_lowercase();
                        let stable = !low.contains("beta") && !low.contains("alpha");
                        items.push((b, stable));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    .await;

    if let Err(e) = res {
        return json!({ "ok": false, "error": e, "versions": [] });
    }

    let mut stable: Vec<(String, bool)> = items.iter().filter(|x| x.1).cloned().collect();
    let mut pre: Vec<(String, bool)> = items.iter().filter(|x| !x.1).cloned().collect();
    stable.sort_by(|a, b| parse_ver_tuple(&b.0).cmp(&parse_ver_tuple(&a.0)));
    pre.sort_by(|a, b| parse_ver_tuple(&b.0).cmp(&parse_ver_tuple(&a.0)));
    stable.extend(pre);
    stable.truncate(60);

    let ordered = Value::Array(
        stable
            .into_iter()
            .map(|(id, st)| json!({ "id": id, "stable": st }))
            .collect(),
    );
    if ordered.as_array().map(|a| !a.is_empty()).unwrap_or(false) {
        state
            .loader_versions_cache
            .write()
            .unwrap()
            .insert(cache_key, ordered.clone());
    }
    json!({ "ok": true, "versions": ordered })
}

pub async fn change_instance_loader(
    state: &AppState,
    inst_id: &str,
    new_loader: &str,
    new_loader_version: &str,
    disable_mods: bool,
    install_now: bool,
) -> Value {
    if state.is_busy.load(Ordering::Acquire) {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    if state.running_inst_id.read().unwrap().as_deref() == Some(inst_id) {
        return json!({ "ok": false, "error": "Нельзя менять загрузчик, пока сборка запущена" });
    }
    let ldr = new_loader.trim();
    if !matches!(ldr, "Vanilla" | "Fabric" | "Quilt" | "Forge" | "NeoForge") {
        return json!({ "ok": false, "error": format!("Неподдерживаемый загрузчик: {}", ldr) });
    }

    let lv = if ldr == "Vanilla" {
        String::new()
    } else {
        new_loader_version.trim().to_string()
    };
    let mc_ver = inst
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let old_loader = inst
        .get("loader")
        .and_then(|v| v.as_str())
        .unwrap_or("Vanilla")
        .to_string();
    let old_lv = inst
        .get("loader_version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let old_vid = inst
        .get("installed_version_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let disable_fn = || -> usize {
        if !(disable_mods && ldr != old_loader) {
            return 0;
        }
        let mut cnt = 0;
        let mods_dir = state.instances_dir.join(inst_id).join("mods");
        if let Ok(rd) = fs::read_dir(&mods_dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let fname = entry.file_name().to_string_lossy().to_string();
                if !fname.to_lowercase().ends_with(".jar") {
                    continue;
                }
                let mut dst_name = format!("{}.disabled", fname);
                if mods_dir.join(&dst_name).exists() {
                    dst_name = format!(
                        "{}_{}.disabled",
                        fname,
                        chrono::Utc::now().timestamp()
                    );
                }
                if fs::rename(&p, mods_dir.join(dst_name)).is_ok() {
                    cnt += 1;
                }
            }
        }
        cnt
    };

    let update_meta = |new_l: &str, new_lv: &str, new_vid: &str| {
        let mut cfg = state.config.write().unwrap();
        if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(slot) = insts
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                slot["loader"] = json!(new_l);
                slot["loader_version"] = json!(new_lv);
                slot["installed_version_id"] = json!(new_vid);
            }
        }
    };

    if !install_now {
        update_meta(ldr, &lv, "");
        let disabled = disable_fn();
        state.save_config();
        return json!({ "ok": true, "disabled_mods": disabled, "state": state.get_state_json() });
    }

    let mc_dir = state.get_mc_dir();
    let _ = fs::create_dir_all(&mc_dir);

    let expected_vid = match ldr {
        "Vanilla" => mc_ver.clone(),
        "Fabric" if !lv.is_empty() => format!("fabric-loader-{}-{}", lv, mc_ver),
        "Quilt" if !lv.is_empty() => format!("quilt-loader-{}-{}", lv, mc_ver),
        "NeoForge" if !lv.is_empty() => format!("neoforge-{}", lv),
        "Forge" if !lv.is_empty() => format!("{}-forge-{}", mc_ver, lv),
        _ => String::new(),
    };

    let installed = mc_versions::get_installed_ids(state, true);
    if !expected_vid.is_empty()
        && installed.contains(&expected_vid)
        && mc_versions::is_version_complete(&mc_dir, &expected_vid, ldr, Some(&mc_ver))
    {
        let disabled = disable_fn();
        update_meta(ldr, &lv, &expected_vid);
        state.save_config();
        state.set_status(
            &format!("Загрузчик обновлён: {} {}", ldr, lv).trim(),
            Some(1.0),
            Some(false),
        );
        return json!({
            "ok": true,
            "installed_version_id": expected_vid,
            "disabled_mods": disabled,
            "state": state.get_state_json()
        });
    }

    if state
        .is_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }

    let pinned = if lv.is_empty() {
        None
    } else {
        Some(lv.as_str())
    };
    let install_res = match ldr {
        "Fabric" => {
            state.set_status(&format!("Установка Fabric {}...", if lv.is_empty() { &mc_ver } else { &lv }), Some(0.08), Some(true));
            mc_install::install_fabric(state, &mc_ver, &mc_dir, inst_id, pinned).await
        }
        "Quilt" => {
            state.set_status(&format!("Установка Quilt {}...", if lv.is_empty() { &mc_ver } else { &lv }), Some(0.08), Some(true));
            mc_install::install_quilt(state, &mc_ver, &mc_dir, inst_id, pinned).await
        }
        "Forge" => {
            state.set_status(&format!("Установка Forge {}...", if lv.is_empty() { &mc_ver } else { &lv }), Some(0.08), Some(true));
            mc_install::install_forge(state, &mc_ver, &mc_dir, inst_id, pinned).await
        }
        "NeoForge" => {
            state.set_status(&format!("Установка NeoForge {}...", if lv.is_empty() { &mc_ver } else { &lv }), Some(0.08), Some(true));
            mc_install::install_neoforge(state, &mc_ver, &mc_dir, inst_id, pinned).await
        }
        _ => {
            state.set_status(&format!("Подготовка Vanilla {}...", mc_ver), Some(0.08), Some(true));
            mc_install::install_vanilla_version(state, &mc_ver, &mc_dir, inst_id).await
        }
    };

    state.is_busy.store(false, Ordering::Release);

    match install_res {
        Ok(target_vid) => {
            let disabled = disable_fn();
            *state.installed_cache.write().unwrap() = (None, Vec::new());
            update_meta(ldr, &lv, &target_vid);
            state.save_config();
            state.set_status(
                &format!("Загрузчик установлен: {} {}", ldr, lv).trim(),
                Some(1.0),
                Some(false),
            );
            json!({
                "ok": true,
                "installed_version_id": target_vid,
                "disabled_mods": disabled,
                "state": state.get_state_json()
            })
        }
        Err(e) => {
            update_meta(&old_loader, &old_lv, &old_vid);
            state.save_config();
            state.set_status("Ошибка смены загрузчика", Some(0.0), Some(false));
            json!({ "ok": false, "error": e })
        }
    }
}

fn format_reqwest_error(err: &reqwest::Error) -> String {
    use std::error::Error as _;
    let mut parts = Vec::new();
    let top = err.to_string();
    if !top.is_empty() {
        parts.push(top);
    }
    let mut cur = err.source();
    while let Some(src) = cur {
        let msg = src.to_string();
        if !msg.is_empty() && !parts.iter().any(|p| p == &msg) {
            parts.push(msg);
        }
        cur = src.source();
    }
    parts.join(" → ")
}

async fn github_get_with_fallback(
    state: &AppState,
    url: &str,
    accept_github_json: bool,
    timeout: Duration,
) -> Result<reqwest::Response, reqwest::Error> {
    let mut req = state
        .http
        .get(url)
        .header("User-Agent", crate::state::USER_AGENT)
        .timeout(timeout);
    if accept_github_json {
        req = req.header("Accept", "application/vnd.github+json");
    }
    match req.send().await {
        Ok(r) => Ok(r),
        Err(_first_err) => {
            let mut direct_req = state
                .http_direct
                .get(url)
                .header("User-Agent", crate::state::USER_AGENT)
                .timeout(timeout);
            if accept_github_json {
                direct_req = direct_req.header("Accept", "application/vnd.github+json");
            }
            direct_req.send().await
        }
    }
}

pub async fn check_launcher_update(state: &AppState) -> Value {
    let current = env!("CARGO_PKG_VERSION");
    let url = "https://api.github.com/repos/d0nhay/GreenPrism/releases/latest";

    let resp = match github_get_with_fallback(state, url, true, Duration::from_secs(12)).await {
        Ok(r) => r,
        Err(e) => {
            return json!({
                "ok": false,
                "has_update": false,
                "current_version": current,
                "error": format!("Не удалось подключиться к GitHub: {}", format_reqwest_error(&e))
            });
        }
    };

    if !resp.status().is_success() {
        return json!({
            "ok": false,
            "has_update": false,
            "current_version": current,
            "error": format!("GitHub вернул ошибку HTTP {}", resp.status().as_u16())
        });
    }

    let data: Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => {
            return json!({
                "ok": false,
                "has_update": false,
                "current_version": current,
                "error": format!("Не удалось разобрать ответ GitHub: {}", e)
            });
        }
    };

    let raw_tag = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let latest = raw_tag.trim_start_matches(|c| c == 'v' || c == 'V').trim();

    let release_url = data
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("https://github.com/d0nhay/GreenPrism/releases/latest")
        .to_string();

    let published_at = data
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let raw_body = data
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let notes: String = if raw_body.chars().count() > 1200 {
        let mut s: String = raw_body.chars().take(1200).collect();
        s.push('…');
        s
    } else {
        raw_body.to_string()
    };

    let download_url = data
        .get("assets")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|a| {
                let name = a
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                if name.ends_with(".exe") {
                    a.get("browser_download_url")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.to_string())
                } else {
                    None
                }
            })
        })
        .unwrap_or_else(|| release_url.clone());

    let has_update = !latest.is_empty()
        && crate::utils::parse_ver_tuple(latest) > crate::utils::parse_ver_tuple(current);

    json!({
        "ok": true,
        "has_update": has_update,
        "current_version": current,
        "latest_version": latest,
        "release_url": release_url,
        "download_url": download_url,
        "notes": notes,
        "published_at": published_at
    })
}

static UPDATE_INSTALLING: AtomicBool = AtomicBool::new(false);

struct UpdateGuard;
impl Drop for UpdateGuard {
    fn drop(&mut self) {
        UPDATE_INSTALLING.store(false, Ordering::Release);
    }
}

fn parse_expected_sha256(sums_text: &str, asset_name: &str) -> Option<String> {
    let target_low = asset_name.to_lowercase();
    let mut fallback: Option<String> = None;
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let token = trimmed
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim()
            .trim_start_matches('\u{feff}');
        if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
            let low_line = trimmed.to_lowercase();
            if low_line.contains(&target_low) {
                return Some(token.to_lowercase());
            }
            if fallback.is_none() {
                fallback = Some(token.to_lowercase());
            }
        }
    }
    fallback
}

pub async fn install_launcher_update(app: AppHandle, state: Arc<AppState>) -> Value {
    if state.running_inst_id.read().unwrap().is_some() {
        return json!({
            "ok": false,
            "error": "Сначала закройте запущенный Minecraft, чтобы обновить лаунчер."
        });
    }
    if UPDATE_INSTALLING.swap(true, Ordering::AcqRel) {
        return json!({
            "ok": false,
            "error": "Обновление уже выполняется…"
        });
    }
    let _guard = UpdateGuard;

    let current = env!("CARGO_PKG_VERSION");
    state.set_status("Поиск последнего релиза на GitHub...", Some(0.03), Some(true));

    let resp = match github_get_with_fallback(
        &state,
        "https://api.github.com/repos/d0nhay/GreenPrism/releases/latest",
        true,
        Duration::from_secs(12),
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!("Не удалось подключиться к GitHub: {}", format_reqwest_error(&e))
            });
        }
    };

    if !resp.status().is_success() {
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": format!("GitHub вернул ошибку HTTP {}", resp.status().as_u16())
        });
    }

    let data: Value = match resp.json().await {
        Ok(v) => v,
        Err(e) => {
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!("Не удалось разобрать ответ GitHub: {}", e)
            });
        }
    };

    let latest = data
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .trim()
        .to_string();

    if latest.is_empty() || parse_ver_tuple(&latest) <= parse_ver_tuple(current) {
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": format!("Уже установлена актуальная версия (v{}).", current)
        });
    }

    let mut exe_asset: Option<(String, String)> = None;
    let mut sha256_url: Option<String> = None;
    if let Some(arr) = data.get("assets").and_then(|v| v.as_array()) {
        for a in arr {
            let name = a
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let dl = a
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if dl.is_empty() {
                continue;
            }
            let low = name.to_lowercase();
            if exe_asset.is_none() && low.ends_with(".exe") {
                exe_asset = Some((dl, name));
            } else if sha256_url.is_none() && low == "sha256sums.txt" {
                sha256_url = Some(dl);
            }
        }
    }

    let Some((download_url, asset_name)) = exe_asset else {
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": "В релизе не найден файл GreenPrism.exe. Попробуйте позже."
        });
    };

    let current_exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!("Не удалось определить путь к лаунчеру: {}", e)
            });
        }
    };
    let Some(exe_name) = current_exe.file_name().and_then(|n| n.to_str()) else {
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": "Некорректное имя исполняемого файла."
        });
    };

    let new_exe = current_exe.with_file_name(format!("{}.update.tmp", exe_name));
    let old_exe = current_exe.with_file_name(format!("{}.old", exe_name));

    let mut file = match fs::File::create(&new_exe) {
        Ok(f) => f,
        Err(e) => {
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!(
                    "Нет прав на запись в папку с лаунчером ({}). Скачайте обновление через «Открыть релиз».",
                    e
                )
            });
        }
    };

    let dl_resp = match github_get_with_fallback(
        &state,
        &download_url,
        false,
        Duration::from_secs(180),
    )
    .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            drop(file);
            let _ = fs::remove_file(&new_exe);
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!("Ошибка загрузки обновления (HTTP {}).", r.status().as_u16())
            });
        }
        Err(e) => {
            drop(file);
            let _ = fs::remove_file(&new_exe);
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!("Ошибка загрузки обновления: {}", format_reqwest_error(&e))
            });
        }
    };

    let total_bytes = dl_resp.content_length().unwrap_or(0);
    let mut stream = dl_resp.bytes_stream();
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut magic = [0u8; 2];
    let mut magic_len: usize = 0;
    let mut last_tick = Instant::now() - Duration::from_secs(1);

    while let Some(item) = stream.next().await {
        let chunk = match item {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&new_exe);
                state.set_status("Готов к запуску", Some(0.0), Some(false));
                return json!({
                    "ok": false,
                    "error": format!("Обрыв связи при загрузке обновления: {}", e)
                });
            }
        };
        if magic_len < 2 {
            let take = (2 - magic_len).min(chunk.len());
            magic[magic_len..magic_len + take].copy_from_slice(&chunk[..take]);
            magic_len += take;
        }
        if let Err(e) = file.write_all(&chunk) {
            drop(file);
            let _ = fs::remove_file(&new_exe);
            state.set_status("Готов к запуску", Some(0.0), Some(false));
            return json!({
                "ok": false,
                "error": format!("Ошибка записи файла обновления: {}", e)
            });
        }
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if last_tick.elapsed() >= Duration::from_millis(120) {
            last_tick = Instant::now();
            let dl_mb = downloaded as f64 / (1024.0 * 1024.0);
            if total_bytes > 0 {
                let total_mb = total_bytes as f64 / (1024.0 * 1024.0);
                let ratio = (downloaded as f64 / total_bytes as f64).clamp(0.0, 1.0);
                let pct = 0.05 + ratio * 0.83;
                state.set_status(
                    &format!("Обновление до v{}: {:.1} / {:.1} МБ", latest, dl_mb, total_mb),
                    Some(pct),
                    Some(true),
                );
            } else {
                state.set_status(
                    &format!("Обновление до v{}: {:.1} МБ", latest, dl_mb),
                    Some(0.45),
                    Some(true),
                );
            }
        }
    }

    if let Err(e) = file.flush() {
        drop(file);
        let _ = fs::remove_file(&new_exe);
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": format!("Ошибка сохранения файла обновления: {}", e)
        });
    }
    drop(file);

    if downloaded < 1_000_000 || magic != *b"MZ" {
        let _ = fs::remove_file(&new_exe);
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": "Скачанный файл обновления повреждён или неполный."
        });
    }

    let actual_sha = hex::encode(hasher.finalize());
    if let Some(sum_url) = sha256_url {
        state.set_status("Проверка контрольной суммы SHA-256...", Some(0.92), Some(true));
        if let Ok(sum_resp) =
            github_get_with_fallback(&state, &sum_url, false, Duration::from_secs(12)).await
        {
            if sum_resp.status().is_success() {
                if let Ok(text) = sum_resp.text().await {
                    if let Some(expected) = parse_expected_sha256(&text, &asset_name) {
                        if !expected.eq_ignore_ascii_case(&actual_sha) {
                            let _ = fs::remove_file(&new_exe);
                            state.set_status("Готов к запуску", Some(0.0), Some(false));
                            return json!({
                                "ok": false,
                                "error": "Ошибка проверки SHA-256: скачанный файл повреждён."
                            });
                        }
                    }
                }
            }
        }
    }

    state.set_status("Установка обновления и перезапуск...", Some(0.98), Some(true));
    let _ = fs::remove_file(&old_exe);
    if let Err(e) = fs::rename(&current_exe, &old_exe) {
        let _ = fs::remove_file(&new_exe);
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": format!("Не удалось заменить файл лаунчера: {}", e)
        });
    }
    if let Err(e) = fs::rename(&new_exe, &current_exe) {
        let _ = fs::rename(&old_exe, &current_exe);
        let _ = fs::remove_file(&new_exe);
        state.set_status("Готов к запуску", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": format!("Не удалось установить новый файл лаунчера: {}", e)
        });
    }

    state.closing.store(true, Ordering::Release);
    state.flush_meta_cache();
    state.discord.close();

    if let Err(e) = std::process::Command::new(&current_exe).spawn() {
        state.closing.store(false, Ordering::Release);
        state.set_status("Обновление установлено — перезапустите лаунчер вручную", Some(0.0), Some(false));
        return json!({
            "ok": false,
            "error": format!("Файл обновлён, но не удалось перезапустить автоматически: {}", e)
        });
    }

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(180)).await;
        app.exit(0);
    });

    json!({
        "ok": true,
        "restarting": true,
        "version": latest
    })
}
