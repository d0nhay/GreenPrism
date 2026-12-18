use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::state::AppState;
use crate::utils::{
    neoforge_ver_to_mc, parse_ver_tuple, sort_mc_versions, write_json_atomic,
};

pub fn default_versions() -> Value {
    json!({
        "Vanilla": [],
        "Fabric": [],
        "Quilt": [],
        "Forge": [],
        "NeoForge": []
    })
}

pub fn load_versions_cache(path: &Path) -> (Value, f64) {
    let Ok(text) = fs::read_to_string(path) else {
        return (default_versions(), 0.0);
    };
    let Ok(data) = serde_json::from_str::<Value>(&text) else {
        return (default_versions(), 0.0);
    };
    let ts = data.get("ts").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let mut versions = default_versions();
    if let Some(vobj) = data.get("versions").and_then(|v| v.as_object()) {
        for k in ["Vanilla", "Fabric", "Quilt", "Forge", "NeoForge"] {
            if let Some(arr) = vobj.get(k) {
                if arr.is_array() {
                    versions[k] = arr.clone();
                }
            }
        }
    }
    (versions, ts)
}

pub fn save_versions_cache(state: &AppState) {
    let ts = *state.versions_cache_ts.read().unwrap();
    let versions = state.versions.read().unwrap().clone();
    let payload = json!({ "ts": ts, "versions": versions });
    let _ = write_json_atomic(&state.versions_cache_path, &payload);
}

fn parse_maven_metadata_versions(xml: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"<version>([^<]+)</version>").unwrap());
    re.captures_iter(xml)
        .filter_map(|c| {
            let s = c[1].trim();
            if s.is_empty() {
                None
            } else {
                Some(s.to_string())
            }
        })
        .collect()
}

pub async fn list_neoforge_builds(state: &AppState, force: bool) -> Vec<String> {
    if !force {
        let cached = state.neoforge_builds.read().unwrap();
        if !cached.is_empty() {
            return cached.clone();
        }
    }
    let url = "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml";
    if let Ok(r) = state
        .http
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(xml) = r.text().await {
                let builds = parse_maven_metadata_versions(&xml);
                if !builds.is_empty() {
                    *state.neoforge_builds.write().unwrap() = builds.clone();
                    return builds;
                }
            }
        }
    }
    state.neoforge_builds.read().unwrap().clone()
}

pub async fn list_forge_builds(state: &AppState, force: bool) -> Vec<String> {
    if !force {
        let cached = state.forge_builds.read().unwrap();
        if !cached.is_empty() {
            return cached.clone();
        }
    }
    let url = "https://files.minecraftforge.net/net/minecraftforge/forge/maven-metadata.json";
    if let Ok(r) = state
        .http
        .get(url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(map) = r.json::<serde_json::Map<String, Value>>().await {
                let mut builds = Vec::new();
                for (_, arr) in map {
                    if let Some(items) = arr.as_array() {
                        for it in items {
                            if let Some(s) = it.as_str() {
                                builds.push(s.trim().to_string());
                            }
                        }
                    }
                }
                if !builds.is_empty() {
                    *state.forge_builds.write().unwrap() = builds.clone();
                    return builds;
                }
            }
        }
    }
    let xml_url = "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";
    if let Ok(r) = state
        .http
        .get(xml_url)
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(xml) = r.text().await {
                let builds = parse_maven_metadata_versions(&xml);
                if !builds.is_empty() {
                    *state.forge_builds.write().unwrap() = builds.clone();
                    return builds;
                }
            }
        }
    }
    state.forge_builds.read().unwrap().clone()
}

pub async fn fetch_versions_async(state: &AppState) {
    let mut mc_order: HashMap<String, usize> = HashMap::new();

    // 1. Vanilla from Mojang manifest
    if let Ok(r) = state
        .http
        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .timeout(Duration::from_secs(15))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(data) = r.json::<Value>().await {
                if let Some(arr) = data.get("versions").and_then(|v| v.as_array()) {
                    let mut vanilla = Vec::new();
                    for (idx, v) in arr.iter().enumerate() {
                        if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                            let vtype = v
                                .get("type")
                                .and_then(|x| x.as_str())
                                .unwrap_or("release");
                            mc_order.insert(id.to_string(), idx);
                            vanilla.push(json!({ "id": id, "type": vtype }));
                        }
                    }
                    if !vanilla.is_empty() {
                        state.versions.write().unwrap()["Vanilla"] = Value::Array(vanilla);
                    }
                }
            }
        }
    }

    // 2. Fabric stable game versions
    if let Ok(r) = state
        .http
        .get("https://meta.fabricmc.net/v2/versions/game")
        .timeout(Duration::from_secs(12))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(arr) = r.json::<Vec<Value>>().await {
                let raw: Vec<String> = arr
                    .iter()
                    .filter(|x| x.get("stable").and_then(|s| s.as_bool()).unwrap_or(false))
                    .filter_map(|x| x.get("version").and_then(|s| s.as_str()).map(|s| s.to_string()))
                    .collect();
                if !raw.is_empty() {
                    let sorted = sort_mc_versions(raw, &mc_order, false);
                    state.versions.write().unwrap()["Fabric"] = json!(sorted);
                }
            }
        }
    }

    // 3. Quilt stable game versions
    if let Ok(r) = state
        .http
        .get("https://meta.quiltmc.org/v3/versions/game")
        .timeout(Duration::from_secs(12))
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(arr) = r.json::<Vec<Value>>().await {
                let raw: Vec<String> = arr
                    .iter()
                    .filter(|x| x.get("stable").and_then(|s| s.as_bool()).unwrap_or(false))
                    .filter_map(|x| x.get("version").and_then(|s| s.as_str()).map(|s| s.to_string()))
                    .collect();
                if !raw.is_empty() {
                    let sorted = sort_mc_versions(raw, &mc_order, false);
                    state.versions.write().unwrap()["Quilt"] = json!(sorted);
                }
            }
        }
    }

    // 4. Forge
    let forge_all = list_forge_builds(state, true).await;
    if !forge_all.is_empty() {
        let raw: Vec<String> = forge_all
            .iter()
            .filter_map(|fv| {
                let mc = fv.split('-').next()?.trim();
                if !mc.is_empty() && !mc.contains('_') {
                    Some(mc.to_string())
                } else {
                    None
                }
            })
            .collect();
        if !raw.is_empty() {
            let sorted = sort_mc_versions(raw, &mc_order, !mc_order.is_empty());
            state.versions.write().unwrap()["Forge"] = json!(sorted);
        }
    }

    // 5. NeoForge
    let nf_all = list_neoforge_builds(state, true).await;
    if !nf_all.is_empty() {
        let raw: Vec<String> = nf_all
            .iter()
            .map(|b| neoforge_ver_to_mc(b))
            .filter(|v| !v.is_empty())
            .collect();
        if !raw.is_empty() {
            let sorted = sort_mc_versions(raw, &mc_order, !mc_order.is_empty());
            state.versions.write().unwrap()["NeoForge"] = json!(sorted);
        }
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    *state.versions_cache_ts.write().unwrap() = now;
    save_versions_cache(state);
    let snap = state.versions.read().unwrap().clone();
    state.emit_event("versions", snap);
}

pub fn get_installed_ids(state: &AppState, force: bool) -> Vec<String> {
    let mc_dir = state.get_mc_dir();
    let mc_key = mc_dir.to_string_lossy().to_string();
    if !force {
        let cache = state.installed_cache.read().unwrap();
        if cache.0.as_deref() == Some(mc_key.as_str()) {
            return cache.1.clone();
        }
    }
    let mut ids = Vec::new();
    let vdir = mc_dir.join("versions");
    if let Ok(rd) = fs::read_dir(&vdir) {
        for de in rd.flatten() {
            let p = de.path();
            if p.is_dir() {
                let id = de.file_name().to_string_lossy().to_string();
                let jp = p.join(format!("{}.json", id));
                if jp.is_file() {
                    ids.push(id);
                }
            }
        }
    }
    *state.installed_cache.write().unwrap() = (Some(mc_key), ids.clone());
    ids
}

pub fn mark_version_ok(mc_dir: &Path, vid: &str) {
    let marker = mc_dir.join("versions").join(vid).join(".greenprism_ok");
    if let Some(p) = marker.parent() {
        let _ = fs::create_dir_all(p);
    }
    let _ = fs::write(marker, "ok");
}

pub fn cleanup_broken_version(mc_dir: &Path, vid: &str) {
    let vdir = mc_dir.join("versions").join(vid);
    if vdir.is_dir() {
        let _ = fs::remove_dir_all(vdir);
    }
}

pub fn is_version_complete(
    mc_dir: &Path,
    vid: &str,
    loader: &str,
    mc_ver: Option<&str>,
) -> bool {
    let vdir = mc_dir.join("versions").join(vid);
    let jp = vdir.join(format!("{}.json", vid));
    if !jp.is_file() {
        return false;
    }
    let Ok(text) = fs::read_to_string(&jp) else {
        return false;
    };
    let Ok(vjson) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    if vjson.get("mainClass").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
        return false;
    }

    let parent_mc = vjson
        .get("inheritsFrom")
        .and_then(|v| v.as_str())
        .or(mc_ver)
        .unwrap_or(vid);

    let parent_jar = mc_dir
        .join("versions")
        .join(parent_mc)
        .join(format!("{}.jar", parent_mc));
    if !fs::metadata(&parent_jar)
        .map(|m| m.is_file() && m.len() > 10 * 1024)
        .unwrap_or(false)
    {
        return false;
    }

    let parent_json = mc_dir
        .join("versions")
        .join(parent_mc)
        .join(format!("{}.json", parent_mc));
    if !parent_json.is_file() {
        return false;
    }

    // For modded loaders ensure marker exists or basic libraries exist
    if loader != "Vanilla" {
        let marker = vdir.join(".greenprism_ok");
        if !marker.is_file() && loader == "NeoForge" {
            // Allow if libraries exist
            if !mc_dir.join("libraries").is_dir() {
                return false;
            }
        }
    }
    true
}

pub fn resolve_existing_version(
    state: &AppState,
    inst: &Value,
    installed_ids: &[String],
    strict: bool,
) -> Option<String> {
    let mc_dir = state.get_mc_dir();
    let loader = inst
        .get("loader")
        .and_then(|v| v.as_str())
        .unwrap_or("Vanilla");
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let saved_vid = inst
        .get("installed_version_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let pinned_lv = inst
        .get("loader_version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();

    if !saved_vid.is_empty() && installed_ids.iter().any(|x| x == saved_vid) {
        if !strict || is_version_complete(&mc_dir, saved_vid, loader, Some(mc_ver)) {
            return Some(saved_vid.to_string());
        }
    }

    if !pinned_lv.is_empty() {
        let expected = match loader {
            "Fabric" => format!("fabric-loader-{}-{}", pinned_lv, mc_ver),
            "Quilt" => format!("quilt-loader-{}-{}", pinned_lv, mc_ver),
            "NeoForge" => format!("neoforge-{}", pinned_lv),
            "Forge" => format!("{}-forge-{}", mc_ver, pinned_lv),
            _ => mc_ver.to_string(),
        };
        if installed_ids.iter().any(|x| x == &expected)
            && (!strict || is_version_complete(&mc_dir, &expected, loader, Some(mc_ver)))
        {
            return Some(expected);
        }
        return None;
    }

    let mut cands: Vec<String> = match loader {
        "Vanilla" => installed_ids
            .iter()
            .filter(|id| id.as_str() == mc_ver)
            .cloned()
            .collect(),
        "Fabric" => {
            let suf = format!("-{}", mc_ver);
            installed_ids
                .iter()
                .filter(|id| id.starts_with("fabric-loader-") && id.ends_with(&suf))
                .cloned()
                .collect()
        }
        "Quilt" => {
            let suf = format!("-{}", mc_ver);
            installed_ids
                .iter()
                .filter(|id| {
                    id.starts_with("quilt-loader-") && id.ends_with(&suf) && !id.contains("0.20.")
                })
                .cloned()
                .collect()
        }
        "Forge" => {
            let pref = format!("{}-forge-", mc_ver);
            installed_ids
                .iter()
                .filter(|id| id.starts_with(&pref))
                .cloned()
                .collect()
        }
        "NeoForge" => installed_ids
            .iter()
            .filter(|id| {
                if let Some(rest) = id.strip_prefix("neoforge-") {
                    neoforge_ver_to_mc(rest) == mc_ver
                } else {
                    false
                }
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    cands.sort_by(|a, b| parse_ver_tuple(b).cmp(&parse_ver_tuple(a)));
    for c in cands {
        if !strict || is_version_complete(&mc_dir, &c, loader, Some(mc_ver)) {
            return Some(c);
        }
    }
    None
}
