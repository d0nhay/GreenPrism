use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Manager;

use crate::accounts;
use crate::crash_rescue;
use crate::mc_install;
use crate::mc_versions;
use crate::state::AppState;
use crate::utils::{
    build_java_proxy_args, clean_java_cmd, format_mc_uuid, is_safe_single_name,
    lib_rules_allow_current_os, maven_coord_to_relpath, offline_uuid, supports_quick_play,
    CREATE_NO_WINDOW,
};

fn load_merged_version_json(mc_dir: &Path, vid: &str) -> Result<(Value, String), String> {
    let jp = mc_dir
        .join("versions")
        .join(vid)
        .join(format!("{}.json", vid));
    let text = fs::read_to_string(&jp)
        .map_err(|e| format!("Не найден профиль версии {}: {}", vid, e))?;
    let child: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;

    let Some(parent_id) = child
        .get("inheritsFrom")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
    else {
        return Ok((child, vid.to_string()));
    };

    let (parent, root_mc) = load_merged_version_json(mc_dir, &parent_id)?;
    let mut merged = parent.clone();

    // Child overrides scalar fields
    if let (Some(mo), Some(co)) = (merged.as_object_mut(), child.as_object()) {
        for (k, v) in co {
            if matches!(k.as_str(), "libraries" | "arguments" | "inheritsFrom") {
                continue;
            }
            mo.insert(k.clone(), v.clone());
        }
    }

    // Merge libraries (child first so child versions take precedence)
    let mut libs = Vec::new();
    if let Some(cl) = child.get("libraries").and_then(|v| v.as_array()) {
        libs.extend(cl.iter().cloned());
    }
    if let Some(pl) = parent.get("libraries").and_then(|v| v.as_array()) {
        libs.extend(pl.iter().cloned());
    }
    merged["libraries"] = Value::Array(libs);

    // Merge arguments
    if child.get("arguments").is_some() || parent.get("arguments").is_some() {
        let mut jvm = Vec::new();
        let mut game = Vec::new();
        for src in [&parent, &child] {
            if let Some(a) = src.pointer("/arguments/jvm").and_then(|v| v.as_array()) {
                jvm.extend(a.iter().cloned());
            }
            if let Some(a) = src.pointer("/arguments/game").and_then(|v| v.as_array()) {
                game.extend(a.iter().cloned());
            }
        }
        merged["arguments"] = json!({ "jvm": jvm, "game": game });
    }

    Ok((merged, root_mc))
}

fn rule_allows_launch(rules: &[Value], features: &HashMap<&str, bool>) -> bool {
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
        if let Some(os_obj) = rule.get("os").and_then(|o| o.as_object()) {
            if let Some(name) = os_obj.get("name").and_then(|n| n.as_str()) {
                if name != cur_os {
                    matched = false;
                }
            }
            if let Some(arch) = os_obj.get("arch").and_then(|a| a.as_str()) {
                if arch == "x86" && cur_arch != "x86" {
                    matched = false;
                }
                if (arch == "x64" || arch == "x86_64") && cur_arch != "x86_64" {
                    matched = false;
                }
            }
        }
        if let Some(feat_obj) = rule.get("features").and_then(|f| f.as_object()) {
            for (fk, fv) in feat_obj {
                let want = fv.as_bool().unwrap_or(false);
                let have = features.get(fk.as_str()).copied().unwrap_or(false);
                if want != have {
                    matched = false;
                    break;
                }
            }
        }
        if matched {
            allowed = action == "allow";
        }
    }
    allowed
}

fn expand_arg_list(
    raw_args: &[Value],
    vars: &HashMap<String, String>,
    features: &HashMap<&str, bool>,
) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw_args {
        if let Some(s) = item.as_str() {
            out.push(subst_vars(s, vars));
        } else if let Some(obj) = item.as_object() {
            if let Some(rules) = obj.get("rules").and_then(|r| r.as_array()) {
                if !rule_allows_launch(rules, features) {
                    continue;
                }
            }
            if let Some(val) = obj.get("value") {
                if let Some(s) = val.as_str() {
                    out.push(subst_vars(s, vars));
                } else if let Some(arr) = val.as_array() {
                    for x in arr {
                        if let Some(xs) = x.as_str() {
                            out.push(subst_vars(xs, vars));
                        }
                    }
                }
            }
        }
    }
    out
}

fn subst_vars(input: &str, vars: &HashMap<String, String>) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\$\{([a-zA-Z0-9_]+)\}").unwrap());
    re.replace_all(input, |caps: &regex::Captures| {
        vars.get(&caps[1])
            .cloned()
            .unwrap_or_else(|| caps[0].to_string())
    })
    .to_string()
}

fn lib_key(lib: &Value) -> Option<String> {
    let name = lib.get("name")?.as_str()?;
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() >= 2 {
        let cls = parts.get(3).copied().unwrap_or("");
        if cls.is_empty() {
            Some(format!("{}:{}", parts[0], parts[1]))
        } else {
            Some(format!("{}:{}:{}", parts[0], parts[1], cls))
        }
    } else {
        Some(name.to_string())
    }
}

fn build_classpath(mc_dir: &Path, merged: &Value, root_mc: &str) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    let libs_root = mc_dir.join("libraries");
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut entries: Vec<String> = Vec::new();

    if let Some(libs) = merged.get("libraries").and_then(|v| v.as_array()) {
        for lib in libs {
            if !lib_rules_allow_current_os(lib) {
                continue;
            }
            if let Some(k) = lib_key(lib) {
                if !seen_keys.insert(k) {
                    continue;
                }
            }
            let rel = lib
                .pointer("/downloads/artifact/path")
                .and_then(|p| p.as_str())
                .map(|s| s.replace('\\', "/").trim_start_matches('/').to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    lib.get("name")
                        .and_then(|n| n.as_str())
                        .map(maven_coord_to_relpath)
                        .filter(|s| !s.is_empty())
                });
            if let Some(r) = rel {
                let fp = libs_root.join(r.replace('/', std::path::MAIN_SEPARATOR_STR));
                if fp.is_file() {
                    let norm = fp.to_string_lossy().to_lowercase();
                    if seen_paths.insert(norm) {
                        entries.push(fp.to_string_lossy().to_string());
                    }
                }
            }
        }
    }

    let jar_id = merged
        .get("jar")
        .and_then(|v| v.as_str())
        .unwrap_or(root_mc);
    let client_jar = mc_dir
        .join("versions")
        .join(jar_id)
        .join(format!("{}.jar", jar_id));
    let fallback_jar = mc_dir
        .join("versions")
        .join(root_mc)
        .join(format!("{}.jar", root_mc));
    let real_jar = if client_jar.is_file() {
        Some(client_jar)
    } else if fallback_jar.is_file() {
        Some(fallback_jar)
    } else {
        None
    };
    if let Some(rj) = real_jar {
        let norm = rj.to_string_lossy().to_lowercase();
        if seen_paths.insert(norm) {
            entries.push(rj.to_string_lossy().to_string());
        }
    }

    entries.join(sep)
}

pub fn launch_instance(
    state: Arc<AppState>,
    inst_id: String,
    force_verify: bool,
    quick_play_world: Option<String>,
    quick_play_server: Option<String>,
) -> Value {
    if !state.has_msa_account() || state.get_active_account().is_none() {
        return json!({
            "ok": false,
            "error": "Для запуска игры войдите в лицензионный аккаунт Microsoft (меню профилей внизу слева)."
        });
    }
    if state.is_busy.load(Ordering::Acquire) {
        return json!({ "ok": false, "error": "Сейчас уже идёт установка или запуск игры" });
    }
    let Some(inst) = state.find_instance(&inst_id) else {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    };
    let name = inst
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Сборка");
    let loader = inst
        .get("loader")
        .and_then(|v| v.as_str())
        .unwrap_or("Vanilla");
    let version = inst
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1");

    let qp_world = quick_play_world
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty());
    let qp_server = quick_play_server
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(ref w) = qp_world {
        if !is_safe_single_name(w) {
            return json!({ "ok": false, "error": "Некорректное имя папки мира" });
        }
        if !state.instances_dir.join(&inst_id).join("saves").join(w).is_dir() {
            return json!({ "ok": false, "error": "Папка выбранного мира не найдена" });
        }
        if !supports_quick_play(version) {
            return json!({ "ok": false, "error": "Быстрый вход в мир поддерживается начиная с Minecraft 1.20" });
        }
    }

    if state
        .is_busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return json!({ "ok": false, "error": "Сейчас уже идёт установка или запуск игры" });
    }

    state.user_stopped.store(false, Ordering::Release);
    *state.last_crash_report.write().unwrap() = None;
    *state.last_crash_full_log.write().unwrap() = String::new();
    *state.running_inst_id.write().unwrap() = Some(inst_id.clone());

    let start_line = if let Some(ref w) = qp_world {
        format!(
            "[GreenPrism] Запуск сборки «{}» ({} {}) в мир «{}»...",
            name, loader, version, w
        )
    } else if let Some(ref s) = qp_server {
        format!(
            "[GreenPrism] Запуск сборки «{}» ({} {}) на сервер {}...",
            name, loader, version, s
        )
    } else {
        format!(
            "[GreenPrism] Запуск сборки «{}» ({} {})...",
            name, loader, version
        )
    };
    state.logs.write().unwrap().insert(inst_id.clone(), vec![start_line]);
    state.emit_event("state", json!(null));

    let st = state.clone();
    tokio::spawn(async move {
        launch_worker(st, inst, force_verify, qp_world, qp_server).await;
    });

    json!({ "ok": true })
}

pub fn stop_game(state: &AppState) -> Value {
    let pid_opt = *state.running_child_pid.lock().unwrap();
    if let Some(pid) = pid_opt {
        state.user_stopped.store(true, Ordering::Release);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        #[cfg(not(windows))]
        {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
        state.set_status("Остановка процесса Minecraft...", Some(0.0), Some(false));
        return json!(true);
    }
    json!(false)
}

async fn launch_worker(
    state: Arc<AppState>,
    mut inst: Value,
    force_verify: bool,
    quick_play_world: Option<String>,
    quick_play_server: Option<String>,
) {
    let inst_id = inst
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let inst_name = inst
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Сборка")
        .to_string();
    let loader = inst
        .get("loader")
        .and_then(|v| v.as_str())
        .unwrap_or("Vanilla")
        .to_string();
    let version = inst
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("1.20.1")
        .to_string();

    let mut started_at: Option<f64> = None;
    let mut was_hidden = false;
    let mut crash_payload: Option<Value> = None;

    let res: Result<(), String> = async {
        let mc_dir = state.get_mc_dir();
        let _ = fs::create_dir_all(&mc_dir);
        let inst_dir = state.instances_dir.join(&inst_id);
        for sub in ["mods", "resourcepacks", "shaderpacks", "datapacks"] {
            let _ = fs::create_dir_all(inst_dir.join(sub));
        }

        let installed_ids = mc_versions::get_installed_ids(&state, true);
        if force_verify && loader != "Vanilla" {
            if let Some(old_vid) =
                mc_versions::resolve_existing_version(&state, &inst, &installed_ids, false)
            {
                state.push_log(
                    &inst_id,
                    format!(
                        "[GreenPrism] Очистка старого профиля {} перед переустановкой...",
                        old_vid
                    ),
                );
                mc_versions::cleanup_broken_version(&mc_dir, &old_vid);
                inst["installed_version_id"] = json!("");
            }
        }

        let mut target_version = if force_verify {
            None
        } else {
            mc_versions::resolve_existing_version(&state, &inst, &installed_ids, true)
        };
        if let Some(ref tv) = target_version {
            if !mc_versions::is_version_complete(&mc_dir, tv, &loader, Some(&version)) {
                target_version = None;
            }
        }

        let target_version = if let Some(tv) = target_version {
            state.set_status(
                &format!("Быстрый запуск {} ({} {})...", inst_name, loader, version),
                Some(0.85),
                Some(true),
            );
            state.push_log(
                &inst_id,
                format!("[GreenPrism] Найдена кэшированная версия: {}", tv),
            );
            tv
        } else {
            let pinned_lv = inst
                .get("loader_version")
                .and_then(|v| v.as_str())
                .map(|s| s.trim())
                .filter(|s| !s.is_empty());
            match loader.as_str() {
                "Fabric" => {
                    state.set_status(&format!("Установка Fabric {}...", version), Some(0.05), Some(true));
                    mc_install::install_fabric(&state, &version, &mc_dir, &inst_id, pinned_lv).await?
                }
                "Quilt" => {
                    state.set_status(&format!("Установка Quilt {}...", version), Some(0.05), Some(true));
                    mc_install::install_quilt(&state, &version, &mc_dir, &inst_id, pinned_lv).await?
                }
                "Forge" => {
                    state.set_status(&format!("Установка Forge {}...", version), Some(0.05), Some(true));
                    mc_install::install_forge(&state, &version, &mc_dir, &inst_id, pinned_lv).await?
                }
                "NeoForge" => {
                    state.set_status(&format!("Установка NeoForge {}...", version), Some(0.05), Some(true));
                    mc_install::install_neoforge(&state, &version, &mc_dir, &inst_id, pinned_lv).await?
                }
                _ => {
                    state.set_status(&format!("Установка Minecraft {}...", version), Some(0.05), Some(true));
                    mc_install::install_vanilla_version(&state, &version, &mc_dir, &inst_id).await?
                }
            }
        };

        *state.installed_cache.write().unwrap() = (None, Vec::new());
        let last_played = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        {
            let mut cfg = state.config.write().unwrap();
            if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
                if let Some(slot) = arr
                    .iter_mut()
                    .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id.as_str()))
                {
                    slot["installed_version_id"] = json!(target_version);
                    slot["last_played"] = json!(last_played);
                }
            }
        }
        state.save_config();

        state.set_status("Подготовка запуска...", Some(1.0), Some(true));

        let mut active_acc = state.get_active_account().ok_or_else(|| {
            "Не выбран аккаунт Microsoft. Откройте меню профилей и выполните вход.".to_string()
        })?;
        let is_msa = active_acc.get("type").and_then(|v| v.as_str()) == Some("msa");
        if is_msa {
            active_acc = accounts::refresh_msa_account(&state, active_acc, Some(&inst_id)).await?;
        }
        let username = active_acc
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("Player")
            .to_string();

        let inst_ram = inst.get("ram_mb").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let global_ram = state
            .config
            .read()
            .unwrap()
            .get("ram_mb")
            .and_then(|v| v.as_f64())
            .unwrap_or(4096.0);
        let raw_ram = if inst_ram > 0.0 { inst_ram } else { global_ram };
        let ram_mb = (((raw_ram / 128.0).round() * 128.0) as i64).clamp(1024, 16384);
        let xms_mb = ram_mb.min(2048);

        let player_uuid = if is_msa {
            let u = format_mc_uuid(active_acc.get("uuid").and_then(|v| v.as_str()).unwrap_or(""));
            if u.is_empty() {
                offline_uuid(&username)
            } else {
                u
            }
        } else {
            offline_uuid(&username)
        };
        let auth_token = if is_msa {
            active_acc
                .get("access_token")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        } else {
            "0".to_string()
        };

        // Load merged version JSON
        let (merged, root_mc) = load_merged_version_json(&mc_dir, &target_version)?;
        // Ensure natives extracted for root vanilla version
        mc_install::extract_natives(&merged, &mc_dir, &target_version);

        let main_class = merged
            .get("mainClass")
            .and_then(|v| v.as_str())
            .unwrap_or("net.minecraft.client.main.Main")
            .to_string();
        let assets_index_name = merged
            .pointer("/assetIndex/id")
            .or_else(|| merged.get("assets"))
            .and_then(|v| v.as_str())
            .unwrap_or(&root_mc)
            .to_string();
        let version_type = merged
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("release")
            .to_string();
        let natives_dir = mc_dir.join("versions").join(&target_version).join("natives");
        let assets_root = mc_dir.join("assets");
        let libs_root = mc_dir.join("libraries");
        let classpath = build_classpath(&mc_dir, &merged, &root_mc);

        // Determine Java executable
        let inst_java = inst
            .get("java_path")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .trim_matches('"')
            .to_string();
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
        let picked_java = if !inst_java.is_empty() && Path::new(&inst_java).is_file() {
            Some(PathBuf::from(&inst_java))
        } else if !cfg_java.is_empty() && Path::new(&cfg_java).is_file() {
            Some(PathBuf::from(&cfg_java))
        } else {
            None
        };
        let java_exe = match picked_java {
            Some(p) => p,
            None => {
                if let Some(rt) =
                    mc_install::ensure_jvm_runtime(&state, &mc_dir, &target_version, &version, &inst_id).await
                {
                    rt
                } else {
                    which::which("javaw")
                        .or_else(|_| which::which("java"))
                        .map_err(|_| {
                            "Не найден файл запуска Java. Используйте «Починить» или проверьте путь к Java."
                                .to_string()
                        })?
                }
            }
        };

        // Build JVM & Game args
        let win_w = inst.get("win_width").and_then(|v| v.as_i64()).unwrap_or(0);
        let win_h = inst.get("win_height").and_then(|v| v.as_i64()).unwrap_or(0);
        let has_res = win_w >= 320 && win_h >= 240;
        let qp_world = quick_play_world
            .filter(|w| !w.is_empty() && supports_quick_play(&version));
        let explicit_srv = quick_play_server.filter(|s| !s.is_empty());
        let srv = if qp_world.is_none() {
            explicit_srv.clone().unwrap_or_else(|| {
                inst.get("server_address")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string()
            })
        } else {
            String::new()
        };
        let use_qp_sp = qp_world.is_some();
        let use_qp_mp = !use_qp_sp && !srv.is_empty() && supports_quick_play(&version);

        let mut features: HashMap<&str, bool> = HashMap::new();
        features.insert("has_custom_resolution", has_res);
        features.insert("has_quick_plays_support", use_qp_sp || use_qp_mp);
        features.insert("is_quick_play_singleplayer", use_qp_sp);
        features.insert("is_quick_play_multiplayer", use_qp_mp);
        features.insert("is_demo_user", false);

        let mut vars: HashMap<String, String> = HashMap::new();
        vars.insert("auth_player_name".to_string(), username.clone());
        vars.insert("version_name".to_string(), target_version.clone());
        vars.insert(
            "game_directory".to_string(),
            inst_dir.to_string_lossy().to_string(),
        );
        vars.insert(
            "assets_root".to_string(),
            assets_root.to_string_lossy().to_string(),
        );
        vars.insert("assets_index_name".to_string(), assets_index_name);
        vars.insert("auth_uuid".to_string(), player_uuid);
        vars.insert("auth_access_token".to_string(), auth_token);
        vars.insert("clientid".to_string(), "0".to_string());
        vars.insert("auth_xuid".to_string(), "0".to_string());
        vars.insert("user_type".to_string(), if is_msa { "msa" } else { "legacy" }.to_string());
        vars.insert("version_type".to_string(), version_type);
        vars.insert(
            "natives_directory".to_string(),
            natives_dir.to_string_lossy().to_string(),
        );
        vars.insert("launcher_name".to_string(), "GreenPrism".to_string());
        vars.insert("launcher_version".to_string(), env!("CARGO_PKG_VERSION").to_string());
        vars.insert("classpath".to_string(), classpath.clone());
        vars.insert(
            "classpath_separator".to_string(),
            if cfg!(windows) { ";" } else { ":" }.to_string(),
        );
        vars.insert(
            "library_directory".to_string(),
            libs_root.to_string_lossy().to_string(),
        );
        if has_res {
            vars.insert("resolution_width".to_string(), win_w.to_string());
            vars.insert("resolution_height".to_string(), win_h.to_string());
        }
        if let Some(ref w) = qp_world {
            vars.insert("quickPlaySingleplayer".to_string(), w.clone());
        } else if use_qp_mp {
            vars.insert("quickPlayMultiplayer".to_string(), srv.clone());
        }

        let mut jvm_args: Vec<String> = Vec::new();
        if is_msa {
            state.push_log(
                &inst_id,
                format!("[Microsoft] Активен лицензионный аккаунт {}", username),
            );
        }

        let extra_raw = inst
            .get("jvm_args")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        let extra_low = extra_raw.to_lowercase();
        if !extra_low.contains("usesystemproxies") && !extra_low.contains("proxyhost") {
            jvm_args.extend(build_java_proxy_args());
        }
        jvm_args.push(format!("-Xmx{}M", ram_mb));
        jvm_args.push(format!("-Xms{}M", xms_mb));
        for tok in extra_raw.split_whitespace() {
            let t = tok.trim();
            if !t.is_empty() && !t.starts_with("-Xmx") && !t.starts_with("-Xms") {
                jvm_args.push(t.to_string());
            }
        }

        let mut has_cp_arg = false;
        if let Some(raw_jvm) = merged.pointer("/arguments/jvm").and_then(|v| v.as_array()) {
            let expanded = expand_arg_list(raw_jvm, &vars, &features);
            if expanded.iter().any(|a| a == "-cp" || a == "-classpath") {
                has_cp_arg = true;
            }
            jvm_args.extend(expanded);
        } else {
            jvm_args.push(format!("-Djava.library.path={}", natives_dir.to_string_lossy()));
        }
        if !has_cp_arg {
            jvm_args.push("-cp".to_string());
            jvm_args.push(classpath);
        }

        let mut game_args: Vec<String> = Vec::new();
        if let Some(raw_game) = merged.pointer("/arguments/game").and_then(|v| v.as_array()) {
            game_args.extend(expand_arg_list(raw_game, &vars, &features));
        } else if let Some(legacy_args) = merged.get("minecraftArguments").and_then(|v| v.as_str()) {
            for tok in legacy_args.split_whitespace() {
                game_args.push(subst_vars(tok, &vars));
            }
        }

        if has_res && !game_args.iter().any(|a| a == "--width") {
            game_args.push("--width".to_string());
            game_args.push(win_w.to_string());
            game_args.push("--height".to_string());
            game_args.push(win_h.to_string());
        }
        if let Some(ref w) = qp_world {
            if !game_args.iter().any(|a| a == "--quickPlaySingleplayer") {
                game_args.push("--quickPlaySingleplayer".to_string());
                game_args.push(w.clone());
            }
            state.push_log(&inst_id, format!("[GreenPrism] Quick Play в мир: {}", w));
        } else if !srv.is_empty() && !use_qp_mp && !game_args.iter().any(|a| a == "--server") {
            if let Some((h, p)) = srv.rsplit_once(':') {
                game_args.push("--server".to_string());
                game_args.push(h.trim().to_string());
                game_args.push("--port".to_string());
                game_args.push(p.trim().to_string());
            } else {
                game_args.push("--server".to_string());
                game_args.push(srv.clone());
            }
        } else if use_qp_mp && !game_args.iter().any(|a| a == "--quickPlayMultiplayer") {
            game_args.push("--quickPlayMultiplayer".to_string());
            game_args.push(srv.clone());
        }
        if use_qp_mp && explicit_srv.is_some() {
            state.push_log(&inst_id, format!("[GreenPrism] Quick Play на сервер: {}", srv));
        }

        state.push_log(
            &inst_id,
            format!(
                "[GreenPrism] RAM: {} МБ • Java: {}",
                ram_mb,
                java_exe.display()
            ),
        );
        state.set_status(
            &format!("Запущено: {} ({} {})", inst_name, loader, version),
            Some(1.0),
            Some(true),
        );
        state.emit_event("state", json!(null));

        let log_file_path = inst_dir.join("greenprism_latest.log");
        let log_fh = File::create(&log_file_path).map_err(|e| e.to_string())?;
        let log_fh_err = log_fh.try_clone().map_err(|e| e.to_string())?;

        let mut cmd = Command::new(&java_exe);
        clean_java_cmd(&mut cmd);
        cmd.args(&jvm_args);
        cmd.arg(&main_class);
        cmd.args(&game_args);
        cmd.current_dir(&inst_dir);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::from(log_fh));
        cmd.stderr(Stdio::from(log_fh_err));
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW | 0x0000_0200);
        }

        let start_ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        started_at = Some(start_ts);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Не удалось запустить Java ({}): {}", java_exe.display(), e))?;
        *state.running_child_pid.lock().unwrap() = Some(child.id());

        state.discord.set_playing(&inst_name, &loader, &version);

        let hide_on_launch = state
            .config
            .read()
            .unwrap()
            .get("hide_on_launch")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if hide_on_launch {
            if let Some(handle) = state.app_handle.read().unwrap().as_ref() {
                if let Some(win) = handle.get_webview_window("main") {
                    if win.hide().is_ok() {
                        was_hidden = true;
                        state.push_log(
                            &inst_id,
                            "[GreenPrism] Окно лаунчера скрыто на время игры.".to_string(),
                        );
                    }
                }
            }
        }

        // Tail log file while process runs
        let exit_code: i32 = tokio::task::spawn_blocking({
            let st = state.clone();
            let iid = inst_id.clone();
            let lfp = log_file_path.clone();
            move || {
                let mut reader = File::open(&lfp).ok().map(BufReader::new);
                let mut line_buf = String::new();
                loop {
                    if st.closing.load(Ordering::Acquire) {
                        return 0;
                    }
                    let mut read_any = false;
                    if let Some(ref mut r) = reader {
                        line_buf.clear();
                        if let Ok(n) = r.read_line(&mut line_buf) {
                            if n > 0 {
                                read_any = true;
                                let trimmed = line_buf.trim_end_matches(&['\r', '\n'][..]);
                                st.push_log(&iid, trimmed.to_string());
                            }
                        }
                    }
                    if !read_any {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                if let Some(ref mut r) = reader {
                                    loop {
                                        line_buf.clear();
                                        match r.read_line(&mut line_buf) {
                                            Ok(0) | Err(_) => break,
                                            Ok(_) => {
                                                let trimmed = line_buf.trim_end_matches(&['\r', '\n'][..]);
                                                st.push_log(&iid, trimmed.to_string());
                                            }
                                        }
                                    }
                                }
                                return status.code().unwrap_or(-1);
                            }
                            Ok(None) => std::thread::sleep(Duration::from_millis(60)),
                            Err(_) => return -1,
                        }
                    }
                }
            }
        })
        .await
        .unwrap_or(-1);

        if state.closing.load(Ordering::Acquire) {
            return Ok(());
        }

        state.push_log(
            &inst_id,
            format!("[GreenPrism] Процесс завершён с кодом {}", exit_code),
        );
        if exit_code != 0 && !state.user_stopped.load(Ordering::Acquire) {
            state.set_status(
                &format!("Игра завершилась с ошибкой (код {})", exit_code),
                Some(0.0),
                Some(false),
            );
            let live_lines = state
                .logs
                .read()
                .unwrap()
                .get(&inst_id)
                .cloned()
                .unwrap_or_default();
            let mut report = crash_rescue::analyze_crash(
                &inst_dir,
                &inst,
                exit_code,
                &live_lines,
                Some(start_ts),
                global_ram as i64,
            );
            let full_log = report
                .as_object_mut()
                .and_then(|o| o.remove("full_log"))
                .and_then(|v| v.as_str().map(|s| s.to_string()))
                .unwrap_or_default();
            *state.last_crash_full_log.write().unwrap() = full_log;
            *state.last_crash_report.write().unwrap() = Some(report.clone());
            crash_payload = Some(report);
        } else {
            state.set_status("Игра закрыта. Готов к запуску.", Some(0.0), Some(false));
        }

        Ok(())
    }
    .await;

    if let Err(e) = res {
        state.push_log(&inst_id, format!("[ERROR] {}", e));
        state.set_status("Ошибка запуска", Some(0.0), Some(false));
        state.emit_toast(&format!("Ошибка: {}", e), "error");
    }

    state.discord.set_launcher_menu();
    if was_hidden && !state.closing.load(Ordering::Acquire) {
        if let Some(handle) = state.app_handle.read().unwrap().as_ref() {
            if let Some(win) = handle.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }
    }
    if let Some(ts) = started_at {
        if !state.closing.load(Ordering::Acquire) {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(ts);
            let elapsed = (now - ts).max(0.0) as i64;
            {
                let mut cfg = state.config.write().unwrap();
                if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
                    if let Some(slot) = arr
                        .iter_mut()
                        .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id.as_str()))
                    {
                        let prev = slot
                            .get("playtime_sec")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0);
                        slot["playtime_sec"] = json!(prev + elapsed);
                    }
                }
            }
            state.save_config();
        }
    }

    *state.running_child_pid.lock().unwrap() = None;
    *state.running_inst_id.write().unwrap() = None;
    state.is_busy.store(false, Ordering::Release);
    state.emit_event("state", json!(null));
    if crash_payload.is_some() && !state.closing.load(Ordering::Acquire) {
        state.emit_event("crash_rescue", json!(null));
    }
}
