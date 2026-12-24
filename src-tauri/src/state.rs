use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::discord_rpc::DiscordRpcManager;
use crate::mc_versions;
use crate::utils::{format_mc_uuid, image_file_to_data_uri, write_json_atomic};

mod embedded_cf {
    include!(concat!(env!("OUT_DIR"), "/embedded_cf.rs"));
}

pub const USER_AGENT: &str = "GreenPrismLauncher/1.3.0 (rust-tauri)";
pub const VERSIONS_CACHE_TTL: f64 = 6.0 * 3600.0;

pub fn content_folder(content_type: &str) -> &'static str {
    match content_type {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        "datapack" => "datapacks",
        _ => "mods",
    }
}

pub fn cf_loader_id(loader: &str) -> Option<u32> {
    match loader {
        "Forge" => Some(1),
        "Fabric" => Some(4),
        "Quilt" => Some(5),
        "NeoForge" => Some(6),
        _ => None,
    }
}

pub fn cf_class_id(content_type: &str) -> u32 {
    match content_type {
        "resourcepack" => 12,
        "shader" => 6552,
        "datapack" => 6945,
        _ => 6,
    }
}

pub fn cf_sort_field(sort: &str) -> u32 {
    match sort {
        "downloads" => 6,
        "updated" => 3,
        "newest" => 11,
        _ => 2,
    }
}

pub struct AppState {
    pub base_dir: PathBuf,
    pub default_mc_dir: PathBuf,
    pub instances_dir: PathBuf,
    pub config_path: PathBuf,
    pub versions_cache_path: PathBuf,
    pub meta_cache_path: PathBuf,
    pub embedded_cf_api_key: String,

    pub config: RwLock<Value>,
    pub versions: RwLock<Value>,
    pub versions_cache_ts: RwLock<f64>,
    pub logs: RwLock<HashMap<String, Vec<String>>>,
    pub running_inst_id: RwLock<Option<String>>,
    pub running_child_pid: Mutex<Option<u32>>,
    pub is_busy: AtomicBool,
    pub user_stopped: AtomicBool,
    pub closing: AtomicBool,
    pub skin_cache: RwLock<HashMap<(String, String), Value>>,
    pub meta_cache: RwLock<HashMap<String, Value>>,
    pub meta_loaded: AtomicBool,
    pub loader_versions_cache: RwLock<HashMap<(String, String), Value>>,
    pub mrpack_contents_cache: RwLock<HashMap<String, Value>>,
    pub neoforge_builds: RwLock<Vec<String>>,
    pub forge_builds: RwLock<Vec<String>>,
    pub cf_categories_cache: RwLock<HashMap<u32, Vec<(String, String, u32)>>>,
    pub installed_cache: RwLock<(Option<String>, Vec<String>)>,
    pub custom_bg_cache: RwLock<Option<(String, u128, u64, String)>>,
    pub last_crash_report: RwLock<Option<Value>>,
    pub last_crash_full_log: RwLock<String>,
    pub last_status: RwLock<String>,
    pub boot_instant: Instant,
    pub http: reqwest::Client,
    pub http_direct: reqwest::Client,
    pub discord: DiscordRpcManager,
    pub app_handle: RwLock<Option<AppHandle>>,
}

impl AppState {
    pub fn new() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let base_dir = home.join(".greenprism_launcher");
        let default_mc_dir = base_dir.join("minecraft");
        let instances_dir = base_dir.join("instances");
        let config_path = base_dir.join("config.json");
        let versions_cache_path = base_dir.join("versions_cache.json");
        let meta_cache_path = base_dir.join("meta_cache.json");
        let _ = fs::create_dir_all(&base_dir);
        let _ = fs::create_dir_all(&instances_dir);

        let embedded_cf_api_key = {
            let from_env = std::env::var("GREENPRISM_CF_API_KEY")
                .unwrap_or_default()
                .trim()
                .to_string();
            if !from_env.is_empty() {
                from_env
            } else {
                embedded_cf::embedded_cf_key()
            }
        };

        let config = load_config(&config_path, &default_mc_dir);
        let rpc_enabled = config
            .get("discord_rpc")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let (versions, versions_cache_ts) = mc_versions::load_versions_cache(&versions_cache_path);

        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(60))
            .pool_max_idle_per_host(16)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        let http_direct = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .no_proxy()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(60))
            .pool_max_idle_per_host(8)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            base_dir,
            default_mc_dir,
            instances_dir,
            config_path,
            versions_cache_path,
            meta_cache_path,
            embedded_cf_api_key,
            config: RwLock::new(config),
            versions: RwLock::new(versions),
            versions_cache_ts: RwLock::new(versions_cache_ts),
            logs: RwLock::new(HashMap::new()),
            running_inst_id: RwLock::new(None),
            running_child_pid: Mutex::new(None),
            is_busy: AtomicBool::new(false),
            user_stopped: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            skin_cache: RwLock::new(HashMap::new()),
            meta_cache: RwLock::new(HashMap::new()),
            meta_loaded: AtomicBool::new(false),
            loader_versions_cache: RwLock::new(HashMap::new()),
            mrpack_contents_cache: RwLock::new(HashMap::new()),
            neoforge_builds: RwLock::new(Vec::new()),
            forge_builds: RwLock::new(Vec::new()),
            cf_categories_cache: RwLock::new(HashMap::new()),
            installed_cache: RwLock::new((None, Vec::new())),
            custom_bg_cache: RwLock::new(None),
            last_crash_report: RwLock::new(None),
            last_crash_full_log: RwLock::new(String::new()),
            last_status: RwLock::new("Готов к запуску".to_string()),
            boot_instant: Instant::now(),
            http,
            http_direct,
            discord: DiscordRpcManager::new(rpc_enabled),
            app_handle: RwLock::new(None),
        }
    }

    pub fn emit_event(&self, event: &str, payload: Value) {
        if let Some(handle) = self.app_handle.read().unwrap().as_ref() {
            let _ = handle.emit(
                "gp-event",
                json!({
                    "event": event,
                    "payload": payload
                }),
            );
        }
    }

    pub fn set_status(&self, text: &str, progress: Option<f64>, active: Option<bool>) {
        *self.last_status.write().unwrap() = text.to_string();
        self.emit_event(
            "status",
            json!({
                "text": text,
                "progress": progress,
                "active": active
            }),
        );
    }

    pub fn emit_dl_speed(&self, text: &str) {
        self.emit_event("dl_speed", json!(text));
    }

    pub fn emit_toast(&self, text: &str, kind: &str) {
        self.emit_event("toast", json!({ "text": text, "kind": kind }));
    }

    pub fn push_log(&self, inst_id: &str, line: String) {
        {
            let mut logs = self.logs.write().unwrap();
            let buf = logs.entry(inst_id.to_string()).or_default();
            buf.push(line.clone());
            if buf.len() > 2500 {
                let drop_n = buf.len() - 2000;
                buf.drain(0..drop_n);
            }
        }
        self.emit_event("log", json!({ "inst_id": inst_id, "line": line }));
    }

    pub fn save_config(&self) {
        let snap = self.config.read().unwrap().clone();
        let _ = write_json_atomic(&self.config_path, &snap);
    }

    pub fn get_mc_dir(&self) -> PathBuf {
        let cfg = self.config.read().unwrap();
        let raw = cfg
            .get("mc_dir")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if raw.is_empty() {
            self.default_mc_dir.clone()
        } else {
            PathBuf::from(raw)
        }
    }

    pub fn get_cf_api_key(&self) -> String {
        let cfg = self.config.read().unwrap();
        let user_key = cfg
            .get("cf_api_key")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if !user_key.is_empty() {
            user_key.to_string()
        } else {
            self.embedded_cf_api_key.clone()
        }
    }

    pub fn find_instance(&self, inst_id: &str) -> Option<Value> {
        let cfg = self.config.read().unwrap();
        cfg.get("instances")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find(|i| i.get("id").and_then(|x| x.as_str()) == Some(inst_id))
                    .cloned()
            })
    }

    pub fn count_mods(&self, inst_id: &str) -> usize {
        let mods_dir = self.instances_dir.join(inst_id).join("mods");
        let Ok(rd) = fs::read_dir(mods_dir) else {
            return 0;
        };
        rd.filter_map(|e| e.ok())
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_lowercase();
                name.ends_with(".jar")
            })
            .count()
    }

    pub fn get_cover_data_uri(&self, inst: &Value) -> String {
        let Some(fname) = inst.get("cover_file").and_then(|v| v.as_str()) else {
            return String::new();
        };
        if fname.is_empty() {
            return String::new();
        }
        let Some(id) = inst.get("id").and_then(|v| v.as_str()) else {
            return String::new();
        };
        let p = self.instances_dir.join(id).join(fname);
        image_file_to_data_uri(&p, 4 * 1024 * 1024)
    }

    pub fn get_icon_data_uri(&self, inst: &Value) -> String {
        let Some(fname) = inst.get("custom_icon_file").and_then(|v| v.as_str()) else {
            return String::new();
        };
        if fname.is_empty() {
            return String::new();
        }
        let Some(id) = inst.get("id").and_then(|v| v.as_str()) else {
            return String::new();
        };
        let p = self.instances_dir.join(id).join(fname);
        image_file_to_data_uri(&p, 2 * 1024 * 1024)
    }

    pub fn get_custom_bg_uri(&self) -> String {
        let fname = {
            let cfg = self.config.read().unwrap();
            cfg.get("custom_bg_file")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };
        if fname.is_empty() {
            return String::new();
        }
        let full = self.base_dir.join(&fname);
        let Ok(meta) = fs::metadata(&full) else {
            return String::new();
        };
        if !meta.is_file() {
            return String::new();
        }
        let mtime_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let size = meta.len();
        let path_str = full.to_string_lossy().to_string();

        if let Some((cp, cm, cs, curi)) = self.custom_bg_cache.read().unwrap().as_ref() {
            if cp == &path_str && *cm == mtime_ns && *cs == size {
                return curi.clone();
            }
        }
        let uri = image_file_to_data_uri(&full, 30 * 1024 * 1024);
        *self.custom_bg_cache.write().unwrap() = Some((path_str, mtime_ns, size, uri.clone()));
        uri
    }

    pub fn has_msa_account_cfg(cfg: &Value) -> bool {
        cfg.get("accounts")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter().any(|a| {
                    a.get("type").and_then(|v| v.as_str()) == Some("msa")
                        && !a
                            .get("uuid")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .is_empty()
                })
            })
            .unwrap_or(false)
    }

    pub fn has_msa_account(&self) -> bool {
        let cfg = self.config.read().unwrap();
        Self::has_msa_account_cfg(&cfg)
    }

    pub fn get_active_account(&self) -> Option<Value> {
        let cfg = self.config.read().unwrap();
        let accs = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if accs.is_empty() {
            return None;
        }
        let active_id = cfg
            .get("active_account_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        accs.iter()
            .find(|a| a.get("id").and_then(|v| v.as_str()) == Some(active_id))
            .or_else(|| accs.first())
            .cloned()
    }

    pub fn public_accounts(cfg: &Value) -> Value {
        let active_id = cfg
            .get("active_account_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let mut out = Vec::new();
        if let Some(accs) = cfg.get("accounts").and_then(|v| v.as_array()) {
            for a in accs {
                let id = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
                out.push(json!({
                    "id": id,
                    "type": a.get("type").and_then(|v| v.as_str()).unwrap_or("offline"),
                    "username": a.get("username").and_then(|v| v.as_str()).unwrap_or("Player"),
                    "uuid": a.get("uuid").and_then(|v| v.as_str()).unwrap_or(""),
                    "active": id == active_id
                }));
            }
        }
        Value::Array(out)
    }

    pub fn sync_profiles_legacy(cfg: &mut Value) {
        let accs = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let active_id = cfg
            .get("active_account_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let active = accs
            .iter()
            .find(|a| a.get("id").and_then(|v| v.as_str()) == Some(active_id.as_str()))
            .or_else(|| accs.first())
            .cloned();
        let profiles: Vec<Value> = accs
            .iter()
            .filter_map(|a| a.get("username").and_then(|u| u.as_str()))
            .map(|u| Value::String(u.to_string()))
            .collect();
        if let Some(obj) = cfg.as_object_mut() {
            if let Some(acc) = active {
                obj.insert(
                    "active_account_id".to_string(),
                    acc.get("id").cloned().unwrap_or(json!("")),
                );
                obj.insert(
                    "username".to_string(),
                    acc.get("username").cloned().unwrap_or(json!("")),
                );
            } else {
                obj.insert("active_account_id".to_string(), json!(""));
                obj.insert("username".to_string(), json!(""));
            }
            obj.insert("profiles".to_string(), Value::Array(profiles));
        }
    }

    pub fn get_state_json(&self) -> Value {
        let installed_ids = mc_versions::get_installed_ids(self, false);
        let running_id = self.running_inst_id.read().unwrap().clone();
        let cfg = self.config.read().unwrap().clone();

        let mut instances_out = Vec::new();
        if let Some(arr) = cfg.get("instances").and_then(|v| v.as_array()) {
            for inst in arr {
                let mut item = inst.clone();
                let iid = item
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let mods_count = self.count_mods(&iid);
                let is_installed =
                    mc_versions::resolve_existing_version(self, &item, &installed_ids, true)
                        .is_some();
                let is_running = running_id.as_deref() == Some(iid.as_str());
                let cover_uri = self.get_cover_data_uri(&item);
                let icon_uri = self.get_icon_data_uri(&item);
                let inst_dir = self.instances_dir.join(&iid);
                let has_settings_files = ["options.txt", "servers.dat", "optionsof.txt", "optionsshaders.txt"]
                    .iter()
                    .any(|f| inst_dir.join(f).is_file());
                if let Some(obj) = item.as_object_mut() {
                    obj.insert("mods_count".to_string(), json!(mods_count));
                    obj.insert("is_installed".to_string(), json!(is_installed));
                    obj.insert("is_running".to_string(), json!(is_running));
                    obj.insert("cover_uri".to_string(), json!(cover_uri));
                    obj.insert("icon_uri".to_string(), json!(icon_uri));
                    obj.insert("has_settings_files".to_string(), json!(has_settings_files));
                }
                instances_out.push(item);
            }
        }

        let raw_mb = cfg
            .get("ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| {
                cfg.get("ram_gb").and_then(|v| v.as_f64()).unwrap_or(4.0) * 1024.0
            });
        let ram_mb = (((raw_mb / 128.0).round() * 128.0) as i64).clamp(1024, 16384);
        let active_acc = self.get_active_account();
        let has_msa = Self::has_msa_account_cfg(&cfg);
        let has_active = active_acc.is_some();
        let mc_dir = self.get_mc_dir().to_string_lossy().to_string();
        let versions = self.versions.read().unwrap().clone();

        json!({
            "username": active_acc.as_ref().and_then(|a| a.get("username")).and_then(|v| v.as_str()).unwrap_or(""),
            "active_account_id": active_acc.as_ref().and_then(|a| a.get("id")).and_then(|v| v.as_str()).unwrap_or(""),
            "active_account_type": active_acc.as_ref().and_then(|a| a.get("type")).and_then(|v| v.as_str()).unwrap_or(""),
            "has_msa_account": has_msa,
            "has_active_account": has_active,
            "accounts": Self::public_accounts(&cfg),
            "profiles": cfg.get("profiles").cloned().unwrap_or(json!([])),
            "ram_mb": ram_mb,
            "ram_gb": ((ram_mb as f64 / 1024.0) * 100.0).round() / 100.0,
            "java_path": cfg.get("java_path").and_then(|v| v.as_str()).unwrap_or(""),
            "cf_api_key": cfg.get("cf_api_key").and_then(|v| v.as_str()).unwrap_or(""),
            "has_embedded_cf_key": !self.embedded_cf_api_key.is_empty(),
            "mc_dir": mc_dir,
            "theme": cfg.get("theme").and_then(|v| v.as_str()).unwrap_or("emerald"),
            "frameless": cfg.get("frameless").and_then(|v| v.as_bool()).unwrap_or(true),
            "ambient_glow": cfg.get("ambient_glow").and_then(|v| v.as_bool()).unwrap_or(true),
            "auto_install_deps": cfg.get("auto_install_deps").and_then(|v| v.as_bool()).unwrap_or(true),
            "hide_on_launch": cfg.get("hide_on_launch").and_then(|v| v.as_bool()).unwrap_or(false),
            "discord_rpc": cfg.get("discord_rpc").and_then(|v| v.as_bool()).unwrap_or(true),
            "sidebar_collapsed": cfg.get("sidebar_collapsed").and_then(|v| v.as_bool()).unwrap_or(false),
            "custom_bg_uri": self.get_custom_bg_uri(),
            "custom_bg_dim": cfg.get("custom_bg_dim").and_then(|v| v.as_i64()).unwrap_or(55),
            "custom_bg_blur": cfg.get("custom_bg_blur").and_then(|v| v.as_f64()).unwrap_or(4.0),
            "custom_bg_pos_x": cfg.get("custom_bg_pos_x").and_then(|v| v.as_f64()).unwrap_or(50.0),
            "custom_bg_pos_y": cfg.get("custom_bg_pos_y").and_then(|v| v.as_f64()).unwrap_or(50.0),
            "custom_bg_scale": cfg.get("custom_bg_scale").and_then(|v| v.as_f64()).unwrap_or(100.0),
            "cached_versions_count": installed_ids.len(),
            "launcher_version": env!("CARGO_PKG_VERSION"),
            "running_inst_id": running_id,
            "boot_ms": self.boot_instant.elapsed().as_millis() as u64,
            "instances": instances_out,
            "versions": versions
        })
    }

    pub fn ensure_meta_cache_loaded(&self) {
        if self
            .meta_loaded
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return;
        }
        if let Ok(text) = fs::read_to_string(&self.meta_cache_path) {
            if let Ok(map) = serde_json::from_str::<HashMap<String, Value>>(&text) {
                *self.meta_cache.write().unwrap() = map;
            }
        }
        self.meta_loaded
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn flush_meta_cache(&self) {
        if !self
            .meta_loaded
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return;
        }
        let mut snap = self.meta_cache.read().unwrap().clone();
        if snap.len() > 600 {
            let keys: Vec<String> = snap.keys().take(snap.len() - 600).cloned().collect();
            for k in keys {
                snap.remove(&k);
            }
        }
        if let Ok(s) = serde_json::to_string(&snap) {
            let _ = crate::utils::write_atomic_bytes(&self.meta_cache_path, s.as_bytes());
        }
    }
}

fn load_config(config_path: &Path, default_mc_dir: &Path) -> Value {
    let mut cfg = json!({
        "username": "Player",
        "profiles": ["Player"],
        "ram_gb": 4,
        "ram_mb": 4096,
        "java_path": "",
        "cf_api_key": "",
        "mc_dir": default_mc_dir.to_string_lossy().to_string(),
        "theme": "emerald",
        "frameless": true,
        "ambient_glow": true,
        "auto_install_deps": true,
        "hide_on_launch": false,
        "discord_rpc": true,
        "sidebar_collapsed": false,
        "custom_bg_file": "",
        "custom_bg_dim": 55,
        "custom_bg_blur": 4,
        "custom_bg_pos_x": 50,
        "custom_bg_pos_y": 50,
        "custom_bg_scale": 100,
        "instances": []
    });

    if config_path.is_file() {
        if let Ok(text) = fs::read_to_string(config_path) {
            if let Ok(Value::Object(loaded)) = serde_json::from_str::<Value>(&text) {
                if let Some(obj) = cfg.as_object_mut() {
                    for (k, v) in loaded {
                        obj.insert(k, v);
                    }
                }
            }
        }
    } else if let Some(home) = dirs::home_dir() {
        let legacy = home.join(".modrinth_prism_launcher").join("minecraft");
        if legacy.join("versions").is_dir() {
            if let Some(obj) = cfg.as_object_mut() {
                obj.insert(
                    "mc_dir".to_string(),
                    json!(legacy.to_string_lossy().to_string()),
                );
            }
        }
    }

    let theme = cfg
        .get("theme")
        .and_then(|v| v.as_str())
        .unwrap_or("emerald");
    if matches!(theme, "nord" | "gold" | "nord_frost" | "royal_gold") {
        cfg["theme"] = json!("emerald");
    }

    // Normalize instances
    if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
        for inst in arr.iter_mut() {
            let loader = inst
                .get("loader")
                .and_then(|v| v.as_str())
                .unwrap_or("Vanilla")
                .to_string();
            let (d_icon, d_color) = match loader.as_str() {
                "Fabric" => ("bolt", "#1bd96a"),
                "Quilt" => ("diamond", "#8b5cf6"),
                "Forge" => ("anvil", "#f16436"),
                "NeoForge" => ("flame", "#f97316"),
                _ => ("grass", "#22d3ee"),
            };
            if let Some(obj) = inst.as_object_mut() {
                if loader == "Quilt"
                    && obj
                        .get("installed_version_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .contains("0.20.")
                {
                    obj.insert("installed_version_id".to_string(), json!(""));
                }
                obj.entry("icon").or_insert_with(|| json!(d_icon));
                obj.entry("color").or_insert_with(|| json!(d_color));
                obj.entry("playtime_sec").or_insert_with(|| json!(0));
                obj.entry("last_played").or_insert_with(|| json!(""));
                obj.entry("cover_file").or_insert_with(|| json!(""));
                obj.entry("custom_icon_file").or_insert_with(|| json!(""));
                obj.entry("installed_projects")
                    .or_insert_with(|| Value::Object(Map::new()));
                obj.entry("server_address").or_insert_with(|| json!(""));
                obj.entry("ram_mb").or_insert_with(|| json!(0));
                obj.entry("java_path").or_insert_with(|| json!(""));
                obj.entry("jvm_args").or_insert_with(|| json!(""));
                obj.entry("win_width").or_insert_with(|| json!(0));
                obj.entry("win_height").or_insert_with(|| json!(0));
            }
        }
    }

    // Normalize accounts (Mojang-compliant: Microsoft accounts + offline only if an MSA account exists; drop unsupported account types)
    let mut msa_accounts: Vec<Value> = Vec::new();
    let mut offline_accounts: Vec<Value> = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    if let Some(raw_accs) = cfg.get("accounts").and_then(|v| v.as_array()) {
        for a in raw_accs {
            let atype = a.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let uname = a
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if uname.is_empty() {
                continue;
            }
            if atype == "msa" {
                let uid = format_mc_uuid(a.get("uuid").and_then(|v| v.as_str()).unwrap_or(""));
                if uid.is_empty() {
                    continue;
                }
                let aid = format!("msa:{}", uid);
                if !seen_ids.insert(aid.clone()) {
                    continue;
                }
                msa_accounts.push(json!({
                    "id": aid,
                    "type": "msa",
                    "username": uname,
                    "uuid": uid,
                    "access_token": a.get("access_token").and_then(|v| v.as_str()).unwrap_or(""),
                    "refresh_token": a.get("refresh_token").and_then(|v| v.as_str()).unwrap_or(""),
                    "expires_at": a.get("expires_at").and_then(|v| v.as_i64()).unwrap_or(0),
                    "skin_url": a.get("skin_url").and_then(|v| v.as_str()).unwrap_or(""),
                    "skin_variant": a.get("skin_variant").and_then(|v| v.as_str()).unwrap_or("classic")
                }));
            } else if atype == "offline" {
                let aid = format!("offline:{}", uname.to_lowercase());
                if !seen_ids.insert(aid.clone()) {
                    continue;
                }
                offline_accounts.push(json!({
                    "id": aid,
                    "type": "offline",
                    "username": uname,
                    "uuid": ""
                }));
            }
        }
    }

    let mut accounts: Vec<Value> = msa_accounts;
    if !accounts.is_empty() {
        accounts.extend(offline_accounts);
    }

    let mut active_id = cfg
        .get("active_account_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if accounts.is_empty() {
        active_id.clear();
    } else if !accounts
        .iter()
        .any(|x| x.get("id").and_then(|v| v.as_str()) == Some(active_id.as_str()))
    {
        active_id = accounts
            .first()
            .and_then(|x| x.get("id").and_then(|v| v.as_str()))
            .unwrap_or("")
            .to_string();
    }

    let raw_mb = cfg
        .get("ram_mb")
        .and_then(|v| v.as_f64())
        .unwrap_or_else(|| cfg.get("ram_gb").and_then(|v| v.as_f64()).unwrap_or(4.0) * 1024.0);
    let ram_mb = (((raw_mb / 128.0).round() * 128.0) as i64).clamp(1024, 16384);

    if let Some(obj) = cfg.as_object_mut() {
        obj.insert("accounts".to_string(), Value::Array(accounts));
        obj.insert("active_account_id".to_string(), json!(active_id));
        obj.insert("ram_mb".to_string(), json!(ram_mb));
        obj.insert(
            "ram_gb".to_string(),
            json!(((ram_mb as f64 / 1024.0) * 100.0).round() / 100.0),
        );
        if obj
            .get("mc_dir")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            obj.insert(
                "mc_dir".to_string(),
                json!(default_mc_dir.to_string_lossy().to_string()),
            );
        }
    }
    AppState::sync_profiles_legacy(&mut cfg);
    cfg
}
