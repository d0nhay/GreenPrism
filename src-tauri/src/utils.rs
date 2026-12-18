use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use futures_util::StreamExt;
use regex::Regex;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use sha2::Sha512;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;
use tokio::io::AsyncWriteExt;
use zip::ZipArchive;

use crate::state::AppState;

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn val_to_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

pub fn safe_join(base_dir: &Path, rel_path: &str, allow_base: bool) -> Result<PathBuf, String> {
    let cleaned = rel_path.replace('\\', "/");
    let cleaned = cleaned.trim_start_matches('/');
    let rel = Path::new(cleaned);
    let mut joined = base_dir.to_path_buf();
    let mut has_part = false;
    for comp in rel.components() {
        match comp {
            Component::Normal(p) => {
                joined.push(p);
                has_part = true;
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Unsafe path: {}", rel_path));
            }
        }
    }
    if !allow_base && !has_part {
        return Err(format!("Unsafe path (matches base): {}", rel_path));
    }
    Ok(joined)
}

pub fn is_safe_single_name(name: &str) -> bool {
    let s = name.trim();
    !s.is_empty() && !s.contains('/') && !s.contains('\\') && s != "." && s != ".."
}

pub fn write_atomic_bytes(dst: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_name = format!(
        "{}.{}.tmp",
        dst.file_name().and_then(|s| s.to_str()).unwrap_or("file"),
        uuid::Uuid::new_v4().simple()
    );
    let tmp = dst.with_file_name(tmp_name);
    {
        let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(data).map_err(|e| e.to_string())?;
        f.flush().map_err(|e| e.to_string())?;
    }
    if let Err(e) = replace_file(&tmp, dst) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

pub fn write_json_atomic(dst: &Path, data: &Value) -> Result<(), String> {
    let s = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    write_atomic_bytes(dst, s.as_bytes())
}

pub fn replace_file(src: &Path, dst: &Path) -> Result<(), String> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // On Windows rename fails if dst already exists
    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    fs::rename(src, dst).map_err(|e| e.to_string())
}

pub fn file_sha1(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn file_hashes(path: &Path) -> Result<(String, String), String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut h1 = Sha1::new();
    let mut h512 = Sha512::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h1.update(&buf[..n]);
        h512.update(&buf[..n]);
    }
    Ok((hex::encode(h1.finalize()), hex::encode(h512.finalize())))
}

pub fn sniff_image_mime(raw: &[u8]) -> Option<&'static str> {
    if raw.len() >= 8 && raw.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if raw.len() >= 3 && raw.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if raw.len() >= 6 && (raw.starts_with(b"GIF87a") || raw.starts_with(b"GIF89a")) {
        Some("image/gif")
    } else if raw.len() >= 12 && &raw[0..4] == b"RIFF" && &raw[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub fn image_bytes_to_data_uri(raw: &[u8], max_bytes: usize) -> String {
    if raw.is_empty() || raw.len() > max_bytes {
        return String::new();
    }
    let Some(mime) = sniff_image_mime(raw) else {
        return String::new();
    };
    format!("data:{};base64,{}", mime, B64.encode(raw))
}

pub fn image_file_to_data_uri(path: &Path, max_bytes: usize) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return String::new();
    };
    if !meta.is_file() || meta.len() == 0 || meta.len() as usize > max_bytes {
        return String::new();
    }
    let Ok(raw) = fs::read(path) else {
        return String::new();
    };
    image_bytes_to_data_uri(&raw, max_bytes)
}

pub fn format_mc_uuid(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if clean.len() == 32 {
        format!(
            "{}-{}-{}-{}-{}",
            &clean[0..8],
            &clean[8..12],
            &clean[12..16],
            &clean[16..20],
            &clean[20..32]
        )
    } else {
        raw.trim().to_string()
    }
}

pub fn offline_uuid(username: &str) -> String {
    let name = format!("OfflinePlayer:{}", username);
    uuid::Uuid::new_v3(&uuid::Uuid::NAMESPACE_DNS, name.as_bytes()).to_string()
}

pub fn supports_quick_play(version_str: &str) -> bool {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\d+").unwrap());
    let nums: Vec<u32> = re
        .find_iter(version_str)
        .filter_map(|m| m.as_str().parse().ok())
        .collect();
    if nums.is_empty() {
        return true;
    }
    if nums[0] >= 2 {
        return true;
    }
    if nums[0] == 1 && nums.len() >= 2 && nums[1] >= 20 {
        return true;
    }
    false
}

pub fn neoforge_ver_to_mc(nf_ver: &str) -> String {
    let s = nf_ver.trim();
    if s.is_empty() || s.starts_with("0.") {
        return String::new();
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^(\d+)\.(\d+)\.(\d+)(?:\.(\d+))?").unwrap());
    let Some(caps) = re.captures(s) else {
        return String::new();
    };
    let g1 = &caps[1];
    let g2 = &caps[2];
    let g3 = &caps[3];
    let g4 = caps.get(4).map(|m| m.as_str());
    let maj: u32 = g1.parse().unwrap_or(0);
    if maj >= 26 {
        if g4.is_some() {
            if g3.parse::<u32>().unwrap_or(0) != 0 {
                return format!("{}.{}.{}", g1, g2, g3);
            }
            return format!("{}.{}", g1, g2);
        }
        return format!("{}.{}", g1, g2);
    }
    if (20..=25).contains(&maj) {
        if g2.parse::<u32>().unwrap_or(0) == 0 {
            return format!("1.{}", g1);
        }
        return format!("1.{}.{}", g1, g2);
    }
    String::new()
}

pub fn mc_to_neoforge_prefixes(mc_ver: &str) -> Vec<String> {
    let s = mc_ver.trim();
    static RE1: OnceLock<Regex> = OnceLock::new();
    static RE2: OnceLock<Regex> = OnceLock::new();
    let re1 = RE1.get_or_init(|| Regex::new(r"^1\.(\d+)(?:\.(\d+))?$").unwrap());
    if let Some(c) = re1.captures(s) {
        let minor: u32 = c[1].parse().unwrap_or(0);
        let patch: u32 = c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        return vec![format!("{}.{}.", minor, patch)];
    }
    let re2 = RE2.get_or_init(|| Regex::new(r"^(\d+)\.(\d+)(?:\.(\d+))?$").unwrap());
    if let Some(c) = re2.captures(s) {
        let maj: u32 = c[1].parse().unwrap_or(0);
        if maj >= 26 {
            if let Some(p) = c.get(3) {
                return vec![format!("{}.{}.{}.", &c[1], &c[2], p.as_str())];
            }
            return vec![
                format!("{}.{}.0.", &c[1], &c[2]),
                format!("{}.{}.", &c[1], &c[2]),
            ];
        }
    }
    vec![]
}

pub fn parse_ver_tuple(ver_str: &str) -> (Vec<u32>, u8, Vec<u32>, String) {
    let s = ver_str.trim();
    static RE_PRE: OnceLock<Regex> = OnceLock::new();
    static RE_NUM: OnceLock<Regex> = OnceLock::new();
    let re_pre = RE_PRE.get_or_init(|| {
        Regex::new(r"(?i)(?:[-._+]?(?:pre|rc|alpha|beta|snapshot)\b|\d+w\d+)").unwrap()
    });
    let re_num = RE_NUM.get_or_init(|| Regex::new(r"\d+").unwrap());

    let (main_part, pre_part, is_stable_flag) = if let Some(m) = re_pre.find(s) {
        (&s[..m.start()], &s[m.start()..], 0u8)
    } else {
        (s, "", 1u8)
    };
    let nums: Vec<u32> = re_num
        .find_iter(main_part)
        .filter_map(|m| m.as_str().parse().ok())
        .collect();
    let pre_nums: Vec<u32> = re_num
        .find_iter(pre_part)
        .filter_map(|m| m.as_str().parse().ok())
        .collect();
    (nums, is_stable_flag, pre_nums, pre_part.to_lowercase())
}

pub fn sort_mc_versions(
    versions: Vec<String>,
    mc_order_map: &HashMap<String, usize>,
    only_manifest: bool,
) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut uniq = Vec::new();
    for v in versions {
        let s = v.trim().to_string();
        if s.is_empty() || !seen.insert(s.clone()) {
            continue;
        }
        if only_manifest && !mc_order_map.is_empty() && !mc_order_map.contains_key(&s) {
            continue;
        }
        uniq.push(s);
    }
    uniq.sort_by(|a, b| {
        let ka = parse_ver_tuple(a);
        let kb = parse_ver_tuple(b);
        kb.cmp(&ka).then_with(|| {
            let oa = mc_order_map.get(a).copied().unwrap_or(usize::MAX);
            let ob = mc_order_map.get(b).copied().unwrap_or(usize::MAX);
            oa.cmp(&ob)
        })
    });
    uniq
}

pub fn maven_coord_to_relpath(coord: &str) -> String {
    let mut s = coord.trim();
    if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 {
        s = s[1..s.len() - 1].trim();
    }
    if s.is_empty() {
        return String::new();
    }
    let mut ext = "jar";
    if let Some((left, right)) = s.rsplit_once('@') {
        s = left;
        let r = right.trim();
        if !r.is_empty() {
            ext = r;
        }
    }
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 3 {
        return String::new();
    }
    let group = parts[0].trim();
    let artifact = parts[1].trim();
    let version = parts[2].trim();
    let classifier = parts.get(3).map(|p| p.trim()).unwrap_or("");
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return String::new();
    }
    let fname = if classifier.is_empty() {
        format!("{}-{}.{}", artifact, version, ext)
    } else {
        format!("{}-{}-{}.{}", artifact, version, classifier, ext)
    };
    format!(
        "{}/{}/{}/{}",
        group.replace('.', "/"),
        artifact,
        version,
        fname
    )
}

pub fn lib_rules_allow_current_os(lib: &Value) -> bool {
    let Some(rules) = lib.get("rules").and_then(|r| r.as_array()) else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let cur_os = if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };
    let cur_arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86"
    };
    let mut allowed = false;
    for rule in rules {
        let action = rule
            .get("action")
            .and_then(|a| a.as_str())
            .unwrap_or("allow");
        let mut matched = true;
        if let Some(os_info) = rule.get("os").and_then(|o| o.as_object()) {
            if let Some(name) = os_info.get("name").and_then(|n| n.as_str()) {
                if name != cur_os {
                    matched = false;
                }
            }
            if let Some(arch) = os_info.get("arch").and_then(|a| a.as_str()) {
                if arch == "x86" && cur_arch != "x86" {
                    matched = false;
                }
                if (arch == "x64" || arch == "x86_64") && cur_arch != "x86_64" {
                    matched = false;
                }
                if (arch == "arm64" || arch == "aarch64") && cur_arch != "arm64" {
                    matched = false;
                }
            }
        }
        if matched {
            allowed = action == "allow";
        }
    }
    allowed
}

pub fn clean_java_cmd(cmd: &mut std::process::Command) {
    for k in [
        "ALL_PROXY",
        "SOCKS_PROXY",
        "SOCKS5_PROXY",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "FTP_PROXY",
        "all_proxy",
        "socks_proxy",
        "socks5_proxy",
        "http_proxy",
        "https_proxy",
        "ftp_proxy",
    ] {
        cmd.env_remove(k);
    }
    for opt_key in ["_JAVA_OPTIONS", "JAVA_TOOL_OPTIONS"] {
        if let Ok(val) = std::env::var(opt_key) {
            let low = val.to_lowercase();
            if low.contains("proxy") || low.contains("usesystemproxies") {
                static RE: OnceLock<Regex> = OnceLock::new();
                let re = RE.get_or_init(|| {
                    Regex::new(r"-D(?:java\.net\.useSystemProxies|socksProxy\w+|https?\.proxy\w+)=\S*")
                        .unwrap()
                });
                let cleaned = re.replace_all(&val, "").trim().to_string();
                if cleaned.is_empty() {
                    cmd.env_remove(opt_key);
                } else {
                    cmd.env(opt_key, cleaned);
                }
            }
        }
    }
}

pub fn build_java_proxy_args() -> Vec<String> {
    vec![
        "-Djava.net.useSystemProxies=false".to_string(),
        "-Djava.net.preferIPv4Stack=true".to_string(),
        "-DsocksProxyHost=".to_string(),
        "-Dhttp.proxyHost=".to_string(),
        "-Dhttps.proxyHost=".to_string(),
    ]
}

fn read_zip_entry_bytes<R: Read + std::io::Seek>(
    zf: &mut ZipArchive<R>,
    name: &str,
    max_bytes: usize,
) -> Option<Vec<u8>> {
    let mut entry = zf.by_name(name).ok()?;
    if entry.size() > max_bytes as u64 {
        return None;
    }
    let mut buf = Vec::new();
    entry.read_to_end(&mut buf).ok()?;
    Some(buf)
}

fn read_zip_icon<R: Read + std::io::Seek>(
    zf: &mut ZipArchive<R>,
    candidates: &[String],
) -> String {
    let names: Vec<String> = (0..zf.len())
        .filter_map(|i| zf.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();
    for cand in candidates {
        let clean = cand.replace('\\', "/").trim_start_matches('/').to_string();
        if clean.is_empty() {
            continue;
        }
        let target = names
            .iter()
            .find(|n| n.eq_ignore_ascii_case(&clean))
            .cloned();
        if let Some(t) = target {
            if let Some(raw) = read_zip_entry_bytes(zf, &t, 600 * 1024) {
                let uri = image_bytes_to_data_uri(&raw, 600 * 1024);
                if !uri.is_empty() {
                    return uri;
                }
            }
        }
    }
    String::new()
}

pub fn extract_jar_metadata(full_path: &Path) -> Value {
    let mut meta = json!({
        "name": "",
        "version": "",
        "description": "",
        "icon": ""
    });
    let Ok(f) = File::open(full_path) else {
        return meta;
    };
    let Ok(mut zf) = ZipArchive::new(f) else {
        return meta;
    };

    // 1. fabric.mod.json
    if let Some(raw) = read_zip_entry_bytes(&mut zf, "fabric.mod.json", 512 * 1024) {
        if let Ok(text) = String::from_utf8(raw) {
            let cleaned = text.trim_start_matches('\u{feff}');
            if let Ok(v) = serde_json::from_str::<Value>(cleaned) {
                let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let ver = v.get("version").and_then(|x| x.as_str()).unwrap_or("");
                let desc = v.get("description").and_then(|x| x.as_str()).unwrap_or("");
                let mut icon_cands = Vec::new();
                if let Some(ic) = v.get("icon") {
                    if let Some(s) = ic.as_str() {
                        icon_cands.push(s.to_string());
                    } else if let Some(map) = ic.as_object() {
                        for k in ["128", "64", "256", "32", "16"] {
                            if let Some(s) = map.get(k).and_then(|x| x.as_str()) {
                                icon_cands.push(s.to_string());
                            }
                        }
                        for (_, val) in map {
                            if let Some(s) = val.as_str() {
                                icon_cands.push(s.to_string());
                            }
                        }
                    }
                }
                let icon = read_zip_icon(&mut zf, &icon_cands);
                meta = json!({
                    "name": name,
                    "version": ver,
                    "description": desc,
                    "icon": icon
                });
                return meta;
            }
        }
    }

    // 2. quilt.mod.json
    if let Some(raw) = read_zip_entry_bytes(&mut zf, "quilt.mod.json", 512 * 1024) {
        if let Ok(text) = String::from_utf8(raw) {
            if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                let ql = v.get("quilt_loader").unwrap_or(&v);
                let md = ql.get("metadata").unwrap_or(&v);
                let name = md.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let ver = ql.get("version").and_then(|x| x.as_str()).unwrap_or("");
                let desc = md.get("description").and_then(|x| x.as_str()).unwrap_or("");
                let mut icon_cands = Vec::new();
                if let Some(ic) = md.get("icon") {
                    if let Some(s) = ic.as_str() {
                        icon_cands.push(s.to_string());
                    }
                }
                let icon = read_zip_icon(&mut zf, &icon_cands);
                meta = json!({
                    "name": name,
                    "version": ver,
                    "description": desc,
                    "icon": icon
                });
                return meta;
            }
        }
    }

    // 3. META-INF/neoforge.mods.toml / META-INF/mods.toml
    for toml_name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(raw) = read_zip_entry_bytes(&mut zf, toml_name, 512 * 1024) {
            let text = String::from_utf8_lossy(&raw);
            if let Ok(val) = toml::from_str::<toml::Value>(&text) {
                if let Some(first) = val
                    .get("mods")
                    .and_then(|m| m.as_array())
                    .and_then(|a| a.first())
                {
                    let name = first
                        .get("displayName")
                        .and_then(|x| x.as_str())
                        .or_else(|| first.get("modId").and_then(|x| x.as_str()))
                        .unwrap_or("");
                    let ver = first
                        .get("version")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .replace("${file.jarVersion}", "");
                    let desc = first
                        .get("description")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let mut icon_cands = Vec::new();
                    if let Some(lf) = first
                        .get("logoFile")
                        .and_then(|x| x.as_str())
                        .or_else(|| val.get("logoFile").and_then(|x| x.as_str()))
                    {
                        icon_cands.push(lf.to_string());
                    }
                    let icon = read_zip_icon(&mut zf, &icon_cands);
                    meta = json!({
                        "name": name,
                        "version": ver,
                        "description": desc,
                        "icon": icon
                    });
                    return meta;
                }
            }
        }
    }

    // 4. mcmod.info
    if let Some(raw) = read_zip_entry_bytes(&mut zf, "mcmod.info", 256 * 1024) {
        let text = String::from_utf8_lossy(&raw);
        if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
            let first = if let Some(arr) = v.as_array() {
                arr.first()
            } else {
                v.get("modList")
                    .and_then(|m| m.as_array())
                    .and_then(|a| a.first())
            };
            if let Some(obj) = first {
                let name = obj.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let ver = obj.get("version").and_then(|x| x.as_str()).unwrap_or("");
                let desc = obj.get("description").and_then(|x| x.as_str()).unwrap_or("");
                let mut icon_cands = Vec::new();
                if let Some(lf) = obj.get("logoFile").and_then(|x| x.as_str()) {
                    icon_cands.push(lf.to_string());
                }
                let icon = read_zip_icon(&mut zf, &icon_cands);
                meta = json!({
                    "name": name,
                    "version": ver,
                    "description": desc,
                    "icon": icon
                });
                return meta;
            }
        }
    }

    meta
}

pub fn extract_pack_metadata(full_path: &Path) -> Value {
    let mut desc = String::new();
    let mut icon = String::new();
    static RE_FMT: OnceLock<Regex> = OnceLock::new();
    let re_fmt = RE_FMT.get_or_init(|| Regex::new(r"§.").unwrap());

    if full_path.is_dir() {
        let mcmeta = full_path.join("pack.mcmeta");
        if let Ok(text) = fs::read_to_string(mcmeta) {
            if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                if let Some(d) = v.pointer("/pack/description").and_then(|x| x.as_str()) {
                    desc = re_fmt.replace_all(d, "").trim().to_string();
                }
            }
        }
        let icon_p = full_path.join("pack.png");
        if icon_p.is_file() {
            icon = image_file_to_data_uri(&icon_p, 600 * 1024);
        }
    } else if let Ok(f) = File::open(full_path) {
        if let Ok(mut zf) = ZipArchive::new(f) {
            if let Some(raw) = read_zip_entry_bytes(&mut zf, "pack.mcmeta", 128 * 1024) {
                let text = String::from_utf8_lossy(&raw);
                if let Ok(v) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
                    if let Some(d) = v.pointer("/pack/description").and_then(|x| x.as_str()) {
                        desc = re_fmt.replace_all(d, "").trim().to_string();
                    }
                }
            }
            icon = read_zip_icon(&mut zf, &["pack.png".to_string()]);
        }
    }
    json!({
        "name": "",
        "version": "",
        "description": desc,
        "icon": icon
    })
}

pub async fn download_file(
    state: &AppState,
    url: &str,
    dst_path: &Path,
    emit_telemetry: bool,
    expected_sha1: &str,
) -> Result<(), String> {
    if let Some(parent) = dst_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_name = format!(
        "{}.{}.part",
        dst_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("dl"),
        uuid::Uuid::new_v4().simple()
    );
    let tmp_path = dst_path.with_file_name(tmp_name);

    let res = async {
        let resp = state
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Network error downloading {}: {}", url, e))?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {} for {}", resp.status(), url));
        }
        let total = resp.content_length().unwrap_or(0);
        let mut file = tokio::fs::File::create(&tmp_path)
            .await
            .map_err(|e| e.to_string())?;
        let mut stream = resp.bytes_stream();
        let mut downloaded: u64 = 0;
        let t0 = Instant::now();
        let mut last_emit = Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| e.to_string())?;
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            downloaded += chunk.len() as u64;

            if emit_telemetry && last_emit.elapsed().as_millis() >= 250 {
                last_emit = Instant::now();
                let elapsed = t0.elapsed().as_secs_f64().max(0.05);
                let speed_mb = (downloaded as f64 / (1024.0 * 1024.0)) / elapsed;
                state.emit_dl_speed(&format!("⚡ {:.1} МБ/с", speed_mb));
                if total > 0 {
                    let pct = (downloaded as f64 / total as f64) * 100.0;
                    let st = state.last_status.read().unwrap().clone();
                    state.emit_event(
                        "status",
                        json!({ "text": st, "progress": (pct * 10.0).round() / 10.0, "active": true }),
                    );
                }
            }
        }
        file.flush().await.map_err(|e| e.to_string())?;
        drop(file);

        let exp = expected_sha1.trim().to_lowercase();
        if !exp.is_empty() {
            let actual = file_sha1(&tmp_path)?.to_lowercase();
            if actual != exp {
                return Err(format!(
                    "SHA-1 mismatch for {} (expected {}, got {})",
                    dst_path.display(),
                    exp,
                    actual
                ));
            }
        }
        replace_file(&tmp_path, dst_path)?;
        Ok::<(), String>(())
    }
    .await;

    if emit_telemetry {
        state.emit_dl_speed("");
    }
    if res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }
    res
}

pub fn copy_image_to_clipboard(filepath: &Path) -> bool {
    if !filepath.is_file() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let abs = fs::canonicalize(filepath).unwrap_or_else(|_| filepath.to_path_buf());
        let abs_str = abs
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             Add-Type -AssemblyName System.Drawing; \
             $do = New-Object System.Windows.Forms.DataObject; \
             $img = [System.Drawing.Image]::FromFile('{p}'); \
             $do.SetImage($img); \
             $files = New-Object System.Collections.Specialized.StringCollection; \
             $files.Add('{p}'); \
             $do.SetFileDropList($files); \
             [System.Windows.Forms.Clipboard]::SetDataObject($do, $true); \
             $img.Dispose()",
            p = abs_str
        );
        let status = std::process::Command::new("powershell")
            .args(["-NoProfile", "-STA", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        return matches!(status, Ok(s) if s.success());
    }
    #[cfg(not(windows))]
    {
        let _ = filepath;
        false
    }
}

pub fn copy_dir_recursive(
    src: &Path,
    dst: &Path,
    ignore_top_dirs: &[&str],
) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let fname = entry.file_name();
        let name_str = fname.to_string_lossy();
        if ignore_top_dirs.iter().any(|ig| ig.eq_ignore_ascii_case(&name_str)) {
            continue;
        }
        let s_path = entry.path();
        let d_path = dst.join(&fname);
        if s_path.is_dir() {
            copy_dir_recursive(&s_path, &d_path, &[])?;
        } else {
            fs::copy(&s_path, &d_path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn strip_mc_motd(desc: &Value) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"§.").unwrap());
    match desc {
        Value::String(s) => re.replace_all(s, "").trim().to_string(),
        Value::Object(map) => {
            let mut out = map
                .get("text")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(extras) = map.get("extra").and_then(|e| e.as_array()) {
                for ex in extras {
                    out.push_str(&strip_mc_motd(ex));
                }
            }
            re.replace_all(&out, "").trim().to_string()
        }
        Value::Array(arr) => {
            let out: String = arr.iter().map(strip_mc_motd).collect();
            re.replace_all(&out, "").trim().to_string()
        }
        _ => String::new(),
    }
}
