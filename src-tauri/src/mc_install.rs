use futures_util::stream::{self, StreamExt};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use zip::ZipArchive;

use crate::mc_versions;
use crate::state::AppState;
use crate::utils::{
    build_java_proxy_args, clean_java_cmd, download_file, file_sha1, lib_rules_allow_current_os,
    maven_coord_to_relpath, mc_to_neoforge_prefixes, neoforge_ver_to_mc, parse_ver_tuple,
    safe_join, write_json_atomic, CREATE_NO_WINDOW,
};

pub async fn ensure_vanilla_version_json(
    state: &AppState,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
) -> Result<PathBuf, String> {
    let ver_str = mc_ver.trim();
    if ver_str.is_empty() {
        return Err("Не указана версия Minecraft".to_string());
    }
    let jp = mc_dir
        .join("versions")
        .join(ver_str)
        .join(format!("{}.json", ver_str));
    if let Ok(meta) = fs::metadata(&jp) {
        if meta.len() > 0 {
            if let Ok(text) = fs::read_to_string(&jp) {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    if v.get("id").is_some() || v.get("mainClass").is_some() {
                        return Ok(jp);
                    }
                }
            }
        }
    }

    state.push_log(
        inst_id,
        format!("[GreenPrism] Загрузка манифеста Mojang для {}...", ver_str),
    );

    let mut manifest: Option<Value> = None;
    let mut last_err = String::new();
    for m_url in [
        "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json",
        "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json",
    ] {
        match state
            .http
            .get(m_url)
            .timeout(Duration::from_secs(20))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => {
                if let Ok(data) = r.json::<Value>().await {
                    if data.get("versions").and_then(|v| v.as_array()).is_some() {
                        manifest = Some(data);
                        break;
                    }
                }
            }
            Ok(r) => last_err = format!("HTTP {}", r.status()),
            Err(e) => last_err = e.to_string(),
        }
    }
    let manifest =
        manifest.ok_or_else(|| format!("Не удалось загрузить манифест Mojang: {}", last_err))?;

    let ver_url = manifest
        .get("versions")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|e| e.get("id").and_then(|i| i.as_str()) == Some(ver_str))
        })
        .and_then(|e| e.get("url").and_then(|u| u.as_str()))
        .ok_or_else(|| format!("Версия Minecraft {} не найдена в манифесте Mojang", ver_str))?;

    let rv = state
        .http
        .get(ver_url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !rv.status().is_success() {
        return Err(format!("Mojang HTTP {}", rv.status()));
    }
    let vdata: Value = rv.json().await.map_err(|e| e.to_string())?;
    if vdata.get("id").is_none() && vdata.get("mainClass").is_none() {
        return Err(format!(
            "Mojang вернул некорректный JSON для версии {}",
            ver_str
        ));
    }
    write_json_atomic(&jp, &vdata)?;
    Ok(jp)
}

pub async fn download_maven_libraries(
    state: &AppState,
    libraries: &[Value],
    mc_dir: &Path,
    extra_repos: &[&str],
    inst_id: &str,
    status_prefix: &str,
) -> (usize, Vec<(String, String)>) {
    let libs_root = mc_dir.join("libraries");
    let _ = fs::create_dir_all(&libs_root);

    let mut fallback_repos: Vec<String> = extra_repos.iter().map(|s| s.to_string()).collect();
    fallback_repos.push("https://libraries.minecraft.net/".to_string());
    fallback_repos.push("https://repo1.maven.org/maven2/".to_string());

    let mut seen = HashSet::new();
    let mut tasks: Vec<(String, PathBuf, Vec<String>, String)> = Vec::new();

    for lib in libraries {
        if !lib.is_object() || !lib_rules_allow_current_os(lib) {
            continue;
        }
        let art = lib.pointer("/downloads/artifact");
        let mut rel_path = art
            .and_then(|a| a.get("path"))
            .and_then(|p| p.as_str())
            .unwrap_or("")
            .replace('\\', "/")
            .trim_start_matches('/')
            .to_string();
        let primary_url = art
            .and_then(|a| a.get("url"))
            .and_then(|u| u.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let mut expected_sha1 = art
            .and_then(|a| a.get("sha1"))
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if expected_sha1.is_empty() {
            expected_sha1 = lib
                .get("sha1")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .trim()
                .to_lowercase();
        }
        if rel_path.is_empty() {
            if let Some(name) = lib.get("name").and_then(|n| n.as_str()) {
                rel_path = maven_coord_to_relpath(name);
            }
        }
        if !rel_path.is_empty() && seen.insert(rel_path.clone()) {
            let dst = libs_root.join(rel_path.replace('/', std::path::MAIN_SEPARATOR_STR));
            let exists_ok = fs::metadata(&dst)
                .map(|m| m.is_file() && m.len() > 0)
                .unwrap_or(false)
                && (expected_sha1.is_empty()
                    || file_sha1(&dst)
                        .map(|h| h.eq_ignore_ascii_case(&expected_sha1))
                        .unwrap_or(false));
            if !exists_ok {
                let mut urls = Vec::new();
                if !primary_url.is_empty() {
                    urls.push(primary_url);
                }
                if let Some(repo) = lib.get("url").and_then(|u| u.as_str()) {
                    let r = repo.trim().trim_end_matches('/');
                    if !r.is_empty() {
                        let u = format!("{}/{}", r, rel_path);
                        if !urls.contains(&u) {
                            urls.push(u);
                        }
                    }
                }
                for repo in &fallback_repos {
                    let u = format!("{}/{}", repo.trim_end_matches('/'), rel_path);
                    if !urls.contains(&u) {
                        urls.push(u);
                    }
                }
                tasks.push((rel_path, dst, urls, expected_sha1));
            }
        }

        // Also download OS-matched native classifier JAR if present (legacy MC <= 1.18.2)
        if let Some(native_art) = pick_native_classifier(lib) {
            let n_rel = native_art
                .get("path")
                .and_then(|p| p.as_str())
                .unwrap_or("")
                .replace('\\', "/")
                .trim_start_matches('/')
                .to_string();
            let n_url = native_art
                .get("url")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let n_sha1 = native_art
                .get("sha1")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .trim()
                .to_lowercase();
            if !n_rel.is_empty() && !n_url.is_empty() && seen.insert(n_rel.clone()) {
                let n_dst = libs_root.join(n_rel.replace('/', std::path::MAIN_SEPARATOR_STR));
                let exists_ok = fs::metadata(&n_dst)
                    .map(|m| m.is_file() && m.len() > 0)
                    .unwrap_or(false)
                    && (n_sha1.is_empty()
                        || file_sha1(&n_dst)
                            .map(|h| h.eq_ignore_ascii_case(&n_sha1))
                            .unwrap_or(false));
                if !exists_ok {
                    tasks.push((n_rel, n_dst, vec![n_url], n_sha1));
                }
            }
        }
    }

    if tasks.is_empty() {
        return (0, Vec::new());
    }

    let total = tasks.len();
    let done = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(std::sync::Mutex::new(Vec::<(String, String)>::new()));
    let prefix = status_prefix.to_string();

    stream::iter(tasks)
        .map(|(rel, dst, urls, sha1)| {
            let done_c = done.clone();
            let failed_c = failed.clone();
            let prefix_c = prefix.clone();
            async move {
                let mut ok = false;
                let mut last_err = String::new();
                for u in urls {
                    for _attempt in 0..2 {
                        match download_file(state, &u, &dst, false, &sha1).await {
                            Ok(_) => {
                                ok = true;
                                break;
                            }
                            Err(e) => {
                                last_err = e;
                                if last_err.contains("HTTP 404") {
                                    break;
                                }
                            }
                        }
                    }
                    if ok {
                        break;
                    }
                }
                if !ok {
                    failed_c.lock().unwrap().push((rel, last_err));
                }
                let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                let pct = 0.2 + 0.45 * (d as f64 / total.max(1) as f64);
                state.set_status(&format!("{} ({}/{})...", prefix_c, d, total), Some(pct), Some(true));
            }
        })
        .buffer_unordered(10)
        .collect::<Vec<()>>()
        .await;

    let fail_vec = failed.lock().unwrap().clone();
    if !fail_vec.is_empty() {
        let sample: Vec<&str> = fail_vec.iter().take(4).map(|x| x.0.as_str()).collect();
        state.push_log(
            inst_id,
            format!(
                "[GreenPrism] Не удалось предзагрузить {} библ.: {}",
                fail_vec.len(),
                sample.join(", ")
            ),
        );
    }
    (total - fail_vec.len(), fail_vec)
}

pub fn pick_native_classifier(lib: &Value) -> Option<&Value> {
    let natives = lib.get("natives")?.as_object()?;
    let os_key = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };
    let cls_raw = natives.get(os_key)?.as_str()?;
    let arch = if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    };
    let cls = cls_raw.replace("${arch}", arch);
    lib.pointer(&format!("/downloads/classifiers/{}", cls))
}

pub fn extract_natives(vjson: &Value, mc_dir: &Path, vid: &str) {
    let libs_root = mc_dir.join("libraries");
    let natives_dir = mc_dir.join("versions").join(vid).join("natives");
    let _ = fs::create_dir_all(&natives_dir);
    let Some(libs) = vjson.get("libraries").and_then(|v| v.as_array()) else {
        return;
    };
    for lib in libs {
        if !lib_rules_allow_current_os(lib) {
            continue;
        }
        let Some(native_art) = pick_native_classifier(lib) else {
            continue;
        };
        let Some(rel) = native_art.get("path").and_then(|p| p.as_str()) else {
            continue;
        };
        let jar_path = libs_root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !jar_path.is_file() {
            continue;
        }
        let exclude: Vec<String> = lib
            .pointer("/extract/exclude")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if let Ok(f) = File::open(&jar_path) {
            if let Ok(mut zf) = ZipArchive::new(f) {
                for i in 0..zf.len() {
                    if let Ok(mut entry) = zf.by_index(i) {
                        let name = entry.name().replace('\\', "/");
                        if name.ends_with('/') || name.starts_with("META-INF/") {
                            continue;
                        }
                        if exclude.iter().any(|ex| name.starts_with(ex)) {
                            continue;
                        }
                        if let Ok(dst) = safe_join(&natives_dir, &name, false) {
                            if let Some(p) = dst.parent() {
                                let _ = fs::create_dir_all(p);
                            }
                            if !dst.exists() {
                                if let Ok(mut out) = File::create(&dst) {
                                    let _ = std::io::copy(&mut entry, &mut out);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub async fn download_assets(
    state: &AppState,
    vjson: &Value,
    mc_dir: &Path,
    inst_id: &str,
) -> Result<(), String> {
    let Some(asset_index) = vjson.get("assetIndex") else {
        return Ok(());
    };
    let idx_id = asset_index
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let idx_url = asset_index
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let idx_sha1 = asset_index
        .get("sha1")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if idx_id.is_empty() || idx_url.is_empty() {
        return Ok(());
    }

    let idx_path = mc_dir
        .join("assets")
        .join("indexes")
        .join(format!("{}.json", idx_id));
    if !idx_path.is_file() {
        download_file(state, idx_url, &idx_path, false, idx_sha1).await?;
    }
    let text = fs::read_to_string(&idx_path).map_err(|e| e.to_string())?;
    let idx_json: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let Some(objects) = idx_json.get("objects").and_then(|v| v.as_object()) else {
        return Ok(());
    };

    let objects_dir = mc_dir.join("assets").join("objects");
    let mut missing: Vec<(String, PathBuf, String)> = Vec::new();
    let mut seen_hashes = HashSet::new();
    for (_key, obj) in objects {
        let hash = obj.get("hash").and_then(|v| v.as_str()).unwrap_or("");
        if hash.len() < 2 || !seen_hashes.insert(hash.to_string()) {
            continue;
        }
        let prefix = &hash[0..2];
        let dst = objects_dir.join(prefix).join(hash);
        if fs::metadata(&dst)
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
        {
            continue;
        }
        let url = format!("https://resources.download.minecraft.net/{}/{}", prefix, hash);
        missing.push((hash.to_string(), dst, url));
    }

    if missing.is_empty() {
        return Ok(());
    }
    let total = missing.len();
    state.push_log(
        inst_id,
        format!("[GreenPrism] Загрузка ассетов ({} файлов)...", total),
    );
    let done = Arc::new(AtomicUsize::new(0));
    stream::iter(missing)
        .map(|(hash, dst, url)| {
            let done_c = done.clone();
            async move {
                let _ = download_file(state, &url, &dst, false, &hash).await;
                let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                if d % 25 == 0 || d == total {
                    let pct = 0.65 + 0.30 * (d as f64 / total.max(1) as f64);
                    state.set_status(
                        &format!("Загрузка ресурсов ({}/{})...", d, total),
                        Some(pct),
                        Some(true),
                    );
                }
            }
        })
        .buffer_unordered(16)
        .collect::<Vec<()>>()
        .await;
    Ok(())
}

pub fn infer_jvm_component(mc_dir: &Path, target_version: &str, mc_version: &str) -> String {
    let read_comp = |vid: &str| -> Option<(String, Option<String>)> {
        let jp = mc_dir
            .join("versions")
            .join(vid)
            .join(format!("{}.json", vid));
        let text = fs::read_to_string(jp).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        let comp = v
            .pointer("/javaVersion/component")
            .and_then(|c| c.as_str())
            .map(|s| s.to_string());
        let parent = v
            .get("inheritsFrom")
            .and_then(|p| p.as_str())
            .map(|s| s.to_string());
        Some((comp.unwrap_or_default(), parent))
    };

    if let Some((comp, parent)) = read_comp(target_version) {
        if !comp.is_empty() {
            return comp;
        }
        if let Some(p) = parent {
            if let Some((pcomp, _)) = read_comp(&p) {
                if !pcomp.is_empty() {
                    return pcomp;
                }
            }
        }
    }

    let parts: Vec<u32> = mc_version
        .split('.')
        .take(3)
        .filter_map(|p| {
            let digits: String = p.chars().take_while(|c| c.is_ascii_digit()).collect();
            digits.parse().ok()
        })
        .collect();
    if let Some(&maj) = parts.first() {
        let minor = parts.get(1).copied().unwrap_or(0);
        let patch = parts.get(2).copied().unwrap_or(0);
        if maj >= 26 {
            return "java-runtime-epsilon".to_string();
        }
        if maj == 1 && (minor >= 21 || (minor == 20 && patch >= 5)) {
            return "java-runtime-delta".to_string();
        }
        if maj == 1 && minor >= 18 {
            return "java-runtime-gamma".to_string();
        }
        if maj == 1 && minor == 17 {
            return "java-runtime-alpha".to_string();
        }
    }
    "jre-legacy".to_string()
}

pub fn get_runtime_java_exe(mc_dir: &Path, component: &str, console: bool) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        if console {
            "java.exe"
        } else {
            "javaw.exe"
        }
    } else {
        "java"
    };
    let platform = if cfg!(windows) {
        "windows-x64"
    } else if cfg!(target_os = "macos") {
        "mac-os"
    } else {
        "linux"
    };
    let p = mc_dir
        .join("runtime")
        .join(component)
        .join(platform)
        .join(component)
        .join("bin")
        .join(exe_name);
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

pub async fn ensure_jvm_runtime(
    state: &AppState,
    mc_dir: &Path,
    target_version: &str,
    mc_version: &str,
    inst_id: &str,
) -> Option<PathBuf> {
    let comp = infer_jvm_component(mc_dir, target_version, mc_version);
    if let Some(exe) = get_runtime_java_exe(mc_dir, &comp, false) {
        return Some(exe);
    }

    state.set_status(
        &format!("Загрузка рантайма Java ({})...", comp),
        Some(0.85),
        Some(true),
    );
    state.push_log(inst_id, format!("[GreenPrism] Установка рантайма {}...", comp));

    let all_url = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
    let platform = if cfg!(windows) {
        "windows-x64"
    } else if cfg!(target_os = "macos") {
        "mac-os"
    } else {
        "linux"
    };

    let all_json: Value = match state
        .http
        .get(all_url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => match r.json().await {
            Ok(v) => v,
            Err(_) => return None,
        },
        _ => return None,
    };

    let manifest_url = all_json
        .pointer(&format!("/{}/{}/0/manifest/url", platform, comp))
        .and_then(|v| v.as_str())?
        .to_string();

    let manifest: Value = match state
        .http
        .get(&manifest_url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => match r.json().await {
            Ok(v) => v,
            Err(_) => return None,
        },
        _ => return None,
    };

    let base_dir = mc_dir.join("runtime").join(&comp).join(platform).join(&comp);
    let Some(files) = manifest.get("files").and_then(|v| v.as_object()) else {
        return None;
    };

    let mut tasks: Vec<(PathBuf, String, String)> = Vec::new();
    for (rel, entry) in files {
        let ftype = entry.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let Ok(dst) = safe_join(&base_dir, rel, false) else {
            continue;
        };
        if ftype == "directory" {
            let _ = fs::create_dir_all(&dst);
            continue;
        }
        if ftype == "file" {
            let Some(dl) = entry.pointer("/downloads/raw") else {
                continue;
            };
            let url = dl.get("url").and_then(|u| u.as_str()).unwrap_or("");
            let sha1 = dl.get("sha1").and_then(|s| s.as_str()).unwrap_or("");
            if !url.is_empty() && !dst.is_file() {
                tasks.push((dst, url.to_string(), sha1.to_string()));
            }
        }
    }

    let total = tasks.len().max(1);
    let done = Arc::new(AtomicUsize::new(0));
    stream::iter(tasks)
        .map(|(dst, url, sha1)| {
            let done_c = done.clone();
            let comp_c = comp.clone();
            async move {
                let _ = download_file(state, &url, &dst, false, &sha1).await;
                let d = done_c.fetch_add(1, Ordering::Relaxed) + 1;
                if d % 10 == 0 || d == total {
                    let pct = 0.85 + 0.14 * (d as f64 / total as f64);
                    state.set_status(
                        &format!("Установка {} ({}/{})...", comp_c, d, total),
                        Some(pct),
                        Some(true),
                    );
                }
            }
        })
        .buffer_unordered(12)
        .collect::<Vec<()>>()
        .await;

    get_runtime_java_exe(mc_dir, &comp, false)
}

pub async fn install_vanilla_version(
    state: &AppState,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
) -> Result<String, String> {
    let ver_str = mc_ver.trim();
    let _ = fs::create_dir_all(mc_dir);
    let jp = ensure_vanilla_version_json(state, ver_str, mc_dir, inst_id).await?;
    let text = fs::read_to_string(&jp).map_err(|e| e.to_string())?;
    let vjson: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;

    let vjar = mc_dir
        .join("versions")
        .join(ver_str)
        .join(format!("{}.jar", ver_str));
    if !fs::metadata(&vjar)
        .map(|m| m.is_file() && m.len() > 10 * 1024)
        .unwrap_or(false)
    {
        if let Some(url) = vjson
            .pointer("/downloads/client/url")
            .and_then(|v| v.as_str())
        {
            let sha1 = vjson
                .pointer("/downloads/client/sha1")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            state.set_status(
                &format!("Скачивание клиента Minecraft {}...", ver_str),
                Some(0.15),
                Some(true),
            );
            download_file(state, url, &vjar, true, sha1).await?;
        }
    }
    if !fs::metadata(&vjar)
        .map(|m| m.is_file() && m.len() > 10 * 1024)
        .unwrap_or(false)
    {
        return Err(format!("Не удалось скачать клиентский файл {}.jar", ver_str));
    }

    let libs = vjson
        .get("libraries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    download_maven_libraries(
        state,
        &libs,
        mc_dir,
        &[],
        inst_id,
        &format!("Библиотеки Minecraft {}", ver_str),
    )
    .await;

    extract_natives(&vjson, mc_dir, ver_str);
    download_assets(state, &vjson, mc_dir, inst_id).await?;

    mc_versions::mark_version_ok(mc_dir, ver_str);
    *state.installed_cache.write().unwrap() = (None, Vec::new());
    Ok(ver_str.to_string())
}

pub async fn install_fabric(
    state: &AppState,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
    loader_ver: Option<&str>,
) -> Result<String, String> {
    state.set_status(
        &format!("Подготовка базовой Minecraft {}...", mc_ver),
        Some(0.08),
        Some(true),
    );
    install_vanilla_version(state, mc_ver, mc_dir, inst_id).await?;

    let mut lv = loader_ver.unwrap_or("").trim().to_string();
    if lv.is_empty() {
        let url = format!("https://meta.fabricmc.net/v2/versions/loader/{}", mc_ver);
        if let Ok(r) = state.http.get(&url).timeout(Duration::from_secs(15)).send().await {
            if r.status().is_success() {
                if let Ok(llist) = r.json::<Vec<Value>>().await {
                    let pick = llist
                        .iter()
                        .find(|x| {
                            x.pointer("/loader/stable")
                                .and_then(|s| s.as_bool())
                                .unwrap_or(false)
                        })
                        .or_else(|| llist.first());
                    if let Some(p) = pick {
                        lv = p
                            .pointer("/loader/version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                    }
                }
            }
        }
    }
    if lv.is_empty() {
        return Err(format!(
            "Не удалось получить версию Fabric Loader для Minecraft {}",
            mc_ver
        ));
    }

    state.set_status(&format!("Загрузка профиля Fabric {}...", lv), Some(0.25), Some(true));
    state.push_log(
        inst_id,
        format!("[GreenPrism] Установка Fabric {} для Minecraft {}...", lv, mc_ver),
    );

    let prof_url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
        mc_ver, lv
    );
    let rp = state
        .http
        .get(&prof_url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !rp.status().is_success() {
        return Err(format!("Fabric Meta HTTP {}", rp.status()));
    }
    let mut profile: Value = rp.json().await.map_err(|e| e.to_string())?;
    if profile.get("mainClass").is_none() {
        return Err("Fabric Meta API вернул некорректный профиль".to_string());
    }
    let vid = profile
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("fabric-loader-{}-{}", lv, mc_ver));
    if profile.get("jar").is_none() {
        let parent = profile
            .get("inheritsFrom")
            .and_then(|v| v.as_str())
            .unwrap_or(mc_ver)
            .to_string();
        profile["jar"] = json!(parent);
    }

    let jp = mc_dir
        .join("versions")
        .join(&vid)
        .join(format!("{}.json", vid));
    write_json_atomic(&jp, &profile)?;

    let libs = profile
        .get("libraries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let (_ok, failed) = download_maven_libraries(
        state,
        &libs,
        mc_dir,
        &["https://maven.fabricmc.net/"],
        inst_id,
        &format!("Библиотеки Fabric {}", mc_ver),
    )
    .await;
    if !failed.is_empty() {
        mc_versions::cleanup_broken_version(mc_dir, &vid);
        return Err(format!(
            "Не удалось скачать библиотеки Fabric ({} шт.): {}",
            failed.len(),
            failed[0].0
        ));
    }
    mc_versions::mark_version_ok(mc_dir, &vid);
    state.push_log(inst_id, format!("[GreenPrism] Fabric {} успешно установлен!", vid));
    Ok(vid)
}

pub async fn install_quilt(
    state: &AppState,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
    loader_ver: Option<&str>,
) -> Result<String, String> {
    state.set_status(
        &format!("Подготовка базовой Minecraft {}...", mc_ver),
        Some(0.08),
        Some(true),
    );
    install_vanilla_version(state, mc_ver, mc_dir, inst_id).await?;

    let mut lv = loader_ver.unwrap_or("").trim().to_string();
    if lv.is_empty() {
        let url = format!("https://meta.quiltmc.org/v3/versions/loader/{}", mc_ver);
        if let Ok(r) = state.http.get(&url).timeout(Duration::from_secs(15)).send().await {
            if r.status().is_success() {
                if let Ok(llist) = r.json::<Vec<Value>>().await {
                    let mut cands: Vec<String> = llist
                        .iter()
                        .filter_map(|x| {
                            x.pointer("/loader/version")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string())
                        })
                        .collect();
                    cands.sort_by(|a, b| parse_ver_tuple(b).cmp(&parse_ver_tuple(a)));
                    if let Some(best) = cands.into_iter().next() {
                        lv = best;
                    }
                }
            }
        }
    }
    if lv.is_empty() {
        lv = "0.28.1".to_string();
    }

    state.set_status(&format!("Загрузка профиля Quilt {}...", lv), Some(0.25), Some(true));
    state.push_log(
        inst_id,
        format!("[GreenPrism] Установка Quilt {} для Minecraft {}...", lv, mc_ver),
    );

    let prof_url = format!(
        "https://meta.quiltmc.org/v3/versions/loader/{}/{}/profile/json",
        mc_ver, lv
    );
    let rp = state
        .http
        .get(&prof_url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !rp.status().is_success() {
        return Err(format!("Quilt Meta HTTP {}", rp.status()));
    }
    let mut profile: Value = rp.json().await.map_err(|e| e.to_string())?;
    if profile.get("mainClass").is_none() {
        return Err("Quilt Meta API вернул некорректный профиль".to_string());
    }
    let vid = profile
        .get("id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("quilt-loader-{}-{}", lv, mc_ver));
    if profile.get("jar").is_none() {
        let parent = profile
            .get("inheritsFrom")
            .and_then(|v| v.as_str())
            .unwrap_or(mc_ver)
            .to_string();
        profile["jar"] = json!(parent);
    }

    let jp = mc_dir
        .join("versions")
        .join(&vid)
        .join(format!("{}.json", vid));
    write_json_atomic(&jp, &profile)?;

    let libs = profile
        .get("libraries")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let (_ok, failed) = download_maven_libraries(
        state,
        &libs,
        mc_dir,
        &[
            "https://maven.quiltmc.org/repository/release/",
            "https://maven.fabricmc.net/",
        ],
        inst_id,
        &format!("Библиотеки Quilt {}", mc_ver),
    )
    .await;
    if !failed.is_empty() {
        mc_versions::cleanup_broken_version(mc_dir, &vid);
        return Err(format!(
            "Не удалось скачать библиотеки Quilt ({} шт.): {}",
            failed.len(),
            failed[0].0
        ));
    }
    mc_versions::mark_version_ok(mc_dir, &vid);
    state.push_log(inst_id, format!("[GreenPrism] Quilt {} успешно установлен!", vid));
    Ok(vid)
}

async fn resolve_console_java(state: &AppState, mc_dir: &Path, mc_ver: &str, inst_id: &str) -> Result<PathBuf, String> {
    let cfg_java = state
        .config
        .read()
        .unwrap()
        .get("java_path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .trim_matches('"')
        .to_string();
    let mut exe: Option<PathBuf> = if !cfg_java.is_empty() && Path::new(&cfg_java).is_file() {
        Some(PathBuf::from(cfg_java))
    } else {
        None
    };
    if exe.is_none() {
        exe = ensure_jvm_runtime(state, mc_dir, mc_ver, mc_ver, inst_id).await;
    }
    if exe.is_none() {
        exe = which::which("java").ok().or_else(|| which::which("javaw").ok());
    }
    let mut java_exe =
        exe.ok_or_else(|| "Не найдена Java для запуска установщика загрузчика.".to_string())?;
    if cfg!(windows) {
        let s = java_exe.to_string_lossy().to_string();
        if s.to_lowercase().ends_with("javaw.exe") {
            let cand = PathBuf::from(format!("{}java.exe", &s[..s.len() - 9]));
            if cand.is_file() {
                java_exe = cand;
            }
        }
    }
    Ok(java_exe)
}

async fn run_java_installer(
    state: &AppState,
    installer_url: &str,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
    loader_label: &str,
    extra_repos: &[&str],
    initial_id: String,
) -> Result<String, String> {
    install_vanilla_version(state, mc_ver, mc_dir, inst_id).await?;
    let java_exe = resolve_console_java(state, mc_dir, mc_ver, inst_id).await?;

    let lp_path = mc_dir.join("launcher_profiles.json");
    if !lp_path.is_file() {
        let _ = fs::write(&lp_path, r#"{"profiles":{}}"#);
    }

    let tmp_jar = std::env::temp_dir().join(format!(
        "gp_inst_{}.jar",
        uuid::Uuid::new_v4().simple()
    ));
    state.set_status(&format!("Скачивание {}...", loader_label), Some(0.16), Some(true));
    state.push_log(inst_id, format!("[GreenPrism] Скачиваю установщик {}...", loader_label));
    download_file(state, installer_url, &tmp_jar, true, "").await?;

    // Extract bundled maven/ files & read pre-download libraries
    let tj = tmp_jar.clone();
    let md = mc_dir.to_path_buf();
    let mut installed_id = initial_id;
    let (pre_libs, mojang_maps_rel, parsed_id) = tokio::task::spawn_blocking(move || {
        let mut libs: Vec<Value> = Vec::new();
        let mut maps_rel = String::new();
        let mut vid_opt: Option<String> = None;
        if let Ok(f) = File::open(&tj) {
            if let Ok(mut zf) = ZipArchive::new(f) {
                let libs_root = md.join("libraries");
                for i in 0..zf.len() {
                    if let Ok(mut e) = zf.by_index(i) {
                        let zname = e.name().replace('\\', "/");
                        if let Some(rel) = zname.strip_prefix("maven/") {
                            if !zname.ends_with('/') {
                                if let Ok(dst) = safe_join(&libs_root, rel, false) {
                                    if !dst.is_file() {
                                        if let Some(p) = dst.parent() {
                                            let _ = fs::create_dir_all(p);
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
                if let Ok(mut e) = zf.by_name("install_profile.json") {
                    let mut txt = String::new();
                    if e.read_to_string(&mut txt).is_ok() {
                        if let Ok(ip) = serde_json::from_str::<Value>(&txt) {
                            if let Some(arr) = ip.get("libraries").and_then(|v| v.as_array()) {
                                libs.extend(arr.iter().cloned());
                            }
                            if let Some(mm) = ip.pointer("/data/MOJANG_MAPS/client").and_then(|v| v.as_str()) {
                                maps_rel = maven_coord_to_relpath(mm);
                            }
                            if let Some(v) = ip.get("version").and_then(|v| v.as_str()) {
                                vid_opt = Some(v.to_string());
                            }
                        }
                    }
                }
                if let Ok(mut e) = zf.by_name("version.json") {
                    let mut txt = String::new();
                    if e.read_to_string(&mut txt).is_ok() {
                        if let Ok(vj) = serde_json::from_str::<Value>(&txt) {
                            if let Some(arr) = vj.get("libraries").and_then(|v| v.as_array()) {
                                libs.extend(arr.iter().cloned());
                            }
                            if let Some(v) = vj.get("id").and_then(|v| v.as_str()) {
                                vid_opt = Some(v.to_string());
                            }
                        }
                    }
                }
            }
        }
        (libs, maps_rel, vid_opt)
    })
    .await
    .unwrap_or_default();

    if let Some(pid) = parsed_id {
        installed_id = pid;
    }

    if !mojang_maps_rel.is_empty() {
        let maps_dst = mc_dir
            .join("libraries")
            .join(mojang_maps_rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !fs::metadata(&maps_dst).map(|m| m.len() > 1024).unwrap_or(false) {
            let vjp = mc_dir
                .join("versions")
                .join(mc_ver)
                .join(format!("{}.json", mc_ver));
            if let Ok(txt) = fs::read_to_string(&vjp) {
                if let Ok(vd) = serde_json::from_str::<Value>(&txt) {
                    if let Some(url) = vd
                        .pointer("/downloads/client_mappings/url")
                        .and_then(|v| v.as_str())
                    {
                        let _ = download_file(state, url, &maps_dst, false, "").await;
                    }
                }
            }
        }
    }

    if !pre_libs.is_empty() {
        download_maven_libraries(
            state,
            &pre_libs,
            mc_dir,
            extra_repos,
            inst_id,
            &format!("Библиотеки {}", loader_label),
        )
        .await;
    }

    mc_versions::cleanup_broken_version(mc_dir, &installed_id);
    state.set_status(&format!("Патчинг клиента {} (~20 сек)...", loader_label), Some(0.72), Some(true));
    state.push_log(
        inst_id,
        format!("[GreenPrism] Запуск установщика {} в {}...", loader_label, mc_dir.display()),
    );

    let mc_dir_s = mc_dir.to_string_lossy().to_string();
    let tj_s = tmp_jar.to_string_lossy().to_string();
    let je = java_exe.clone();
    let mc_dir_c = mc_dir.to_path_buf();
    let run_res = tokio::task::spawn_blocking(move || {
        let mut cmd = Command::new(&je);
        clean_java_cmd(&mut cmd);
        for arg in build_java_proxy_args() {
            cmd.arg(arg);
        }
        cmd.args(["-jar", &tj_s, "--installClient", &mc_dir_s]);
        cmd.current_dir(&mc_dir_c);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd.output()
    })
    .await;

    let _ = fs::remove_file(&tmp_jar);

    let out = match run_res {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Err(format!("Ошибка запуска установщика: {}", e)),
        Err(e) => return Err(e.to_string()),
    };

    if !out.status.success() {
        let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
        combined.push_str(&String::from_utf8_lossy(&out.stderr));
        let tail: String = combined
            .chars()
            .rev()
            .take(1800)
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        state.push_log(inst_id, format!("[{} Installer]\n{}", loader_label, tail));
        mc_versions::cleanup_broken_version(mc_dir, &installed_id);
        return Err(format!(
            "Установщик {} завершился с кодом {}",
            loader_label,
            out.status.code().unwrap_or(-1)
        ));
    }

    let final_jp = mc_dir
        .join("versions")
        .join(&installed_id)
        .join(format!("{}.json", installed_id));
    if final_jp.is_file() {
        if let Ok(txt) = fs::read_to_string(&final_jp) {
            if let Ok(mut fj) = serde_json::from_str::<Value>(&txt) {
                if fj.get("jar").is_none() {
                    let parent = fj
                        .get("inheritsFrom")
                        .and_then(|v| v.as_str())
                        .unwrap_or(mc_ver)
                        .to_string();
                    fj["jar"] = json!(parent);
                    let _ = write_json_atomic(&final_jp, &fj);
                }
                if let Some(libs) = fj.get("libraries").and_then(|v| v.as_array()) {
                    download_maven_libraries(
                        state,
                        libs,
                        mc_dir,
                        extra_repos,
                        inst_id,
                        &format!("Проверка библиотек {}", loader_label),
                    )
                    .await;
                }
            }
        }
        mc_versions::mark_version_ok(mc_dir, &installed_id);
        state.push_log(
            inst_id,
            format!("[GreenPrism] {} успешно установлен!", loader_label),
        );
        return Ok(installed_id);
    }

    Err(format!(
        "После установки не найден профиль {} ({})",
        loader_label, installed_id
    ))
}

pub async fn install_neoforge(
    state: &AppState,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
    nf_ver: Option<&str>,
) -> Result<String, String> {
    let mut ver = nf_ver.unwrap_or("").trim().to_string();
    if ver.is_empty() {
        let mut builds = mc_versions::list_neoforge_builds(state, false).await;
        if builds.is_empty() {
            builds = mc_versions::list_neoforge_builds(state, true).await;
        }
        let mut matching: Vec<String> = builds
            .iter()
            .filter(|b| neoforge_ver_to_mc(b) == mc_ver)
            .cloned()
            .collect();
        if matching.is_empty() {
            let prefixes = mc_to_neoforge_prefixes(mc_ver);
            matching = builds
                .into_iter()
                .filter(|b| prefixes.iter().any(|p| b.starts_with(p)))
                .collect();
        }
        let stable: Vec<String> = matching
            .iter()
            .filter(|b| {
                let l = b.to_lowercase();
                !l.contains("beta") && !l.contains("alpha")
            })
            .cloned()
            .collect();
        let mut pool = if stable.is_empty() { matching } else { stable };
        pool.sort_by(|a, b| parse_ver_tuple(b).cmp(&parse_ver_tuple(a)));
        ver = pool
            .into_iter()
            .next()
            .ok_or_else(|| format!("NeoForge не найден для Minecraft {}", mc_ver))?;
    }
    let url = format!(
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{}/neoforge-{}-installer.jar",
        ver, ver
    );
    let initial_id = format!("neoforge-{}", ver);
    run_java_installer(
        state,
        &url,
        mc_ver,
        mc_dir,
        inst_id,
        &format!("NeoForge {}", ver),
        &[
            "https://maven.neoforged.net/releases/",
            "https://maven.minecraftforge.net/",
        ],
        initial_id,
    )
    .await
}

pub async fn install_forge(
    state: &AppState,
    mc_ver: &str,
    mc_dir: &Path,
    inst_id: &str,
    forge_ver: Option<&str>,
) -> Result<String, String> {
    let mut full_fv = forge_ver.unwrap_or("").trim().to_string();
    if !full_fv.is_empty() && !full_fv.contains('-') {
        full_fv = format!("{}-{}", mc_ver, full_fv);
    }
    if full_fv.is_empty() {
        let all = mc_versions::list_forge_builds(state, false).await;
        let mut matching: Vec<String> = all
            .into_iter()
            .filter(|fv| fv.split('-').next() == Some(mc_ver))
            .collect();
        matching.sort_by(|a, b| {
            let va = a.split_once('-').map(|x| x.1).unwrap_or(a);
            let vb = b.split_once('-').map(|x| x.1).unwrap_or(b);
            parse_ver_tuple(vb).cmp(&parse_ver_tuple(va))
        });
        full_fv = matching
            .into_iter()
            .next()
            .ok_or_else(|| format!("Forge не найден для Minecraft {}", mc_ver))?;
    }
    let short_fv = full_fv
        .split_once('-')
        .map(|x| x.1)
        .unwrap_or(&full_fv)
        .to_string();
    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{}/forge-{}-installer.jar",
        full_fv, full_fv
    );
    let initial_id = format!("{}-forge-{}", mc_ver, short_fv);
    run_java_installer(
        state,
        &url,
        mc_ver,
        mc_dir,
        inst_id,
        &format!("Forge {}", full_fv),
        &["https://maven.minecraftforge.net/"],
        initial_id,
    )
    .await
}
