use rayon::prelude::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};

use crate::dialogs;
use crate::state::{cf_class_id, cf_loader_id, cf_sort_field, content_folder, AppState};
use crate::utils::{
    download_file, extract_jar_metadata, extract_pack_metadata, file_sha1, is_safe_single_name,
    replace_file, safe_join, val_to_str,
};

fn format_iso_date(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        format!("{}.{}.{}", &s[8..10], &s[5..7], &s[0..4])
    } else {
        s.to_string()
    }
}

pub fn get_instance_content(state: &AppState, inst_id: &str, content_type: &str) -> Value {
    let folder = content_folder(content_type);
    let target_dir = state.instances_dir.join(inst_id).join(folder);
    let _ = fs::create_dir_all(&target_dir);
    state.ensure_meta_cache_loaded();

    let mut entries: Vec<(String, PathBuf, bool, u64, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir(&target_dir) {
        for de in rd.flatten() {
            let p = de.path();
            let fname = de.file_name().to_string_lossy().to_string();
            let is_dir = p.is_dir();
            if content_type == "mod" {
                if !(fname.ends_with(".jar") || fname.ends_with(".jar.disabled")) {
                    continue;
                }
            } else if !(is_dir || fname.ends_with(".zip") || fname.ends_with(".zip.disabled")) {
                continue;
            }
            let (size_kb, cache_key) = match de.metadata() {
                Ok(st) => {
                    let mt = st
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    let kb = if is_dir {
                        0
                    } else {
                        (st.len() as f64 / 1024.0).round() as u64
                    };
                    (kb, format!("{}|{}|{}|{}", content_type, fname, mt, st.len()))
                }
                Err(_) => (0, String::new()),
            };
            entries.push((fname, p, is_dir, size_kb, cache_key));
        }
    }
    entries.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

    let mut meta_results: HashMap<String, Value> = HashMap::new();
    let mut missing: Vec<(PathBuf, String)> = Vec::new();
    {
        let cache = state.meta_cache.read().unwrap();
        for (_, full, _, _, ckey) in &entries {
            if !ckey.is_empty() {
                if let Some(hit) = cache.get(ckey) {
                    meta_results.insert(full.to_string_lossy().to_string(), hit.clone());
                    continue;
                }
            }
            missing.push((full.clone(), ckey.clone()));
        }
    }

    if !missing.is_empty() {
        let is_mod = content_type == "mod";
        let parsed: Vec<(String, String, Value)> = missing
            .par_iter()
            .map(|(full, ckey)| {
                let m = if is_mod {
                    extract_jar_metadata(full)
                } else {
                    extract_pack_metadata(full)
                };
                (full.to_string_lossy().to_string(), ckey.clone(), m)
            })
            .collect();
        let mut cache = state.meta_cache.write().unwrap();
        for (fp, ckey, m) in parsed {
            meta_results.insert(fp, m.clone());
            if !ckey.is_empty() {
                cache.insert(ckey, m);
            }
        }
        drop(cache);
        state.flush_meta_cache();
    }

    let mut items = Vec::new();
    for (fname, full, is_dir, size_kb, _) in entries {
        let enabled = !fname.ends_with(".disabled");
        let meta = meta_results
            .get(&full.to_string_lossy().to_string())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let mut clean_file = fname.clone();
        for suf in [".jar.disabled", ".jar", ".zip.disabled", ".zip", ".disabled"] {
            if let Some(stripped) = clean_file.strip_suffix(suf) {
                clean_file = stripped.to_string();
                break;
            }
        }
        let m_name = meta.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let display_name = if m_name.is_empty() {
            clean_file.clone()
        } else {
            m_name.to_string()
        };
        let subtitle = meta
            .get("version")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                meta.get("description")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or("");
        items.push(json!({
            "filename": fname,
            "display_name": display_name,
            "raw_name": clean_file,
            "subtitle": subtitle,
            "icon": meta.get("icon").and_then(|v| v.as_str()).unwrap_or(""),
            "enabled": enabled,
            "size_kb": size_kb,
            "is_dir": is_dir
        }));
    }
    Value::Array(items)
}

pub fn toggle_content_item(
    state: &AppState,
    inst_id: &str,
    content_type: &str,
    filename: &str,
) -> Value {
    let fn_s = filename.trim();
    if is_safe_single_name(fn_s) {
        let folder = content_folder(content_type);
        if let Ok(inst_dir) = safe_join(&state.instances_dir, inst_id, false) {
            if let Ok(target_dir) = safe_join(&inst_dir, folder, false) {
                if let Ok(src) = safe_join(&target_dir, fn_s, false) {
                    if src.exists() {
                        let dst_name = if let Some(s) = fn_s.strip_suffix(".disabled") {
                            s.to_string()
                        } else {
                            format!("{}.disabled", fn_s)
                        };
                        if let Ok(dst) = safe_join(&target_dir, &dst_name, false) {
                            let _ = fs::rename(src, dst);
                        }
                    }
                }
            }
        }
    }
    get_instance_content(state, inst_id, content_type)
}

pub fn delete_content_item(
    state: &AppState,
    inst_id: &str,
    content_type: &str,
    filename: &str,
) -> Value {
    let fn_s = filename.trim();
    if is_safe_single_name(fn_s) {
        let folder = content_folder(content_type);
        if let Ok(inst_dir) = safe_join(&state.instances_dir, inst_id, false) {
            if let Ok(target_dir) = safe_join(&inst_dir, folder, false) {
                if let Ok(target) = safe_join(&target_dir, fn_s, false) {
                    if target.is_dir() {
                        let _ = fs::remove_dir_all(target);
                    } else if target.exists() {
                        let _ = fs::remove_file(target);
                    }
                }
            }
        }
        let base_fn = fn_s.strip_suffix(".disabled").unwrap_or(fn_s);
        let mut changed = false;
        {
            let mut cfg = state.config.write().unwrap();
            if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
                if let Some(inst) = insts
                    .iter_mut()
                    .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
                {
                    if let Some(map) = inst
                        .get_mut("installed_projects")
                        .and_then(|v| v.as_object_mut())
                    {
                        let before = map.len();
                        map.retain(|_, v| {
                            let s = v.as_str().unwrap_or("");
                            s != base_fn && s != fn_s
                        });
                        changed = map.len() != before;
                    }
                }
            }
        }
        if changed {
            state.save_config();
        }
    }
    get_instance_content(state, inst_id, content_type)
}

pub fn toggle_all_content(
    state: &AppState,
    inst_id: &str,
    content_type: &str,
    enable: bool,
) -> Value {
    let folder = content_folder(content_type);
    let target_dir = state.instances_dir.join(inst_id).join(folder);
    if !target_dir.is_dir() {
        return json!({ "ok": true, "changed": 0 });
    }
    let ext = if content_type == "mod" { ".jar" } else { ".zip" };
    let dis_ext = format!("{}.disabled", ext);
    let mut changed = 0usize;
    if let Ok(rd) = fs::read_dir(&target_dir) {
        let entries: Vec<_> = rd.flatten().collect();
        for de in entries {
            let src = de.path();
            if !src.is_file() {
                continue;
            }
            let fname = de.file_name().to_string_lossy().to_string();
            if enable && fname.ends_with(&dis_ext) {
                let dst = target_dir.join(&fname[..fname.len() - 9]);
                if !dst.exists() && fs::rename(&src, dst).is_ok() {
                    changed += 1;
                }
            } else if !enable && fname.ends_with(ext) {
                let dst = target_dir.join(format!("{}.disabled", fname));
                if !dst.exists() && fs::rename(&src, dst).is_ok() {
                    changed += 1;
                }
            }
        }
    }
    json!({ "ok": true, "changed": changed })
}

pub async fn import_local_content(state: &AppState, inst_id: &str, content_type: &str) -> Value {
    let folder = content_folder(content_type);
    let target_dir = state.instances_dir.join(inst_id).join(folder);
    let _ = fs::create_dir_all(&target_dir);
    let (filter_name, ext) = if content_type == "mod" {
        ("Моды Minecraft", "jar")
    } else {
        ("Архивы Minecraft", "zip")
    };
    let Some(files) = dialogs::pick_open_files("Добавить файлы", filter_name, &[ext]).await else {
        return json!({ "ok": false, "cancelled": true });
    };
    let mut copied = 0usize;
    for src in files {
        if src.is_file() {
            if let Some(fname) = src.file_name() {
                if fs::copy(&src, target_dir.join(fname)).is_ok() {
                    copied += 1;
                }
            }
        }
    }
    state.set_status(
        &format!("Добавлено файлов в {}: {}", folder, copied),
        Some(1.0),
        Some(false),
    );
    json!({ "ok": true, "copied": copied })
}

pub fn get_installed_signatures(
    state: &AppState,
    inst: &Value,
    content_type: &str,
) -> (Vec<String>, HashSet<String>) {
    let inst_id = inst.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let folder = content_folder(content_type);
    let target_dir = state.instances_dir.join(inst_id).join(folder);
    let mut files_lower = Vec::new();
    if let Ok(rd) = fs::read_dir(&target_dir) {
        for de in rd.flatten() {
            files_lower.push(de.file_name().to_string_lossy().to_lowercase());
        }
    }
    let existing_set: HashSet<&str> = files_lower.iter().map(|s| s.as_str()).collect();
    let mut tracked_keys = HashSet::new();
    if let Some(map) = inst.get("installed_projects").and_then(|v| v.as_object()) {
        for (k, v) in map {
            let fname = v.as_str().unwrap_or("").to_lowercase();
            let fname_dis = format!("{}.disabled", fname);
            if existing_set.contains(fname.as_str()) || existing_set.contains(fname_dis.as_str()) {
                tracked_keys.insert(k.clone());
            }
        }
    }
    (files_lower, tracked_keys)
}

fn is_item_installed(
    item: &Value,
    files_lower: &[String],
    tracked_keys: &HashSet<String>,
) -> bool {
    let source = item.get("source").and_then(|v| v.as_str()).unwrap_or("");
    let id = val_to_str(item.get("id").unwrap_or(&Value::Null));
    let proj_key = format!("{}:{}", source, id);
    if tracked_keys.contains(&proj_key) {
        return true;
    }
    let slug = item
        .get("slug")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase()
        .trim()
        .to_string();
    if slug.len() >= 4 {
        let slug_nd = slug.replace('-', "").replace('_', "");
        static RE_EXT: OnceLock<Regex> = OnceLock::new();
        let re_ext = RE_EXT.get_or_init(|| Regex::new(r"\.(jar|zip)(\.disabled)?$").unwrap());
        for fn_s in files_lower {
            let base = re_ext.replace(fn_s, "");
            if base == slug
                || base.starts_with(&format!("{}-", slug))
                || base.starts_with(&format!("{}_", slug))
            {
                return true;
            }
            if slug_nd.len() >= 5 && base.replace('-', "").replace('_', "").contains(&slug_nd) {
                return true;
            }
        }
    }
    false
}

fn is_legacy_version(v: &str) -> bool {
    v.starts_with('a')
        || v.starts_with('b')
        || v.starts_with('c')
        || v.starts_with("rd-")
        || v.starts_with("inf-")
}

pub async fn search_content(
    state: &AppState,
    content_type: &str,
    platform: &str,
    query: &str,
    inst_id: &str,
    offset: usize,
    sort: &str,
) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let ctype = match content_type {
        "resourcepack" | "shader" | "datapack" => content_type,
        _ => "mod",
    };
    let cf_key = state.get_cf_api_key();
    if platform == "CurseForge" && cf_key.is_empty() {
        return json!({ "ok": false, "need_key": true, "error": "Не указан CurseForge API Key" });
    }

    let limit = 24usize;
    let clean_query = query.trim();
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let loader = inst.get("loader").and_then(|v| v.as_str()).unwrap_or("Vanilla");
    let (files_lower, tracked_keys) = get_installed_signatures(state, &inst, ctype);

    if platform == "Modrinth" {
        let mut facets = vec![json!([format!("project_type:{}", ctype)])];
        if ctype == "mod" {
            facets.push(json!([format!("versions:{}", mc_ver)]));
            if loader == "Quilt" {
                facets.push(json!(["categories:quilt", "categories:fabric"]));
            } else {
                facets.push(json!([format!("categories:{}", loader.to_lowercase())]));
            }
        } else if !is_legacy_version(mc_ver) {
            facets.push(json!([format!("versions:{}", mc_ver)]));
        }

        let mut mr_index = match sort {
            "relevance" | "downloads" | "updated" | "newest" | "follows" => sort,
            _ => "relevance",
        };
        if mr_index == "relevance" && clean_query.is_empty() {
            mr_index = "downloads";
        }
        let facets_str = serde_json::to_string(&facets).unwrap_or_else(|_| "[]".to_string());
        let resp = match state
            .http
            .get("https://api.modrinth.com/v2/search")
            .timeout(Duration::from_secs(15))
            .query(&[
                ("query", clean_query),
                ("limit", &limit.to_string()),
                ("offset", &offset.to_string()),
                ("index", mr_index),
                ("facets", &facets_str),
            ])
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        if !resp.status().is_success() {
            return json!({ "ok": false, "error": format!("Modrinth HTTP {}", resp.status()) });
        }
        let payload: Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        let hits = payload
            .get("hits")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let total = payload
            .get("total_hits")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as usize;
        let mut items = Vec::new();
        for h in hits {
            let pid = h.get("project_id").and_then(|v| v.as_str()).unwrap_or("");
            let slug = h.get("slug").and_then(|v| v.as_str()).unwrap_or("");
            let mut it = json!({
                "source": "Modrinth",
                "content_type": ctype,
                "id": pid,
                "slug": slug,
                "title": h.get("title").and_then(|v| v.as_str()).unwrap_or("Без названия"),
                "author": h.get("author").and_then(|v| v.as_str()).unwrap_or("unknown"),
                "description": h.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                "downloads": h.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
                "icon_url": h.get("icon_url").and_then(|v| v.as_str()).unwrap_or(""),
                "web_url": format!("https://modrinth.com/{}/{}", ctype, if slug.is_empty() { pid } else { slug })
            });
            let inst_flag = is_item_installed(&it, &files_lower, &tracked_keys);
            it["installed"] = json!(inst_flag);
            items.push(it);
        }
        let next_offset = offset + items.len();
        let has_more = !items.is_empty() && next_offset < total;
        json!({
            "ok": true,
            "items": items,
            "total": total,
            "next_offset": next_offset,
            "has_more": has_more
        })
    } else {
        if offset + limit > 10000 {
            return json!({ "ok": true, "items": [], "total": 10000, "next_offset": offset, "has_more": false });
        }
        let mut params: Vec<(&str, String)> = vec![
            ("gameId", "432".to_string()),
            ("classId", cf_class_id(ctype).to_string()),
            ("sortField", cf_sort_field(sort).to_string()),
            ("sortOrder", "desc".to_string()),
            ("pageSize", limit.to_string()),
            ("index", offset.to_string()),
        ];
        if !is_legacy_version(mc_ver) {
            params.push(("gameVersion", mc_ver.to_string()));
        }
        if ctype == "mod" {
            params.push(("modLoaderType", cf_loader_id(loader).unwrap_or(0).to_string()));
        }
        if !clean_query.is_empty() {
            params.push(("searchFilter", clean_query.to_string()));
        }
        let resp = match state
            .http
            .get("https://api.curseforge.com/v1/mods/search")
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(15))
            .query(&params)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        if resp.status().as_u16() == 403 {
            return json!({ "ok": false, "error": "CurseForge отклонил API-ключ (403). Проверь ключ в настройках." });
        }
        if !resp.status().is_success() {
            return json!({ "ok": false, "error": format!("CurseForge HTTP {}", resp.status()) });
        }
        let payload: Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        let data = payload
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let total = payload
            .pointer("/pagination/totalCount")
            .and_then(|v| v.as_u64())
            .unwrap_or(data.len() as u64)
            .min(10000) as usize;
        let mut items = Vec::new();
        for item in data {
            let id_v = item.get("id").cloned().unwrap_or(json!(0));
            let slug = item.get("slug").and_then(|v| v.as_str()).unwrap_or("");
            let author = item
                .pointer("/authors/0/name")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let icon = item
                .pointer("/logo/thumbnailUrl")
                .and_then(|v| v.as_str())
                .or_else(|| item.pointer("/logo/url").and_then(|v| v.as_str()))
                .unwrap_or("");
            let web = item
                .pointer("/links/websiteUrl")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/mc-mods/{}", slug));
            let mut it = json!({
                "source": "CurseForge",
                "content_type": ctype,
                "id": id_v,
                "slug": slug,
                "title": item.get("name").and_then(|v| v.as_str()).unwrap_or("Без названия"),
                "author": author,
                "description": item.get("summary").and_then(|v| v.as_str()).unwrap_or(""),
                "downloads": item.get("downloadCount").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64,
                "icon_url": icon,
                "web_url": web
            });
            let inst_flag = is_item_installed(&it, &files_lower, &tracked_keys);
            it["installed"] = json!(inst_flag);
            items.push(it);
        }
        let next_offset = offset + items.len();
        let has_more = !items.is_empty() && next_offset < total && next_offset + limit <= 10000;
        json!({
            "ok": true,
            "items": items,
            "total": total,
            "next_offset": next_offset,
            "has_more": has_more
        })
    }
}

pub async fn get_project_details(state: &AppState, item: &Value, inst_id: &str) -> Value {
    let source = item.get("source").and_then(|v| v.as_str()).unwrap_or("Modrinth");
    let ctype = item.get("content_type").and_then(|v| v.as_str()).unwrap_or("mod");
    let id = val_to_str(item.get("id").unwrap_or(&Value::Null));
    let inst = state.find_instance(inst_id);

    if source == "Modrinth" {
        let p: Value = match state
            .http
            .get(format!("https://api.modrinth.com/v2/project/{}", id))
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => match r.json().await {
                Ok(v) => v,
                Err(e) => return json!({ "ok": false, "error": e.to_string() }),
            },
            Ok(r) => return json!({ "ok": false, "error": format!("HTTP {}", r.status()) }),
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };

        let mut raw_gal = p
            .get("gallery")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        raw_gal.sort_by_key(|g| {
            let feat = g.get("featured").and_then(|v| v.as_bool()).unwrap_or(false);
            let ord = g.get("ordering").and_then(|v| v.as_i64()).unwrap_or(0);
            (!feat, ord)
        });
        let gallery: Vec<Value> = raw_gal
            .into_iter()
            .filter_map(|g| {
                let u = g
                    .get("url")
                    .and_then(|v| v.as_str())
                    .or_else(|| g.get("raw_url").and_then(|v| v.as_str()))?;
                let full = g
                    .get("raw_url")
                    .and_then(|v| v.as_str())
                    .unwrap_or(u);
                Some(json!({
                    "url": u,
                    "raw_url": full,
                    "title": g.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                    "description": g.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                    "featured": g.get("featured").and_then(|v| v.as_bool()).unwrap_or(false)
                }))
            })
            .collect();

        let mut changelogs = Vec::new();
        let mut vparams: Vec<(&str, String)> = Vec::new();
        if let Some(ref i) = inst {
            if ctype == "mod" {
                let l_low = i
                    .get("loader")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Fabric")
                    .to_lowercase();
                let loaders_json = if l_low == "quilt" {
                    r#"["quilt","fabric"]"#.to_string()
                } else {
                    format!(r#"["{}"]"#, l_low)
                };
                let gv = i.get("version").and_then(|v| v.as_str()).unwrap_or("");
                vparams.push(("loaders", loaders_json));
                vparams.push(("game_versions", format!(r#"["{}"]"#, gv)));
            }
        }
        let v_url = format!("https://api.modrinth.com/v2/project/{}/version", id);
        let mut vlist: Vec<Value> = if let Ok(rv) = state
            .http
            .get(&v_url)
            .query(&vparams)
            .timeout(Duration::from_secs(12))
            .send()
            .await
        {
            if rv.status().is_success() {
                rv.json().await.unwrap_or_default()
            } else {
                vec![]
            }
        } else {
            vec![]
        };
        if vlist.is_empty() && !vparams.is_empty() {
            if let Ok(rv2) = state
                .http
                .get(&v_url)
                .timeout(Duration::from_secs(12))
                .send()
                .await
            {
                if rv2.status().is_success() {
                    vlist = rv2.json().await.unwrap_or_default();
                }
            }
        }
        for v in vlist.into_iter().take(10) {
            let dp = format_iso_date(v.get("date_published").and_then(|x| x.as_str()).unwrap_or(""));
            let gvs: Vec<Value> = v
                .get("game_versions")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().take(5).cloned().collect())
                .unwrap_or_default();
            changelogs.push(json!({
                "name": v.get("name").and_then(|x| x.as_str()).or_else(|| v.get("version_number").and_then(|x| x.as_str())).unwrap_or(""),
                "version_number": v.get("version_number").and_then(|x| x.as_str()).unwrap_or(""),
                "channel": v.get("version_type").and_then(|x| x.as_str()).unwrap_or("release").to_lowercase(),
                "date": dp,
                "changelog": v.get("changelog").and_then(|x| x.as_str()).unwrap_or("").trim(),
                "game_versions": gvs
            }));
        }

        let slug = p.get("slug").and_then(|v| v.as_str()).unwrap_or(&id);
        let lic = p
            .pointer("/license/name")
            .and_then(|v| v.as_str())
            .or_else(|| p.pointer("/license/id").and_then(|v| v.as_str()))
            .unwrap_or("");
        let upd = format_iso_date(p.get("updated").and_then(|v| v.as_str()).unwrap_or(""));

        json!({
            "ok": true,
            "source": "Modrinth",
            "title": p.get("title").and_then(|v| v.as_str()).or_else(|| item.get("title").and_then(|v| v.as_str())).unwrap_or(""),
            "description": p.get("description").and_then(|v| v.as_str()).or_else(|| item.get("description").and_then(|v| v.as_str())).unwrap_or(""),
            "body_format": "markdown",
            "body": p.get("body").and_then(|v| v.as_str()).unwrap_or(""),
            "icon_url": p.get("icon_url").and_then(|v| v.as_str()).or_else(|| item.get("icon_url").and_then(|v| v.as_str())).unwrap_or(""),
            "downloads": p.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
            "followers": p.get("followers").and_then(|v| v.as_u64()).unwrap_or(0),
            "categories": p.get("categories").cloned().unwrap_or(json!([])),
            "client_side": p.get("client_side").and_then(|v| v.as_str()).unwrap_or(""),
            "server_side": p.get("server_side").and_then(|v| v.as_str()).unwrap_or(""),
            "license": lic,
            "updated": upd,
            "links": {
                "web": item.get("web_url").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("https://modrinth.com/{}/{}", ctype, slug)),
                "source": p.get("source_url").and_then(|v| v.as_str()).unwrap_or(""),
                "wiki": p.get("wiki_url").and_then(|v| v.as_str()).unwrap_or(""),
                "issues": p.get("issues_url").and_then(|v| v.as_str()).unwrap_or(""),
                "discord": p.get("discord_url").and_then(|v| v.as_str()).unwrap_or("")
            },
            "gallery": gallery,
            "changelogs": changelogs
        })
    } else {
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({ "ok": false, "error": "Не указан CurseForge API Key" });
        }
        let resp = match state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}", id))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        if resp.status().as_u16() == 403 {
            return json!({ "ok": false, "error": "CurseForge отклонил API-ключ (403)." });
        }
        if !resp.status().is_success() {
            return json!({ "ok": false, "error": format!("HTTP {}", resp.status()) });
        }
        let root: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        let p = root.get("data").cloned().unwrap_or(json!({}));

        let body_html = match state
            .http
            .get(format!(
                "https://api.curseforge.com/v1/mods/{}/description",
                id
            ))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(12))
            .send()
            .await
        {
            Ok(rd) if rd.status().is_success() => rd
                .json::<Value>()
                .await
                .ok()
                .and_then(|v| v.get("data").and_then(|s| s.as_str()).map(|s| s.to_string()))
                .unwrap_or_default(),
            _ => String::new(),
        };

        let gallery: Vec<Value> = p
            .get("screenshots")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|sc| {
                        let u = sc.get("url").and_then(|v| v.as_str())?;
                        Some(json!({
                            "url": u,
                            "title": sc.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                            "description": sc.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                            "featured": false
                        }))
                    })
                    .collect()
            })
            .unwrap_or_default();

        static RE_VER: OnceLock<Regex> = OnceLock::new();
        let re_ver = RE_VER.get_or_init(|| Regex::new(r"^\d+\.\d+").unwrap());
        let changelogs: Vec<Value> = p
            .get("latestFiles")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .take(8)
                    .map(|f| {
                        let chan = match f.get("releaseType").and_then(|v| v.as_u64()).unwrap_or(1) {
                            2 => "beta",
                            3 => "alpha",
                            _ => "release",
                        };
                        let gvs: Vec<Value> = f
                            .get("gameVersions")
                            .and_then(|v| v.as_array())
                            .map(|ga| {
                                ga.iter()
                                    .filter(|g| re_ver.is_match(g.as_str().unwrap_or("")))
                                    .take(5)
                                    .cloned()
                                    .collect()
                            })
                            .unwrap_or_default();
                        json!({
                            "name": f.get("displayName").and_then(|v| v.as_str()).or_else(|| f.get("fileName").and_then(|v| v.as_str())).unwrap_or(""),
                            "version_number": f.get("fileName").and_then(|v| v.as_str()).unwrap_or(""),
                            "channel": chan,
                            "date": format_iso_date(f.get("fileDate").and_then(|v| v.as_str()).unwrap_or("")),
                            "changelog": "",
                            "game_versions": gvs
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let cats: Vec<Value> = p
            .get("categories")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|c| c.get("name").and_then(|n| n.as_str()).map(|s| json!(s)))
                    .collect()
            })
            .unwrap_or_default();
        let upd = format_iso_date(p.get("dateModified").and_then(|v| v.as_str()).unwrap_or(""));

        json!({
            "ok": true,
            "source": "CurseForge",
            "title": p.get("name").and_then(|v| v.as_str()).or_else(|| item.get("title").and_then(|v| v.as_str())).unwrap_or(""),
            "description": p.get("summary").and_then(|v| v.as_str()).or_else(|| item.get("description").and_then(|v| v.as_str())).unwrap_or(""),
            "body_format": "html",
            "body": body_html,
            "icon_url": p.pointer("/logo/url").and_then(|v| v.as_str()).or_else(|| p.pointer("/logo/thumbnailUrl").and_then(|v| v.as_str())).or_else(|| item.get("icon_url").and_then(|v| v.as_str())).unwrap_or(""),
            "downloads": p.get("downloadCount").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64,
            "followers": p.get("thumbsUpCount").and_then(|v| v.as_u64()).unwrap_or(0),
            "categories": cats,
            "client_side": "",
            "server_side": "",
            "license": "",
            "updated": upd,
            "links": {
                "web": p.pointer("/links/websiteUrl").and_then(|v| v.as_str()).or_else(|| item.get("web_url").and_then(|v| v.as_str())).unwrap_or(""),
                "source": p.pointer("/links/sourceUrl").and_then(|v| v.as_str()).unwrap_or(""),
                "wiki": p.pointer("/links/wikiUrl").and_then(|v| v.as_str()).unwrap_or(""),
                "issues": p.pointer("/links/issuesUrl").and_then(|v| v.as_str()).unwrap_or(""),
                "discord": ""
            },
            "gallery": gallery,
            "changelogs": changelogs
        })
    }
}

pub async fn get_project_versions(
    state: &AppState,
    item: &Value,
    inst_id: &str,
    show_all: bool,
) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let ctype = item.get("content_type").and_then(|v| v.as_str()).unwrap_or("mod");
    let source = item.get("source").and_then(|v| v.as_str()).unwrap_or("Modrinth");
    let id = val_to_str(item.get("id").unwrap_or(&Value::Null));
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let loader = inst.get("loader").and_then(|v| v.as_str()).unwrap_or("Vanilla");
    let loader_low = loader.to_lowercase();

    if source == "Modrinth" {
        let mut params: Vec<(&str, String)> = Vec::new();
        if !show_all {
            if ctype == "mod" {
                let ls = if loader_low == "quilt" {
                    r#"["quilt","fabric"]"#.to_string()
                } else {
                    format!(r#"["{}"]"#, loader_low)
                };
                params.push(("loaders", ls));
                params.push(("game_versions", format!(r#"["{}"]"#, mc_ver)));
            } else if ctype == "datapack" {
                params.push(("loaders", r#"["datapack"]"#.to_string()));
                params.push(("game_versions", format!(r#"["{}"]"#, mc_ver)));
            } else if !is_legacy_version(mc_ver) {
                params.push(("game_versions", format!(r#"["{}"]"#, mc_ver)));
            }
        }
        let resp = match state
            .http
            .get(format!("https://api.modrinth.com/v2/project/{}/version", id))
            .query(&params)
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => return json!({ "ok": false, "error": format!("HTTP {}", r.status()) }),
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        let raw_list: Vec<Value> = resp.json().await.unwrap_or_default();
        let mut out = Vec::new();
        for v in raw_list.into_iter().take(60) {
            let Some(files) = v.get("files").and_then(|f| f.as_array()) else {
                continue;
            };
            if files.is_empty() {
                continue;
            }
            let primary = files
                .iter()
                .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
                .unwrap_or(&files[0]);
            let gvers: Vec<String> = v
                .get("game_versions")
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let vloaders: Vec<String> = v
                .get("loaders")
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
                        .collect()
                })
                .unwrap_or_default();
            let compat = if ctype == "mod" {
                let l_ok = if loader_low == "quilt" {
                    vloaders.iter().any(|l| l == "quilt" || l == "fabric")
                } else {
                    vloaders.iter().any(|l| l == &loader_low)
                };
                gvers.iter().any(|g| g == mc_ver) && l_ok
            } else {
                gvers.is_empty() || gvers.iter().any(|g| g == mc_ver)
            };
            let dp = format_iso_date(v.get("date_published").and_then(|x| x.as_str()).unwrap_or(""));
            let fname = primary.get("filename").and_then(|x| x.as_str()).unwrap_or("");
            out.push(json!({
                "source": "Modrinth",
                "version_id": v.get("id").and_then(|x| x.as_str()).unwrap_or(""),
                "name": v.get("name").and_then(|x| x.as_str()).or_else(|| v.get("version_number").and_then(|x| x.as_str())).unwrap_or(fname),
                "version_number": v.get("version_number").and_then(|x| x.as_str()).unwrap_or(""),
                "channel": v.get("version_type").and_then(|x| x.as_str()).unwrap_or("release").to_lowercase(),
                "date": dp,
                "downloads": v.get("downloads").and_then(|x| x.as_u64()).unwrap_or(0),
                "game_versions": gvers.into_iter().take(6).collect::<Vec<_>>(),
                "loaders": v.get("loaders").cloned().unwrap_or(json!([])),
                "filename": fname,
                "size_kb": (primary.get("size").and_then(|x| x.as_f64()).unwrap_or(0.0) / 1024.0).round() as u64,
                "download_url": primary.get("url").and_then(|x| x.as_str()).unwrap_or(""),
                "dependencies": v.get("dependencies").cloned().unwrap_or(json!([])),
                "compatible": compat
            }));
        }
        json!({ "ok": true, "versions": out })
    } else {
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({ "ok": false, "error": "Не указан CurseForge API Key" });
        }
        let mut params = vec![("pageSize", "50".to_string())];
        if !show_all {
            if !is_legacy_version(mc_ver) {
                params.push(("gameVersion", mc_ver.to_string()));
            }
            if ctype == "mod" {
                params.push(("modLoaderType", cf_loader_id(loader).unwrap_or(0).to_string()));
            }
        }
        let resp = match state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}/files", id))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .query(&params)
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        if resp.status().as_u16() == 403 {
            return json!({ "ok": false, "error": "CurseForge отклонил API-ключ (403)." });
        }
        if !resp.status().is_success() {
            return json!({ "ok": false, "error": format!("HTTP {}", resp.status()) });
        }
        let root: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        let raw_files = root
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        static RE_VER: OnceLock<Regex> = OnceLock::new();
        let re_ver = RE_VER.get_or_init(|| Regex::new(r"^\d+\.\d+").unwrap());
        let mut out = Vec::new();
        for f in raw_files.into_iter().take(60) {
            let gvers: Vec<String> = f
                .get("gameVersions")
                .and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let mc_tags: Vec<String> = gvers
                .iter()
                .filter(|g| re_ver.is_match(g))
                .cloned()
                .collect();
            let loader_tags: Vec<String> = gvers
                .iter()
                .filter(|g| {
                    matches!(
                        g.to_lowercase().as_str(),
                        "fabric" | "forge" | "neoforge" | "quilt"
                    )
                })
                .cloned()
                .collect();
            let compat = if ctype == "mod" {
                gvers.iter().any(|g| g == mc_ver)
                    && (loader_tags.is_empty()
                        || loader_tags
                            .iter()
                            .any(|l| l.eq_ignore_ascii_case(&loader_low)))
            } else {
                mc_tags.is_empty() || gvers.iter().any(|g| g == mc_ver)
            };
            let chan = match f.get("releaseType").and_then(|v| v.as_u64()).unwrap_or(1) {
                2 => "beta",
                3 => "alpha",
                _ => "release",
            };
            let fname = f.get("fileName").and_then(|x| x.as_str()).unwrap_or("");
            out.push(json!({
                "source": "CurseForge",
                "version_id": val_to_str(f.get("id").unwrap_or(&Value::Null)),
                "name": f.get("displayName").and_then(|x| x.as_str()).unwrap_or(fname),
                "version_number": "",
                "channel": chan,
                "date": format_iso_date(f.get("fileDate").and_then(|x| x.as_str()).unwrap_or("")),
                "downloads": f.get("downloadCount").and_then(|x| x.as_u64()).unwrap_or(0),
                "game_versions": mc_tags.into_iter().take(6).collect::<Vec<_>>(),
                "loaders": loader_tags,
                "filename": fname,
                "size_kb": (f.get("fileLength").and_then(|x| x.as_f64()).unwrap_or(0.0) / 1024.0).round() as u64,
                "download_url": f.get("downloadUrl").and_then(|x| x.as_str()).unwrap_or(""),
                "dependencies": f.get("dependencies").cloned().unwrap_or(json!([])),
                "compatible": compat
            }));
        }
        json!({ "ok": true, "versions": out })
    }
}

fn record_installed_project(state: &AppState, inst_id: &str, key: &str, filename: &str) {
    let mut cfg = state.config.write().unwrap();
    if let Some(insts) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
        if let Some(inst) = insts
            .iter_mut()
            .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
        {
            if !inst.get("installed_projects").map(|v| v.is_object()).unwrap_or(false) {
                inst["installed_projects"] = Value::Object(Map::new());
            }
            if let Some(map) = inst
                .get_mut("installed_projects")
                .and_then(|v| v.as_object_mut())
            {
                map.insert(key.to_string(), json!(filename));
            }
        }
    }
}

async fn resolve_modrinth_deps(
    state: &AppState,
    inst_id: &str,
    mc_ver: &str,
    loader: &str,
    deps: &[Value],
    target_dir: &Path,
    visited: &mut HashSet<String>,
    installed_deps: &mut Vec<String>,
    tracked_keys: &mut HashSet<String>,
    files_lower: &mut Vec<String>,
) {
    let loader_low = loader.to_lowercase();
    let ls_json = if loader_low == "quilt" {
        r#"["quilt","fabric"]"#.to_string()
    } else {
        format!(r#"["{}"]"#, loader_low)
    };
    let gv_json = format!(r#"["{}"]"#, mc_ver);

    for dep in deps {
        if dep.get("dependency_type").and_then(|v| v.as_str()) != Some("required") {
            continue;
        }
        if visited.len() > 25 {
            break;
        }
        let pid = dep
            .get("project_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let vid = dep
            .get("version_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut chosen: Option<Value> = None;
        if !vid.is_empty() {
            if let Ok(r) = state
                .http
                .get(format!("https://api.modrinth.com/v2/version/{}", vid))
                .timeout(Duration::from_secs(12))
                .send()
                .await
            {
                if r.status().is_success() {
                    chosen = r.json().await.ok();
                }
            }
        }
        if chosen.is_none() && !pid.is_empty() {
            let key = format!("Modrinth:{}", pid);
            if visited.contains(&key) || tracked_keys.contains(&key) {
                continue;
            }
            if let Ok(r) = state
                .http
                .get(format!("https://api.modrinth.com/v2/project/{}/version", pid))
                .query(&[("loaders", &ls_json), ("game_versions", &gv_json)])
                .timeout(Duration::from_secs(12))
                .send()
                .await
            {
                if r.status().is_success() {
                    if let Ok(arr) = r.json::<Vec<Value>>().await {
                        chosen = arr.into_iter().next();
                    }
                }
            }
        }
        let Some(ver) = chosen else {
            continue;
        };
        let resolved_pid = ver
            .get("project_id")
            .and_then(|v| v.as_str())
            .unwrap_or(&pid)
            .to_string();
        if resolved_pid.is_empty() {
            continue;
        }
        let key = format!("Modrinth:{}", resolved_pid);
        if visited.contains(&key) || tracked_keys.contains(&key) {
            continue;
        }
        visited.insert(key.clone());

        let Some(files) = ver.get("files").and_then(|v| v.as_array()) else {
            continue;
        };
        if files.is_empty() {
            continue;
        }
        let primary = files
            .iter()
            .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
            .unwrap_or(&files[0]);
        let dl_url = primary.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let fname = primary.get("filename").and_then(|v| v.as_str()).unwrap_or("");
        if dl_url.is_empty() || fname.is_empty() {
            continue;
        }
        let fname_low = fname.to_lowercase();
        if !files_lower.contains(&fname_low) {
            state.set_status(&format!("Установка зависимости: {}...", fname), Some(0.75), Some(true));
            if download_file(state, dl_url, &target_dir.join(fname), false, "")
                .await
                .is_ok()
            {
                files_lower.push(fname_low);
                tracked_keys.insert(key.clone());
                record_installed_project(state, inst_id, &key, fname);
                installed_deps.push(fname.to_string());
            }
        }
        if let Some(sub_deps) = ver.get("dependencies").and_then(|v| v.as_array()) {
            let sub_clone = sub_deps.clone();
            Box::pin(resolve_modrinth_deps(
                state,
                inst_id,
                mc_ver,
                loader,
                &sub_clone,
                target_dir,
                visited,
                installed_deps,
                tracked_keys,
                files_lower,
            ))
            .await;
        }
    }
}

async fn resolve_curseforge_deps(
    state: &AppState,
    inst_id: &str,
    mc_ver: &str,
    loader: &str,
    deps: &[Value],
    target_dir: &Path,
    visited: &mut HashSet<String>,
    installed_deps: &mut Vec<String>,
    manual_deps: &mut Vec<String>,
    tracked_keys: &mut HashSet<String>,
    files_lower: &mut Vec<String>,
) {
    let cf_key = state.get_cf_api_key();
    if cf_key.is_empty() {
        return;
    }
    let loader_id = cf_loader_id(loader).unwrap_or(0);
    for dep in deps {
        // relationType == 3 is RequiredDependency in CurseForge API
        if dep.get("relationType").and_then(|v| v.as_u64()) != Some(3) {
            continue;
        }
        if visited.len() > 25 {
            break;
        }
        let mod_id = val_to_str(dep.get("modId").unwrap_or(&Value::Null));
        if mod_id.is_empty() || mod_id == "0" {
            continue;
        }
        let key = format!("CurseForge:{}", mod_id);
        if visited.contains(&key) || tracked_keys.contains(&key) {
            continue;
        }
        visited.insert(key.clone());

        let mut params = vec![("pageSize", "3".to_string())];
        if !is_legacy_version(mc_ver) {
            params.push(("gameVersion", mc_ver.to_string()));
        }
        params.push(("modLoaderType", loader_id.to_string()));

        let Ok(r) = state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}/files", mod_id))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .query(&params)
            .timeout(Duration::from_secs(12))
            .send()
            .await
        else {
            continue;
        };
        if !r.status().is_success() {
            continue;
        }
        let Ok(root) = r.json::<Value>().await else {
            continue;
        };
        let Some(target) = root
            .get("data")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        else {
            continue;
        };
        let fname = target.get("fileName").and_then(|v| v.as_str()).unwrap_or("");
        let dl_url = target
            .get("downloadUrl")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if dl_url.is_empty() {
            manual_deps.push(fname.to_string());
            continue;
        }
        if !fname.is_empty() && !files_lower.contains(&fname.to_lowercase()) {
            state.set_status(&format!("Установка зависимости: {}...", fname), Some(0.75), Some(true));
            if download_file(state, dl_url, &target_dir.join(fname), false, "")
                .await
                .is_ok()
            {
                files_lower.push(fname.to_lowercase());
                tracked_keys.insert(key.clone());
                record_installed_project(state, inst_id, &key, fname);
                installed_deps.push(fname.to_string());
            }
        }
        if let Some(sub_deps) = target.get("dependencies").and_then(|v| v.as_array()) {
            let sub_clone = sub_deps.clone();
            Box::pin(resolve_curseforge_deps(
                state,
                inst_id,
                mc_ver,
                loader,
                &sub_clone,
                target_dir,
                visited,
                installed_deps,
                manual_deps,
                tracked_keys,
                files_lower,
            ))
            .await;
        }
    }
}

pub async fn install_content(state: &AppState, item: &Value, inst_id: &str) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "status": "error", "error": "Сборка не найдена" });
    };
    let ctype = item.get("content_type").and_then(|v| v.as_str()).unwrap_or("mod");
    let source = item.get("source").and_then(|v| v.as_str()).unwrap_or("Modrinth");
    let id = val_to_str(item.get("id").unwrap_or(&Value::Null));
    let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("Файл");
    let slug = item.get("slug").and_then(|v| v.as_str()).unwrap_or("file");
    let web_url = item.get("web_url").and_then(|v| v.as_str()).unwrap_or("");
    let folder = content_folder(ctype);
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let loader = inst.get("loader").and_then(|v| v.as_str()).unwrap_or("Vanilla");
    let auto_deps = state
        .config
        .read()
        .unwrap()
        .get("auto_install_deps")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
        && ctype == "mod";

    let target_dir = state.instances_dir.join(inst_id).join(folder);
    let _ = fs::create_dir_all(&target_dir);
    state.set_status(&format!("Поиск файла {}...", title), Some(0.25), Some(true));

    let (download_url, filename, raw_deps) = if source == "Modrinth" {
        let mut params: Vec<(&str, String)> = Vec::new();
        if ctype == "mod" {
            let l_low = loader.to_lowercase();
            let ls = if l_low == "quilt" {
                r#"["quilt","fabric"]"#.to_string()
            } else {
                format!(r#"["{}"]"#, l_low)
            };
            params.push(("loaders", ls));
            params.push(("game_versions", format!(r#"["{}"]"#, mc_ver)));
        } else if ctype == "datapack" {
            params.push(("loaders", r#"["datapack"]"#.to_string()));
            params.push(("game_versions", format!(r#"["{}"]"#, mc_ver)));
        } else {
            params.push(("game_versions", format!(r#"["{}"]"#, mc_ver)));
        }
        let v_url = format!("https://api.modrinth.com/v2/project/{}/version", id);
        let mut versions: Vec<Value> = match state
            .http
            .get(&v_url)
            .query(&params)
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
            Ok(r) => return json!({ "status": "error", "error": format!("HTTP {}", r.status()) }),
            Err(e) => return json!({ "status": "error", "error": e.to_string() }),
        };
        if versions.is_empty() && (ctype == "shader" || ctype == "resourcepack") {
            if let Ok(r2) = state
                .http
                .get(&v_url)
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                if r2.status().is_success() {
                    versions = r2.json().await.unwrap_or_default();
                }
            }
        }
        let Some(chosen) = versions.into_iter().next() else {
            return json!({ "status": "error", "error": "Нет совместимого файла на Modrinth" });
        };
        let deps = chosen
            .get("dependencies")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let Some(files) = chosen.get("files").and_then(|v| v.as_array()) else {
            return json!({ "status": "error", "error": "Нет файлов у версии" });
        };
        let primary = files
            .iter()
            .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
            .unwrap_or(&files[0]);
        (
            primary
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            primary
                .get("filename")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            deps,
        )
    } else {
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({ "status": "error", "error": "Не указан CurseForge API Key" });
        }
        let mut params = vec![("pageSize", "5".to_string())];
        if !is_legacy_version(mc_ver) {
            params.push(("gameVersion", mc_ver.to_string()));
        }
        if ctype == "mod" {
            params.push(("modLoaderType", cf_loader_id(loader).unwrap_or(0).to_string()));
        }
        let f_url = format!("https://api.curseforge.com/v1/mods/{}/files", id);
        let mut files: Vec<Value> = match state
            .http
            .get(&f_url)
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .query(&params)
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r
                .json::<Value>()
                .await
                .ok()
                .and_then(|v| v.get("data").and_then(|d| d.as_array()).cloned())
                .unwrap_or_default(),
            Ok(r) => return json!({ "status": "error", "error": format!("HTTP {}", r.status()) }),
            Err(e) => return json!({ "status": "error", "error": e.to_string() }),
        };
        if files.is_empty() && (ctype == "shader" || ctype == "resourcepack") {
            if let Ok(r2) = state
                .http
                .get(&f_url)
                .header("x-api-key", &cf_key)
                .header("Accept", "application/json")
                .query(&[("pageSize", "5")])
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                if r2.status().is_success() {
                    files = r2
                        .json::<Value>()
                        .await
                        .ok()
                        .and_then(|v| v.get("data").and_then(|d| d.as_array()).cloned())
                        .unwrap_or_default();
                }
            }
        }
        let Some(target) = files.into_iter().next() else {
            return json!({ "status": "error", "error": "Нет совместимого файла на CurseForge" });
        };
        let dl = target
            .get("downloadUrl")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if dl.is_empty() {
            state.set_status("Автор ограничил загрузку — скачай вручную", Some(0.0), Some(false));
            return json!({ "status": "manual", "url": web_url, "subfolder": folder });
        }
        let ext = if ctype == "mod" { ".jar" } else { ".zip" };
        let fn_s = target
            .get("fileName")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{}{}", slug, ext));
        let deps = target
            .get("dependencies")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        (dl, fn_s, deps)
    };

    state.set_status(&format!("Скачивание {}...", filename), Some(0.55), Some(true));
    if let Err(e) = download_file(state, &download_url, &target_dir.join(&filename), true, "").await
    {
        state.set_status("Ошибка установки", Some(0.0), Some(false));
        return json!({ "status": "error", "error": e });
    }

    let main_key = format!("{}:{}", source, id);
    record_installed_project(state, inst_id, &main_key, &filename);

    let mut installed_deps = Vec::new();
    let mut manual_deps = Vec::new();
    if auto_deps && !raw_deps.is_empty() {
        let (mut files_lower, mut tracked_keys) = get_installed_signatures(state, &inst, "mod");
        let fn_low = filename.to_lowercase();
        if !files_lower.contains(&fn_low) {
            files_lower.push(fn_low);
        }
        tracked_keys.insert(main_key.clone());
        let mut visited = HashSet::new();
        visited.insert(main_key);
        if source == "Modrinth" {
            resolve_modrinth_deps(
                state,
                inst_id,
                mc_ver,
                loader,
                &raw_deps,
                &target_dir,
                &mut visited,
                &mut installed_deps,
                &mut tracked_keys,
                &mut files_lower,
            )
            .await;
        } else {
            resolve_curseforge_deps(
                state,
                inst_id,
                mc_ver,
                loader,
                &raw_deps,
                &target_dir,
                &mut visited,
                &mut installed_deps,
                &mut manual_deps,
                &mut tracked_keys,
                &mut files_lower,
            )
            .await;
        }
    }

    state.save_config();
    let dep_suffix = if installed_deps.is_empty() {
        String::new()
    } else {
        format!(" (+{} завис.)", installed_deps.len())
    };
    state.set_status(
        &format!("Установлено в {}: {}{}", folder, filename, dep_suffix),
        Some(1.0),
        Some(false),
    );
    json!({
        "status": "ok",
        "filename": filename,
        "folder": folder,
        "deps_count": installed_deps.len(),
        "deps": installed_deps,
        "manual_deps": manual_deps
    })
}

pub async fn install_specific_version(
    state: &AppState,
    item: &Value,
    inst_id: &str,
    version_entry: &Value,
) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "status": "error", "error": "Сборка не найдена" });
    };
    let ctype = item.get("content_type").and_then(|v| v.as_str()).unwrap_or("mod");
    let source = item.get("source").and_then(|v| v.as_str()).unwrap_or("Modrinth");
    let id = val_to_str(item.get("id").unwrap_or(&Value::Null));
    let slug = item.get("slug").and_then(|v| v.as_str()).unwrap_or("file");
    let web_url = item.get("web_url").and_then(|v| v.as_str()).unwrap_or("");
    let folder = content_folder(ctype);
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let loader = inst.get("loader").and_then(|v| v.as_str()).unwrap_or("Vanilla");
    let auto_deps = state
        .config
        .read()
        .unwrap()
        .get("auto_install_deps")
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
        && ctype == "mod";

    let download_url = version_entry
        .get("download_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if download_url.is_empty() {
        state.set_status("Автор ограничил загрузку — скачай вручную", Some(0.0), Some(false));
        return json!({ "status": "manual", "url": web_url, "subfolder": folder });
    }
    let ext = if ctype == "mod" { ".jar" } else { ".zip" };
    let filename = version_entry
        .get("filename")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{}{}", slug, ext));

    let target_dir = state.instances_dir.join(inst_id).join(folder);
    let _ = fs::create_dir_all(&target_dir);
    state.set_status(&format!("Скачивание {}...", filename), Some(0.55), Some(true));
    if let Err(e) = download_file(state, download_url, &target_dir.join(&filename), true, "").await
    {
        state.set_status("Ошибка установки версии", Some(0.0), Some(false));
        return json!({ "status": "error", "error": e });
    }

    let main_key = format!("{}:{}", source, id);
    record_installed_project(state, inst_id, &main_key, &filename);

    let mut installed_deps = Vec::new();
    let mut manual_deps = Vec::new();
    let raw_deps = version_entry
        .get("dependencies")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if auto_deps && !raw_deps.is_empty() {
        let (mut files_lower, mut tracked_keys) = get_installed_signatures(state, &inst, "mod");
        let fn_low = filename.to_lowercase();
        if !files_lower.contains(&fn_low) {
            files_lower.push(fn_low);
        }
        tracked_keys.insert(main_key.clone());
        let mut visited = HashSet::new();
        visited.insert(main_key);
        if source == "Modrinth" {
            resolve_modrinth_deps(
                state,
                inst_id,
                mc_ver,
                loader,
                &raw_deps,
                &target_dir,
                &mut visited,
                &mut installed_deps,
                &mut tracked_keys,
                &mut files_lower,
            )
            .await;
        } else {
            resolve_curseforge_deps(
                state,
                inst_id,
                mc_ver,
                loader,
                &raw_deps,
                &target_dir,
                &mut visited,
                &mut installed_deps,
                &mut manual_deps,
                &mut tracked_keys,
                &mut files_lower,
            )
            .await;
        }
    }

    state.save_config();
    let dep_suffix = if installed_deps.is_empty() {
        String::new()
    } else {
        format!(" (+{} завис.)", installed_deps.len())
    };
    state.set_status(
        &format!("Установлено в {}: {}{}", folder, filename, dep_suffix),
        Some(1.0),
        Some(false),
    );
    json!({
        "status": "ok",
        "filename": filename,
        "folder": folder,
        "deps_count": installed_deps.len(),
        "deps": installed_deps,
        "manual_deps": manual_deps
    })
}

pub async fn check_mod_updates(state: &AppState, inst_id: &str) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Обновление модов недоступно" });
    };
    let loader = inst.get("loader").and_then(|v| v.as_str()).unwrap_or("Vanilla");
    if loader == "Vanilla" {
        return json!({ "ok": false, "error": "Обновление модов недоступно для Vanilla" });
    }
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let mods_dir = state.instances_dir.join(inst_id).join("mods");
    if !mods_dir.is_dir() {
        return json!({ "ok": true, "updates": {}, "checked": 0 });
    }

    let mut hash_to_file: HashMap<String, String> = HashMap::new();
    if let Ok(rd) = fs::read_dir(&mods_dir) {
        for de in rd.flatten() {
            let p = de.path();
            if p.is_file() {
                let fn_s = de.file_name().to_string_lossy().to_string();
                if fn_s.ends_with(".jar") {
                    if let Ok(h) = file_sha1(&p) {
                        hash_to_file.insert(h, fn_s);
                    }
                }
            }
        }
    }
    if hash_to_file.is_empty() {
        return json!({ "ok": true, "updates": {}, "checked": 0 });
    }

    state.set_status(
        &format!("Проверка обновлений для {} модов...", hash_to_file.len()),
        Some(0.35),
        Some(true),
    );
    let loader_low = loader.to_lowercase();
    let q_loaders: Vec<&str> = if loader_low == "quilt" {
        vec!["quilt", "fabric"]
    } else {
        vec![loader_low.as_str()]
    };
    let hashes: Vec<&String> = hash_to_file.keys().collect();
    let resp = match state
        .http
        .post("https://api.modrinth.com/v2/version_files/update")
        .timeout(Duration::from_secs(20))
        .json(&json!({
            "hashes": hashes,
            "algorithm": "sha1",
            "loaders": q_loaders,
            "game_versions": [mc_ver]
        }))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            state.set_status("Ошибка проверки обновлений", Some(0.0), Some(false));
            return json!({ "ok": false, "error": format!("HTTP {}", r.status()) });
        }
        Err(e) => {
            state.set_status("Ошибка проверки обновлений", Some(0.0), Some(false));
            return json!({ "ok": false, "error": e.to_string() });
        }
    };
    let data: Map<String, Value> = resp.json().await.unwrap_or_default();
    let mut updates = Map::new();
    for (old_hash, ver_obj) in data {
        let Some(old_fname) = hash_to_file.get(&old_hash) else {
            continue;
        };
        let Some(files) = ver_obj.get("files").and_then(|v| v.as_array()) else {
            continue;
        };
        if files.is_empty() {
            continue;
        }
        let primary = files
            .iter()
            .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
            .unwrap_or(&files[0]);
        let new_hash = primary
            .pointer("/hashes/sha1")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let new_url = primary.get("url").and_then(|v| v.as_str()).unwrap_or("");
        let new_fname = primary.get("filename").and_then(|v| v.as_str()).unwrap_or("");
        if !new_url.is_empty()
            && !new_fname.is_empty()
            && !new_hash.is_empty()
            && !new_hash.eq_ignore_ascii_case(&old_hash)
        {
            updates.insert(
                old_fname.clone(),
                json!({
                    "old_filename": old_fname,
                    "new_filename": new_fname,
                    "new_version": ver_obj.get("version_number").and_then(|v| v.as_str()).unwrap_or("новая"),
                    "download_url": new_url,
                    "project_id": ver_obj.get("project_id").and_then(|v| v.as_str()).unwrap_or("")
                }),
            );
        }
    }

    let count = updates.len();
    if count > 0 {
        state.set_status(&format!("Найдено обновлений модов: {}", count), Some(1.0), Some(false));
    } else {
        state.set_status("Все моды уже актуальной версии", Some(1.0), Some(false));
    }
    json!({ "ok": true, "updates": updates, "checked": hash_to_file.len() })
}

pub async fn apply_mod_updates(state: &AppState, inst_id: &str, updates_list: &[Value]) -> Value {
    if state.find_instance(inst_id).is_none() {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    }
    let mods_dir = state.instances_dir.join(inst_id).join("mods");
    let _ = fs::create_dir_all(&mods_dir);
    let total = updates_list.len().max(1);
    let mut updated = 0usize;
    let mut errors = Vec::new();
    for (idx, upd) in updates_list.iter().enumerate() {
        let old_fn = upd.get("old_filename").and_then(|v| v.as_str()).unwrap_or("");
        let new_fn = upd.get("new_filename").and_then(|v| v.as_str()).unwrap_or("");
        let url = upd.get("download_url").and_then(|v| v.as_str()).unwrap_or("");
        state.set_status(
            &format!("Обновление ({}/{}): {}...", idx + 1, total, new_fn),
            Some((idx + 1) as f64 / total as f64),
            Some(true),
        );
        let tmp = mods_dir.join(format!("{}.tmp", new_fn));
        let dst = mods_dir.join(new_fn);
        match download_file(state, url, &tmp, false, "").await {
            Ok(_) => {
                let old_path = mods_dir.join(old_fn);
                if old_path.exists() && old_fn != new_fn {
                    let _ = fs::remove_file(&old_path);
                }
                if let Err(e) = replace_file(&tmp, &dst) {
                    let _ = fs::remove_file(&tmp);
                    errors.push(format!("{}: {}", old_fn, e));
                    continue;
                }
                if let Some(pid) = upd.get("project_id").and_then(|v| v.as_str()) {
                    if !pid.is_empty() {
                        record_installed_project(state, inst_id, &format!("Modrinth:{}", pid), new_fn);
                    }
                }
                updated += 1;
            }
            Err(e) => {
                errors.push(format!("{}: {}", old_fn, e));
            }
        }
    }
    state.save_config();
    state.set_status(&format!("Обновлено модов: {}", updated), Some(1.0), Some(false));
    json!({ "ok": true, "updated": updated, "errors": errors })
}
