use flate2::read::DeflateDecoder;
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
use crate::state::{cf_loader_id, cf_sort_field, AppState};
use crate::utils::{download_file, file_hashes, file_sha1, safe_join, val_to_str};

fn is_protected_user_path(rel: &str) -> bool {
    let low = rel.replace('\\', "/").trim_start_matches('/').to_lowercase();
    low.starts_with("saves/")
        || low.starts_with("screenshots/")
        || low.starts_with("backups/")
        || matches!(
            low.as_str(),
            "options.txt" | "servers.dat" | "optionsof.txt" | "optionsshaders.txt"
        )
        || low.starts_with("greenprism_cover.")
        || low.starts_with("greenprism_icon.")
}

fn cf_loader_name(id: u64) -> Option<&'static str> {
    match id {
        1 => Some("Forge"),
        4 => Some("Fabric"),
        5 => Some("Quilt"),
        6 => Some("NeoForge"),
        _ => None,
    }
}

fn cf_parse_manifest_from_zip(zip_path: &Path) -> Result<Value, String> {
    let f = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zf = ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zf.by_name("manifest.json")
        .map_err(|_| "В архиве CurseForge нет manifest.json".to_string())?
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn cf_parse_modpack_meta_from_manifest(manifest: &Value) -> (String, String, String) {
    let mc_ver = manifest
        .pointer("/minecraft/version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1")
        .to_string();
    let mut loader = "Vanilla".to_string();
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
                loader = "Fabric".to_string();
                loader_ver = rest.to_string();
            } else if let Some(rest) = lid.strip_prefix("quilt-") {
                loader = "Quilt".to_string();
                loader_ver = rest.to_string();
            } else if let Some(rest) = lid.strip_prefix("neoforge-") {
                loader = "NeoForge".to_string();
                loader_ver = rest.to_string();
            } else if let Some(rest) = lid.strip_prefix("forge-") {
                loader = "Forge".to_string();
                loader_ver = rest.to_string();
            }
        }
    }
    (mc_ver, loader, loader_ver)
}

fn mr_parse_deps(deps: &Value) -> (String, String, String, &'static str, &'static str) {
    let mc_ver = deps
        .get("minecraft")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1")
        .to_string();
    let (loader, loader_ver, icon, color) =
        if let Some(v) = deps.get("fabric-loader").and_then(|x| x.as_str()) {
            ("Fabric".to_string(), v.to_string(), "bolt", "#1bd96a")
        } else if let Some(v) = deps.get("quilt-loader").and_then(|x| x.as_str()) {
            ("Quilt".to_string(), v.to_string(), "diamond", "#8b5cf6")
        } else if let Some(v) = deps.get("neoforge").and_then(|x| x.as_str()) {
            ("NeoForge".to_string(), v.to_string(), "flame", "#f97316")
        } else if let Some(v) = deps.get("forge").and_then(|x| x.as_str()) {
            ("Forge".to_string(), v.to_string(), "anvil", "#f16436")
        } else {
            ("Vanilla".to_string(), String::new(), "grass", "#22d3ee")
        };
    (mc_ver, loader, loader_ver, icon, color)
}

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
    platform: &str,
    query: &str,
    loader_filter: &str,
    offset: usize,
    sort: &str,
) -> Value {
    let limit = 20usize;
    let clean_query = query.trim();

    if platform == "CurseForge" {
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({
                "ok": false,
                "need_key": true,
                "error": "Не указан CurseForge API Key"
            });
        }
        if offset + limit > 10000 {
            return json!({ "ok": true, "items": [], "total": 10000, "next_offset": offset, "has_more": false });
        }
        let mut params: Vec<(&str, String)> = vec![
            ("gameId", "432".to_string()),
            ("classId", "4471".to_string()),
            ("sortField", cf_sort_field(sort).to_string()),
            ("sortOrder", "desc".to_string()),
            ("pageSize", limit.to_string()),
            ("index", offset.to_string()),
        ];
        let loader_nice = match loader_filter {
            "fabric" => "Fabric",
            "quilt" => "Quilt",
            "forge" => "Forge",
            "neoforge" => "NeoForge",
            _ => "",
        };
        if let Some(lid) = cf_loader_id(loader_nice) {
            params.push(("modLoaderType", lid.to_string()));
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
            let pid = val_to_str(item.get("id").unwrap_or(&Value::Null));
            let slug = item.get("slug").and_then(|v| v.as_str()).unwrap_or("");
            let mut loaders: Vec<&'static str> = Vec::new();
            let mut latest_ver = String::new();
            if let Some(lfi) = item.get("latestFilesIndexes").and_then(|v| v.as_array()) {
                for entry in lfi {
                    if latest_ver.is_empty() {
                        if let Some(gv) = entry.get("gameVersion").and_then(|v| v.as_str()) {
                            latest_ver = gv.to_string();
                        }
                    }
                    if let Some(ml) = entry.get("modLoader").and_then(|v| v.as_u64()) {
                        if let Some(name) = cf_loader_name(ml) {
                            if !loaders.contains(&name) {
                                loaders.push(name);
                            }
                        }
                    }
                }
            }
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
                .unwrap_or_else(|| format!("https://www.curseforge.com/minecraft/modpacks/{}", slug));
            items.push(json!({
                "source": "CurseForge",
                "id": pid,
                "slug": slug,
                "title": item.get("name").and_then(|v| v.as_str()).unwrap_or("Без названия"),
                "author": author,
                "description": item.get("summary").and_then(|v| v.as_str()).unwrap_or(""),
                "downloads": item.get("downloadCount").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64,
                "icon_url": icon,
                "loaders": loaders,
                "latest_version": latest_ver,
                "web_url": web
            }));
        }
        let next_offset = offset + items.len();
        let has_more = !items.is_empty() && next_offset < total && next_offset + limit <= 10000;
        return json!({
            "ok": true,
            "items": items,
            "total": total,
            "next_offset": next_offset,
            "has_more": has_more
        });
    }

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
            "source": "Modrinth",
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
    let source = pack
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("Modrinth");
    let pid = pack
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| pack.get("slug").and_then(|v| v.as_str()).filter(|s| !s.is_empty()))
        .unwrap_or("");
    if pid.is_empty() {
        return json!({ "ok": false, "error": "Не указан ID модпака" });
    }

    if source == "CurseForge" {
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({ "ok": false, "error": "Не указан CurseForge API Key" });
        }
        let resp = match state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}", pid))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r,
            Ok(r) if r.status().as_u16() == 403 => {
                return json!({ "ok": false, "error": "CurseForge отклонил API-ключ (403)." })
            }
            Ok(r) => return json!({ "ok": false, "error": format!("HTTP {}", r.status()) }),
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        let root: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        let p = root.get("data").cloned().unwrap_or(json!({}));

        let body_html = match state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}/description", pid))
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
                            "raw_url": u,
                            "title": sc.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                            "description": sc.get("description").and_then(|v| v.as_str()).unwrap_or("")
                        }))
                    })
                    .collect()
            })
            .unwrap_or_default();

        static RE_MC_GV: OnceLock<Regex> = OnceLock::new();
        let re_mc_gv = RE_MC_GV.get_or_init(|| Regex::new(r"^\d+\.\d+").unwrap());
        let mut versions = Vec::new();
        if let Ok(rf) = state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}/files", pid))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .query(&[("pageSize", "30")])
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            if rf.status().is_success() {
                if let Ok(fv) = rf.json::<Value>().await {
                    if let Some(arr) = fv.get("data").and_then(|v| v.as_array()) {
                        for f in arr {
                            let fid = val_to_str(f.get("id").unwrap_or(&Value::Null));
                            let fname = f.get("fileName").and_then(|v| v.as_str()).unwrap_or("");
                            let dname = f
                                .get("displayName")
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or(fname);
                            let dl_url = f
                                .get("downloadUrl")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let chan = match f.get("releaseType").and_then(|v| v.as_u64()).unwrap_or(1) {
                                2 => "beta",
                                3 => "alpha",
                                _ => "release",
                            };
                            let mut nice_loaders = Vec::new();
                            let mut gvs = Vec::new();
                            if let Some(gva) = f.get("gameVersions").and_then(|v| v.as_array()) {
                                for g in gva {
                                    let gs = g.as_str().unwrap_or("");
                                    let gl = gs.to_lowercase();
                                    if matches!(gl.as_str(), "fabric" | "forge" | "neoforge" | "quilt") {
                                        let nice = match gl.as_str() {
                                            "fabric" => "Fabric",
                                            "forge" => "Forge",
                                            "neoforge" => "NeoForge",
                                            _ => "Quilt",
                                        };
                                        if !nice_loaders.contains(&nice) {
                                            nice_loaders.push(nice);
                                        }
                                    } else if re_mc_gv.is_match(gs) && gvs.len() < 6 {
                                        gvs.push(json!(gs));
                                    }
                                }
                            }
                            let supported = !dl_url.is_empty();
                            versions.push(json!({
                                "id": fid,
                                "source": "CurseForge",
                                "name": dname,
                                "version_number": dname,
                                "channel": chan,
                                "date": format_iso_date(f.get("fileDate").and_then(|x| x.as_str()).unwrap_or("")),
                                "downloads": f.get("downloadCount").and_then(|x| x.as_u64()).unwrap_or(0),
                                "game_versions": gvs,
                                "loaders": nice_loaders,
                                "supported": supported,
                                "changelog": "",
                                "file_url": dl_url,
                                "filename": fname,
                                "file_size": f.get("fileLength").and_then(|x| x.as_u64()).unwrap_or(0)
                            }));
                        }
                    }
                }
            }
        }

        let slug = p
            .get("slug")
            .and_then(|v| v.as_str())
            .or_else(|| pack.get("slug").and_then(|v| v.as_str()))
            .unwrap_or(pid);
        let cats: Vec<Value> = p
            .get("categories")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|c| c.get("name").and_then(|n| n.as_str()).map(|s| json!(s)))
                    .collect()
            })
            .unwrap_or_default();

        return json!({
            "ok": true,
            "source": "CurseForge",
            "id": val_to_str(p.get("id").unwrap_or(&json!(pid))),
            "slug": slug,
            "title": p.get("name").and_then(|v| v.as_str()).or_else(|| pack.get("title").and_then(|v| v.as_str())).unwrap_or("Модпак"),
            "description": p.get("summary").and_then(|v| v.as_str()).or_else(|| pack.get("description").and_then(|v| v.as_str())).unwrap_or(""),
            "body_format": "html",
            "body": body_html,
            "icon_url": p.pointer("/logo/url").and_then(|v| v.as_str()).or_else(|| p.pointer("/logo/thumbnailUrl").and_then(|v| v.as_str())).or_else(|| pack.get("icon_url").and_then(|v| v.as_str())).unwrap_or(""),
            "downloads": p.get("downloadCount").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64,
            "followers": p.get("thumbsUpCount").and_then(|v| v.as_u64()).unwrap_or(0),
            "categories": cats,
            "license": "",
            "updated": format_iso_date(p.get("dateModified").and_then(|v| v.as_str()).unwrap_or("")),
            "gallery": gallery,
            "versions": versions,
            "links": {
                "web": p.pointer("/links/websiteUrl").and_then(|v| v.as_str()).unwrap_or(""),
                "source": p.pointer("/links/sourceUrl").and_then(|v| v.as_str()).unwrap_or(""),
                "wiki": p.pointer("/links/wikiUrl").and_then(|v| v.as_str()).unwrap_or(""),
                "discord": ""
            }
        });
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
        "source": "Modrinth",
        "id": p.get("id").and_then(|v| v.as_str()).unwrap_or(pid),
        "slug": slug,
        "title": p.get("title").and_then(|v| v.as_str()).or_else(|| pack.get("title").and_then(|v| v.as_str())).unwrap_or("Модпак"),
        "description": p.get("description").and_then(|v| v.as_str()).or_else(|| pack.get("description").and_then(|v| v.as_str())).unwrap_or(""),
        "body_format": "markdown",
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

const MAX_REMOTE_ENTRY_COMP_BYTES: u64 = 32 * 1024 * 1024;
const MAX_REMOTE_ENTRY_UNCOMP_BYTES: u64 = 64 * 1024 * 1024;
const MAX_FULL_FALLBACK_ZIP_BYTES: u64 = 180 * 1024 * 1024;

fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let b = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let b = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn extract_from_zip_bytes(bytes: &[u8], target_name: &str) -> Result<Vec<u8>, String> {
    let mut zf = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..zf.len() {
        let mut entry = match zf.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let norm = entry.name().replace('\\', "/");
        let trimmed = norm.trim_start_matches('/');
        if trimmed.eq_ignore_ascii_case(target_name) {
            let mut out = Vec::new();
            entry
                .by_ref()
                .take(MAX_REMOTE_ENTRY_UNCOMP_BYTES)
                .read_to_end(&mut out)
                .map_err(|e| e.to_string())?;
            return Ok(out);
        }
    }
    Err(format!("Внутри архива не найден {}", target_name))
}

fn find_eocd(tail: &[u8]) -> Option<(u64, u64)> {
    if tail.len() < 22 {
        return None;
    }
    let mut pos = tail.len() - 22;
    loop {
        if tail[pos..pos + 4] == [0x50, 0x4b, 0x05, 0x06] {
            let comment_len = read_u16_le(tail, pos + 20)? as usize;
            if pos + 22 + comment_len == tail.len() {
                let cd_size = read_u32_le(tail, pos + 12)? as u64;
                let cd_offset = read_u32_le(tail, pos + 16)? as u64;
                return Some((cd_offset, cd_size));
            }
        }
        if pos == 0 {
            break;
        }
        pos -= 1;
    }
    None
}

struct CdTargetEntry {
    method: u16,
    comp_size: u64,
    uncomp_size: u64,
    name_len: u64,
    local_offset: u64,
}

fn find_entry_in_cd(cd: &[u8], target_name: &str) -> Option<CdTargetEntry> {
    let mut pos = 0usize;
    while pos + 46 <= cd.len() {
        if cd[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        let method = read_u16_le(cd, pos + 10)?;
        let comp_size = read_u32_le(cd, pos + 20)? as u64;
        let uncomp_size = read_u32_le(cd, pos + 24)? as u64;
        let name_len = read_u16_le(cd, pos + 28)? as usize;
        let extra_len = read_u16_le(cd, pos + 30)? as usize;
        let comment_len = read_u16_le(cd, pos + 32)? as usize;
        let local_offset = read_u32_le(cd, pos + 42)? as u64;

        let name_end = pos.checked_add(46)?.checked_add(name_len)?;
        if name_end > cd.len() {
            break;
        }
        let raw_name = String::from_utf8_lossy(&cd[pos + 46..name_end]);
        let norm = raw_name.replace('\\', "/");
        let trimmed = norm.trim_start_matches('/');
        if trimmed.eq_ignore_ascii_case(target_name) {
            return Some(CdTargetEntry {
                method,
                comp_size,
                uncomp_size,
                name_len: name_len as u64,
                local_offset,
            });
        }
        pos = name_end.checked_add(extra_len)?.checked_add(comment_len)?;
    }
    None
}

fn decompress_zip_entry(method: u16, comp: &[u8]) -> Result<Vec<u8>, String> {
    match method {
        0 => Ok(comp.to_vec()),
        8 => {
            let mut out = Vec::new();
            DeflateDecoder::new(comp)
                .take(MAX_REMOTE_ENTRY_UNCOMP_BYTES)
                .read_to_end(&mut out)
                .map_err(|e| format!("Ошибка распаковки {}: {}", "ZIP", e))?;
            Ok(out)
        }
        other => Err(format!("Неподдерживаемый метод сжатия ZIP: {}", other)),
    }
}

async fn fetch_file_from_remote_zip(
    state: &AppState,
    url: &str,
    target_name: &str,
) -> Result<Vec<u8>, String> {
    let mut final_url = url.to_string();
    let mut total_len: Option<u64> = None;

    if let Ok(head) = state
        .http
        .head(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if head.status().is_success() {
            final_url = head.url().to_string();
            total_len = head
                .headers()
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok());
        }
    }

    if let Some(len) = total_len {
        if len > 0 && len <= 4 * 1024 * 1024 {
            let resp = state
                .http
                .get(&final_url)
                .timeout(Duration::from_secs(20))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("HTTP {}", resp.status()));
            }
            let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
            return extract_from_zip_bytes(&bytes, target_name);
        }

        if len > 4 * 1024 * 1024 {
            let tail_len = len.min(65557);
            let tail_start = len - tail_len;
            let tail_range = format!("bytes={}-{}", tail_start, len - 1);
            if let Ok(tail_resp) = state
                .http
                .get(&final_url)
                .header(reqwest::header::RANGE, tail_range)
                .timeout(Duration::from_secs(20))
                .send()
                .await
            {
                let st = tail_resp.status();
                if st == reqwest::StatusCode::OK {
                    let bytes = tail_resp.bytes().await.map_err(|e| e.to_string())?;
                    if (bytes.len() as u64) > MAX_FULL_FALLBACK_ZIP_BYTES {
                        return Err("Сервер не поддерживает частичное чтение и архив слишком большой (>180 МБ)".to_string());
                    }
                    return extract_from_zip_bytes(&bytes, target_name);
                }
                if st == reqwest::StatusCode::PARTIAL_CONTENT {
                    let tail_bytes = tail_resp.bytes().await.map_err(|e| e.to_string())?;
                    if let Some((cd_offset, cd_size)) = find_eocd(&tail_bytes) {
                        if cd_size > 0
                            && cd_size <= MAX_REMOTE_ENTRY_COMP_BYTES
                            && cd_offset.saturating_add(cd_size) <= len
                        {
                            let cd_bytes_opt = if cd_offset >= tail_start {
                                let rel = (cd_offset - tail_start) as usize;
                                let end = rel.saturating_add(cd_size as usize);
                                tail_bytes.get(rel..end).map(|s| s.to_vec())
                            } else {
                                let cd_range = format!("bytes={}-{}", cd_offset, cd_offset + cd_size - 1);
                                match state
                                    .http
                                    .get(&final_url)
                                    .header(reqwest::header::RANGE, cd_range)
                                    .timeout(Duration::from_secs(20))
                                    .send()
                                    .await
                                {
                                    Ok(r) if r.status() == reqwest::StatusCode::PARTIAL_CONTENT => {
                                        r.bytes().await.ok().map(|b| b.to_vec())
                                    }
                                    _ => None,
                                }
                            };

                            if let Some(cd_bytes) = cd_bytes_opt {
                                let Some(entry) = find_entry_in_cd(&cd_bytes, target_name) else {
                                    return Err(format!("Внутри архива не найден {}", target_name));
                                };
                                if entry.comp_size > MAX_REMOTE_ENTRY_COMP_BYTES
                                    || entry.uncomp_size > MAX_REMOTE_ENTRY_UNCOMP_BYTES
                                {
                                    return Err(format!("Файл {} слишком большой для предпросмотра", target_name));
                                }
                                let end = entry
                                    .local_offset
                                    .saturating_add(30)
                                    .saturating_add(entry.name_len)
                                    .saturating_add(1024)
                                    .saturating_add(entry.comp_size)
                                    .saturating_sub(1)
                                    .min(len - 1);
                                let entry_range = format!("bytes={}-{}", entry.local_offset, end);
                                let lh_resp = state
                                    .http
                                    .get(&final_url)
                                    .header(reqwest::header::RANGE, entry_range)
                                    .timeout(Duration::from_secs(25))
                                    .send()
                                    .await
                                    .map_err(|e| e.to_string())?;
                                if lh_resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                                    let lh_bytes = lh_resp.bytes().await.map_err(|e| e.to_string())?;
                                    if lh_bytes.len() >= 30
                                        && lh_bytes[0..4] == [0x50, 0x4b, 0x03, 0x04]
                                    {
                                        let lh_name_len = read_u16_le(&lh_bytes, 26).unwrap_or(0) as usize;
                                        let lh_extra_len = read_u16_le(&lh_bytes, 28).unwrap_or(0) as usize;
                                        let data_start = 30 + lh_name_len + lh_extra_len;
                                        let data_end = data_start.saturating_add(entry.comp_size as usize);
                                        let comp_slice = if data_end <= lh_bytes.len() {
                                            lh_bytes[data_start..data_end].to_vec()
                                        } else {
                                            let ds = entry.local_offset + data_start as u64;
                                            let de = ds + entry.comp_size - 1;
                                            let payload_resp = state
                                                .http
                                                .get(&final_url)
                                                .header(reqwest::header::RANGE, format!("bytes={}-{}", ds, de))
                                                .timeout(Duration::from_secs(25))
                                                .send()
                                                .await
                                                .map_err(|e| e.to_string())?;
                                            if payload_resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                                                return Err("Не удалось дочитать данные манифеста по Range".to_string());
                                            }
                                            payload_resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
                                        };
                                        return decompress_zip_entry(entry.method, &comp_slice);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Fallback: full download with generous cap
    if let Some(len) = total_len {
        if len > MAX_FULL_FALLBACK_ZIP_BYTES {
            return Err("Архив слишком большой (>180 МБ), и сервер не поддержал частичное чтение".to_string());
        }
    }
    let resp = state
        .http
        .get(&final_url)
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    if let Some(cl) = resp
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
    {
        if cl > MAX_FULL_FALLBACK_ZIP_BYTES {
            return Err("Архив слишком большой (>180 МБ) для предпросмотра".to_string());
        }
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if (bytes.len() as u64) > MAX_FULL_FALLBACK_ZIP_BYTES {
        return Err("Архив слишком большой (>180 МБ) для предпросмотра".to_string());
    }
    extract_from_zip_bytes(&bytes, target_name)
}

pub async fn get_modpack_version_contents(
    state: &AppState,
    file_url: &str,
    version_id: &str,
    source: &str,
) -> Value {
    let src = if source == "CurseForge" {
        "CurseForge"
    } else {
        "Modrinth"
    };
    let cache_key = if !version_id.is_empty() {
        format!("{}:{}", src, version_id)
    } else if !file_url.is_empty() {
        format!("{}:{}", src, file_url)
    } else {
        String::new()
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

    if src == "CurseForge" {
        if file_url.trim().is_empty() {
            return json!({ "ok": false, "error": "Автор ограничил скачивание этой версии через API CurseForge" });
        }
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({ "ok": false, "error": "Не указан CurseForge API Key" });
        }
        let manifest_bytes = match fetch_file_from_remote_zip(state, file_url, "manifest.json").await {
            Ok(b) => b,
            Err(e) => return json!({ "ok": false, "error": e }),
        };
        let manifest: Value = match serde_json::from_slice(&manifest_bytes) {
            Ok(v) => v,
            Err(e) => return json!({ "ok": false, "error": format!("Ошибка чтения manifest.json: {}", e) }),
        };

        let mut mod_ids: Vec<u64> = Vec::new();
        let mut seen = HashSet::new();
        if let Some(files) = manifest.get("files").and_then(|v| v.as_array()) {
            for fe in files {
                if let Some(id) = fe.get("projectID").and_then(|v| v.as_u64()) {
                    if seen.insert(id) {
                        mod_ids.push(id);
                    }
                }
            }
        }
        let mut counts = json!({ "mod": 0, "resourcepack": 0, "shader": 0, "datapack": 0, "total": 0 });
        let mut items_with_key: Vec<(u8, String, Value)> = Vec::new();
        for chunk in mod_ids.chunks(100) {
            let body = json!({ "modIds": chunk });
            let Ok(r) = state
                .http
                .post("https://api.curseforge.com/v1/mods")
                .header("x-api-key", &cf_key)
                .header("Accept", "application/json")
                .json(&body)
                .timeout(Duration::from_secs(20))
                .send()
                .await
            else {
                continue;
            };
            if !r.status().is_success() {
                continue;
            }
            let Ok(v) = r.json::<Value>().await else {
                continue;
            };
            if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
                for m in arr {
                    let class_id = m.get("classId").and_then(|x| x.as_u64()).unwrap_or(6);
                    let (ctype, t_ord) = match class_id {
                        12 => ("resourcepack", 1u8),
                        6552 => ("shader", 2u8),
                        6945 => ("datapack", 3u8),
                        _ => ("mod", 0u8),
                    };
                    counts[ctype] = json!(counts[ctype].as_u64().unwrap_or(0) + 1);
                    counts["total"] = json!(counts["total"].as_u64().unwrap_or(0) + 1);
                    let title = m.get("name").and_then(|x| x.as_str()).unwrap_or("Без названия");
                    let slug = m.get("slug").and_then(|x| x.as_str()).unwrap_or("");
                    let item = json!({
                        "title": title,
                        "filename": slug,
                        "type": ctype,
                        "description": m.get("summary").and_then(|x| x.as_str()).unwrap_or(""),
                        "icon_url": m.pointer("/logo/thumbnailUrl").and_then(|x| x.as_str()).or_else(|| m.pointer("/logo/url").and_then(|x| x.as_str())).unwrap_or(""),
                        "downloads": m.get("downloadCount").and_then(|x| x.as_f64()).unwrap_or(0.0) as u64,
                        "file_size": 0,
                        "web_url": m.pointer("/links/websiteUrl").and_then(|x| x.as_str()).unwrap_or(""),
                        "source": "CurseForge"
                    });
                    items_with_key.push((t_ord, title.to_lowercase(), item));
                }
            }
        }
        items_with_key.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let items: Vec<Value> = items_with_key.into_iter().map(|x| x.2).collect();
        let result = json!({
            "ok": true,
            "items": items,
            "counts": counts,
            "dependencies": manifest.get("minecraft").cloned().unwrap_or(json!({}))
        });
        if !cache_key.is_empty() {
            state
                .mrpack_contents_cache
                .write()
                .unwrap()
                .insert(cache_key, result.clone());
        }
        return result;
    }

    if file_url.trim().is_empty() {
        return json!({ "ok": false, "error": "У выбранной версии нет ссылки на .mrpack" });
    }

    let mut full_zip_bytes: Option<Vec<u8>> = None;
    let idx_bytes: Vec<u8> = match state
        .http
        .head(file_url)
        .timeout(Duration::from_secs(12))
        .send()
        .await
    {
        Ok(h)
            if h.status().is_success()
                && h.headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .map(|l| l > 25 * 1024 * 1024)
                    .unwrap_or(false) =>
        {
            match fetch_file_from_remote_zip(state, file_url, "modrinth.index.json").await {
                Ok(b) => b,
                Err(e) => return json!({ "ok": false, "error": e }),
            }
        }
        _ => {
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
                Ok(b) if b.len() <= 25 * 1024 * 1024 => b.to_vec(),
                Ok(_) => match fetch_file_from_remote_zip(state, file_url, "modrinth.index.json").await {
                    Ok(b) => b,
                    Err(e) => return json!({ "ok": false, "error": e }),
                },
                Err(e) => return json!({ "ok": false, "error": e.to_string() }),
            };
            if bytes.len() <= 25 * 1024 * 1024 {
                let extracted = match extract_from_zip_bytes(&bytes, "modrinth.index.json") {
                    Ok(b) => b,
                    Err(e) => return json!({ "ok": false, "error": e }),
                };
                full_zip_bytes = Some(bytes);
                extracted
            } else {
                bytes
            }
        }
    };

    struct RawEntry {
        filename: String,
        ctype: &'static str,
        sha1: String,
        file_size: u64,
        is_override: bool,
    }

    let (raw_entries, deps, sha1_list) = match (|| -> Result<(Vec<RawEntry>, Value, Vec<String>), String> {
        let index: Value = serde_json::from_slice(&idx_bytes).map_err(|e| e.to_string())?;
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
        if let Some(ref bytes) = full_zip_bytes {
            if let Ok(mut zf) = ZipArchive::new(Cursor::new(bytes)) {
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
    modpack_meta: Option<Value>,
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
    let mut dl_tasks: Vec<(String, PathBuf, String, String)> = Vec::new();
    if let Some(files) = index.get("files").and_then(|v| v.as_array()) {
        for fe in files {
            if fe.pointer("/env/client").and_then(|v| v.as_str()) == Some("unsupported") {
                continue;
            }
            let rel = fe
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let norm_rel = rel.replace('\\', "/").trim_start_matches('/').to_string();
            let Ok(dst) = safe_join(&inst_dir, &norm_rel, false) else {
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
                dl_tasks.push((url, dst, sha1, norm_rel));
            }
        }
    }

    let total = dl_tasks.len().max(1);
    let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let failed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let managed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    state.set_status(
        &format!("Скачивание {} файлов модпака «{}»...", dl_tasks.len(), pack_name),
        Some(0.1),
        Some(true),
    );

    stream::iter(dl_tasks)
        .map(|(url, dst, sha1, norm_rel)| {
            let done_c = done.clone();
            let failed_c = failed.clone();
            let managed_c = managed.clone();
            let pack_name_c = pack_name.clone();
            async move {
                let ok_dl = download_file(state, &url, &dst, false, &sha1).await.is_ok()
                    || download_file(state, &url, &dst, false, "").await.is_ok();
                if ok_dl {
                    managed_c.lock().unwrap().push(norm_rel);
                } else {
                    failed_c.fetch_add(1, Ordering::Relaxed);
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

    let managed_files = managed.lock().unwrap().clone();
    let mut new_inst = json!({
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
    if let Some(mut meta) = modpack_meta {
        if let Some(obj) = meta.as_object_mut() {
            obj.insert("managed_files".to_string(), json!(managed_files));
        }
        new_inst["modpack_meta"] = meta;
    }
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
        let source = pack
            .get("source")
            .and_then(|v| v.as_str())
            .unwrap_or("Modrinth");
        let title = pack
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Modpack");
        let pid = pack.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let slug = pack.get("slug").and_then(|v| v.as_str()).unwrap_or("");
        let icon_url = pack.get("icon_url").and_then(|v| v.as_str()).unwrap_or("");
        state.set_status(
            &format!("Поиск версии модпака «{}»...", title),
            Some(0.05),
            Some(true),
        );

        if source == "CurseForge" {
            let cf_key = state.get_cf_api_key();
            if cf_key.is_empty() {
                return Err("Не указан CurseForge API Key".to_string());
            }
            let mut chosen: Option<Value> = None;
            if let Some(vid) = version_id.filter(|s| !s.is_empty()) {
                let r = state
                    .http
                    .get(format!("https://api.curseforge.com/v1/mods/{}/files/{}", pid, vid))
                    .header("x-api-key", &cf_key)
                    .header("Accept", "application/json")
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if r.status().is_success() {
                    if let Ok(v) = r.json::<Value>().await {
                        chosen = v.get("data").cloned();
                    }
                }
            }
            if chosen.is_none() {
                let r = state
                    .http
                    .get(format!("https://api.curseforge.com/v1/mods/{}/files", pid))
                    .header("x-api-key", &cf_key)
                    .header("Accept", "application/json")
                    .query(&[("pageSize", "20")])
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !r.status().is_success() {
                    return Err(format!("CurseForge HTTP {}", r.status()));
                }
                let fv: Value = r.json().await.unwrap_or_else(|_| json!({}));
                let arr = fv
                    .get("data")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                chosen = arr
                    .iter()
                    .find(|f| {
                        !f.get("downloadUrl")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .is_empty()
                    })
                    .cloned()
                    .or_else(|| arr.into_iter().next());
            }
            let Some(file_obj) = chosen else {
                return Err("У модпака нет доступных файлов".to_string());
            };
            let dl_url = file_obj
                .get("downloadUrl")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if dl_url.is_empty() {
                return Err("Автор этого модпака на CurseForge запретил скачивание через API. Скачайте архив с сайта и перетащите его в лаунчер.".to_string());
            }
            let ver_id = val_to_str(file_obj.get("id").unwrap_or(&Value::Null));
            let fname = file_obj
                .get("fileName")
                .and_then(|v| v.as_str())
                .unwrap_or("modpack.zip");
            let ver_name = file_obj
                .get("displayName")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(fname)
                .to_string();
            let tmp = std::env::temp_dir().join(format!("gp_cf_{}.zip", uuid::Uuid::new_v4().simple()));
            state.set_status(&format!("Скачивание архива {}...", fname), Some(0.08), Some(true));
            if let Err(e) = download_file(state, dl_url, &tmp, true, "").await {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
            let tmp_c = tmp.clone();
            let manifest_res = tokio::task::spawn_blocking(move || cf_parse_manifest_from_zip(&tmp_c)).await;
            let manifest = match manifest_res {
                Ok(Ok(m)) => m,
                Ok(Err(e)) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e.to_string());
                }
            };
            let meta = json!({
                "source": "CurseForge",
                "project_id": pid,
                "slug": slug,
                "title": title,
                "version_id": ver_id,
                "version_name": ver_name
            });
            let out = install_curseforge_archive(state, &tmp, &manifest, icon_url, Some(meta)).await;
            let _ = fs::remove_file(&tmp);
            return Ok(out);
        }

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
        let ver_id = ver.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let ver_name = ver
            .get("version_number")
            .and_then(|v| v.as_str())
            .or_else(|| ver.get("name").and_then(|v| v.as_str()))
            .unwrap_or(&ver_id)
            .to_string();
        let tmp = std::env::temp_dir().join(format!("gp_{}.mrpack", uuid::Uuid::new_v4().simple()));
        state.set_status(&format!("Скачивание архива {}...", fname), Some(0.08), Some(true));
        let dl_res = download_file(state, url, &tmp, true, "").await;
        if let Err(e) = dl_res {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        let meta = json!({
            "source": "Modrinth",
            "project_id": pid,
            "slug": slug,
            "title": title,
            "version_id": ver_id,
            "version_name": ver_name
        });
        let out = install_mrpack_archive(state, &tmp, title, icon_url, Some(meta)).await;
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
    let res = install_mrpack_archive(state, &path, &fallback, "", None).await;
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
    icon_url: &str,
    modpack_meta: Option<Value>,
) -> Value {
    let cf_key = state.get_cf_api_key();
    let (mc_ver, loader_s, loader_ver) = cf_parse_modpack_meta_from_manifest(manifest);
    let loader = loader_s.as_str();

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

    let mut custom_icon_file = String::new();
    if !icon_url.trim().is_empty() {
        let icon_dst = inst_dir.join("greenprism_icon.png");
        if download_file(state, icon_url, &icon_dst, false, "").await.is_ok() {
            custom_icon_file = "greenprism_icon.png".to_string();
        }
    }

    // Download CurseForge files
    let files_list = manifest
        .get("files")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let skipped = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let managed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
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
                let managed_c = managed.clone();
                let pname = pack_name.clone();
                async move {
                    let pid = val_to_str(fe.get("projectID").unwrap_or(&Value::Null));
                    let fid = val_to_str(fe.get("fileID").unwrap_or(&Value::Null));
                    if !pid.is_empty() && !fid.is_empty() {
                        let url = format!(
                            "https://api.curseforge.com/v1/mods/{}/files/{}",
                            pid, fid
                        );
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
                                            managed_c
                                                .lock()
                                                .unwrap()
                                                .push(format!("mods/{}", fn_s));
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

    let managed_files = managed.lock().unwrap().clone();
    let mut new_inst = json!({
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
    if let Some(mut meta) = modpack_meta {
        if let Some(obj) = meta.as_object_mut() {
            obj.insert("managed_files".to_string(), json!(managed_files));
        }
        new_inst["modpack_meta"] = meta;
    }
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
            let res = install_mrpack_archive(state, file_path, fb, "", None).await;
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
            let res = install_curseforge_archive(state, file_path, &manifest, "", None).await;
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

pub async fn check_modpack_update(state: &AppState, inst_id: &str) -> Value {
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let Some(meta) = inst.get("modpack_meta").and_then(|v| v.as_object()) else {
        return json!({ "ok": true, "has_modpack": false, "has_update": false });
    };
    let source = meta
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("Modrinth");
    let pid = meta
        .get("project_id")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let cur_ver_id = meta
        .get("version_id")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let cur_ver_name = meta
        .get("version_name")
        .and_then(|v| v.as_str())
        .unwrap_or(cur_ver_id);
    if pid.is_empty() {
        return json!({ "ok": true, "has_modpack": false, "has_update": false });
    }

    if source == "CurseForge" {
        let cf_key = state.get_cf_api_key();
        if cf_key.is_empty() {
            return json!({ "ok": false, "error": "Не указан CurseForge API Key" });
        }
        let resp = match state
            .http
            .get(format!("https://api.curseforge.com/v1/mods/{}/files", pid))
            .header("x-api-key", &cf_key)
            .header("Accept", "application/json")
            .query(&[("pageSize", "15")])
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r,
            Ok(r) => return json!({ "ok": false, "error": format!("CurseForge HTTP {}", r.status()) }),
            Err(e) => return json!({ "ok": false, "error": e.to_string() }),
        };
        let fv: Value = resp.json().await.unwrap_or_else(|_| json!({}));
        let arr = fv
            .get("data")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let Some(latest) = arr.iter().find(|f| {
            !f.get("downloadUrl")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .is_empty()
        }) else {
            return json!({ "ok": true, "has_modpack": true, "has_update": false, "current_version": cur_ver_name });
        };
        let latest_id = val_to_str(latest.get("id").unwrap_or(&Value::Null));
        let latest_name = latest
            .get("displayName")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| latest.get("fileName").and_then(|v| v.as_str()))
            .unwrap_or(&latest_id)
            .to_string();
        let has_update = !latest_id.is_empty() && latest_id != cur_ver_id;
        return json!({
            "ok": true,
            "has_modpack": true,
            "has_update": has_update,
            "source": "CurseForge",
            "current_version": cur_ver_name,
            "latest_version_id": latest_id,
            "latest_version_name": latest_name,
            "date": format_iso_date(latest.get("fileDate").and_then(|v| v.as_str()).unwrap_or(""))
        });
    }

    let resp = match state
        .http
        .get(format!("https://api.modrinth.com/v2/project/{}/version", pid))
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => return json!({ "ok": false, "error": format!("Modrinth HTTP {}", r.status()) }),
        Err(e) => return json!({ "ok": false, "error": e.to_string() }),
    };
    let versions: Vec<Value> = resp.json().await.unwrap_or_default();
    let Some(latest) = versions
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
    else {
        return json!({ "ok": true, "has_modpack": true, "has_update": false, "current_version": cur_ver_name });
    };
    let latest_id = latest.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let latest_name = latest
        .get("version_number")
        .and_then(|v| v.as_str())
        .or_else(|| latest.get("name").and_then(|v| v.as_str()))
        .unwrap_or(latest_id);
    let has_update = !latest_id.is_empty() && latest_id != cur_ver_id;
    let latest_mc = latest
        .get("game_versions")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let latest_loader = latest
        .get("loaders")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|x| x.as_str())
        .unwrap_or("");
    json!({
        "ok": true,
        "has_modpack": true,
        "has_update": has_update,
        "source": "Modrinth",
        "current_version": cur_ver_name,
        "latest_version_id": latest_id,
        "latest_version_name": latest_name,
        "latest_mc_version": latest_mc,
        "latest_loader": latest_loader,
        "date": format_iso_date(latest.get("date_published").and_then(|v| v.as_str()).unwrap_or(""))
    })
}

pub async fn update_installed_modpack(
    state: &AppState,
    inst_id: &str,
    target_version_id: Option<&str>,
) -> Value {
    if state.running_inst_id.read().unwrap().as_deref() == Some(inst_id) {
        return json!({ "ok": false, "error": "Сначала закройте запущенную игру этой сборки" });
    }
    let Some(inst) = state.find_instance(inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let Some(meta_obj) = inst.get("modpack_meta").and_then(|v| v.as_object()).cloned() else {
        return json!({ "ok": false, "error": "Эта сборка не связана с модпаком" });
    };
    if state
        .is_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return json!({ "ok": false, "error": "Дождитесь завершения текущей операции" });
    }

    let inst_name = inst
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Сборка")
        .to_string();
    let old_ver_name = meta_obj
        .get("version_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let source = meta_obj
        .get("source")
        .and_then(|v| v.as_str())
        .unwrap_or("Modrinth")
        .to_string();
    let pid = meta_obj
        .get("project_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let old_managed: Vec<String> = meta_obj
        .get("managed_files")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(|s| s.replace('\\', "/")))
                .collect()
        })
        .unwrap_or_default();

    let res = async {
        let inst_dir = safe_join(&state.instances_dir, inst_id, false)?;
        let (new_ver_id, new_ver_name, new_mc_ver, new_loader, new_loader_ver, new_managed, skipped_mods): (
            String,
            String,
            String,
            String,
            String,
            Vec<String>,
            Vec<Value>,
        ) = if source == "CurseForge" {
            let cf_key = state.get_cf_api_key();
            if cf_key.is_empty() {
                return Err("Не указан CurseForge API Key".to_string());
            }
            let mut chosen: Option<Value> = None;
            if let Some(vid) = target_version_id.filter(|s| !s.is_empty()) {
                let r = state
                    .http
                    .get(format!("https://api.curseforge.com/v1/mods/{}/files/{}", pid, vid))
                    .header("x-api-key", &cf_key)
                    .header("Accept", "application/json")
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if r.status().is_success() {
                    if let Ok(v) = r.json::<Value>().await {
                        chosen = v.get("data").cloned();
                    }
                }
            }
            if chosen.is_none() {
                let r = state
                    .http
                    .get(format!("https://api.curseforge.com/v1/mods/{}/files", pid))
                    .header("x-api-key", &cf_key)
                    .header("Accept", "application/json")
                    .query(&[("pageSize", "15")])
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !r.status().is_success() {
                    return Err(format!("CurseForge HTTP {}", r.status()));
                }
                let fv: Value = r.json().await.unwrap_or_else(|_| json!({}));
                chosen = fv
                    .get("data")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| {
                        arr.iter()
                            .find(|f| {
                                !f.get("downloadUrl")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("")
                                    .is_empty()
                            })
                            .cloned()
                    });
            }
            let Some(file_obj) = chosen else {
                return Err("Не найдена версия обновления на CurseForge".to_string());
            };
            let dl_url = file_obj
                .get("downloadUrl")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if dl_url.is_empty() {
                return Err("Автор ограничил скачивание этой версии через API CurseForge".to_string());
            }
            let ver_id = val_to_str(file_obj.get("id").unwrap_or(&Value::Null));
            let fname = file_obj.get("fileName").and_then(|v| v.as_str()).unwrap_or("update.zip");
            let ver_name = file_obj
                .get("displayName")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(fname)
                .to_string();

            let tmp = std::env::temp_dir().join(format!("gp_cf_upd_{}.zip", uuid::Uuid::new_v4().simple()));
            state.set_status(&format!("Скачивание обновления «{}»...", ver_name), Some(0.08), Some(true));
            if let Err(e) = download_file(state, dl_url, &tmp, true, "").await {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
            let tmp_m = tmp.clone();
            let manifest = match tokio::task::spawn_blocking(move || cf_parse_manifest_from_zip(&tmp_m)).await {
                Ok(Ok(m)) => m,
                Ok(Err(e)) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e.to_string());
                }
            };
            let (mc_ver, loader, loader_ver) = cf_parse_modpack_meta_from_manifest(&manifest);
            let files_list = manifest
                .get("files")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            let overrides_dir = manifest
                .get("overrides")
                .and_then(|v| v.as_str())
                .unwrap_or("overrides")
                .trim_matches('/')
                .to_string();

            let skipped = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
            let managed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            let total = files_list.len().max(1);
            let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            stream::iter(files_list)
                .map(|fe| {
                    let cf_k = cf_key.clone();
                    let mods_dir = inst_dir.join("mods");
                    let done_c = done.clone();
                    let skip_c = skipped.clone();
                    let managed_c = managed.clone();
                    let pname = inst_name.clone();
                    async move {
                        let pid = val_to_str(fe.get("projectID").unwrap_or(&Value::Null));
                        let fid = val_to_str(fe.get("fileID").unwrap_or(&Value::Null));
                        if !pid.is_empty() && !fid.is_empty() {
                            let url = format!("https://api.curseforge.com/v1/mods/{}/files/{}", pid, fid);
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
                                        let fn_s = fdata.get("fileName").and_then(|x| x.as_str()).unwrap_or("");
                                        let dl_u = fdata.get("downloadUrl").and_then(|x| x.as_str()).unwrap_or("");
                                        if !fn_s.is_empty() {
                                            let dst = mods_dir.join(fn_s);
                                            if dst.is_file() {
                                                managed_c.lock().unwrap().push(format!("mods/{}", fn_s));
                                            } else if !dl_u.is_empty() {
                                                if download_file(state, dl_u, &dst, false, "").await.is_ok() {
                                                    managed_c.lock().unwrap().push(format!("mods/{}", fn_s));
                                                }
                                            } else {
                                                skip_c.lock().unwrap().push(json!({
                                                    "name": fn_s,
                                                    "project_id": pid,
                                                    "url": format!("https://www.curseforge.com/projects/{}", pid)
                                                }));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                        state.set_status(
                            &format!("Обновление «{}»: {}/{}", pname, d, total),
                            Some(0.1 + 0.7 * (d as f64 / total as f64)),
                            Some(true),
                        );
                    }
                })
                .buffer_unordered(8)
                .collect::<Vec<()>>()
                .await;

            // Extract overrides while preserving user files
            let tmp_ov = tmp.clone();
            let idir_ov = inst_dir.clone();
            let ov_pref = format!("{}/", overrides_dir);
            let _ = tokio::task::spawn_blocking(move || {
                if let Ok(f) = File::open(&tmp_ov) {
                    if let Ok(mut zf) = ZipArchive::new(f) {
                        for i in 0..zf.len() {
                            if let Ok(mut e) = zf.by_index(i) {
                                let name = e.name().replace('\\', "/");
                                if name.ends_with('/') {
                                    continue;
                                }
                                if let Some(pos) = name.find(&ov_pref) {
                                    let rel = &name[pos + ov_pref.len()..];
                                    if is_protected_user_path(rel) {
                                        continue;
                                    }
                                    if let Ok(dst) = safe_join(&idir_ov, rel, false) {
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
            let _ = fs::remove_file(&tmp);
            let managed_vec = managed.lock().unwrap().clone();
            let skipped_vec = skipped.lock().unwrap().clone();
            (
                ver_id,
                ver_name,
                mc_ver,
                loader,
                loader_ver,
                managed_vec,
                skipped_vec,
            )
        } else {
            let mut chosen: Option<Value> = None;
            if let Some(vid) = target_version_id.filter(|s| !s.is_empty()) {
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
            if chosen.is_none() {
                let r = state
                    .http
                    .get(format!("https://api.modrinth.com/v2/project/{}/version", pid))
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !r.status().is_success() {
                    return Err(format!("Modrinth HTTP {}", r.status()));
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
                return Err("Не найдена версия обновления на Modrinth".to_string());
            };
            let ver_id = ver.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ver_name = ver
                .get("version_number")
                .and_then(|v| v.as_str())
                .or_else(|| ver.get("name").and_then(|v| v.as_str()))
                .unwrap_or(&ver_id)
                .to_string();
            let files = ver
                .get("files")
                .and_then(|v| v.as_array())
                .ok_or_else(|| "У версии нет файлов".to_string())?;
            let primary = files
                .iter()
                .find(|f| f.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))
                .or_else(|| files.first())
                .ok_or_else(|| "Нет файла .mrpack".to_string())?;
            let url = primary.get("url").and_then(|v| v.as_str()).unwrap_or("");
            let tmp = std::env::temp_dir().join(format!("gp_mr_upd_{}.mrpack", uuid::Uuid::new_v4().simple()));
            state.set_status(&format!("Скачивание обновления «{}»...", ver_name), Some(0.08), Some(true));
            if let Err(e) = download_file(state, url, &tmp, true, "").await {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
            let tmp_i = tmp.clone();
            let index: Value = match tokio::task::spawn_blocking(move || -> Result<Value, String> {
                let f = File::open(&tmp_i).map_err(|e| e.to_string())?;
                let mut zf = ZipArchive::new(f).map_err(|e| e.to_string())?;
                let mut text = String::new();
                zf.by_name("modrinth.index.json")
                    .map_err(|_| "В архиве нет modrinth.index.json".to_string())?
                    .read_to_string(&mut text)
                    .map_err(|e| e.to_string())?;
                serde_json::from_str(&text).map_err(|e| e.to_string())
            })
            .await
            {
                Ok(Ok(v)) => v,
                Ok(Err(e)) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e.to_string());
                }
            };
            let deps = index.get("dependencies").cloned().unwrap_or(json!({}));
            let (mc_ver, loader, loader_ver, _, _) = mr_parse_deps(&deps);

            let mut dl_tasks: Vec<(String, PathBuf, String, String)> = Vec::new();
            if let Some(files) = index.get("files").and_then(|v| v.as_array()) {
                for fe in files {
                    if fe.pointer("/env/client").and_then(|v| v.as_str()) == Some("unsupported") {
                        continue;
                    }
                    let rel = fe.get("path").and_then(|v| v.as_str()).unwrap_or("");
                    let norm_rel = rel.replace('\\', "/").trim_start_matches('/').to_string();
                    if is_protected_user_path(&norm_rel) {
                        continue;
                    }
                    let Ok(dst) = safe_join(&inst_dir, &norm_rel, false) else {
                        continue;
                    };
                    let u = fe
                        .get("downloads")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let sha1 = fe.pointer("/hashes/sha1").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    if !u.is_empty() {
                        dl_tasks.push((u, dst, sha1, norm_rel));
                    }
                }
            }
            let total = dl_tasks.len().max(1);
            let done = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let managed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            stream::iter(dl_tasks)
                .map(|(u, dst, sha1, norm_rel)| {
                    let done_c = done.clone();
                    let managed_c = managed.clone();
                    let pname = inst_name.clone();
                    async move {
                        let already_ok = !sha1.is_empty()
                            && dst.is_file()
                            && file_sha1(&dst)
                                .map(|h| h.eq_ignore_ascii_case(&sha1))
                                .unwrap_or(false);
                        let ok_dl = already_ok
                            || download_file(state, &u, &dst, false, &sha1).await.is_ok()
                            || download_file(state, &u, &dst, false, "").await.is_ok();
                        if ok_dl {
                            managed_c.lock().unwrap().push(norm_rel);
                        }
                        let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                        state.set_status(
                            &format!("Обновление «{}»: {}/{}", pname, d, total),
                            Some(0.1 + 0.7 * (d as f64 / total as f64)),
                            Some(true),
                        );
                    }
                })
                .buffer_unordered(10)
                .collect::<Vec<()>>()
                .await;

            // Extract overrides while preserving user files
            let tmp_ov = tmp.clone();
            let idir_ov = inst_dir.clone();
            let _ = tokio::task::spawn_blocking(move || {
                if let Ok(f) = File::open(&tmp_ov) {
                    if let Ok(mut zf) = ZipArchive::new(f) {
                        for i in 0..zf.len() {
                            if let Ok(mut e) = zf.by_index(i) {
                                let name = e.name().replace('\\', "/");
                                if name.ends_with('/') {
                                    continue;
                                }
                                let rel = name
                                    .strip_prefix("overrides/")
                                    .or_else(|| name.strip_prefix("client-overrides/"));
                                if let Some(rel_p) = rel {
                                    if is_protected_user_path(rel_p) {
                                        continue;
                                    }
                                    if let Ok(dst) = safe_join(&idir_ov, rel_p, false) {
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
            let _ = fs::remove_file(&tmp);
            let managed_vec = managed.lock().unwrap().clone();
            (
                ver_id,
                ver_name,
                mc_ver,
                loader,
                loader_ver,
                managed_vec,
                Vec::new(),
            )
        };

        // Remove stale managed files that are no longer part of the new pack version
        let new_set: HashSet<String> = new_managed.iter().map(|s| s.to_lowercase()).collect();
        for old_rel in old_managed {
            if is_protected_user_path(&old_rel) || new_set.contains(&old_rel.to_lowercase()) {
                continue;
            }
            if let Ok(p) = safe_join(&inst_dir, &old_rel, false) {
                if p.is_file() {
                    let _ = fs::remove_file(&p);
                }
                let dis = PathBuf::from(format!("{}.disabled", p.to_string_lossy()));
                if dis.is_file() {
                    let _ = fs::remove_file(&dis);
                }
            }
        }

        // Persist updated instance metadata
        {
            let mut cfg = state.config.write().unwrap();
            if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
                if let Some(slot) = arr
                    .iter_mut()
                    .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
                {
                    let old_mc = slot.get("version").and_then(|v| v.as_str()).unwrap_or("");
                    let old_ld = slot.get("loader").and_then(|v| v.as_str()).unwrap_or("");
                    let old_lv = slot.get("loader_version").and_then(|v| v.as_str()).unwrap_or("");
                    if old_mc != new_mc_ver || old_ld != new_loader || old_lv != new_loader_ver {
                        slot["version"] = json!(new_mc_ver);
                        slot["loader"] = json!(new_loader);
                        slot["loader_version"] = json!(new_loader_ver);
                        slot["installed_version_id"] = json!("");
                    }
                    let mut updated_meta = meta_obj.clone();
                    updated_meta.insert("version_id".to_string(), json!(new_ver_id));
                    updated_meta.insert("version_name".to_string(), json!(new_ver_name));
                    updated_meta.insert("managed_files".to_string(), json!(new_managed));
                    slot["modpack_meta"] = Value::Object(updated_meta);
                }
            }
        }
        state.save_config();
        state.set_status(
            &format!("Модпак «{}» обновлён до {}!", inst_name, new_ver_name),
            Some(1.0),
            Some(false),
        );
        Ok(json!({
            "ok": true,
            "old_version": old_ver_name,
            "new_version": new_ver_name,
            "skipped_mods": skipped_mods,
            "state": state.get_state_json()
        }))
    }
    .await;

    state.is_busy.store(false, Ordering::Release);
    match res {
        Ok(v) => v,
        Err(e) => {
            state.set_status("Ошибка обновления модпака", Some(0.0), Some(false));
            json!({ "ok": false, "error": e })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_zip_cd_parse_and_deflate_extracts_manifest() {
        let manifest_content = br#"{"minecraft":{"version":"1.21.1"},"files":[{"projectID":123,"fileID":456}]}"#;
        let big_dummy = vec![b'X'; 128 * 1024];

        let mut buf = Cursor::new(Vec::<u8>::new());
        {
            let mut zw = ZipWriter::new(&mut buf);
            let opts_def = SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zw.start_file("overrides/config/big.txt", opts_def).unwrap();
            zw.write_all(&big_dummy).unwrap();

            zw.start_file("manifest.json", opts_def).unwrap();
            zw.write_all(manifest_content).unwrap();
            zw.finish().unwrap();
        }
        let zip_bytes = buf.into_inner();
        let tail_len = zip_bytes.len().min(65557);
        let tail = &zip_bytes[zip_bytes.len() - tail_len..];
        let (cd_off, cd_size) = find_eocd(tail).expect("EOCD not found");
        let cd = &zip_bytes[cd_off as usize..(cd_off + cd_size) as usize];
        let entry = find_entry_in_cd(cd, "manifest.json").expect("manifest not found in CD");

        let lh = &zip_bytes[entry.local_offset as usize..];
        assert_eq!(&lh[0..4], &[0x50, 0x4b, 0x03, 0x04]);
        let lh_name_len = read_u16_le(lh, 26).unwrap() as usize;
        let lh_extra_len = read_u16_le(lh, 28).unwrap() as usize;
        let ds = 30 + lh_name_len + lh_extra_len;
        let comp = &lh[ds..ds + entry.comp_size as usize];
        let extracted = decompress_zip_entry(entry.method, comp).expect("decompress failed");
        assert_eq!(extracted, manifest_content);

        // Also test stored (method 0)
        let mut buf2 = Cursor::new(Vec::<u8>::new());
        {
            let mut zw = ZipWriter::new(&mut buf2);
            let opts_stored = SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zw.start_file("manifest.json", opts_stored).unwrap();
            zw.write_all(manifest_content).unwrap();
            zw.finish().unwrap();
        }
        let zip2 = buf2.into_inner();
        let (cd_off2, cd_size2) = find_eocd(&zip2).expect("EOCD2 not found");
        let cd2 = &zip2[cd_off2 as usize..(cd_off2 + cd_size2) as usize];
        let e2 = find_entry_in_cd(cd2, "manifest.json").expect("manifest2 not found");
        let lh2 = &zip2[e2.local_offset as usize..];
        let ds2 = 30 + read_u16_le(lh2, 26).unwrap() as usize + read_u16_le(lh2, 28).unwrap() as usize;
        let out2 = decompress_zip_entry(e2.method, &lh2[ds2..ds2 + e2.comp_size as usize]).unwrap();
        assert_eq!(out2, manifest_content);
    }
}
