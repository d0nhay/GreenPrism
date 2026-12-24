use regex::Regex;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::mc_launch;
use crate::state::AppState;
use crate::utils::{is_safe_single_name, safe_join};

fn read_tail_text(path: &Path, max_bytes: u64) -> String {
    let Ok(mut f) = File::open(path) else {
        return String::new();
    };
    let Ok(meta) = f.metadata() else {
        return String::new();
    };
    let size = meta.len();
    if size > max_bytes {
        let _ = f.seek(SeekFrom::Start(size - max_bytes));
    }
    let mut buf = Vec::new();
    let _ = f.read_to_end(&mut buf);
    String::from_utf8_lossy(&buf).to_string()
}

fn find_latest_file(dir: &Path, prefix: &str, suffix: &str, min_mtime: f64) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    let mut best: Option<(f64, PathBuf)> = None;
    let pref = prefix.to_lowercase();
    let suf = suffix.to_lowercase();
    for de in rd.flatten() {
        let p = de.path();
        if !p.is_file() {
            continue;
        }
        let low = de.file_name().to_string_lossy().to_lowercase();
        if (!pref.is_empty() && !low.starts_with(&pref))
            || (!suf.is_empty() && !low.ends_with(&suf))
        {
            continue;
        }
        let mt = de
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        if mt >= min_mtime && best.as_ref().map(|b| mt >= b.0).unwrap_or(true) {
            best = Some((mt, p));
        }
    }
    best.map(|x| x.1)
}

fn file_mtime_secs(p: &Path) -> f64 {
    fs::metadata(p)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn extract_primary_error(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    static RE_VM: OnceLock<Regex> = OnceLock::new();
    let re_vm = RE_VM.get_or_init(|| {
        Regex::new(r"(?i)Unrecognized VM option|Improperly specified VM option|Unrecognized option:").unwrap()
    });
    for ln in &lines {
        if re_vm.is_match(ln) {
            return ln.chars().take(260).collect();
        }
    }
    for ln in &lines {
        if let Some(rest) = ln.strip_prefix("Description:") {
            let d = rest.trim();
            if !d.is_empty() {
                return d.chars().take(260).collect();
            }
        }
    }
    if let Some(last) = lines.iter().rev().find(|l| l.starts_with("Caused by:")) {
        return last.chars().take(260).collect();
    }
    static RE_EXC: OnceLock<Regex> = OnceLock::new();
    let re_exc = RE_EXC.get_or_init(|| {
        Regex::new(r"([a-zA-Z0-9_.$]+(?:Exception|Error|Throwable)\s*:\s*.+|EXCEPTION_ACCESS_VIOLATION.*|Incompatible mods found!)").unwrap()
    });
    for ln in lines.iter().rev() {
        if ln.starts_with("at ") || ln.starts_with("[GreenPrism]") {
            continue;
        }
        if let Some(c) = re_exc.captures(ln) {
            return c[1].trim().chars().take(260).collect();
        }
    }
    for ln in lines.iter().rev() {
        if !ln.starts_with("[GreenPrism]")
            && (ln.contains("/FATAL]")
                || ln.contains("/ERROR]")
                || ln.contains("[FATAL]")
                || ln.contains("[ERROR]"))
        {
            return ln.chars().take(260).collect();
        }
    }
    lines
        .iter()
        .rev()
        .find(|l| !l.starts_with("[GreenPrism]"))
        .map(|s| s.chars().take(260).collect())
        .unwrap_or_default()
}

fn match_mod_jars(candidate: &str, jar_files: &[String]) -> Vec<String> {
    let clean = candidate.trim().to_lowercase();
    if clean.len() < 3 {
        return Vec::new();
    }
    let clean_nd = clean.replace(['-', '_', '.', ' '], "");
    jar_files
        .iter()
        .filter(|jf| {
            let jl = jf.to_lowercase();
            jl == clean
                || jl.contains(&clean)
                || (clean_nd.len() >= 4
                    && jl.replace(['-', '_', '.', ' '], "").contains(&clean_nd))
        })
        .cloned()
        .collect()
}

pub fn analyze_crash(
    inst_dir: &Path,
    inst: &Value,
    exit_code: i32,
    live_lines: &[String],
    launch_ts: Option<f64>,
    global_ram_mb: i64,
) -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let min_mtime = launch_ts.map(|t| t - 5.0).unwrap_or(now - 600.0);

    let crash_path = find_latest_file(&inst_dir.join("crash-reports"), "crash-", ".txt", min_mtime);
    let hs_err_path = find_latest_file(inst_dir, "hs_err_pid", ".log", min_mtime);
    let latest_p = inst_dir.join("logs").join("latest.log");
    let latest_path = if latest_p.is_file() && file_mtime_secs(&latest_p) >= min_mtime {
        Some(latest_p)
    } else {
        None
    };
    let gp_p = inst_dir.join("greenprism_latest.log");
    let gp_path = if gp_p.is_file() && file_mtime_secs(&gp_p) >= min_mtime {
        Some(gp_p)
    } else {
        None
    };

    let crash_text = crash_path
        .as_ref()
        .map(|p| read_tail_text(p, 96 * 1024))
        .unwrap_or_default();
    let hs_err_text = hs_err_path
        .as_ref()
        .map(|p| read_tail_text(p, 64 * 1024))
        .unwrap_or_default();
    let gp_text = gp_path
        .as_ref()
        .map(|p| read_tail_text(p, 96 * 1024))
        .unwrap_or_default();
    let latest_text = latest_path
        .as_ref()
        .map(|p| read_tail_text(p, 96 * 1024))
        .unwrap_or_default();
    let live_text: String = live_lines
        .iter()
        .filter(|l| !l.starts_with("[GreenPrism]"))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    let stdout_text = if !gp_text.trim().is_empty() {
        gp_text
    } else {
        live_text.clone()
    };

    let mut combined_parts = Vec::new();
    for p in [&crash_text, &hs_err_text, &stdout_text, &latest_text] {
        if !p.trim().is_empty() {
            combined_parts.push(p.as_str());
        }
    }
    let text = combined_parts.join("\n\n");

    let mut upload_parts = Vec::new();
    if !crash_text.is_empty() {
        let name = crash_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("crash.txt");
        upload_parts.push(format!("=== CRASH REPORT ({}) ===\n{}", name, crash_text));
    }
    if !hs_err_text.is_empty() {
        let name = hs_err_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("hs_err.log");
        upload_parts.push(format!("=== JVM CRASH ({}) ===\n{}", name, hs_err_text));
    }
    if !stdout_text.is_empty() {
        upload_parts.push(format!("=== PROCESS OUTPUT ===\n{}", stdout_text));
    }
    if !latest_text.is_empty() && latest_text != stdout_text {
        upload_parts.push(format!("=== logs/latest.log ===\n{}", latest_text));
    }
    let full_log = if upload_parts.is_empty() {
        text.clone()
    } else {
        upload_parts.join("\n\n")
    };

    let primary_error = extract_primary_error(&text);
    let preferred = if !crash_text.is_empty() {
        &crash_text
    } else if !hs_err_text.is_empty() {
        &hs_err_text
    } else if !stdout_text.is_empty() {
        &stdout_text
    } else {
        &latest_text
    };
    let excerpt: String = preferred.lines().take(45).collect::<Vec<_>>().join("\n");

    let inst_id = inst.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let inst_name = inst.get("name").and_then(|v| v.as_str()).unwrap_or("Сборка");
    let loader = inst.get("loader").and_then(|v| v.as_str()).unwrap_or("Vanilla");
    let mc_ver = inst.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let inst_ram = inst.get("ram_mb").and_then(|v| v.as_i64()).unwrap_or(0);
    let cur_ram = if inst_ram > 0 { inst_ram } else { global_ram_mb };

    let mut jar_files = Vec::new();
    if let Ok(rd) = fs::read_dir(inst_dir.join("mods")) {
        for de in rd.flatten() {
            let fn_s = de.file_name().to_string_lossy().to_string();
            if fn_s.to_lowercase().ends_with(".jar") {
                jar_files.push(fn_s);
            }
        }
    }

    let make_report = |kind: &str, severity: &str, title: &str, detail: &str, action: Value, culprits: Vec<String>| -> Value {
        json!({
            "inst_id": inst_id,
            "inst_name": inst_name,
            "loader": loader,
            "mc_version": mc_ver,
            "exit_code": exit_code,
            "kind": kind,
            "severity": severity,
            "title": title,
            "detail": detail,
            "primary_error": primary_error,
            "excerpt": excerpt,
            "crash_report_file": crash_path.as_ref().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or(""),
            "hs_err_file": hs_err_path.as_ref().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or(""),
            "culprit_files": culprits,
            "action": action,
            "full_log": full_log
        })
    };

    // 1. OutOfMemoryError
    if text.contains("OutOfMemoryError") || text.contains("GC overhead limit exceeded") {
        let new_ram = (cur_ram + 2048).min(16384);
        return make_report(
            "oom",
            "error",
            "Недостаточно оперативной памяти (RAM)",
            &format!(
                "Выделено {} МБ RAM — этого не хватило для запуска. Увеличь лимит до {} МБ и попробуй снова.",
                cur_ram, new_ram
            ),
            json!({
                "type": "increase_ram",
                "new_ram_mb": new_ram,
                "label": format!("Выделить {} МБ и перезапустить", new_ram)
            }),
            vec![],
        );
    }

    // 2. Java version mismatch
    if text.contains("UnsupportedClassVersionError") || text.contains("requires Java") {
        return make_report(
            "java_version",
            "error",
            "Неподходящая версия Java",
            "Версия Java не подходит для этой сборки Minecraft. Очисти «Свой путь к Java» в настройках для автоподбора нужного рантайма.",
            json!({ "type": "open_settings", "label": "Открыть настройки" }),
            vec![],
        );
    }

    // 3. Missing dependency
    static RE_FAB_DEP: OnceLock<Regex> = OnceLock::new();
    let re_fab = RE_FAB_DEP.get_or_init(|| {
        Regex::new(r"(?i)Install\s+([a-zA-Z0-9 _-]+?),\s+(?:any version|version[^\n]+)").unwrap()
    });
    static RE_FG_DEP: OnceLock<Regex> = OnceLock::new();
    let re_fg = RE_FG_DEP.get_or_init(|| {
        Regex::new(r"Missing or unsupported mandatory dependencies:[\s\S]{0,300}?Mod ID:\s*'([^']+)'").unwrap()
    });
    let dep = re_fab
        .captures(&text)
        .or_else(|| re_fg.captures(&text))
        .map(|c| c[1].trim().to_string())
        .unwrap_or_default();
    if !dep.is_empty()
        || text.contains("Incompatible mods found")
        || text.contains("ModResolutionException")
    {
        if !dep.is_empty() {
            return make_report(
                "missing_dep",
                "error",
                &format!("Не хватает зависимости: {}", dep),
                &format!(
                    "Одному из модов требуется библиотека «{}» (совместимая с {} {}).",
                    dep, loader, mc_ver
                ),
                json!({
                    "type": "search_modrinth",
                    "query": dep,
                    "label": format!("Найти «{}» на Modrinth", dep)
                }),
                vec![],
            );
        }
        return make_report(
            "missing_dep",
            "error",
            "Конфликт или нехватка зависимостей модов",
            "Загрузчик не смог разрешить зависимости. Проверь вкладку «Моды».",
            json!({ "type": "open_mods", "label": "Открыть список модов" }),
            vec![],
        );
    }

    // 4. GPU / OpenGL
    let low = text.to_lowercase();
    if low.contains("nvoglv64.dll")
        || low.contains("atio6axx.dll")
        || low.contains("glfw error")
        || low.contains("pixel format not accelerated")
    {
        return make_report(
            "gpu_driver",
            "error",
            "Сбой графического драйвера или OpenGL",
            "Обнови драйвер видеокарты или временно отключи шейдеры / моды рендеринга (Iris / OptiFine / Sodium).",
            json!({ "type": "open_mods", "label": "Открыть моды" }),
            vec![],
        );
    }

    // 5. Culprit mod via Mixin / Mod File
    static RE_CULP: OnceLock<Regex> = OnceLock::new();
    let re_culp = RE_CULP.get_or_init(|| {
        Regex::new(r"(?i)(?:Mod File:\s*([^\r\n]+?\.jar)|Mixin(?:Apply|Transformer)Error.*?from mod\s+([a-zA-Z0-9_.-]+))").unwrap()
    });
    for cap in re_culp.captures_iter(&text) {
        let cand = cap
            .get(1)
            .or_else(|| cap.get(2))
            .map(|m| m.as_str().trim())
            .unwrap_or("");
        let hits = match_mod_jars(cand, &jar_files);
        if let Some(hit) = hits.into_iter().next() {
            return make_report(
                "culprit_mod",
                "error",
                "Сбой вызван конкретным модом",
                &format!(
                    "По логу сбой связан с модом «{}». Можно безопасно отключить его (.disabled) и перезапустить игру.",
                    hit
                ),
                json!({
                    "type": "disable_mod",
                    "filenames": [hit],
                    "label": format!("Отключить {}", hit)
                }),
                vec![hit],
            );
        }
    }

    // 6. Broken profile
    if low.contains("couldn't locate the game")
        || low.contains("absent from the class path")
        || low.contains("cannot find launch target")
        || low.contains("can't connect to socks proxy")
    {
        return make_report(
            "broken_profile",
            "error",
            "Повреждены файлы версии или загрузчика",
            "Нажми «Починить сборку» — лаунчер перепроверит и переустановит профиль.",
            json!({ "type": "repair_instance", "label": "Починить сборку" }),
            vec![],
        );
    }

    make_report(
        "unknown",
        "warn",
        &format!("Игра завершилась с ошибкой (код {})", exit_code),
        "Точную причину автоматически определить не удалось. Вы можете посмотреть фрагмент лога или загрузить его на mclo.gs.",
        json!({ "type": "open_logs", "label": "Открыть полную консоль" }),
        vec![],
    )
}

pub fn analyze_instance_logs(state: &AppState, inst_id: &str) -> Value {
    let lines = state
        .logs
        .read()
        .unwrap()
        .get(inst_id)
        .cloned()
        .unwrap_or_default();
    let text = lines.join("\n");
    if text.trim().is_empty() {
        return json!([]);
    }
    let mut findings = Vec::new();
    if text.contains("UnsupportedClassVersionError") || text.contains("requires Java") {
        findings.push(json!({
            "severity": "error",
            "title": "Неподходящая версия Java",
            "detail": "Укажите путь к javaw.exe в настройках или оставьте поле пустым для автовыбора.",
            "action": "settings",
            "action_label": "Открыть настройки"
        }));
    }
    if text.contains("OutOfMemoryError") || text.contains("GC overhead limit exceeded") {
        findings.push(json!({
            "severity": "error",
            "title": "Недостаточно оперативной памяти (RAM)",
            "detail": "Увеличьте лимит RAM в настройках (для сборок с модами обычно требуется 4–8 ГБ).",
            "action": "settings",
            "action_label": "Настроить RAM"
        }));
    }
    if text.contains("Incompatible mods found") || text.contains("ModResolutionException") {
        findings.push(json!({
            "severity": "error",
            "title": "Конфликт или нехватка зависимостей",
            "detail": "Загрузчик не смог разрешить зависимости модов. Проверьте вкладку «Моды».",
            "action": "mods",
            "action_label": "К списку модов"
        }));
    }
    if text.contains("MixinApplyError") || text.contains("MixinTransformerError") {
        findings.push(json!({
            "severity": "warn",
            "title": "Конфликт Mixin",
            "detail": "Отключите недавно добавленные моды во вкладке «Моды» для проверки.",
            "action": "mods",
            "action_label": "Открыть моды"
        }));
    }
    if text.contains("GLFW error") || text.contains("Pixel format not accelerated") {
        findings.push(json!({
            "severity": "error",
            "title": "Ошибка OpenGL / GLFW",
            "detail": "Обновите драйвер видеокарты или отключите несовместимый мод рендеринга / шейдер.",
            "action": "none",
            "action_label": ""
        }));
    }
    Value::Array(findings)
}

pub fn rescue_increase_ram_and_relaunch(
    state: Arc<AppState>,
    inst_id: &str,
    new_ram_mb: i64,
) -> Value {
    if state.find_instance(inst_id).is_none() {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    }
    let mb = (((new_ram_mb as f64 / 128.0).round() * 128.0) as i64).clamp(1024, 16384);
    {
        let mut cfg = state.config.write().unwrap();
        if let Some(arr) = cfg.get_mut("instances").and_then(|v| v.as_array_mut()) {
            if let Some(slot) = arr
                .iter_mut()
                .find(|i| i.get("id").and_then(|v| v.as_str()) == Some(inst_id))
            {
                slot["ram_mb"] = json!(mb);
            }
        }
    }
    state.save_config();
    let mut res = mc_launch::launch_instance(state.clone(), inst_id.to_string(), false, None, None);
    if let Some(obj) = res.as_object_mut() {
        obj.insert("ram_mb".to_string(), json!(mb));
        obj.insert("state".to_string(), state.get_state_json());
    }
    res
}

pub fn rescue_disable_mods(state: &AppState, inst_id: &str, filenames: &[String]) -> Value {
    if state.find_instance(inst_id).is_none() {
        return json!({ "ok": false, "error": "Сборка не найдена" });
    }
    let Ok(inst_dir) = safe_join(&state.instances_dir, inst_id, false) else {
        return json!({ "ok": false, "error": "Некорректный путь сборки" });
    };
    let mods_dir = inst_dir.join("mods");
    let mut disabled = Vec::new();
    let mut errors = Vec::new();
    for raw_fn in filenames {
        let fn_s = raw_fn.trim();
        if !is_safe_single_name(fn_s) {
            continue;
        }
        let Ok(src) = safe_join(&mods_dir, fn_s, false) else {
            continue;
        };
        if !src.exists() {
            continue;
        }
        if fn_s.ends_with(".disabled") {
            disabled.push(fn_s.to_string());
            continue;
        }
        let mut dst_name = format!("{}.disabled", fn_s);
        if mods_dir.join(&dst_name).exists() {
            dst_name = format!("{}_{}.disabled", fn_s, chrono::Utc::now().timestamp());
        }
        match fs::rename(&src, mods_dir.join(dst_name)) {
            Ok(_) => disabled.push(fn_s.to_string()),
            Err(e) => errors.push(format!("{}: {}", fn_s, e)),
        }
    }
    json!({
        "ok": !disabled.is_empty(),
        "disabled": disabled,
        "errors": errors,
        "state": state.get_state_json()
    })
}

pub fn get_last_crash_report(state: &AppState) -> Value {
    state
        .last_crash_report
        .read()
        .unwrap()
        .clone()
        .unwrap_or(Value::Null)
}

pub async fn rescue_upload_mclogs(state: &AppState, inst_id: Option<&str>) -> Value {
    let mut content = state.last_crash_full_log.read().unwrap().clone();
    if content.trim().is_empty() {
        if let Some(iid) = inst_id {
            let lines = state
                .logs
                .read()
                .unwrap()
                .get(iid)
                .cloned()
                .unwrap_or_default();
            content = lines.join("\n");
        }
    }
    let text = content.trim();
    if text.is_empty() {
        return json!({ "ok": false, "error": "Лог пуст — нечего загружать" });
    }
    let trimmed: String = if text.len() > 500_000 {
        text[text.len() - 500_000..].to_string()
    } else {
        text.to_string()
    };

    let resp = match state
        .http
        .post("https://api.mclo.gs/1/log")
        .timeout(Duration::from_secs(20))
        .form(&[("content", trimmed.as_str())])
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => return json!({ "ok": false, "error": format!("mclo.gs HTTP {}", r.status()) }),
        Err(e) => return json!({ "ok": false, "error": format!("Не удалось загрузить лог на mclo.gs: {}", e) }),
    };
    let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));
    if data.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        if let Some(url) = data.get("url").and_then(|v| v.as_str()) {
            return json!({
                "ok": true,
                "url": url,
                "raw": data.get("raw").and_then(|v| v.as_str()).unwrap_or("")
            });
        }
    }
    json!({
        "ok": false,
        "error": data.get("error").and_then(|v| v.as_str()).unwrap_or("Сервис mclo.gs вернул ошибку")
    })
}
