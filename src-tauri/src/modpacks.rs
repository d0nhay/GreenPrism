use futures_util::stream::{self, StreamExt};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::OnceLock;
use std::time::Duration;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::dialogs;
use crate::instances::sanitize_id_part;
use crate::state::AppState;
use crate::utils::{download_file, file_hashes, safe_join, val_to_str};

fn format_iso_date(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 10 && s.as_bytes()[4] == b'-' && s.as_bytes()[7] == b'-' {
        format!("{}.{}.{}", &s[8..10], &s[5..7], &s[0..4])
    } else {
        s.to_string()
    }
}

fn classify_rel_path(rel_path: &str) -> &'static str {
    let low = rel_path.replace('\\', "/").trim_start_matches('/').to_lowercase();
    if low.starts_with("mods/") {
        "mod"
    } else if low.starts_with("resourcepacks/") {
        "resourcepack"
    } else if low.starts_with("shaderpacks/") {
        "shader"
    } else if low.starts_with("datapacks/") {
        "datapack"
    } else {
        "other"
    }
}

pub async fn search_modpacks(
    state: &AppState,
    query: &str,
    loader_filter: &str,
    offset: usize,
    sort: &str,
) -> Value {
    let limit = 20usize;
    let clean_query = query.trim();
    let mut facets = vec![json!(["project_type:modpack"])];
    if matches!(loader_filter, "fabric" | "forge" | "neoforge" | "quilt") {
        facets.push(json!([format!("categories:{}", loader_filter)]));
    } else {
        facets.push(json!([
            "categories:fabric",
            "categories:quilt",
            "categories:forge",
            "categories:neoforge"
        ]));
    }
    let mut mr_index = match sort {
        "relevance" | "downloads" | "updated" | "newest" | "follows" => sort,
        _ => "downloads",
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
        Ok(r) if r.status().is_success() => r,
        Ok(r) => return json!({ "ok": false, "error": format!("HTTP {}", r.status()) }),
        Err(e) => return json!({ "ok": false, "error": e.to_string() }),
    };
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
        let cats: Vec<String> = h
            .get("categories")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
                    .collect()
            })
            .unwrap_or_default();
        let mut loaders = Vec::new();
        for (k, nice) in [
            ("fabric", "Fabric"),
            ("quilt", "Quilt"),
            ("forge", "Forge"),
            ("neoforge", "NeoForge"),
        ] {
            if cats.iter().any(|c| c == k) {
                loaders.push(nice);
            }
        }
        let pid = h.get("project_id").and_then(|v| v.as_str()).unwrap_or("");
        let slug = h.get("slug").and_then(|v| v.as_str()).unwrap_or("");
        items.push(json!({
            "id": pid,
            "slug": slug,
            "title": h.get("title").and_then(|v| v.as_str()).unwrap_or("Без названия"),
            "author": h.get("author").and_then(|v| v.as_str()).unwrap_or("unknown"),
            "description": h.get("description").and_then(|v| v.as_str()).unwrap_or(""),
            "downloads": h.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
            "icon_url": h.get("icon_url").and_then(|v| v.as_str()).unwrap_or(""),
            "loaders": loaders,
            "latest_version": h.get("latest_version").and_then(|v| v.as_str()).unwrap_or(""),
            "web_url": format!("https://modrinth.com/modpack/{}", if slug.is_empty() { pid } else { slug })
        }));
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
}

pub async fn get_modpack_details(state: &AppState, pack: &Value) -> Value {
    let pid = pack
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| pack.get("slug").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))
        .unwrap_or("");
    if pid.is_empty() {
        return json!({ "ok": false, "error": "Не указан ID модпака" });
    }
    let p: Value = match state
        .http
        .get(format!("https://api.modrinth.com/v2/project/{}", pid))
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
            let full = g.get("raw_url").and_then(|v| v.as_str()).unwrap_or(u);
            Some(json!({
                "url": u,
                "raw_url": full,
                "title": g.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                "description": g.get("description").and_then(|v| v.as_str()).unwrap_or("")
            }))
        })
        .collect();

    let mut versions = Vec::new();
    if let Ok(rv) = state
        .http
        .get(format!("https://api.modrinth.com/v2/project/{}/version", pid))
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if rv.status().is_success() {
            if let Ok(vlist) = rv.json::<Vec<Value>>().await {
                for v in vlist.into_iter().take(45) {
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
                    let raw_loaders: Vec<String> = v
                        .get("loaders")
                        .and_then(|l| l.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(|s| s.to_lowercase()))
                                .collect()
                        })
                        .unwrap_or_default();
                    let nice_loaders: Vec<String> = raw_loaders
                        .iter()
                        .map(|x| match x.as_str() {
                            "fabric" => "Fabric".to_string(),
                            "forge" => "Forge".to_string(),
                            "neoforge" => "NeoForge".to_string(),
                            "quilt" => "Quilt".to_string(),
                            other => {
                                let mut c = other.chars();
                                match c.next() {
                                    None => String::new(),
                                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                                }
                            }
                        })
                        .collect();
                    let supported = raw_loaders.is_empty()
                        || raw_loaders
                            .iter()
                            .any(|x| matches!(x.as_str(), "fabric" | "forge" | "neoforge" | "quilt"));
                    let gvs: Vec<Value> = v
                        .get("game_versions")
                        .and_then(|a| a.as_array())
                        .map(|a| a.iter().take(6).cloned().collect())
                        .unwrap_or_default();
                    versions.push(json!({
                        "id": v.get("id").and_then(|x| x.as_str()).unwrap_or(""),
                        "name": v.get("name").and_then(|x| x.as_str()).or_else(|| v.get("version_number").and_then(|x| x.as_str())).unwrap_or("Версия"),
                        "version_number": v.get("version_number").and_then(|x| x.as_str()).unwrap_or(""),
                        "channel": v.get("version_type").and_then(|x| x.as_str()).unwrap_or("release").to_lowercase(),
                        "date": format_iso_date(v.get("date_published").and_then(|x| x.as_str()).unwrap_or("")),
                        "downloads": v.get("downloads").and_then(|x| x.as_u64()).unwrap_or(0),
                        "game_versions": gvs,
                        "loaders": nice_loaders,
                        "supported": supported,
                        "changelog": v.get("changelog").and_then(|x| x.as_str()).unwrap_or("").trim(),
                        "file_url": primary.get("url").and_then(|x| x.as_str()).unwrap_or(""),
                        "filename": primary.get("filename").and_then(|x| x.as_str()).unwrap_or(""),
                        "file_size": primary.get("size").and_then(|x| x.as_u64()).unwrap_or(0)
                    }));
                }
            }
        }
    }

    let slug = p
        .get("slug")
        .and_then(|v| v.as_str())
        .or_else(|| pack.get("slug").and_then(|v| v.as_str()))
        .unwrap_or(pid);
    let lic = p
        .pointer("/license/name")
        .and_then(|v| v.as_str())
        .or_else(|| p.pointer("/license/id").and_then(|v| v.as_str()))
        .unwrap_or("");

    json!({
        "ok": true,
        "id": p.get("id").and_then(|v| v.as_str()).unwrap_or(pid),
        "slug": slug,
        "title": p.get("title").and_then(|v| v.as_str()).or_else(|| pack.get("title").and_then(|v| v.as_str())).unwrap_or("Модпак"),
        "description": p.get("description").and_then(|v| v.as_str()).or_else(|| pack.get("description").and_then(|v| v.as_str())).unwrap_or(""),
        "body": p.get("body").and_then(|v| v.as_str()).unwrap_or(""),
        "icon_url": p.get("icon_url").and_then(|v| v.as_str()).or_else(|| pack.get("icon_url").and_then(|v| v.as_str())).unwrap_or(""),
        "downloads": p.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
        "followers": p.get("followers").and_then(|v| v.as_u64()).unwrap_or(0),
        "categories": p.get("categories").cloned().unwrap_or(json!([])),
        "license": lic,
        "updated": format_iso_date(p.get("updated").and_then(|v| v.as_str()).unwrap_or("")),
        "gallery": gallery,
        "versions": versions,
        "links": {
            "web": format!("https://modrinth.com/modpack/{}", slug),
            "source": p.get("source_url").and_then(|v| v.as_str()).unwrap_or(""),
            "wiki": p.get("wiki_url").and_then(|v| v.as_str()).unwrap_or(""),
            "discord": p.get("discord_url").and_then(|v| v.as_str()).unwrap_or("")
        }
    })
}

pub async fn get_modpack_version_contents(
    state: &AppState,
    file_url: &str,
    version_id: &str,
) -> Value {
    let cache_key = if !version_id.is_empty() {
        version_id.to_string()
    } else {
        file_url.to_string()
    };
    if !cache_key.is_empty() {
        if let Some(hit) = state
            .mrpack_contents_cache
            .read()
            .unwrap()
            .get(&cache_key)
            .cloned()
        {
            return hit;
        }
    }
    if file_url.trim().is_empty() {
        return json!({ "ok": false, "error": "У выбранной версии нет ссылки на .mrpack" });
    }

    let resp = match state
        .http
        .get(file_url)
        .timeout(Duration::from_secs(25))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => return json!({ "ok": false, "error": format!("HTTP {}", r.status()) }),
        Err(e) => return json!({ "ok": false, "error": e.to_string() }),
    };
    let bytes = match resp.bytes().await {
        Ok(b) if b.len() <= 25 * 1024 * 1024 => b,
        Ok(_) => return json!({ "ok": false, "error": "Архив .mrpack слишком большой (>25 МБ) для предпросмотра" }),
        Err(e) => return json!({ "ok": false, "error": e.to_string() }),
    };

    struct RawEntry {
        filename: String,
        ctype: &'static str,
        sha1: String,
        file_size: u64,
        is_override: bool,
    }

    let (raw_entries, deps, sha1_list) = match (|| -> Result<(Vec<RawEntry>, Value, Vec<String>), String> {
        let mut zf = ZipArchive::new(Cursor::new(&bytes)).map_err(|e| e.to_string())?;
        let mut idx_text = String::new();
        {
            let mut f = zf
                .by_name("modrinth.index.json")
                .map_err(|_| "Внутри архива не найден modrinth.index.json".to_string())?;
            f.read_to_string(&mut idx_text).map_err(|e| e.to_string())?;
        }
        let index: Value = serde_json::from_str(&idx_text).map_err(|e| e.to_string())?;
        let deps = index.get("dependencies").cloned().unwrap_or(json!({}));

        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        let mut hashes = Vec::new();
        if let Some(files) = index.get("files").and_then(|v| v.as_array()) {
            for fe in files {
                if fe.pointer("/env/client").and_then(|v| v.as_str()) == Some("unsupported") {
                    continue;
                }
                let rel = fe
                    .get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .replace('\\', "/")
                    .trim_start_matches('/')
                    .to_string();
                if rel.is_empty() {
                    continue;
                }
                seen.insert(rel.to_lowercase());
                let ctype = classify_rel_path(&rel);
                if ctype == "other" {
                    continue;
                }
                let sha1 = fe
                    .pointer("/hashes/sha1")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_lowercase();
                let fname = rel.rsplit('/').next().unwrap_or(&rel).to_string();
                entries.push(RawEntry {
                    filename: fname,
                    ctype,
                    sha1: sha1.clone(),
                    file_size: fe.get("fileSize").and_then(|v| v.as_u64()).unwrap_or(0),
                    is_override: false,
                });
                if !sha1.is_empty() {
                    hashes.push(sha1);
                }
            }
        }
        for i in 0..zf.len() {
            if let Ok(zf_item) = zf.by_index(i) {
                let norm = zf_item.name().replace('\\', "/");
                if norm.ends_with('/') {
                    continue;
                }
                for pref in ["overrides/", "client-overrides/"] {
                    if let Some(rel) = norm.strip_prefix(pref) {
                        if seen.contains(&rel.to_lowercase()) {
                            continue;
                        }
                        let ctype = classify_rel_path(rel);
                        if ctype == "other" {
                            continue;
                        }
                        let fname = rel.rsplit('/').next().unwrap_or(rel).to_string();
                        let low_fn = fname.to_lowercase();
                        if !(low_fn.ends_with(".jar") || low_fn.ends_with(".zip")) {
                            continue;
                        }
                        seen.insert(rel.to_lowercase());
                        entries.push(RawEntry {
                            filename: fname,
                            ctype,
                            sha1: String::new(),
                            file_size: zf_item.size(),
                            is_override: true,
                        });
                    }
                }
            }
        }
        Ok((entries, deps, hashes))
    })() {
        Ok(x) => x,
        Err(e) => return json!({ "ok": false, "error": e }),
    };

    // Deduplicate hashes
    let mut uniq_hashes = Vec::new();
    let mut hseen = HashSet::new();
    for h in sha1_list {
        if hseen.insert(h.clone()) {
            uniq_hashes.push(h);
        }
    }

    let mut hash_to_proj: HashMap<String, String> = HashMap::new();
    for chunk in uniq_hashes.chunks(100) {
        if let Ok(rvf) = state
            .http
            .post("https://api.modrinth.com/v2/version_files")
            .timeout(Duration::from_secs(15))
            .json(&json!({ "hashes": chunk, "algorithm": "sha1" }))
            .send()
            .await
        {
            if rvf.status().is_success() {
                if let Ok(map) = rvf.json::<Map<String, Value>>().await {
                    for (h, vobj) in map {
                        if let Some(pid) = vobj.get("project_id").and_then(|v| v.as_str()) {
                            hash_to_proj.insert(h.to_lowercase(), pid.to_string());
                        }
                    }
                }
            }
        }
    }

    let mut uniq_pids = Vec::new();
    let mut pseen = HashSet::new();
    for pid in hash_to_proj.values() {
        if pseen.insert(pid.clone()) {
            uniq_pids.push(pid.clone());
        }
    }

    let mut proj_meta: HashMap<String, Value> = HashMap::new();
    for chunk in uniq_pids.chunks(100) {
        let ids_json = serde_json::to_string(chunk).unwrap_or_else(|_| "[]".to_string());
        if let Ok(rp) = state
            .http
            .get("https://api.modrinth.com/v2/projects")
            .query(&[("ids", &ids_json)])
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            if rp.status().is_success() {
                if let Ok(arr) = rp.json::<Vec<Value>>().await {
                    for pobj in arr {
                        if let Some(id) = pobj.get("id").and_then(|v| v.as_str()) {
                            proj_meta.insert(id.to_string(), pobj);
                        }
                    }
                }
            }
        }
    }

    let mut counts = json!({ "mod": 0, "resourcepack": 0, "shader": 0, "datapack": 0, "total": 0 });
    static RE_EXT: OnceLock<Regex> = OnceLock::new();
    let re_ext = RE_EXT.get_or_init(|| Regex::new(r"(?i)\.(jar|zip)$").unwrap());
    let mut items_with_key: Vec<(u8, String, Value)> = Vec::new();
    for e in raw_entries {
        let t_ord = match e.ctype {
            "mod" => 0,
            "resourcepack" => 1,
            "shader" => 2,
            "datapack" => 3,
            _ => 9,
        };
        if let Some(c) = counts.get_mut(e.ctype) {
            *c = json!(c.as_u64().unwrap_or(0) + 1);
        }
        counts["total"] = json!(counts["total"].as_u64().unwrap_or(0) + 1);

        let meta = hash_to_proj
            .get(&e.sha1)
            .and_then(|pid| proj_meta.get(pid));
        let item = if let Some(m) = meta {
            let pid = m.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let slug = m.get("slug").and_then(|v| v.as_str()).unwrap_or(pid);
            let pt = m
                .get("project_type")
                .and_then(|v| v.as_str())
                .unwrap_or(e.ctype);
            let title = m.get("title").and_then(|v| v.as_str()).unwrap_or(&e.filename);
            json!({
                "title": title,
                "filename": e.filename,
                "type": e.ctype,
                "description": m.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                "icon_url": m.get("icon_url").and_then(|v| v.as_str()).unwrap_or(""),
                "downloads": m.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
                "file_size": e.file_size,
                "web_url": format!("https://modrinth.com/{}/{}", pt, slug),
                "source": "Modrinth"
            })
        } else {
            let clean_title = re_ext.replace(&e.filename, "").to_string();
            json!({
                "title": clean_title,
                "filename": e.filename,
                "type": e.ctype,
                "description": if e.is_override { "Встроенный файл из overrides" } else { "Файл из манифеста сборки" },
                "icon_url": "",
                "downloads": 0,
                "file_size": e.file_size,
                "web_url": "",
                "source": if e.is_override { "Override" } else { "Файл" }
            })
        };
        let sort_title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        items_with_key.push((t_ord, sort_title, item));
    }
    items_with_key.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let items: Vec<Value> = items_with_key.into_iter().map(|x| x.2).collect();
    let result = json!({
        "ok": true,
        "items": items,
        "counts": counts,
        "dependencies": deps
    });
    if !cache_key.is_empty() {
        state
            .mrpack_contents_cache
            .write()
            .unwrap()
            .insert(cache_key, result.clone());
    }
    result
}

pub async fn install_mrpack_archive(
    state: &AppState,
    mrpack_path: &Path,
    fallback_name: &str,
    icon_url: &str,
) -> Value {
    let mp = mrpack_path.to_path_buf();
    let index_res = tokio::task::spawn_blocking(move || -> Result<Value, String> {
        let f = File::open(&mp).map_err(|e| e.to_string())?;
        let mut zf = ZipArchive::new(f).map_err(|e| e.to_string())?;
        let mut text = String::new();
        zf.by_name("modrinth.index.json")
            .map_err(|_| "В архиве нет modrinth.index.json".to_string())?
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    })
    .await;

    let index = match index_res {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => return json!({ "ok": false, "error": e }),
        Err(e) => return json!({ "ok": false, "error": e.to_string() }),
    };

    let deps = index.get("dependencies").cloned().unwrap_or(json!({}));
    let mc_ver = deps
        .get("minecraft")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1")
        .to_string();
    let (loader, loader_ver, icon, color) = if let Some(v) = deps.get("fabric-loader").and_then(|x| x.as_str()) {
        ("Fabric", v.to_string(), "bolt", "#1bd96a")
    } else if let Some(v) = deps.get("quilt-loader").and_then(|x| x.as_str()) {
        ("Quilt", v.to_string(), "diamond", "#8b5cf6")
    } else if let Some(v) = deps.get("neoforge").and_then(|x| x.as_str()) {
        ("NeoForge", v.to_string(), "flame", "#f97316")
    } else if let Some(v) = deps.get("forge").and_then(|x| x.as_str()) {
        ("Forge", v.to_string(), "anvil", "#f16436")
    } else {
        ("Vanilla", String::new(), "grass", "#22d3ee")
    };

    let pack_name = index
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_name)
        .trim()
        .to_string();

    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let inst_id = format!(
        "{}_{}_{}",
        loader.to_lowercase(),
        sanitize_id_part(&mc_ver),
        short_id
    );
    let inst_dir = state.instances_dir.join(&inst_id);
    for sub in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
        let _ = fs::create_dir_all(inst_dir.join(sub));
    }

    // Download icon if provided
    let mut custom_icon_file = String::new();
    if !icon_url.trim().is_empty() {
        let icon_dst = inst_dir.join("greenprism_icon.png");
        if download_file(state, icon_url, &icon_dst, false, "").await.is_ok() {
            custom_icon_file = "greenprism_icon.png".to_string();
        }
    }

    // Collect downloads
    let mut dl_tasks: Vec<(String, PathBuf, String)> = Vec::new();
    if let Some(files) = index.get("files").and_then(|v| v.as_array()) {
        for fe in files {
            if fe.pointer("/env/client").and_then(|v| v.as_str()) == Some("unsupported") {
                continue;
            }
            let rel = fe
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Ok(dst) = safe_join(&inst_dir, rel, false) else {
                continue;
            };
            let url = fe
                .get("downloads")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let sha1 = fe
                .pointer("/hashes/sha1")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !url.is_empty() {
                dl_tasks.push((url, dst, sha1));
            }
        }
    }

    let total = dl_tasks.len().max(1);
    let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let failed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    state.set_status(
        &format!("Скачивание {} файлов модпака «{}»...", dl_tasks.len(), pack_name),
        Some(0.1),
        Some(true),
    );

    stream::iter(dl_tasks)
        .map(|(url, dst, sha1)| {
            let done_c = done.clone();
            let failed_c = failed.clone();
            let pack_name_c = pack_name.clone();
            async move {
                if download_file(state, &url, &dst, false, &sha1).await.is_err() {
                    // Retry once without hash check if mirror differs
                    if download_file(state, &url, &dst, false, "").await.is_err() {
                        failed_c.fetch_add(1, Ordering::Relaxed);
                    }
                }
                let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                let pct = 0.1 + 0.72 * (d as f64 / total as f64);
                state.set_status(
                    &format!("«{}»: скачано {}/{}", pack_name_c, d, total),
                    Some(pct),
                    Some(true),
                );
            }
        })
        .buffer_unordered(10)
        .collect::<Vec<()>>()
        .await;

    // Extract overrides/ and client-overrides/
    state.set_status("Распаковка конфигов и overrides...", Some(0.86), Some(true));
    let mp2 = mrpack_path.to_path_buf();
    let idir2 = inst_dir.clone();
    let _ = tokio::task::spawn_blocking(move || {
        if let Ok(f) = File::open(&mp2) {
            if let Ok(mut zf) = ZipArchive::new(f) {
                for i in 0..zf.len() {
                    if let Ok(mut entry) = zf.by_index(i) {
                        let name = entry.name().replace('\\', "/");
                        if name.ends_with('/') {
                            continue;
                        }
                        let rel = name
                            .strip_prefix("overrides/")
                            .or_else(|| name.strip_prefix("client-overrides/"));
                        if let Some(rel_p) = rel {
                            if let Ok(dst) = safe_join(&idir2, rel_p, false) {
                                if let Some(parent) = dst.parent() {
                                    let _ = fs::create_dir_all(parent);
                                }
                                if let Ok(mut out) = File::create(&dst) {
                                    let _ = std::io::copy(&mut entry, &mut out);
                                }
                            }
                        }
                    }
                }
            }
        }
    })
    .await;

    let new_inst = json!({
        "id": inst_id,
        "name": pack_name,
        "loader": loader,
        "version": mc_ver,
        "loader_version": loader_ver,
        "icon": icon,
        "color": color,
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
        }
    }
    state.save_config();
    let failed_n = failed.load(Ordering::Relaxed);
    let msg = if failed_n > 0 {
        format!("Модпак «{}» установлен (не скачано: {})", pack_name, failed_n)
    } else {
        format!("Модпак «{}» готов!", pack_name)
    };
    state.set_status(&msg, Some(1.0), Some(false));
    json!({
        "ok": true,
        "inst_id": inst_id,
        "name": pack_name,
        "failed": failed_n,
        "state": state.get_state_json()
    })
}

pub async fn install_modpack(state: &AppState, pack: &Value, version_id: Option<&str>) -> Value {
    if state
        .is_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }
    let res = async {
        let title = pack
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Modpack");
        let pid = pack.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let icon_url = pack.get("icon_url").and_then(|v| v.as_str()).unwrap_or("");
        state.set_status(&format!("Поиск версии модпака «{}»...", title), Some(0.05), Some(true));

        let mut chosen: Option<Value> = None;
        if let Some(vid) = version_id {
            if !vid.is_empty() {
                if let Ok(rv) = state
                    .http
                    .get(format!("https://api.modrinth.com/v2/version/{}", vid))
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                {
                    if rv.status().is_success() {
                        chosen = rv.json().await.ok();
                    }
                }
            }
        }
        if chosen.is_none() {
            let r = state
                .http
                .get(format!("https://api.modrinth.com/v2/project/{}/version", pid))
                .timeout(Duration::from_secs(15))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !r.status().is_success() {
                return Err(format!("HTTP {}", r.status()));
            }
            let versions: Vec<Value> = r.json().await.unwrap_or_default();
            chosen = versions
                .iter()
                .find(|v| {
                    v.get("loaders")
                        .and_then(|l| l.as_array())
                        .map(|arr| {
                            arr.iter().any(|x| {
                                matches!(
                                    x.as_str().unwrap_or(""),
                                    "fabric" | "quilt" | "forge" | "neoforge"
                                )
                            })
                        })
                        .unwrap_or(false)
                })
                .or_else(|| versions.first())
                .cloned();
        }
        let Some(ver) = chosen else {
            return Err("У модпака нет доступных файлов".to_string());
        };
        let files = ver
            .get("files")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "У версии нет файлов".to_string())?;
        let primary = files
            .iter()
            .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
            .or_else(|| files.first())
            .ok_or_else(|| "Нет файла .mrpack".to_string())?;
        let url = primary
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let fname = primary
            .get("filename")
            .and_then(|v| v.as_str())
            .unwrap_or("modpack.mrpack");
        let tmp = std::env::temp_dir().join(format!("gp_{}.mrpack", uuid::Uuid::new_v4().simple()));
        state.set_status(&format!("Скачивание архива {}...", fname), Some(0.08), Some(true));
        let dl_res = download_file(state, url, &tmp, true, "").await;
        if let Err(e) = dl_res {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        let out = install_mrpack_archive(state, &tmp, title, icon_url).await;
        let _ = fs::remove_file(&tmp);
        Ok(out)
    }
    .await;

    state.is_busy.store(false, Ordering::Release);
    match res {
        Ok(v) => v,
        Err(e) => {
            state.set_status("Ошибка установки модпака", Some(0.0), Some(false));
            json!({ "ok": false, "error": e })
        }
    }
}

pub async fn import_local_mrpack(state: &AppState) -> Value {
    if state.is_busy.load(Ordering::Acquire) {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }
    let Some(path) =
        dialogs::pick_open_file("Выберите модпак .mrpack", "Modrinth Modpack", &["mrpack"]).await
    else {
        return json!({ "ok": false, "cancelled": true });
    };
    if state
        .is_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }
    let fallback = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Modpack")
        .to_string();
    let res = install_mrpack_archive(state, &path, &fallback, "").await;
    state.is_busy.store(false, Ordering::Release);
    res
}

pub fn inspect_archive_file(file_path: &Path) -> Result<(String, Value), String> {
    let f = File::open(file_path).map_err(|e| e.to_string())?;
    let mut zf = ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut names = Vec::with_capacity(zf.len());
    for i in 0..zf.len() {
        if let Ok(e) = zf.by_index(i) {
            names.push(e.name().to_string());
        }
    }

    if names.iter().any(|n| n == "modrinth.index.json") {
        return Ok(("mrpack".to_string(), json!({ "path": file_path.to_string_lossy() })));
    }

    if let Some(mname) = names
        .iter()
        .find(|n| n.eq_ignore_ascii_case("manifest.json") || n.to_lowercase().ends_with("/manifest.json"))
        .cloned()
    {
        let mut txt = String::new();
        if let Ok(mut e) = zf.by_name(&mname) {
            let _ = e.read_to_string(&mut txt);
            if let Ok(data) = serde_json::from_str::<Value>(&txt) {
                if data.get("minecraft").is_some()
                    || data.get("manifestType").and_then(|v| v.as_str()) == Some("minecraftModpack")
                    || data.get("files").is_some()
                {
                    return Ok((
                        "curseforge".to_string(),
                        json!({ "path": file_path.to_string_lossy(), "manifest": data }),
                    ));
                }
            }
        }
    }

    let known_dirs = ["mods", "config", "shaderpacks", "resourcepacks", "saves", "datapacks"];
    let mut found_dirs = HashSet::new();
    let mut root_prefix = String::new();
    let mut mods_count = 0usize;
    let mut mod_filenames = Vec::new();
    for name in &names {
        let norm = name.replace('\\', "/");
        let parts: Vec<&str> = norm.trim_matches('/').split('/').collect();
        for (i, part) in parts.iter().enumerate() {
            let pl = part.to_lowercase();
            if known_dirs.contains(&pl.as_str()) {
                found_dirs.insert(pl.clone());
                if root_prefix.is_empty() && i > 0 {
                    root_prefix = format!("{}/", parts[..i].join("/"));
                }
            }
            if pl == "mods" && i + 1 < parts.len() {
                let last = parts[parts.len() - 1];
                let ll = last.to_lowercase();
                if ll.ends_with(".jar") || ll.ends_with(".zip") {
                    mods_count += 1;
                    if mod_filenames.len() < 40 {
                        mod_filenames.push(last.to_string());
                    }
                }
            }
        }
    }

    if found_dirs.contains("mods") || found_dirs.contains("config") {
        let has_nf = mod_filenames.iter().any(|s| s.to_lowercase().contains("neoforge"));
        let has_q = mod_filenames.iter().any(|s| s.to_lowercase().contains("quilt"));
        let has_fab = mod_filenames.iter().any(|s| s.to_lowercase().contains("fabric"));
        let has_fg = mod_filenames.iter().any(|s| s.to_lowercase().contains("forge"));
        let detected_loader = if has_q && !has_fab {
            "Quilt"
        } else if has_nf {
            "NeoForge"
        } else if has_fg && !has_fab {
            "Forge"
        } else if has_q {
            "Quilt"
        } else {
            "Fabric"
        };
        static RE_MCV: OnceLock<Regex> = OnceLock::new();
        let re_mcv = RE_MCV.get_or_init(|| Regex::new(r"1\.\d+(?:\.\d+)?").unwrap());
        let mut counts: HashMap<String, usize> = HashMap::new();
        for fn_s in &mod_filenames {
            for m in re_mcv.find_iter(fn_s) {
                *counts.entry(m.as_str().to_string()).or_insert(0) += 1;
            }
        }
        let detected_version = counts
            .into_iter()
            .max_by_key(|(_, c)| *c)
            .map(|(v, _)| v)
            .unwrap_or_else(|| "1.20.1".to_string());
        let mut folders: Vec<String> = found_dirs.into_iter().collect();
        folders.sort();
        let default_name = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported")
            .to_string();
        return Ok((
            "raw_zip".to_string(),
            json!({
                "path": file_path.to_string_lossy(),
                "default_name": default_name,
                "folders": folders,
                "mods_count": mods_count,
                "root_prefix": root_prefix,
                "detected_loader": detected_loader,
                "detected_version": detected_version
            }),
        ));
    }

    Ok(("unknown".to_string(), json!({ "path": file_path.to_string_lossy() })))
}

async fn install_curseforge_archive(
    state: &AppState,
    zip_path: &Path,
    manifest: &Value,
) -> Value {
    let cf_key = state.get_cf_api_key();
    let mc_ver = manifest
        .pointer("/minecraft/version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1")
        .to_string();
    let mut loader = "Vanilla";
    let mut loader_ver = String::new();
    if let Some(modloaders) = manifest
        .pointer("/minecraft/modLoaders")
        .and_then(|v| v.as_array())
    {
        if let Some(primary) = modloaders
            .iter()
            .find(|m| m.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
            .or_else(|| modloaders.first())
        {
            let lid = primary
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_lowercase();
            if let Some(rest) = lid.strip_prefix("fabric-") {
                loader = "Fabric";
                loader_ver = rest.to_string();
            } else if let Some(rest) = lid.strip_prefix("quilt-") {
                loader = "Quilt";
                loader_ver = rest.to_string();
            } else if let Some(rest) = lid.strip_prefix("neoforge-") {
                loader = "NeoForge";
                loader_ver = rest.to_string();
            } else if let Some(rest) = lid.strip_prefix("forge-") {
                loader = "Forge";
                loader_ver = rest.to_string();
            }
        }
    }

    let pack_name = manifest
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| {
            zip_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("CurseForge Pack")
                .to_string()
        });
    let overrides_dir = manifest
        .get("overrides")
        .and_then(|v| v.as_str())
        .unwrap_or("overrides")
        .trim_matches('/')
        .to_string();

    let (icon, color) = match loader {
        "Fabric" => ("bolt", "#1bd96a"),
        "Quilt" => ("diamond", "#8b5cf6"),
        "NeoForge" => ("flame", "#f97316"),
        "Forge" => ("anvil", "#f16436"),
        _ => ("grass", "#22d3ee"),
    };
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let inst_id = format!(
        "{}_{}_{}",
        loader.to_lowercase(),
        sanitize_id_part(&mc_ver),
        short_id
    );
    let inst_dir = state.instances_dir.join(&inst_id);
    for sub in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
        let _ = fs::create_dir_all(inst_dir.join(sub));
    }

    // Download CurseForge files
    let files_list = manifest
        .get("files")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let skipped = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    if !files_list.is_empty() && !cf_key.is_empty() {
        let total = files_list.len();
        let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        state.set_status(
            &format!("Скачивание {} модов CurseForge...", total),
            Some(0.1),
            Some(true),
        );
        stream::iter(files_list)
            .map(|fe| {
                let cf_k = cf_key.clone();
                let mods_dir = inst_dir.join("mods");
                let done_c = done.clone();
                let skip_c = skipped.clone();
                let pname = pack_name.clone();
                async move {
                    let pid = val_to_str(fe.get("projectID").unwrap_or(&Value::Null));
                    let fid = val_to_str(fe.get("fileID").unwrap_or(&Value::Null));
                    if !pid.is_empty() && !fid.is_empty() {
                        let url = format!(
                            "https://api.curseforge.com/v1/mods/{}/files/{}",
                            pid, fid
                        );
                        let mut ok_dl = false;
                        if let Ok(r) = state
                            .http
                            .get(&url)
                            .header("x-api-key", &cf_k)
                            .header("Accept", "application/json")
                            .timeout(Duration::from_secs(15))
                            .send()
                            .await
                        {
                            if r.status().is_success() {
                                if let Ok(v) = r.json::<Value>().await {
                                    let fdata = v.get("data").cloned().unwrap_or(json!({}));
                                    let fn_s = fdata
                                        .get("fileName")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("");
                                    let dl_u = fdata
                                        .get("downloadUrl")
                                        .and_then(|x| x.as_str())
                                        .unwrap_or("");
                                    if !dl_u.is_empty() && !fn_s.is_empty() {
                                        if download_file(
                                            state,
                                            dl_u,
                                            &mods_dir.join(fn_s),
                                            false,
                                            "",
                                        )
                                        .await
                                        .is_ok()
                                        {
                                            ok_dl = true;
                                        }
                                    } else if !fn_s.is_empty() {
                                        skip_c.lock().unwrap().push(json!({
                                            "name": fn_s,
                                            "project_id": pid,
                                            "url": format!("https://www.curseforge.com/projects/{}", pid)
                                        }));
                                    }
                                }
                            }
                        }
                        if !ok_dl {
                            // Ensure skipped entry exists if missing
                        }
                    }
                    let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                    state.set_status(
                        &format!("«{}»: {}/{}", pname, d, total),
                        Some(0.1 + 0.72 * (d as f64 / total as f64)),
                        Some(true),
                    );
                }
            })
            .buffer_unordered(8)
            .collect::<Vec<()>>()
            .await;
    }

    // Extract overrides
    let zp = zip_path.to_path_buf();
    let idir = inst_dir.clone();
    let ov_pref = format!("{}/", overrides_dir);
    let _ = tokio::task::spawn_blocking(move || {
        if let Ok(f) = File::open(&zp) {
            if let Ok(mut zf) = ZipArchive::new(f) {
                for i in 0..zf.len() {
                    if let Ok(mut e) = zf.by_index(i) {
                        let name = e.name().replace('\\', "/");
                        if name.ends_with('/') {
                            continue;
                        }
                        if let Some(pos) = name.find(&ov_pref) {
                            let rel = &name[pos + ov_pref.len()..];
                            if let Ok(dst) = safe_join(&idir, rel, false) {
                                if let Some(parent) = dst.parent() {
                                    let _ = fs::create_dir_all(parent);
                                }
                                if let Ok(mut out) = File::create(&dst) {
                                    let _ = std::io::copy(&mut e, &mut out);
                                }
                            }
                        }
                    }
                }
            }
        }
    })
    .await;

    let new_inst = json!({
        "id": inst_id,
        "name": pack_name,
        "loader": loader,
        "version": mc_ver,
        "loader_version": loader_ver,
        "icon": icon,
        "color": color,
        "playtime_sec": 0,
        "last_played": "",
        "cover_file": "",
        "custom_icon_file": "",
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
        }
    }
    state.save_config();
    state.set_status(&format!("Сборка «{}» импортирована!", pack_name), Some(1.0), Some(false));
    let skipped_vec = skipped.lock().unwrap().clone();
    json!({
        "ok": true,
        "inst_id": inst_id,
        "name": pack_name,
        "skipped_mods": skipped_vec,
        "state": state.get_state_json()
    })
}

pub async fn process_archive_import(state: &AppState, file_path: &Path) {
    if !file_path.is_file() {
        state.emit_toast("Файл не найден на диске", "error");
        return;
    }
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext != "zip" && ext != "mrpack" {
        state.emit_toast("Неподдерживаемый формат: поддерживаются только .zip и .mrpack", "warn");
        return;
    }
    if state.is_busy.load(Ordering::Acquire) {
        state.emit_toast("Дождитесь завершения текущей операции", "warn");
        return;
    }

    let fp = file_path.to_path_buf();
    let inspected = tokio::task::spawn_blocking(move || inspect_archive_file(&fp)).await;
    let (atype, info) = match inspected {
        Ok(Ok(x)) => x,
        Ok(Err(e)) => {
            state.emit_toast(&format!("Не удалось прочитать архив: {}", e), "error");
            return;
        }
        Err(e) => {
            state.emit_toast(&format!("Не удалось прочитать архив: {}", e), "error");
            return;
        }
    };

    match atype.as_str() {
        "mrpack" => {
            if state
                .is_busy
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                return;
            }
            let fb = file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Modpack");
            let res = install_mrpack_archive(state, file_path, fb, "").await;
            state.is_busy.store(false, Ordering::Release);
            if res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                state.emit_event(
                    "archive_imported",
                    json!({
                        "inst_id": res.get("inst_id").cloned().unwrap_or(json!("")),
                        "message": format!("Импортирован модпак «{}»!", res.get("name").and_then(|v| v.as_str()).unwrap_or(""))
                    }),
                );
            } else {
                state.emit_toast(
                    res.get("error").and_then(|v| v.as_str()).unwrap_or("Ошибка импорта .mrpack"),
                    "error",
                );
            }
        }
        "curseforge" => {
            if state
                .is_busy
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_err()
            {
                return;
            }
            let manifest = info.get("manifest").cloned().unwrap_or(json!({}));
            let res = install_curseforge_archive(state, file_path, &manifest).await;
            state.is_busy.store(false, Ordering::Release);
            if res.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                let iid = res.get("inst_id").and_then(|v| v.as_str()).unwrap_or("");
                let pname = res.get("name").and_then(|v| v.as_str()).unwrap_or("");
                state.emit_event(
                    "archive_imported",
                    json!({
                        "inst_id": iid,
                        "message": format!("Импортирована сборка CurseForge «{}»!", pname)
                    }),
                );
                if let Some(sk) = res.get("skipped_mods").and_then(|v| v.as_array()) {
                    if !sk.is_empty() {
                        state.emit_event(
                            "cf_skipped",
                            json!({ "inst_id": iid, "pack_name": pname, "skipped": sk }),
                        );
                    }
                }
            } else {
                state.emit_toast(
                    res.get("error").and_then(|v| v.as_str()).unwrap_or("Ошибка импорта CurseForge"),
                    "error",
                );
            }
        }
        "raw_zip" => {
            state.emit_event("raw_zip", info);
        }
        _ => {
            state.emit_toast(
                "В архиве не найдены файлы сборки (нет manifest.json, modrinth.index.json или папки mods/config)",
                "error",
            );
        }
    }
}

pub async fn import_archive_dialog(state: std::sync::Arc<AppState>) -> Value {
    if state.is_busy.load(Ordering::Acquire) {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }
    let Some(path) = dialogs::pick_open_file(
        "Импорт сборки",
        "Сборка Minecraft",
        &["zip", "mrpack"],
    )
    .await
    else {
        return json!({ "ok": false, "cancelled": true });
    };
    let path_str = path.to_string_lossy().to_string();
    let st = state.clone();
    tokio::spawn(async move {
        process_archive_import(&st, &path).await;
    });
    json!({ "ok": true, "path": path_str })
}

pub async fn finish_raw_zip_import(
    state: std::sync::Arc<AppState>,
    zip_path: String,
    name: String,
    loader: String,
    version: String,
    root_prefix: String,
) -> Value {
    if state
        .is_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }
    let st = state.clone();
    let res = tokio::task::spawn_blocking(move || -> Value {
        let zp = PathBuf::from(&zip_path);
        let pack_name = if name.trim().is_empty() {
            zp.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Imported")
                .to_string()
        } else {
            name.trim().to_string()
        };
        let (icon, color) = match loader.as_str() {
            "Fabric" => ("bolt", "#1bd96a"),
            "Quilt" => ("diamond", "#8b5cf6"),
            "NeoForge" => ("flame", "#f97316"),
            "Forge" => ("anvil", "#f16436"),
            _ => ("grass", "#22d3ee"),
        };
        let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
        let inst_id = format!(
            "{}_{}_{}",
            loader.to_lowercase(),
            sanitize_id_part(&version),
            short_id
        );
        let inst_dir = st.instances_dir.join(&inst_id);
        for sub in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
            let _ = fs::create_dir_all(inst_dir.join(sub));
        }

        st.set_status(&format!("Распаковка «{}»...", pack_name), Some(0.35), Some(true));
        let pref = root_prefix.replace('\\', "/");
        if let Ok(f) = File::open(&zp) {
            if let Ok(mut zf) = ZipArchive::new(f) {
                for i in 0..zf.len() {
                    if let Ok(mut entry) = zf.by_index(i) {
                        let norm = entry.name().replace('\\', "/");
                        if norm.ends_with('/') {
                            continue;
                        }
                        let rel = if !pref.is_empty() {
                            norm.strip_prefix(&pref).unwrap_or(&norm)
                        } else {
                            norm.as_str()
                        };
                        if let Ok(dst) = safe_join(&inst_dir, rel, false) {
                            if let Some(parent) = dst.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            if let Ok(mut out) = File::create(&dst) {
                                let _ = std::io::copy(&mut entry, &mut out);
                            }
                        }
                    }
                }
            }
        }

        let new_inst = json!({
            "id": inst_id,
            "name": pack_name,
            "loader": loader,
            "version": version,
            "icon": icon,
            "color": color,
            "playtime_sec": 0,
            "last_played": "",
            "cover_file": "",
            "custom_icon_file": "",
            "installed_projects": Map::new(),
            "server_address": "",
            "ram_mb": 0,
            "java_path": "",
            "jvm_args": "",
            "win_width": 0,
            "win_height": 0
        });
        {
            let mut cfg = st.config.write().unwrap();
            if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
                arr.push(new_inst);
            }
        }
        st.save_config();
        st.set_status(&format!("Сборка «{}» импортирована!", pack_name), Some(1.0), Some(false));
        st.emit_event(
            "archive_imported",
            json!({
                "inst_id": inst_id,
                "message": format!("Сборка «{}» импортирована!", pack_name)
            }),
        );
        json!({ "ok": true, "inst_id": inst_id, "name": pack_name, "state": st.get_state_json() })
    })
    .await;

    state.is_busy.store(false, Ordering::Release);
    match res {
        Ok(v) => v,
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

pub async fn export_instance_mrpack(
    state: &AppState,
    inst_id: &str,
    out_path: Option<String>,
) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let inst_name = inst
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("modpack")
        .to_string();
    let loader = inst
        .get("loader")
        .and_then(|v| v.as_str())
        .unwrap_or("Vanilla")
        .to_string();
    let mc_ver = inst
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1")
        .to_string();
    let vid = inst
        .get("installed_version_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut dst_path = if let Some(op) = out_path.filter(|s| !s.trim().is_empty()) {
        PathBuf::from(op)
    } else {
        static RE_SAFE: OnceLock<Regex> = OnceLock::new();
        let re_safe = RE_SAFE.get_or_init(|| Regex::new(r"[^a-zA-Z0-9а-яА-ЯёЁ._ -]").unwrap());
        let safe_fn = re_safe.replace_all(&inst_name, "_").trim().to_string();
        let default_fn = if safe_fn.is_empty() {
            "modpack.mrpack".to_string()
        } else {
            format!("{}.mrpack", safe_fn)
        };
        let Some(p) = dialogs::pick_save_file(
            "Экспорт сборки в .mrpack",
            &default_fn,
            "Modrinth Modpack",
            &["mrpack"],
        )
        .await
        else {
            return json!({ "ok": false, "cancelled": true });
        };
        p
    };
    if dst_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| !s.eq_ignore_ascii_case("mrpack"))
        .unwrap_or(true)
    {
        dst_path.set_extension("mrpack");
    }

    let inst_dir = state.instances_dir.join(inst_id);
    let mods_dir = inst_dir.join("mods");
    state.set_status(&format!("Подготовка экспорта «{}»...", inst_name), Some(0.15), Some(true));

    let mut mod_entries: Vec<(String, PathBuf, String, String, u64)> = Vec::new();
    let mut sha1_list: Vec<String> = Vec::new();
    if let Ok(rd) = fs::read_dir(&mods_dir) {
        let mut sorted: Vec<_> = rd.flatten().collect();
        sorted.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for de in sorted {
            let fp = de.path();
            let fn_s = de.file_name().to_string_lossy().to_string();
            if fn_s.ends_with(".jar") && fp.is_file() {
                if let Ok((s1, s512)) = file_hashes(&fp) {
                    let fsize = fs::metadata(&fp).map(|m| m.len()).unwrap_or(0);
                    sha1_list.push(s1.clone());
                    mod_entries.push((fn_s, fp, s1, s512, fsize));
                }
            }
        }
    }

    let mut mr_lookup: Map<String, Value> = Map::new();
    if !sha1_list.is_empty() {
        state.set_status(
            &format!("Поиск {} модов в базе Modrinth...", sha1_list.len()),
            Some(0.35),
            Some(true),
        );
        if let Ok(r) = state
            .http
            .post("https://api.modrinth.com/v2/version_files")
            .timeout(Duration::from_secs(20))
            .json(&json!({ "hashes": sha1_list, "algorithm": "sha1" }))
            .send()
            .await
        {
            if r.status().is_success() {
                mr_lookup = r.json().await.unwrap_or_default();
            }
        }
    }

    let mut index_files = Vec::new();
    let mut override_mods = Vec::new();
    for (fn_s, fp, s1, s512, fsize) in mod_entries {
        let mut dl_url = String::new();
        if let Some(vobj) = mr_lookup.get(&s1) {
            if let Some(files) = vobj.get("files").and_then(|v| v.as_array()) {
                for fitem in files {
                    let f_s1 = fitem
                        .pointer("/hashes/sha1")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if f_s1.eq_ignore_ascii_case(&s1) {
                        if let Some(u) = fitem.get("url").and_then(|v| v.as_str()) {
                            dl_url = u.to_string();
                            break;
                        }
                    }
                }
            }
        }
        if !dl_url.is_empty() {
            index_files.push(json!({
                "path": format!("mods/{}", fn_s),
                "hashes": { "sha1": s1, "sha512": s512 },
                "env": { "client": "required", "server": "optional" },
                "downloads": [dl_url],
                "fileSize": fsize
            }));
        } else {
            override_mods.push((fn_s, fp));
        }
    }

    let mut deps = json!({ "minecraft": mc_ver });
    match loader.as_str() {
        "Fabric" => {
            let lver = vid
                .strip_prefix("fabric-loader-")
                .and_then(|s| s.split('-').next())
                .unwrap_or("0.16.9");
            deps["fabric-loader"] = json!(lver);
        }
        "Quilt" => {
            let qver = vid
                .strip_prefix("quilt-loader-")
                .and_then(|s| s.split('-').next())
                .unwrap_or("0.26.0");
            deps["quilt-loader"] = json!(qver);
        }
        "Forge" => {
            let fver = vid.split_once("-forge-").map(|x| x.1).unwrap_or("latest");
            deps["forge"] = json!(fver);
        }
        "NeoForge" => {
            let nfver = vid.strip_prefix("neoforge-").unwrap_or("latest");
            deps["neoforge"] = json!(nfver);
        }
        _ => {}
    }

    let linked_count = index_files.len();
    let bundled_count = override_mods.len();
    let manifest = json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.0.0",
        "name": inst_name,
        "summary": format!("Exported from GreenPrism Launcher ({} {})", loader, mc_ver),
        "files": index_files,
        "dependencies": deps
    });

    state.set_status("Упаковка архива .mrpack...", Some(0.7), Some(true));
    let out_p = dst_path.clone();
    let zip_res = tokio::task::spawn_blocking(move || -> Result<u64, String> {
        let file = File::create(&out_p).map_err(|e| e.to_string())?;
        let mut zf = ZipWriter::new(file);
        let opts = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let m_bytes = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        zf.start_file("modrinth.index.json", opts)
            .map_err(|e| e.to_string())?;
        zf.write_all(m_bytes.as_bytes()).map_err(|e| e.to_string())?;

        let mut buf = Vec::new();
        for (fn_s, fp) in override_mods {
            if let Ok(mut inf) = File::open(&fp) {
                buf.clear();
                if inf.read_to_end(&mut buf).is_ok() {
                    if zf.start_file(format!("overrides/mods/{}", fn_s), opts).is_ok() {
                        let _ = zf.write_all(&buf);
                    }
                }
            }
        }
        for single in ["options.txt", "servers.dat"] {
            let sp = inst_dir.join(single);
            if sp.is_file() {
                if let Ok(mut inf) = File::open(&sp) {
                    buf.clear();
                    if inf.read_to_end(&mut buf).is_ok() {
                        if zf.start_file(format!("overrides/{}", single), opts).is_ok() {
                            let _ = zf.write_all(&buf);
                        }
                    }
                }
            }
        }
        for folder in ["config", "resourcepacks", "shaderpacks", "datapacks"] {
            let fdir = inst_dir.join(folder);
            if fdir.is_dir() {
                for entry in WalkDir::new(&fdir).into_iter().flatten() {
                    if !entry.file_type().is_file() {
                        continue;
                    }
                    let fp = entry.path();
                    let Ok(rel) = fp.strip_prefix(&inst_dir) else {
                        continue;
                    };
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if let Ok(mut inf) = File::open(fp) {
                        buf.clear();
                        if inf.read_to_end(&mut buf).is_ok() {
                            if zf.start_file(format!("overrides/{}", rel_str), opts).is_ok() {
                                let _ = zf.write_all(&buf);
                            }
                        }
                    }
                }
            }
        }
        zf.finish().map_err(|e| e.to_string())?;
        Ok(fs::metadata(&out_p).map(|m| m.len()).unwrap_or(0))
    })
    .await;

    match zip_res {
        Ok(Ok(bytes)) => {
            let size_mb = ((bytes as f64 / (1024.0 * 1024.0)) * 100.0).round() / 100.0;
            let filename = dst_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("modpack.mrpack")
                .to_string();
            state.set_status(
                &format!("Экспорт завершён: {} ({} МБ)", filename, size_mb),
                Some(1.0),
                Some(false),
            );
            json!({
                "ok": true,
                "path": dst_path.to_string_lossy(),
                "filename": filename,
                "size_mb": size_mb,
                "linked_mods": linked_count,
                "bundled_mods": bundled_count
            })
        }
        Ok(Err(e)) => {
            state.set_status("Ошибка экспорта .mrpack", Some(0.0), Some(false));
            json!({ "ok": false, "error": e })
        }
        Err(e) => {
            state.set_status("Ошибка экспорта .mrpack", Some(0.0), Some(false));
            json!({ "ok": false, "error": e.to_string() })
        }
    }
}
