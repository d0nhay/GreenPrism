mod accounts;
mod content;
mod crash_rescue;
mod dialogs;
mod discord_rpc;
mod instances;
mod mc_install;
mod mc_launch;
mod mc_versions;
mod modpacks;
mod servers;
mod state;
mod utils;
mod window_ops;
mod worlds_shots;

use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, DragDropEvent, Manager, State, WindowEvent};

use crate::state::{AppState, VERSIONS_CACHE_TTL};

fn arg_str(args: &[Value], idx: usize) -> String {
    args.get(idx)
        .map(|v| match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

fn arg_opt_str(args: &[Value], idx: usize) -> Option<String> {
    match args.get(idx) {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(v) => Some(utils::val_to_str(v)),
    }
}

fn arg_bool(args: &[Value], idx: usize, default: bool) -> bool {
    match args.get(idx) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.to_lowercase().as_str(), "true" | "1" | "yes"),
        _ => default,
    }
}

fn arg_opt_bool(args: &[Value], idx: usize) -> Option<bool> {
    match args.get(idx) {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

fn arg_f64(args: &[Value], idx: usize, default: f64) -> f64 {
    match args.get(idx) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(default),
        _ => default,
    }
}

fn arg_i64(args: &[Value], idx: usize, default: i64) -> i64 {
    arg_f64(args, idx, default as f64).round() as i64
}

fn arg_opt_i64(args: &[Value], idx: usize) -> Option<i64> {
    match args.get(idx) {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => n.as_f64().map(|f| f.round() as i64),
        Some(Value::String(s)) => s.trim().parse::<f64>().ok().map(|f| f.round() as i64),
        _ => None,
    }
}

fn arg_val(args: &[Value], idx: usize) -> Value {
    args.get(idx).cloned().unwrap_or(Value::Null)
}

#[tauri::command]
async fn api_dispatch(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    method: String,
    args: Vec<Value>,
) -> Result<Value, String> {
    let st = state.inner().clone();
    let res = match method.as_str() {
        // State & Settings
        "get_state" => st.get_state_json(),
        "set_theme" => instances::set_theme(&st, &arg_str(&args, 0), arg_opt_bool(&args, 1)),
        "set_sidebar_collapsed" => instances::set_sidebar_collapsed(&st, arg_bool(&args, 0, false)),
        "set_discord_rpc_enabled" => {
            instances::set_discord_rpc_enabled(&st, arg_bool(&args, 0, true))
        }
        "save_settings" => instances::save_settings(
            &st,
            &arg_str(&args, 0),
            arg_f64(&args, 1, 4096.0),
            &arg_str(&args, 2),
            &arg_str(&args, 3),
            &arg_str(&args, 4),
            &arg_str(&args, 5),
            arg_bool(&args, 6, true),
            arg_bool(&args, 7, true),
            arg_bool(&args, 8, true),
            arg_bool(&args, 9, false),
            arg_bool(&args, 10, true),
        ),
        "refresh_versions_now" => {
            let st_bg = st.clone();
            tokio::spawn(async move {
                mc_versions::fetch_versions_async(&st_bg).await;
            });
            json!(true)
        }
        "check_launcher_update" => instances::check_launcher_update(&st).await,
        "install_launcher_update" => {
            instances::install_launcher_update(app.clone(), st.clone()).await
        }

        // Window Controls
        "win_show" => window_ops::win_show(&app),
        "win_minimize" => window_ops::win_minimize(&app),
        "win_toggle_max" => window_ops::win_toggle_max(&app),
        "start_drag" | "win_start_drag" => window_ops::win_start_drag(&app),
        "win_start_resize" => window_ops::win_start_resize(&app, &st, &arg_str(&args, 0)),
        "win_close" => window_ops::win_close(&app, &st),

        // Dialogs & Appearance
        "choose_java_file" => instances::choose_java_file().await,
        "choose_mc_dir" => instances::choose_mc_dir(&st).await,
        "choose_instance_cover" => instances::choose_instance_cover(&st, &arg_str(&args, 0)).await,
        "clear_instance_cover" => instances::clear_instance_cover(&st, &arg_str(&args, 0)),
        "pick_custom_icon_file" => instances::pick_custom_icon_file().await,
        "choose_instance_icon" => instances::choose_instance_icon(&st, &arg_str(&args, 0)).await,
        "clear_instance_icon" => instances::clear_instance_icon(&st, &arg_str(&args, 0)),
        "select_background_image" => instances::select_background_image(&st).await,
        "reset_background_image" => instances::reset_background_image(&st),
        "save_background_settings" => instances::save_background_settings(
            &st,
            arg_f64(&args, 0, 55.0),
            arg_f64(&args, 1, 4.0),
            arg_f64(&args, 2, 50.0),
            arg_f64(&args, 3, 50.0),
            arg_f64(&args, 4, 100.0),
        ),

        // Instances
        "create_instance" => instances::create_instance(
            &st,
            &arg_str(&args, 0),
            &arg_str(&args, 1),
            &arg_str(&args, 2),
            &arg_str(&args, 3),
            &arg_str(&args, 4),
            &arg_str(&args, 5),
            &arg_str(&args, 6),
        ),
        "update_instance_appearance" => instances::update_instance_appearance(
            &st,
            &arg_str(&args, 0),
            &arg_str(&args, 1),
            &arg_str(&args, 2),
            &arg_str(&args, 3),
            arg_opt_str(&args, 4),
            arg_opt_i64(&args, 5),
            arg_opt_str(&args, 6),
            arg_opt_str(&args, 7),
            arg_opt_i64(&args, 8),
            arg_opt_i64(&args, 9),
        ),
        "get_loader_versions" => {
            instances::get_loader_versions(&st, &arg_str(&args, 0), &arg_str(&args, 1)).await
        }
        "change_instance_loader" => {
            instances::change_instance_loader(
                &st,
                &arg_str(&args, 0),
                &arg_str(&args, 1),
                &arg_str(&args, 2),
                arg_bool(&args, 3, false),
                arg_bool(&args, 4, true),
            )
            .await
        }
        "duplicate_instance" => instances::duplicate_instance(&st, &arg_str(&args, 0)),
        "delete_instance" => instances::delete_instance(&st, &arg_str(&args, 0)),
        "open_instance_folder" => {
            instances::open_instance_folder(&st, &arg_str(&args, 0), &arg_str(&args, 1))
        }
        "open_url" => instances::open_url(&arg_str(&args, 0)),

        // Accounts & Skins
        "switch_account" => accounts::switch_account(&st, &arg_str(&args, 0)),
        "switch_profile" => accounts::switch_profile(&st, &arg_str(&args, 0)),
        "add_profile" => accounts::add_profile(&st, &arg_str(&args, 0)),
        "delete_account" => accounts::delete_account(&st, &arg_str(&args, 0)).await,
        "delete_profile" => accounts::delete_profile(&st, &arg_str(&args, 0)).await,
        "ms_auth_browser_start" => accounts::ms_auth_browser_start(st.clone()).await,
        "ms_auth_browser_poll" => accounts::ms_auth_browser_poll(&st, &arg_str(&args, 0)),
        "ms_auth_browser_cancel" => accounts::ms_auth_browser_cancel(),
        "ms_auth_start" => accounts::ms_auth_start(&st).await,
        "ms_auth_poll" => accounts::ms_auth_poll(&st, &arg_str(&args, 0)).await,
        "get_skin_texture" => {
            let at = arg_opt_str(&args, 1);
            accounts::get_skin_texture(&st, &arg_str(&args, 0), at.as_deref()).await
        }
        "pick_local_skin_file" => accounts::pick_local_skin_file().await,
        "get_mc_cosmetics" => accounts::get_mc_cosmetics(&st).await,
        "upload_mc_skin_file" => accounts::upload_mc_skin_file(&st, &arg_str(&args, 0)).await,
        "apply_saved_skin" => {
            let vo = arg_opt_str(&args, 1);
            accounts::apply_saved_skin(&st, &arg_str(&args, 0), vo.as_deref()).await
        }
        "set_mc_skin_variant" => accounts::set_mc_skin_variant(&st, &arg_str(&args, 0)).await,
        "delete_saved_skin" => accounts::delete_saved_skin(&st, &arg_str(&args, 0)),
        "set_mc_cape" => accounts::set_mc_cape(&st, &arg_str(&args, 0)).await,

        // Logs
        "get_instance_logs" => {
            let iid = arg_str(&args, 0);
            let lines = st
                .logs
                .read()
                .unwrap()
                .get(&iid)
                .cloned()
                .unwrap_or_default();
            json!(lines)
        }
        "clear_instance_logs" => {
            let iid = arg_str(&args, 0);
            st.logs.write().unwrap().insert(iid, Vec::new());
            json!(true)
        }
        "analyze_instance_logs" => crash_rescue::analyze_instance_logs(&st, &arg_str(&args, 0)),

        // Content & Search
        "get_instance_content" => {
            let ctype = if args.len() >= 2 {
                arg_str(&args, 1)
            } else {
                "mod".to_string()
            };
            content::get_instance_content(&st, &arg_str(&args, 0), &ctype)
        }
        "enrich_instance_content" => {
            let ctype = if args.len() >= 2 {
                arg_str(&args, 1)
            } else {
                "mod".to_string()
            };
            content::enrich_instance_content(&st, &arg_str(&args, 0), &ctype).await
        }
        "toggle_content_item" => content::toggle_content_item(
            &st,
            &arg_str(&args, 0),
            &arg_str(&args, 1),
            &arg_str(&args, 2),
        ),
        "delete_content_item" => content::delete_content_item(
            &st,
            &arg_str(&args, 0),
            &arg_str(&args, 1),
            &arg_str(&args, 2),
        ),
        "toggle_all_content" => content::toggle_all_content(
            &st,
            &arg_str(&args, 0),
            &arg_str(&args, 1),
            arg_bool(&args, 2, true),
        ),
        "import_local_content" => {
            let ctype = if args.len() >= 2 {
                arg_str(&args, 1)
            } else {
                "mod".to_string()
            };
            content::import_local_content(&st, &arg_str(&args, 0), &ctype).await
        }
        "open_installed_content_link" => {
            content::open_installed_content_link(
                &st,
                &arg_str(&args, 0),
                &arg_str(&args, 1),
                &arg_str(&args, 2),
                &arg_str(&args, 3),
            )
            .await
        }
        "resolve_installed_project" => {
            content::resolve_installed_project(
                &st,
                &arg_str(&args, 0),
                &arg_str(&args, 1),
                &arg_str(&args, 2),
                &arg_str(&args, 3),
            )
            .await
        }
        "search_content" => {
            let sort = if args.len() >= 6 {
                arg_str(&args, 5)
            } else {
                "relevance".to_string()
            };
            content::search_content(
                &st,
                &arg_str(&args, 0),
                &arg_str(&args, 1),
                &arg_str(&args, 2),
                &arg_str(&args, 3),
                arg_i64(&args, 4, 0).max(0) as usize,
                &sort,
                &arg_str(&args, 6),
                &arg_str(&args, 7),
            )
            .await
        }
        "install_content" => {
            let item = arg_val(&args, 0);
            content::install_content(&st, &item, &arg_str(&args, 1)).await
        }
        "get_project_details" => {
            let item = arg_val(&args, 0);
            content::get_project_details(&st, &item, &arg_str(&args, 1)).await
        }
        "translate_texts" => utils::translate_texts(&st, &args).await,
        "get_project_versions" => {
            let item = arg_val(&args, 0);
            content::get_project_versions(&st, &item, &arg_str(&args, 1), arg_bool(&args, 2, false))
                .await
        }
        "install_specific_version" => {
            let item = arg_val(&args, 0);
            let ver = arg_val(&args, 2);
            content::install_specific_version(&st, &item, &arg_str(&args, 1), &ver).await
        }
        "check_mod_updates" => content::check_mod_updates(&st, &arg_str(&args, 0)).await,
        "apply_mod_updates" => {
            let list = arg_val(&args, 1)
                .as_array()
                .cloned()
                .unwrap_or_default();
            content::apply_mod_updates(&st, &arg_str(&args, 0), &list).await
        }

        // Modpacks & Archives
        "search_modpacks" => {
            if args.len() >= 5 {
                let sort = arg_str(&args, 4);
                modpacks::search_modpacks(
                    &st,
                    &arg_str(&args, 0),
                    &arg_str(&args, 1),
                    &arg_str(&args, 2),
                    arg_i64(&args, 3, 0).max(0) as usize,
                    if sort.is_empty() { "downloads" } else { &sort },
                )
                .await
            } else {
                let sort = if args.len() >= 4 {
                    arg_str(&args, 3)
                } else {
                    "downloads".to_string()
                };
                modpacks::search_modpacks(
                    &st,
                    "Modrinth",
                    &arg_str(&args, 0),
                    &arg_str(&args, 1),
                    arg_i64(&args, 2, 0).max(0) as usize,
                    &sort,
                )
                .await
            }
        }
        "get_modpack_details" => {
            let pack = arg_val(&args, 0);
            modpacks::get_modpack_details(&st, &pack).await
        }
        "get_modpack_version_contents" => {
            let src = if args.len() >= 3 && !arg_str(&args, 2).is_empty() {
                arg_str(&args, 2)
            } else {
                "Modrinth".to_string()
            };
            modpacks::get_modpack_version_contents(
                &st,
                &arg_str(&args, 0),
                &arg_str(&args, 1),
                &src,
            )
            .await
        }
        "check_modpack_update" => modpacks::check_modpack_update(&st, &arg_str(&args, 0)).await,
        "update_installed_modpack" => {
            modpacks::update_installed_modpack(&st, &arg_str(&args, 0), arg_opt_str(&args, 1).as_deref())
                .await
        }
        "install_modpack" => {
            let pack = arg_val(&args, 0);
            let vid = arg_opt_str(&args, 1);
            modpacks::install_modpack(&st, &pack, vid.as_deref()).await
        }
        "import_local_mrpack" => modpacks::import_local_mrpack(&st).await,
        "import_archive_dialog" => modpacks::import_archive_dialog(st.clone()).await,
        "finish_raw_zip_import" => {
            modpacks::finish_raw_zip_import(
                st.clone(),
                arg_str(&args, 0),
                arg_str(&args, 1),
                arg_str(&args, 2),
                arg_str(&args, 3),
                arg_str(&args, 4),
            )
            .await
        }
        "export_instance_mrpack" => {
            modpacks::export_instance_mrpack(&st, &arg_str(&args, 0), arg_opt_str(&args, 1)).await
        }

        // Worlds, Screenshots, Server Ping
        "get_instance_worlds" => worlds_shots::get_instance_worlds(&st, &arg_str(&args, 0)),
        "backup_world" => {
            worlds_shots::backup_world(&st, &arg_str(&args, 0), &arg_str(&args, 1)).await
        }
        "delete_world" => {
            worlds_shots::delete_world(&st, &arg_str(&args, 0), &arg_str(&args, 1))
        }
        "get_world_backups" => worlds_shots::get_world_backups(&st, &arg_str(&args, 0)),
        "restore_world_backup" => {
            worlds_shots::restore_world_backup(&st, &arg_str(&args, 0), &arg_str(&args, 1)).await
        }
        "delete_world_backup" => {
            worlds_shots::delete_world_backup(&st, &arg_str(&args, 0), &arg_str(&args, 1))
        }
        "get_instance_servers" => servers::get_instance_servers(&st, &arg_str(&args, 0)),
        "add_instance_server" => servers::add_instance_server(
            &st,
            &arg_str(&args, 0),
            &arg_str(&args, 1),
            &arg_str(&args, 2),
        ),
        "delete_instance_server" => servers::delete_instance_server(
            &st,
            &arg_str(&args, 0),
            arg_i64(&args, 1, -1).max(0) as usize,
        ),
        "get_instance_screenshots" => worlds_shots::get_instance_screenshots(
            &st,
            &arg_str(&args, 0),
            arg_i64(&args, 1, 0).max(0) as usize,
            arg_i64(&args, 2, 24).clamp(1, 48) as usize,
        ),
        "delete_screenshot" => {
            worlds_shots::delete_screenshot(&st, &arg_str(&args, 0), &arg_str(&args, 1))
        }
        "copy_screenshot_to_clipboard" => {
            worlds_shots::copy_screenshot_to_clipboard(&st, &arg_str(&args, 0), &arg_str(&args, 1))
                .await
        }
        "ping_mc_server" => worlds_shots::ping_mc_server(&arg_str(&args, 0)).await,

        // Launch & Crash Rescue
        "launch_instance" => mc_launch::launch_instance(
            st.clone(),
            arg_str(&args, 0),
            arg_bool(&args, 1, false),
            arg_opt_str(&args, 2).filter(|s| !s.trim().is_empty()),
            arg_opt_str(&args, 3).filter(|s| !s.trim().is_empty()),
        ),
        "stop_game" => mc_launch::stop_game(&st),
        "get_last_crash_report" => crash_rescue::get_last_crash_report(&st),
        "rescue_increase_ram_and_relaunch" => crash_rescue::rescue_increase_ram_and_relaunch(
            st.clone(),
            &arg_str(&args, 0),
            arg_i64(&args, 1, 6144),
        ),
        "rescue_disable_mods" => {
            let files: Vec<String> = arg_val(&args, 1)
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            crash_rescue::rescue_disable_mods(&st, &arg_str(&args, 0), &files)
        }
        "rescue_upload_mclogs" => {
            let iid = arg_opt_str(&args, 0);
            crash_rescue::rescue_upload_mclogs(&st, iid.as_deref()).await
        }

        unknown => {
            return Err(format!("Unknown API method: {}", unknown));
        }
    };
    Ok(res)
}

pub fn run() {
    let app_state = Arc::new(AppState::new());
    let setup_state = app_state.clone();
    let event_state = app_state.clone();

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![api_dispatch])
        .setup(move |app| {
            let handle = app.handle().clone();
            *setup_state.app_handle.write().unwrap() = Some(handle.clone());

            // Refresh versions cache in background if stale or empty
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            let cache_ts = *setup_state.versions_cache_ts.read().unwrap();
            let empty_vanilla = setup_state
                .versions
                .read()
                .unwrap()
                .get("Vanilla")
                .and_then(|v| v.as_array())
                .map(|a| a.is_empty())
                .unwrap_or(true);
            if empty_vanilla || (now - cache_ts) > VERSIONS_CACHE_TTL {
                let st_bg = setup_state.clone();
                tauri::async_runtime::spawn(async move {
                    mc_versions::fetch_versions_async(&st_bg).await;
                });
            }

            // Start Discord RPC menu state
            setup_state.discord.set_launcher_menu();

            // Clean up leftover .old binary after self-update
            tauri::async_runtime::spawn(async move {
                if let Ok(cur) = std::env::current_exe() {
                    if let Some(name) = cur.file_name().and_then(|n| n.to_str()) {
                        let old = cur.with_file_name(format!("{}.old", name));
                        if old.exists() {
                            for _ in 0..4 {
                                tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                                if std::fs::remove_file(&old).is_ok() || !old.exists() {
                                    break;
                                }
                            }
                        }
                    }
                }
            });

            // Safety fallback: ensure main window becomes visible even if JS takes longer
            let fallback_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                if let Some(win) = fallback_handle.get_webview_window("main") {
                    if !win.is_visible().unwrap_or(true) {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            });
            Ok(())
        })
        .on_window_event(move |window, event| {
            match event {
                WindowEvent::Resized(_) => {
                    let is_max = window.is_maximized().unwrap_or(false);
                    event_state.emit_event("window_max", json!(is_max));
                }
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    if let Some(first) = paths.first() {
                        let p = first.clone();
                        let st = event_state.clone();
                        tauri::async_runtime::spawn(async move {
                            modpacks::process_archive_import(&st, &p).await;
                        });
                    }
                }
                WindowEvent::CloseRequested { .. } => {
                    event_state
                        .closing
                        .store(true, std::sync::atomic::Ordering::Release);
                    event_state.flush_meta_cache();
                    event_state.discord.close();
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running GreenPrism Launcher");
}
