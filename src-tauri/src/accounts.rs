use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Manager;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use crate::dialogs;
use crate::state::AppState;
use crate::utils::{format_mc_uuid, image_bytes_to_data_uri};

pub const MS_CLIENT_ID: &str = "2aafb0a4-8827-4f9a-a095-5a684cc7dd84";
const MS_SCOPE: &str = "XboxLive.signin offline_access";
const MS_AUTHORIZE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize";
const MS_DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MS_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

fn now_unix_sec() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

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
            badge = if target.get("type").and_then(|v| v.as_str()) == Some("msa") {
                " (Microsoft)"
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
    if !state.has_msa_account() {
        return json!({
            "ok": false,
            "error": "Для создания оффлайн-профиля сначала войдите в лицензионный аккаунт Microsoft."
        });
    }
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

        // Mojang compliance: offline profiles require at least one signed-in Microsoft account
        let still_has_msa = accs.iter().any(|a| {
            a.get("type").and_then(|v| v.as_str()) == Some("msa")
                && !a
                    .get("uuid")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .is_empty()
        });
        if !still_has_msa {
            accs.clear();
        }

        let need_reset = cfg.get("active_account_id").and_then(|v| v.as_str()) == Some(account_id)
            || accs.is_empty();
        let new_active = if need_reset {
            accs.first()
                .and_then(|a| a.get("id").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string()
        } else {
            cfg.get("active_account_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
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

pub async fn ms_auth_start(state: &AppState) -> Value {
    let body = format!(
        "client_id={}&scope={}",
        urlencoding::encode(MS_CLIENT_ID),
        urlencoding::encode(MS_SCOPE)
    );
    let resp = match state
        .http
        .post(MS_DEVICE_CODE_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .timeout(Duration::from_secs(15))
        .body(body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("Не удалось подключиться к Microsoft: {}", e)
            });
        }
    };

    let status = resp.status();
    let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let msg = data
            .get("error_description")
            .or_else(|| data.get("error"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        return json!({ "ok": false, "error": format!("Microsoft: {}", msg) });
    }

    let device_code = data
        .get("device_code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let user_code = data
        .get("user_code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let verification_uri = data
        .get("verification_uri")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("https://www.microsoft.com/link")
        .to_string();
    let expires_in = data.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(900);
    let interval = data.get("interval").and_then(|v| v.as_i64()).unwrap_or(5).clamp(2, 30);

    if device_code.is_empty() || user_code.is_empty() {
        return json!({
            "ok": false,
            "error": "Microsoft вернул неполный ответ авторизации"
        });
    }

    json!({
        "ok": true,
        "device_code": device_code,
        "user_code": user_code,
        "verification_uri": verification_uri,
        "expires_in": expires_in,
        "interval": interval
    })
}

pub async fn ms_auth_poll(state: &AppState, device_code: &str) -> Value {
    let dc = device_code.trim();
    if dc.is_empty() {
        return json!({ "ok": false, "status": "error", "error": "Отсутствует код устройства" });
    }

    let body = format!(
        "grant_type={}&client_id={}&device_code={}",
        urlencoding::encode("urn:ietf:params:oauth:grant-type:device_code"),
        urlencoding::encode(MS_CLIENT_ID),
        urlencoding::encode(dc)
    );
    let resp = match state
        .http
        .post(MS_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .timeout(Duration::from_secs(15))
        .body(body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            return json!({
                "ok": false,
                "status": "error",
                "error": format!("Ошибка сети при проверке входа: {}", e)
            });
        }
    };

    let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));

    if let Some(err_code) = data.get("error").and_then(|v| v.as_str()) {
        return match err_code {
            "authorization_pending" => json!({ "ok": true, "status": "pending" }),
            "slow_down" => json!({ "ok": true, "status": "slow_down" }),
            "expired_token" => json!({
                "ok": false,
                "status": "expired",
                "error": "Срок действия кода истёк. Нажмите «Войти через Microsoft» ещё раз."
            }),
            "authorization_declined" => json!({
                "ok": false,
                "status": "declined",
                "error": "Вход отменён пользователем."
            }),
            _ => {
                let desc = data
                    .get("error_description")
                    .and_then(|v| v.as_str())
                    .unwrap_or(err_code);
                json!({
                    "ok": false,
                    "status": "error",
                    "error": format!("Microsoft: {}", desc)
                })
            }
        };
    }

    let ms_access = data
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let ms_refresh = data
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if ms_access.is_empty() {
        return json!({
            "ok": false,
            "status": "error",
            "error": "Microsoft не вернул токен доступа."
        });
    }

    let acc = match complete_msa_chain(state, &ms_access, &ms_refresh).await {
        Ok(a) => a,
        Err(e) => return json!({ "ok": false, "status": "error", "error": e }),
    };

    let (uname, state_json) = save_msa_account(state, acc);
    json!({
        "ok": true,
        "status": "done",
        "username": uname,
        "state": state_json
    })
}

fn save_msa_account(state: &AppState, acc: Value) -> (String, Value) {
    let aid = acc
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let uname = acc
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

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
        accs.insert(0, acc);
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

    state.set_status(&format!("Вход выполнен: {} (Microsoft)", uname), Some(0.0), Some(false));
    (uname, state.get_state_json())
}

enum BrowserAuthPhase {
    Waiting,
    Exchanging,
    Done { username: String },
    Error(String),
    Cancelled,
}

struct BrowserAuthSession {
    id: String,
    phase: BrowserAuthPhase,
    cancel_tx: Option<oneshot::Sender<()>>,
}

static BROWSER_AUTH: OnceLock<Mutex<Option<BrowserAuthSession>>> = OnceLock::new();

fn browser_auth_slot() -> &'static Mutex<Option<BrowserAuthSession>> {
    BROWSER_AUTH.get_or_init(|| Mutex::new(None))
}

fn set_browser_auth_phase(session_id: &str, phase: BrowserAuthPhase) {
    if let Ok(mut guard) = browser_auth_slot().lock() {
        if let Some(sess) = guard.as_mut() {
            if sess.id == session_id {
                sess.phase = phase;
            }
        }
    }
}

fn generate_pkce() -> (String, String) {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(&uuid::Uuid::new_v4().into_bytes());
    bytes[16..].copy_from_slice(&uuid::Uuid::new_v4().into_bytes());
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn render_callback_html(ok: bool, title: &str, subtitle: &str) -> String {
    let accent = if ok { "#10b981" } else { "#f87171" };
    let badge = if ok { "✓" } else { "✕" };
    format!(
        "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>GreenPrism Launcher</title>\
        <style>body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;background:#0c0f14;color:#f1f5f9;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;}}\
        .card{{max-width:420px;margin:20px;padding:32px 28px;border-radius:16px;background:#141922;border:1px solid rgba(255,255,255,0.09);text-align:center;box-shadow:0 24px 60px rgba(0,0,0,0.45);}}\
        .icon{{width:56px;height:56px;margin:0 auto 16px;border-radius:50%;display:flex;align-items:center;justify-content:center;font-size:28px;font-weight:700;color:{accent};background:rgba(255,255,255,0.05);border:1px solid {accent};}}\
        h1{{margin:0 0 10px;font-size:20px;font-weight:700;}}\
        p{{margin:0;font-size:14px;line-height:1.5;color:#94a3b8;}}</style></head>\
        <body><div class=\"card\"><div class=\"icon\">{badge}</div><h1>{t}</h1><p>{s}</p></div></body></html>",
        accent = accent,
        badge = badge,
        t = html_escape(title),
        s = html_escape(subtitle),
    )
}

async fn send_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let resp = if status.starts_with("204") {
        format!(
            "HTTP/1.1 {}\r\nConnection: close\r\n\r\n",
            status
        )
    } else {
        format!(
            "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
            status,
            content_type,
            body.as_bytes().len(),
            body
        )
    };
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.flush().await;
    let _ = stream.shutdown().await;
}

fn parse_query_params(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            let dec_k = urlencoding::decode(&k.replace('+', "%20"))
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| k.to_string());
            let dec_v = urlencoding::decode(&v.replace('+', "%20"))
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| v.to_string());
            (dec_k, dec_v)
        })
        .collect()
}

async fn accept_any(v4: &TcpListener, v6: &Option<TcpListener>) -> std::io::Result<TcpStream> {
    if let Some(l6) = v6.as_ref() {
        tokio::select! {
            res = v4.accept() => res.map(|(s, _)| s),
            res = l6.accept() => res.map(|(s, _)| s),
        }
    } else {
        v4.accept().await.map(|(s, _)| s)
    }
}

pub async fn ms_auth_browser_start(state: Arc<AppState>) -> Value {
    // Cancel any previous in-flight browser auth session
    let prev = browser_auth_slot().lock().ok().and_then(|mut g| g.take());
    if let Some(mut s) = prev {
        if let Some(tx) = s.cancel_tx.take() {
            let _ = tx.send(());
        }
    }

    let listener_v4 = match TcpListener::bind("127.0.0.1:0").await {
        Ok(l) => l,
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("Не удалось открыть локальный порт для входа: {}", e)
            });
        }
    };
    let port = match listener_v4.local_addr() {
        Ok(a) => a.port(),
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("Не удалось определить локальный порт: {}", e)
            });
        }
    };
    let listener_v6 = TcpListener::bind(format!("[::1]:{}", port)).await.ok();

    let redirect_uri = format!("http://localhost:{}", port);
    let (code_verifier, code_challenge) = generate_pkce();
    let oauth_state = uuid::Uuid::new_v4().simple().to_string();

    let auth_url = format!(
        "{}?client_id={}&response_type=code&redirect_uri={}&response_mode=query&scope={}&state={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        MS_AUTHORIZE_URL,
        urlencoding::encode(MS_CLIENT_ID),
        urlencoding::encode(&redirect_uri),
        urlencoding::encode(MS_SCOPE),
        urlencoding::encode(&oauth_state),
        urlencoding::encode(&code_challenge),
    );

    let session_id = uuid::Uuid::new_v4().simple().to_string();
    let (cancel_tx, cancel_rx) = oneshot::channel();
    if let Ok(mut guard) = browser_auth_slot().lock() {
        *guard = Some(BrowserAuthSession {
            id: session_id.clone(),
            phase: BrowserAuthPhase::Waiting,
            cancel_tx: Some(cancel_tx),
        });
    }

    let opened = open::that(&auth_url).is_ok();

    tokio::spawn(run_browser_auth_task(
        state,
        session_id.clone(),
        listener_v4,
        listener_v6,
        redirect_uri,
        code_verifier,
        oauth_state,
        cancel_rx,
    ));

    json!({
        "ok": true,
        "session_id": session_id,
        "auth_url": auth_url,
        "opened": opened
    })
}

#[allow(clippy::too_many_arguments)]
async fn run_browser_auth_task(
    state: Arc<AppState>,
    session_id: String,
    listener_v4: TcpListener,
    listener_v6: Option<TcpListener>,
    redirect_uri: String,
    code_verifier: String,
    expected_state: String,
    mut cancel_rx: oneshot::Receiver<()>,
) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(300);
    let auth_code: String;

    loop {
        let mut stream = tokio::select! {
            _ = &mut cancel_rx => {
                set_browser_auth_phase(&session_id, BrowserAuthPhase::Cancelled);
                return;
            }
            _ = tokio::time::sleep_until(deadline) => {
                set_browser_auth_phase(
                    &session_id,
                    BrowserAuthPhase::Error("Время ожидания входа истекло (5 мин). Попробуйте снова.".to_string()),
                );
                return;
            }
            accepted = accept_any(&listener_v4, &listener_v6) => {
                match accepted {
                    Ok(s) => s,
                    Err(_) => continue,
                }
            }
        };

        let mut buf = [0u8; 4096];
        let read_res = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await;
        let n = match read_res {
            Ok(Ok(n)) if n > 0 => n,
            _ => continue,
        };

        let req_text = String::from_utf8_lossy(&buf[..n]);
        let first_line = req_text.lines().next().unwrap_or("");
        let target = first_line.split_whitespace().nth(1).unwrap_or("/");
        let (path, query) = target.split_once('?').unwrap_or((target, ""));

        if path == "/favicon.ico" {
            send_http_response(&mut stream, "204 No Content", "text/plain", "").await;
            continue;
        }

        let params = parse_query_params(query);
        let get_param = |key: &str| -> Option<String> {
            params.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
        };

        let code_opt = get_param("code");
        let err_opt = get_param("error");
        if code_opt.is_none() && err_opt.is_none() {
            send_http_response(&mut stream, "204 No Content", "text/plain", "").await;
            continue;
        }

        if let Some(err_code) = err_opt {
            let msg = if err_code == "access_denied" {
                "Вход отменён пользователем.".to_string()
            } else {
                let desc = get_param("error_description").unwrap_or_else(|| err_code.clone());
                format!("Microsoft: {}", desc)
            };
            let html = render_callback_html(false, "Вход не выполнен", &msg);
            send_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", &html).await;
            set_browser_auth_phase(&session_id, BrowserAuthPhase::Error(msg));
            return;
        }

        let got_state = get_param("state").unwrap_or_default();
        if got_state != expected_state {
            let html = render_callback_html(
                false,
                "Ошибка безопасности",
                "Несовпадение параметра state. Закройте вкладку и попробуйте войти ещё раз.",
            );
            send_http_response(
                &mut stream,
                "400 Bad Request",
                "text/html; charset=utf-8",
                &html,
            )
            .await;
            continue;
        }

        if let Some(code) = code_opt.filter(|c| !c.trim().is_empty()) {
            let html = render_callback_html(
                true,
                "Вход выполнен!",
                "Можете закрыть эту вкладку и вернуться в GreenPrism Launcher.",
            );
            send_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", &html).await;
            auth_code = code;
            break;
        }
    }

    drop(listener_v4);
    drop(listener_v6);

    set_browser_auth_phase(&session_id, BrowserAuthPhase::Exchanging);

    let body = format!(
        "client_id={}&grant_type=authorization_code&code={}&redirect_uri={}&code_verifier={}&scope={}",
        urlencoding::encode(MS_CLIENT_ID),
        urlencoding::encode(&auth_code),
        urlencoding::encode(&redirect_uri),
        urlencoding::encode(&code_verifier),
        urlencoding::encode(MS_SCOPE),
    );
    let resp = match state
        .http
        .post(MS_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .timeout(Duration::from_secs(15))
        .body(body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            set_browser_auth_phase(
                &session_id,
                BrowserAuthPhase::Error(format!("Ошибка сети при обмене кода Microsoft: {}", e)),
            );
            return;
        }
    };

    let status = resp.status();
    let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));
    if !status.is_success() {
        let desc = data
            .get("error_description")
            .or_else(|| data.get("error"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        set_browser_auth_phase(
            &session_id,
            BrowserAuthPhase::Error(format!("Microsoft: {}", desc)),
        );
        return;
    }

    let ms_access = data
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let ms_refresh = data
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if ms_access.is_empty() {
        set_browser_auth_phase(
            &session_id,
            BrowserAuthPhase::Error("Microsoft не вернул токен доступа.".to_string()),
        );
        return;
    }

    let acc = match complete_msa_chain(&state, &ms_access, &ms_refresh).await {
        Ok(a) => a,
        Err(e) => {
            set_browser_auth_phase(&session_id, BrowserAuthPhase::Error(e));
            return;
        }
    };

    let (uname, _) = save_msa_account(&state, acc);

    if let Some(handle) = state.app_handle.read().unwrap().as_ref() {
        if let Some(win) = handle.get_webview_window("main") {
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }

    set_browser_auth_phase(&session_id, BrowserAuthPhase::Done { username: uname });
}

pub fn ms_auth_browser_poll(state: &AppState, session_id: &str) -> Value {
    let outcome = {
        let mut guard = match browser_auth_slot().lock() {
            Ok(g) => g,
            Err(_) => {
                return json!({
                    "ok": false,
                    "status": "error",
                    "error": "Внутренняя ошибка сессии входа."
                });
            }
        };
        let matches = guard
            .as_ref()
            .map(|s| s.id == session_id)
            .unwrap_or(false);
        if !matches {
            return json!({
                "ok": false,
                "status": "cancelled",
                "error": "Сессия входа не найдена."
            });
        }
        match guard.as_ref().unwrap().phase {
            BrowserAuthPhase::Waiting => return json!({ "ok": true, "status": "pending" }),
            BrowserAuthPhase::Exchanging => return json!({ "ok": true, "status": "exchanging" }),
            BrowserAuthPhase::Done { ref username } => {
                let u = username.clone();
                guard.take();
                Ok(u)
            }
            BrowserAuthPhase::Error(ref msg) => {
                let m = msg.clone();
                guard.take();
                Err(Some(m))
            }
            BrowserAuthPhase::Cancelled => {
                guard.take();
                Err(None)
            }
        }
    };

    match outcome {
        Ok(username) => json!({
            "ok": true,
            "status": "done",
            "username": username,
            "state": state.get_state_json()
        }),
        Err(Some(msg)) => json!({
            "ok": false,
            "status": "error",
            "error": msg
        }),
        Err(None) => json!({
            "ok": false,
            "status": "cancelled",
            "error": "Вход отменён."
        }),
    }
}

pub fn ms_auth_browser_cancel() -> Value {
    let prev = browser_auth_slot().lock().ok().and_then(|mut g| g.take());
    if let Some(mut s) = prev {
        if let Some(tx) = s.cancel_tx.take() {
            let _ = tx.send(());
        }
    }
    json!({ "ok": true })
}

async fn complete_msa_chain(
    state: &AppState,
    ms_access_token: &str,
    ms_refresh_token: &str,
) -> Result<Value, String> {
    // 1. Xbox Live (XBL) authentication
    let xbl_payload = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={}", ms_access_token)
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let xbl_resp = state
        .http
        .post(XBL_AUTH_URL)
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(15))
        .json(&xbl_payload)
        .send()
        .await
        .map_err(|e| format!("Ошибка Xbox Live: {}", e))?;
    if !xbl_resp.status().is_success() {
        return Err(format!("Xbox Live вернул HTTP {}", xbl_resp.status().as_u16()));
    }
    let xbl_data: Value = xbl_resp
        .json()
        .await
        .map_err(|e| format!("Не удалось разобрать ответ Xbox Live: {}", e))?;
    let xbl_token = xbl_data
        .get("Token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let uhs = xbl_data
        .pointer("/DisplayClaims/xui/0/uhs")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if xbl_token.is_empty() || uhs.is_empty() {
        return Err("Xbox Live вернул неполный ответ авторизации.".to_string());
    }

    // 2. XSTS authorization
    let xsts_payload = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let xsts_resp = state
        .http
        .post(XSTS_AUTH_URL)
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(15))
        .json(&xsts_payload)
        .send()
        .await
        .map_err(|e| format!("Ошибка XSTS: {}", e))?;
    let xsts_status = xsts_resp.status();
    let xsts_data: Value = xsts_resp.json().await.unwrap_or_else(|_| json!({}));
    if !xsts_status.is_success() {
        let xerr = xsts_data.get("XErr").and_then(|v| v.as_u64()).unwrap_or(0);
        let msg = match xerr {
            2148916233 => "У этого аккаунта Microsoft ещё нет профиля Xbox. Создайте его на xbox.com.",
            2148916235 => "Сервисы Xbox недоступны в вашем регионе.",
            2148916236 | 2148916237 => "Требуется подтверждение возраста аккаунта на xbox.com.",
            2148916238 => "Детский аккаунт Microsoft: добавьте его в семью (family.microsoft.com).",
            _ => "Ошибка авторизации Xbox Live (XSTS).",
        };
        return Err(msg.to_string());
    }
    let xsts_token = xsts_data
        .get("Token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if xsts_token.is_empty() {
        return Err("XSTS не вернул токен.".to_string());
    }

    // 3. Minecraft Services login
    let mc_login_payload = json!({
        "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_token)
    });
    let mc_resp = state
        .http
        .post(MC_LOGIN_URL)
        .header("Accept", "application/json")
        .timeout(Duration::from_secs(15))
        .json(&mc_login_payload)
        .send()
        .await
        .map_err(|e| format!("Ошибка входа в Minecraft Services: {}", e))?;
    let mc_status = mc_resp.status();
    let mc_data: Value = mc_resp.json().await.unwrap_or_else(|_| json!({}));
    if mc_status.as_u16() == 403 {
        return Err(
            "Mojang отклонил запрос (HTTP 403): приложение GreenPrism ещё ожидает одобрения App ID (aka.ms/mce-reviewappid)."
                .to_string(),
        );
    }
    if !mc_status.is_success() {
        let emsg = mc_data
            .get("errorMessage")
            .or_else(|| mc_data.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        return Err(format!(
            "Minecraft Services HTTP {}{}",
            mc_status.as_u16(),
            if emsg.is_empty() {
                String::new()
            } else {
                format!(": {}", emsg)
            }
        ));
    }
    let mc_token = mc_data
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let expires_in = mc_data.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(86400);
    if mc_token.is_empty() {
        return Err("Minecraft Services не вернул токен доступа.".to_string());
    }

    // 4. Minecraft profile & game ownership check
    let prof_resp = state
        .http
        .get(MC_PROFILE_URL)
        .header("Authorization", format!("Bearer {}", mc_token))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Ошибка получения профиля Minecraft: {}", e))?;
    if prof_resp.status().as_u16() == 404 {
        return Err("На этом аккаунте Microsoft нет купленной лицензии Minecraft: Java Edition.".to_string());
    }
    if !prof_resp.status().is_success() {
        return Err(format!(
            "Не удалось получить профиль Minecraft (HTTP {}).",
            prof_resp.status().as_u16()
        ));
    }
    let prof: Value = prof_resp
        .json()
        .await
        .map_err(|e| format!("Не удалось разобрать профиль Minecraft: {}", e))?;
    let raw_id = prof.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let uname = prof
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let uid = format_mc_uuid(raw_id);
    if uid.is_empty() || uname.is_empty() {
        return Err("На этом аккаунте Microsoft нет активного профиля Minecraft: Java Edition.".to_string());
    }

    let (skin_url, skin_variant) = prof
        .get("skins")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .find(|s| s.get("state").and_then(|v| v.as_str()) == Some("ACTIVE"))
                .or_else(|| arr.first())
        })
        .map(|s| {
            let url = s
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let var = if s
                .get("variant")
                .and_then(|v| v.as_str())
                .map(|x| x.eq_ignore_ascii_case("slim"))
                .unwrap_or(false)
            {
                "slim"
            } else {
                "classic"
            };
            (url, var.to_string())
        })
        .unwrap_or_else(|| (String::new(), "classic".to_string()));

    let expires_at = now_unix_sec() + expires_in;
    Ok(json!({
        "id": format!("msa:{}", uid),
        "type": "msa",
        "username": uname,
        "uuid": uid,
        "access_token": mc_token,
        "refresh_token": ms_refresh_token,
        "expires_at": expires_at,
        "skin_url": skin_url,
        "skin_variant": skin_variant
    }))
}

pub async fn refresh_msa_account(
    state: &AppState,
    acc: Value,
    inst_id: Option<&str>,
) -> Result<Value, String> {
    let cached_token = acc
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let expires_at = acc.get("expires_at").and_then(|v| v.as_i64()).unwrap_or(0);
    if !cached_token.is_empty() && expires_at > now_unix_sec() + 300 {
        return Ok(acc);
    }

    let refresh_token = acc
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if refresh_token.is_empty() {
        return Err("Сессия Microsoft пуста. Откройте «Профили» и войдите заново.".to_string());
    }

    let body = format!(
        "grant_type=refresh_token&client_id={}&refresh_token={}&scope={}",
        urlencoding::encode(MS_CLIENT_ID),
        urlencoding::encode(&refresh_token),
        urlencoding::encode(MS_SCOPE)
    );
    let resp = match state
        .http
        .post(MS_TOKEN_URL)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .timeout(Duration::from_secs(15))
        .body(body)
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => {
            if !cached_token.is_empty() {
                if let Some(iid) = inst_id {
                    state.push_log(
                        iid,
                        format!(
                            "[Microsoft] Не удалось обновить токен ({}), использую кэшированную сессию...",
                            e
                        ),
                    );
                }
                return Ok(acc);
            }
            return Err(format!("Ошибка подключения к Microsoft: {}", e));
        }
    };

    let status = resp.status();
    let data: Value = resp.json().await.unwrap_or_else(|_| json!({}));
    if status.as_u16() == 400 || status.as_u16() == 401 {
        return Err(
            "Сессия Microsoft истекла. Откройте «Профили» и войдите через Microsoft заново."
                .to_string(),
        );
    }
    if !status.is_success() {
        if !cached_token.is_empty() {
            return Ok(acc);
        }
        return Err(format!("Microsoft HTTP {}", status.as_u16()));
    }

    let new_ms_access = data
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let new_ms_refresh = data
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(refresh_token);
    if new_ms_access.is_empty() {
        return Err("Microsoft не вернул новый токен доступа.".to_string());
    }

    let updated = complete_msa_chain(state, &new_ms_access, &new_ms_refresh).await?;
    let aid = updated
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
                *slot = updated.clone();
            }
        }
        AppState::sync_profiles_legacy(&mut cfg);
    }
    state.save_config();

    if let Some(iid) = inst_id {
        state.push_log(
            iid,
            format!(
                "[Microsoft] Токен сессии обновлён ({}).",
                updated.get("username").and_then(|v| v.as_str()).unwrap_or("")
            ),
        );
    }
    Ok(updated)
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
            "source": cached.get("source").and_then(|v| v.as_str()).unwrap_or("mojang"),
            "username": clean
        });
    }

    // Try direct Mojang skin URL saved on the Microsoft account first
    let direct_skin = {
        let cfg = state.config.read().unwrap();
        cfg.get("accounts")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter().find(|a| {
                    a.get("type").and_then(|v| v.as_str()) == Some("msa")
                        && a.get("username")
                            .and_then(|v| v.as_str())
                            .map(|u| u.eq_ignore_ascii_case(clean))
                            .unwrap_or(false)
                })
            })
            .and_then(|a| {
                let url = a.get("skin_url").and_then(|v| v.as_str()).unwrap_or("").trim();
                if url.is_empty() {
                    None
                } else {
                    let slim = a
                        .get("skin_variant")
                        .and_then(|v| v.as_str())
                        .map(|s| s.eq_ignore_ascii_case("slim"))
                        .unwrap_or(false);
                    Some((url.to_string(), slim))
                }
            })
    };

    if let Some((surl, is_slim)) = direct_skin {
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
                                json!({ "uri": uri, "slim": is_slim, "source": "mojang" }),
                            );
                            return json!({
                                "ok": true,
                                "uri": uri,
                                "slim": is_slim,
                                "source": "mojang",
                                "username": clean
                            });
                        }
                    }
                }
            }
        }
    }

    let qname = urlencoding::encode(clean).to_string();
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
    if let Some(active) = state.get_active_account() {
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
