use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DISCORD_CLIENT_ID: &str = "1573850750784774144";
pub const DISCORD_LARGE_IMAGE: &str = "greenprism_logo";

enum RpcCommand {
    SetEnabled(bool),
    SetMenu,
    SetPlaying {
        name: String,
        loader: String,
        version: String,
        start_ts: i64,
    },
    Clear,
    Close,
}

#[derive(Clone)]
pub struct DiscordRpcManager {
    tx: Sender<RpcCommand>,
}

impl DiscordRpcManager {
    pub fn new(enabled: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("greenprism-discord-rpc".to_string())
            .spawn(move || worker_loop(rx, enabled))
            .ok();
        Self { tx }
    }

    pub fn set_enabled(&self, enabled: bool) {
        let _ = self.tx.send(RpcCommand::SetEnabled(enabled));
    }

    pub fn set_launcher_menu(&self) {
        let _ = self.tx.send(RpcCommand::SetMenu);
    }

    pub fn set_playing(&self, inst_name: &str, loader: &str, version: &str) {
        let start_ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let _ = self.tx.send(RpcCommand::SetPlaying {
            name: inst_name.to_string(),
            loader: loader.to_string(),
            version: version.to_string(),
            start_ts,
        });
    }

    pub fn clear(&self) {
        let _ = self.tx.send(RpcCommand::Clear);
    }

    pub fn close(&self) {
        let _ = self.tx.send(RpcCommand::Close);
    }
}

#[derive(Clone)]
enum DesiredActivity {
    None,
    Menu,
    Playing {
        details: String,
        state: String,
        start_ts: i64,
    },
}

fn worker_loop(rx: Receiver<RpcCommand>, initial_enabled: bool) {
    let mut enabled = initial_enabled;
    let mut desired = if enabled {
        DesiredActivity::Menu
    } else {
        DesiredActivity::None
    };
    let mut client: Option<DiscordIpcClient> = None;
    let mut dirty = enabled;
    let mut last_connect_attempt = Instant::now() - Duration::from_secs(60);

    loop {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(cmd) => {
                process_cmd(cmd, &mut enabled, &mut desired, &mut dirty, &mut client);
                if matches!(desired, DesiredActivity::None) && !enabled {
                    // Drain any queued commands right away
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(mut c) = client.take() {
                    let _ = c.close();
                }
                return;
            }
        }

        loop {
            match rx.try_recv() {
                Ok(RpcCommand::Close) => {
                    if let Some(mut c) = client.take() {
                        let _ = c.clear_activity();
                        let _ = c.close();
                    }
                    return;
                }
                Ok(cmd) => {
                    process_cmd(cmd, &mut enabled, &mut desired, &mut dirty, &mut client);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if let Some(mut c) = client.take() {
                        let _ = c.close();
                    }
                    return;
                }
            }
        }

        if !enabled {
            if let Some(mut c) = client.take() {
                let _ = c.clear_activity();
                let _ = c.close();
            }
            dirty = false;
            continue;
        }

        if client.is_none() {
            if last_connect_attempt.elapsed() < Duration::from_secs(12) {
                continue;
            }
            last_connect_attempt = Instant::now();
            if let Ok(mut c) = DiscordIpcClient::new(DISCORD_CLIENT_ID) {
                if c.connect().is_ok() {
                    client = Some(c);
                    dirty = true;
                }
            }
        }

        if dirty {
            if let Some(c) = client.as_mut() {
                let ok = match &desired {
                    DesiredActivity::None => c.clear_activity().is_ok(),
                    DesiredActivity::Menu => {
                        let assets = activity::Assets::new()
                            .large_image(DISCORD_LARGE_IMAGE)
                            .large_text("GreenPrism Launcher");
                        let act = activity::Activity::new()
                            .details("В меню лаунчера")
                            .state("GreenPrism")
                            .assets(assets);
                        c.set_activity(act).is_ok()
                    }
                    DesiredActivity::Playing {
                        details,
                        state,
                        start_ts,
                    } => {
                        let assets = activity::Assets::new()
                            .large_image(DISCORD_LARGE_IMAGE)
                            .large_text("GreenPrism Launcher");
                        let ts = activity::Timestamps::new().start(*start_ts);
                        let act = activity::Activity::new()
                            .details(details)
                            .state(state)
                            .assets(assets)
                            .timestamps(ts);
                        c.set_activity(act).is_ok()
                    }
                };
                if ok {
                    dirty = false;
                } else {
                    if let Some(mut broken) = client.take() {
                        let _ = broken.close();
                    }
                }
            }
        }
    }
}

fn process_cmd(
    cmd: RpcCommand,
    enabled: &mut bool,
    desired: &mut DesiredActivity,
    dirty: &mut bool,
    client: &mut Option<DiscordIpcClient>,
) {
    match cmd {
        RpcCommand::SetEnabled(en) => {
            *enabled = en;
            if !en {
                if let Some(mut c) = client.take() {
                    let _ = c.clear_activity();
                    let _ = c.close();
                }
                *dirty = false;
            } else {
                if matches!(desired, DesiredActivity::None) {
                    *desired = DesiredActivity::Menu;
                }
                *dirty = true;
            }
        }
        RpcCommand::SetMenu => {
            *desired = DesiredActivity::Menu;
            *dirty = true;
        }
        RpcCommand::SetPlaying {
            name,
            loader,
            version,
            start_ts,
        } => {
            let clean_name = if name.trim().is_empty() {
                "Сборка".to_string()
            } else {
                name.trim().to_string()
            };
            *desired = DesiredActivity::Playing {
                details: format!("Играет: {}", clean_name),
                state: format!("{} {}", loader.trim(), version.trim()).trim().to_string(),
                start_ts,
            };
            *dirty = true;
        }
        RpcCommand::Clear => {
            *desired = DesiredActivity::None;
            *dirty = true;
        }
        RpcCommand::Close => {
            if let Some(mut c) = client.take() {
                let _ = c.clear_activity();
                let _ = c.close();
            }
            *enabled = false;
            *dirty = false;
        }
    }
}
