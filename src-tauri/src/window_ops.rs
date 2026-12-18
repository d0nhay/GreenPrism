use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_runtime::ResizeDirection;

use crate::state::AppState;

pub fn win_minimize(app: &AppHandle) -> Value {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
    json!(true)
}

pub fn win_show(app: &AppHandle) -> Value {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
    }
    json!(true)
}

pub fn win_toggle_max(app: &AppHandle) -> Value {
    let Some(win) = app.get_webview_window("main") else {
        return json!(false);
    };
    let is_max = win.is_maximized().unwrap_or(false);
    if is_max {
        let _ = win.unmaximize();
    } else {
        let _ = win.maximize();
    }
    let now_max = win.is_maximized().unwrap_or(!is_max);
    json!(now_max)
}

pub fn win_start_drag(app: &AppHandle) -> Value {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.start_dragging();
    }
    json!(true)
}

pub fn win_start_resize(app: &AppHandle, state: &AppState, edge: &str) -> Value {
    let dir = match edge.to_lowercase().as_str() {
        "n" => Some(ResizeDirection::North),
        "s" => Some(ResizeDirection::South),
        "e" => Some(ResizeDirection::East),
        "w" => Some(ResizeDirection::West),
        "ne" => Some(ResizeDirection::NorthEast),
        "nw" => Some(ResizeDirection::NorthWest),
        "se" => Some(ResizeDirection::SouthEast),
        "sw" => Some(ResizeDirection::SouthWest),
        _ => None,
    };
    if let (Some(win), Some(d)) = (app.get_webview_window("main"), dir) {
        let _ = win.as_ref().window().start_resize_dragging(d);
    }
    state.emit_event("resize_end", json!(null));
    json!(true)
}

pub fn win_close(app: &AppHandle, state: &AppState) -> Value {
    state
        .closing
        .store(true, std::sync::atomic::Ordering::Release);
    state.flush_meta_cache();
    state.discord.close();
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.close();
    }
    app.exit(0);
    json!(true)
}
