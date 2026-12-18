use regex::Regex;
use serde_json::{json, Value};
use std::fs;
use std::sync::OnceLock;
use std::time::Duration;

use crate::dialogs;
use crate::state::AppState;
use crate::utils::{download_file, format_mc_uuid, image_bytes_to_data_uri, replace_file};

pub fn switch_account(state: &AppState, account_id: &str) -> Value {
    let mut badge = "";
    let mut uname = String::new();
    let mut found = false;
    {
        let mut cfg = state.config.write().unwrap();
        let mut accs = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if let Some(pos) = accs
            .iter()
            .position(|a| a.get("id").and_then(|v| v.as_str()) == Some(account_id))
        {
            let target = accs.remove(pos);
            badge = if target.get("type").and_then(|v| v.as_str()) == Some("elyby") {
                " (Ely.by)"
            } else {
                ""
            };
            uname = target
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("Player")
                .to_string();
            accs.insert(0, target);
            cfg["accounts"] = Value::Array(accs);
            cfg["active_account_id"] = json!(account_id);
            AppState::sync_profiles_legacy(&mut cfg);
            found = true;
        }
    }
    if found {
        state.save_config();
        state.set_status(&format!("Профиль: {}{}", uname, badge), Some(0.0), Some(false));
    }
    state.get_state_json()
}

pub fn switch_profile(state: &AppState, username: &str) -> Value {
    let clean = username.trim();
    if clean.is_empty() {
        return state.get_state_json();
    }
    let match_id = {
        let cfg = state.config.read().unwrap();
        cfg.get("accounts")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter().find(|a| {
                    a.get("username")
                        .and_then(|v| v.as_str())
                        .map(|u| u.eq_ignore_ascii_case(clean))
                        .unwrap_or(false)
                })
            })
            .and_then(|a| a.get("id").and_then(|v| v.as_str()))
            .map(|s| s.to_string())
    };
    if let Some(aid) = match_id {
        return switch_account(state, &aid);
    }
    let res = add_profile(state, clean);
    res.get("state")
        .cloned()
        .unwrap_or_else(|| state.get_state_json())
}

pub fn add_profile(state: &AppState, username: &str) -> Value {
    let clean = username.trim();
    if clean.is_empty() {
        return json!({ "ok": false, "error": "Введи никнейм" });
    }
    if clean.chars().count() > 24 {
        return json!({ "ok": false, "error": "Никнейм слишком длинный (макс. 24 символа)" });
    }
    {
        let mut cfg = state.config.write().unwrap();
        let mut accs = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let aid = format!("offline:{}", clean.to_lowercase());
        if let Some(pos) = accs
            .iter()
            .position(|a| a.get("id").and_then(|v| v.as_str()) == Some(aid.as_str()))
        {
            let mut ex = accs.remove(pos);
            ex["username"] = json!(clean);
            accs.insert(0, ex);
        } else {
            accs.insert(
                0,
                json!({
                    "id": aid,
                    "type": "offline",
                    "username": clean,
                    "uuid": ""
                }),
            );
        }
        cfg["accounts"] = Value::Array(accs);
        cfg["active_account_id"] = json!(aid);
        AppState::sync_profiles_legacy(&mut cfg);
    }
    state.save_config();
    json!({ "ok": true, "state": state.get_state_json() })
}

pub async fn delete_account(state: &AppState, account_id: &str) -> Value {
    let ely_tokens = {
        let cfg = state.config.read().unwrap();
        cfg.get("accounts")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter()
                    .find(|a| a.get("id").and_then(|v| v.as_str()) == Some(account_id))
            })
            .filter(|a| a.get("type").and_then(|v| v.as_str()) == Some("elyby"))
            .and_then(|a| {
                let at = a.get("access_token").and_then(|v| v.as_str()).unwrap_or("");
                let ct = a.get("client_token").and_then(|v| v.as_str()).unwrap_or("");
                if at.is_empty() {
                    None
                } else {
                    Some((at.to_string(), ct.to_string()))
                }
            })
    };

    if let Some((at, ct)) = ely_tokens {
        let _ = state
            .http
            .post("https://authserver.ely.by/auth/invalidate")
            .timeout(Duration::from_secs(4))
            .json(&json!({ "accessToken": at, "clientToken": ct }))
            .send()
            .await;
    }

    {
        let mut cfg = state.config.write().unwrap();
        let mut accs: Vec<Value> = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.get("id").and_then(|v| v.as_str()) != Some(account_id))
            .collect();
        if accs.is_empty() {
            accs.push(json!({
                "id": "offline:player",
                "type": "offline",
                "username": "Player",
                "uuid": ""
            }));
        }
        let need_reset = cfg.get("active_account_id").and_then(|v| v.as_str()) == Some(account_id);
        let new_active = if need_reset {
            accs[0]
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("offline:player")
                .to_string()
        } else {
            cfg.get("active_account_id")
                .and_then(|v| v.as_str())
                .unwrap_or("offline:player")
                .to_string()
        };
        cfg["accounts"] = Value::Array(accs);
        cfg["active_account_id"] = json!(new_active);
        AppState::sync_profiles_legacy(&mut cfg);
    }
    state.save_config();
    state.get_state_json()
}

pub async fn delete_profile(state: &AppState, username: &str) -> Value {
    let clean = username.trim();
    let aid = {
        let cfg = state.config.read().unwrap();
        cfg.get("accounts")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter().find(|a| {
                    a.get("username")
                        .and_then(|v| v.as_str())
                        .map(|u| u.eq_ignore_ascii_case(clean))
                        .unwrap_or(false)
                })
            })
            .and_then(|a| a.get("id").and_then(|v| v.as_str()))
            .map(|s| s.to_string())
    };
    if let Some(id) = aid {
        return delete_account(state, &id).await;
    }
    state.get_state_json()
}

pub async fn elyby_login(state: &AppState, login: &str, password: &str, totp_code: &str) -> Value {
    let clean_login = login.trim();
    static RE_WS: OnceLock<Regex> = OnceLock::new();
    let re_ws = RE_WS.get_or_init(|| Regex::new(r"\s+").unwrap());
    let clean_totp = re_ws.replace_all(totp_code, "").to_string();

    if clean_login.is_empty() || password.is_empty() {
        return json!({ "ok": false, "error": "Введи логин/email и пароль от Ely.by" });
    }

    let client_token = uuid::Uuid::new_v4().simple().to_string();
    let full_pass = if clean_totp.is_empty() {
        password.to_string()
    } else {
        format!("{}:{}", password, clean_totp)
    };
    let payload = json!({
        "username": clean_login,
        "password": full_pass,
        "clientToken": client_token,
        "requestUser": true
    });

    let resp = match state
        .http
        .post("https://authserver.ely.by/auth/authenticate")
        .timeout(Duration::from_secs(15))
        .json(&payload)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => return json!({ "ok": false, "error": format!("Ошибка подключения к Ely.by: {}", e) }),
    };

    let status = resp.status();
    let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));

    if !status.is_success() {
        let err_msg = data
            .get("errorMessage")
            .or_else(|| data.get("error"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        let low = err_msg.to_lowercase();
        if low.contains("two factor") || low.contains("totp") || low.contains("2fa") {
            return json!({
                "ok": false,
                "need_2fa": true,
                "error": "Аккаунт защищён 2FA. Введи 6-значный код из приложения."
            });
        }
        if low.contains("invalid credentials") || status.as_u16() == 401 || status.as_u16() == 403 {
            return json!({ "ok": false, "error": "Неверный логин, пароль или код 2FA." });
        }
        return json!({ "ok": false, "error": format!("Ely.by: {}", err_msg) });
    }

    let access_token = data
        .get("accessToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let resp_client = data
        .get("clientToken")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(client_token);
    let sel = data.get("selectedProfile").cloned().unwrap_or(json!({}));
    let uname = sel
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let uid = format_mc_uuid(sel.get("id").and_then(|v| v.as_str()).unwrap_or(""));

    if access_token.is_empty() || uname.is_empty() || uid.is_empty() {
        return json!({ "ok": false, "error": "Ely.by вернул неполный ответ авторизации" });
    }

    let aid = format!("elyby:{}", uid);
    {
        let mut cfg = state.config.write().unwrap();
        let mut accs: Vec<Value> = cfg
            .get("accounts")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.get("id").and_then(|v| v.as_str()) != Some(aid.as_str()))
            .collect();
        accs.insert(
            0,
            json!({
                "id": aid,
                "type": "elyby",
                "username": uname,
                "uuid": uid,
                "access_token": access_token,
                "client_token": resp_client
            }),
        );
        cfg["accounts"] = Value::Array(accs);
        cfg["active_account_id"] = json!(aid);
        AppState::sync_profiles_legacy(&mut cfg);
    }
    state.save_config();

    {
        let mut cache = state.skin_cache.write().unwrap();
        let low = uname.to_lowercase();
        cache.retain(|(_, u), _| u != &low);
    }

    state.set_status(&format!("Вход выполнен: {} (Ely.by)", uname), Some(0.0), Some(false));
    json!({
        "ok": true,
        "username": uname,
        "state": state.get_state_json()
    })
}

pub async fn refresh_elyby_account(
    state: &AppState,
    mut acc: Value,
    inst_id: Option<&str>,
) -> Result<Value, String> {
    let access_token = acc
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let client_token = acc
        .get("client_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if access_token.is_empty() {
        return Err("Сессия Ely.by пуста. Войди заново в окне «Профили и 3D-скин».".to_string());
    }

    match state
        .http
        .post("https://authserver.ely.by/auth/validate")
        .timeout(Duration::from_secs(8))
        .json(&json!({ "accessToken": access_token, "clientToken": client_token }))
        .send()
        .await
    {
        Ok(r) if r.status().as_u16() == 204 => return Ok(acc),
        Err(e) => {
            if let Some(iid) = inst_id {
                state.push_log(
                    iid,
                    format!(
                        "[Ely.by] Не удалось проверить токен ({}), запускаю с кэшированной сессией...",
                        e
                    ),
                );
            }
            return Ok(acc);
        }
        _ => {}
    }

    match state
        .http
        .post("https://authserver.ely.by/auth/refresh")
        .timeout(Duration::from_secs(10))
        .json(&json!({
            "accessToken": access_token,
            "clientToken": client_token,
            "requestUser": true
        }))
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => {
            if let Ok(rdata) = r.json::<Value>().await {
                if let Some(nt) = rdata.get("accessToken").and_then(|v| v.as_str()) {
                    if !nt.trim().is_empty() {
                        acc["access_token"] = json!(nt.trim());
                    }
                }
                if let Some(ct) = rdata.get("clientToken").and_then(|v| v.as_str()) {
                    if !ct.trim().is_empty() {
                        acc["client_token"] = json!(ct.trim());
                    }
                }
                if let Some(sel) = rdata.get("selectedProfile") {
                    if let Some(n) = sel.get("name").and_then(|v| v.as_str()) {
                        if !n.trim().is_empty() {
                            acc["username"] = json!(n.trim());
                        }
                    }
                    if let Some(id) = sel.get("id").and_then(|v| v.as_str()) {
                        let uid = format_mc_uuid(id);
                        if !uid.is_empty() {
                            acc["uuid"] = json!(uid);
                        }
                    }
                }
                let aid = acc
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                {
                    let mut cfg = state.config.write().unwrap();
                    if let Some(arr) = cfg.get_mut("accounts").and_then(|v| v.as_array_mut()) {
                        if let Some(slot) = arr
                            .iter_mut()
                            .find(|a| a.get("id").and_then(|v| v.as_str()) == Some(aid.as_str()))
                        {
                            *slot = acc.clone();
                        }
                    }
                    AppState::sync_profiles_legacy(&mut cfg);
                }
                state.save_config();
                if let Some(iid) = inst_id {
                    state.push_log(
                        iid,
                        format!(
                            "[Ely.by] Токен сессии обновлён ({}).",
                            acc.get("username").and_then(|v| v.as_str()).unwrap_or("")
                        ),
                    );
                }
            }
            Ok(acc)
        }
        Ok(r) if r.status().as_u16() == 401 || r.status().as_u16() == 403 => {
            Err("Сессия Ely.by истекла. Открой «Профили» и войди в Ely.by заново.".to_string())
        }
        Ok(_) => Ok(acc),
        Err(e) => {
            if let Some(iid) = inst_id {
                state.push_log(
                    iid,
                    format!(
                        "[Ely.by] Ошибка обновления токена ({}), пробую запуск с текущим токеном...",
                        e
                    ),
                );
            }
            Ok(acc)
        }
    }
}

pub async fn ensure_authlib_injector(
    state: &AppState,
    inst_id: Option<&str>,
) -> Result<String, String> {
    let target = &state.authlib_injector_path;
    if let Ok(meta) = fs::metadata(target) {
        if meta.is_file() && meta.len() > 100 * 1024 {
            return Ok(target.to_string_lossy().to_string());
        }
    }

    state.set_status("Загрузка authlib-injector (Ely.by)...", Some(0.88), Some(true));
    if let Some(iid) = inst_id {
        state.push_log(
            iid,
            "[Ely.by] Скачиваю authlib-injector.jar для поддержки скинов и авторизации..."
                .to_string(),
        );
    }

    let mut dl_urls = Vec::new();
    for murl in [
        "https://authlib-injector.yushi.moe/artifact/latest.json",
        "https://bmclapi2.bangbang93.com/mirrors/authlib-injector/artifact/latest.json",
    ] {
        if let Ok(r) = state
            .http
            .get(murl)
            .timeout(Duration::from_secs(10))
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(data) = r.json::<Value>().await {
                    if let Some(du) = data.get("download_url").and_then(|v| v.as_str()) {
                        let s = du.trim().to_string();
                        if !s.is_empty() && !dl_urls.contains(&s) {
                            dl_urls.push(s);
                        }
                    }
                }
            }
        }
    }
    dl_urls.push(
        "https://authlib-injector.yushi.moe/artifact/53/authlib-injector-1.2.5.jar".to_string(),
    );

    let tmp_path = target.with_extension("jar.tmp");
    let mut last_err = String::new();
    for du in dl_urls {
        match download_file(state, &du, &tmp_path, true, "").await {
            Ok(_) => {
                let valid = fs::metadata(&tmp_path)
                    .map(|m| m.len() > 100 * 1024)
                    .unwrap_or(false)
                    && fs::read(&tmp_path)
                        .map(|b| b.len() >= 2 && &b[0..2] == b"PK")
                        .unwrap_or(false);
                if valid {
                    match replace_file(&tmp_path, target) {
                        Ok(_) => {
                            if let Some(iid) = inst_id {
                                state.push_log(
                                    iid,
                                    format!(
                                        "[Ely.by] authlib-injector готов: {}",
                                        target.display()
                                    ),
                                );
                            }
                            return Ok(target.to_string_lossy().to_string());
                        }
                        Err(e) => {
                            let _ = fs::remove_file(&tmp_path);
                            if fs::metadata(target)
                                .map(|m| m.is_file() && m.len() > 0)
                                .unwrap_or(false)
                            {
                                if let Some(iid) = inst_id {
                                    state.push_log(
                                        iid,
                                        format!(
                                            "[Ely.by] Файл занят ({}), использую существующий authlib-injector.jar",
                                            e
                                        ),
                                    );
                                }
                                return Ok(target.to_string_lossy().to_string());
                            }
                            last_err = e;
                        }
                    }
                }
                let _ = fs::remove_file(&tmp_path);
            }
            Err(e) => {
                last_err = e;
                let _ = fs::remove_file(&tmp_path);
            }
        }
    }

    if fs::metadata(target)
        .map(|m| m.is_file() && m.len() > 0)
        .unwrap_or(false)
    {
        return Ok(target.to_string_lossy().to_string());
    }
    Err(format!(
        "Не удалось скачать authlib-injector для Ely.by: {}",
        last_err
    ))
}

pub async fn get_skin_texture(
    state: &AppState,
    username: &str,
    account_type: Option<&str>,
) -> Value {
    let clean = username.trim();
    let clean = if clean.is_empty() { "Player" } else { clean };

    let atype = if let Some(t) = account_type {
        if t.is_empty() {
            infer_account_type(state, clean)
        } else {
            t.to_string()
        }
    } else {
        infer_account_type(state, clean)
    };

    let cache_key = (atype.clone(), clean.to_lowercase());
    if let Some(cached) = state.skin_cache.read().unwrap().get(&cache_key).cloned() {
        return json!({
            "ok": true,
            "uri": cached.get("uri").and_then(|v| v.as_str()).unwrap_or(""),
            "slim": cached.get("slim").and_then(|v| v.as_bool()).unwrap_or(false),
            "source": cached.get("source").and_then(|v| v.as_str()).unwrap_or(&atype),
            "username": clean
        });
    }

    let qname = urlencoding::encode(clean).to_string();

    if atype == "elyby" {
        let tex_url = format!("https://skinsystem.ely.by/textures/{}", qname);
        if let Ok(rt) = state
            .http
            .get(&tex_url)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            if rt.status().is_success() {
                if let Ok(tdata) = rt.json::<Value>().await {
                    let skin_info = tdata.get("SKIN").cloned().unwrap_or(json!({}));
                    let surl = skin_info
                        .get("url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let is_slim = skin_info
                        .pointer("/metadata/model")
                        .and_then(|v| v.as_str())
                        .map(|s| s.eq_ignore_ascii_case("slim"))
                        .unwrap_or(false);
                    if !surl.is_empty() {
                        if let Ok(rs) = state
                            .http
                            .get(&surl)
                            .timeout(Duration::from_secs(8))
                            .send()
                            .await
                        {
                            if rs.status().is_success() {
                                if let Ok(bytes) = rs.bytes().await {
                                    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                                        let uri = image_bytes_to_data_uri(&bytes, 512 * 1024);
                                        if !uri.is_empty() {
                                            state.skin_cache.write().unwrap().insert(
                                                cache_key,
                                                json!({ "uri": uri, "slim": is_slim, "source": "elyby" }),
                                            );
                                            return json!({
                                                "ok": true,
                                                "uri": uri,
                                                "slim": is_slim,
                                                "source": "elyby",
                                                "username": clean
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        let fallback = format!("https://skinsystem.ely.by/skins/{}.png", qname);
        if let Ok(r) = state
            .http
            .get(&fallback)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(bytes) = r.bytes().await {
                    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                        let uri = image_bytes_to_data_uri(&bytes, 512 * 1024);
                        if !uri.is_empty() {
                            state.skin_cache.write().unwrap().insert(
                                cache_key,
                                json!({ "uri": uri, "slim": false, "source": "elyby" }),
                            );
                            return json!({
                                "ok": true,
                                "uri": uri,
                                "slim": false,
                                "source": "elyby",
                                "username": clean
                            });
                        }
                    }
                }
            }
        }
    }

    for u in [
        format!("https://mc-heads.net/skin/{}", qname),
        format!("https://minotar.net/skin/{}", qname),
    ] {
        if let Ok(r) = state
            .http
            .get(&u)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            if r.status().is_success() {
                if let Ok(bytes) = r.bytes().await {
                    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                        let uri = image_bytes_to_data_uri(&bytes, 512 * 1024);
                        if !uri.is_empty() {
                            state.skin_cache.write().unwrap().insert(
                                cache_key,
                                json!({ "uri": uri, "slim": false, "source": "mojang" }),
                            );
                            return json!({
                                "ok": true,
                                "uri": uri,
                                "slim": false,
                                "source": "mojang",
                                "username": clean
                            });
                        }
                    }
                }
            }
        }
    }

    json!({ "ok": false, "uri": "", "slim": false, "source": atype, "username": clean })
}

fn infer_account_type(state: &AppState, clean: &str) -> String {
    let active = state.get_active_account();
    if active
        .get("username")
        .and_then(|v| v.as_str())
        .map(|u| u.eq_ignore_ascii_case(clean))
        .unwrap_or(false)
    {
        return active
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("offline")
            .to_string();
    }
    let cfg = state.config.read().unwrap();
    cfg.get("accounts")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find(|a| {
                a.get("username")
                    .and_then(|v| v.as_str())
                    .map(|u| u.eq_ignore_ascii_case(clean))
                    .unwrap_or(false)
            })
        })
        .and_then(|a| a.get("type").and_then(|v| v.as_str()))
        .unwrap_or("offline")
        .to_string()
}

pub async fn pick_local_skin_file() -> Value {
    let Some(path) = dialogs::pick_open_file("Скин Minecraft", "Скин Minecraft", &["png"]).await
    else {
        return json!({ "ok": false, "cancelled": true });
    };
    let Ok(bytes) = fs::read(&path) else {
        return json!({ "ok": false, "error": "Не удалось прочитать файл" });
    };
    let uri = image_bytes_to_data_uri(&bytes, 512 * 1024);
    if uri.is_empty() {
        return json!({ "ok": false, "error": "Выбери корректный PNG-файл скина" });
    }
    json!({ "ok": true, "uri": uri })
}
