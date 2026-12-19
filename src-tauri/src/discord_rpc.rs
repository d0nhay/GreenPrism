use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DISCORD_CLIENT_ID: &str = "1573850750784774144";
pub const DISCORD_LARGE_IMAGE: &str = "greenprism_logo";

const RECONNECT_BACKOFF: Duration = Duration::from_secs(12);
const TOGGLE_DEBOUNCE: Duration = Duration::from_millis(450);
const POLL_INTERVAL: Duration = Duration::from_secs(2);

enum RpcCommand {
    SetEnabled(bool),
    SetMenu,
    SetPlaying {
        name: String,
        loader: String,
        version: String,
        start_ts: i64,
    },
    #[allow(dead_code)]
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

    #[allow(dead_code)]
    pub fn clear(&self) {
        let _ = self.tx.send(RpcCommand::Clear);
    }

    pub fn close(&self) {
        let _ = self.tx.send(RpcCommand::Close);
    }
}

#[derive(Clone, PartialEq, Eq)]
enum DesiredActivity {
    None,
    Menu,
    Playing {
        details: String,
        state: String,
        start_ts: i64,
    },
}

fn close_client(client: &mut Option<DiscordIpcClient>, applied: &mut Option<DesiredActivity>) {
    if let Some(mut c) = client.take() {
        let _ = c.clear_activity();
        let _ = c.close();
    }
    *applied = None;
}

fn connect_client() -> Option<DiscordIpcClient> {
    let mut c = DiscordIpcClient::new(DISCORD_CLIENT_ID).ok()?;
    if c.connect().is_ok() {
        Some(c)
    } else {
        None
    }
}

fn apply_activity(c: &mut DiscordIpcClient, desired: &DesiredActivity) -> bool {
    match desired {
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
    }
}

fn worker_loop(rx: Receiver<RpcCommand>, initial_enabled: bool) {
    let mut enabled = initial_enabled;
    let mut desired = if enabled {
        DesiredActivity::Menu
    } else {
        DesiredActivity::None
    };
    let mut client: Option<DiscordIpcClient> = None;
    let mut applied: Option<DesiredActivity> = None;
    let mut last_failed_connect: Option<Instant> = None;
    let mut toggle_settle_at: Option<Instant> = None;

    loop {
        let wait_dur = match toggle_settle_at {
            Some(deadline) => deadline
                .saturating_duration_since(Instant::now())
                .min(POLL_INTERVAL),
            None => POLL_INTERVAL,
        };

        match rx.recv_timeout(wait_dur) {
            Ok(cmd) => {
                if process_cmd(
                    cmd,
                    &mut enabled,
                    &mut desired,
                    &mut last_failed_connect,
                    &mut toggle_settle_at,
                ) {
                    close_client(&mut client, &mut applied);
                    return;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                close_client(&mut client, &mut applied);
                return;
            }
        }

        loop {
            match rx.try_recv() {
                Ok(cmd) => {
                    if process_cmd(
                        cmd,
                        &mut enabled,
                        &mut desired,
                        &mut last_failed_connect,
                        &mut toggle_settle_at,
                    ) {
                        close_client(&mut client, &mut applied);
                        return;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    close_client(&mut client, &mut applied);
                    return;
                }
            }
        }

        if let Some(deadline) = toggle_settle_at {
            if Instant::now() < deadline {
                continue;
            }
            toggle_settle_at = None;
        }

        if !enabled {
            close_client(&mut client, &mut applied);
            last_failed_connect = None;
            continue;
        }

        if client.is_none() {
            if last_failed_connect.is_some_and(|t| t.elapsed() < RECONNECT_BACKOFF) {
                continue;
            }
            match connect_client() {
                Some(c) => {
                    client = Some(c);
                    applied = None;
                    last_failed_connect = None;
                }
                None => {
                    last_failed_connect = Some(Instant::now());
                    continue;
                }
            }
        }

        if applied.as_ref() != Some(&desired) {
            if let Some(c) = client.as_mut() {
                if apply_activity(c, &desired) {
                    applied = Some(desired.clone());
                } else {
                    if let Some(mut broken) = client.take() {
                        let _ = broken.close();
                    }
                    applied = None;

                    if let Some(mut new_c) = connect_client() {
                        if apply_activity(&mut new_c, &desired) {
                            client = Some(new_c);
                            applied = Some(desired.clone());
                            last_failed_connect = None;
                        } else {
                            let _ = new_c.close();
                            last_failed_connect = Some(Instant::now());
                        }
                    } else {
                        last_failed_connect = Some(Instant::now());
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
    last_failed_connect: &mut Option<Instant>,
    toggle_settle_at: &mut Option<Instant>,
) -> bool {
    match cmd {
        RpcCommand::SetEnabled(en) => {
            if en == *enabled {
                return false;
            }
            *enabled = en;
            if en {
                if matches!(desired, DesiredActivity::None) {
                    *desired = DesiredActivity::Menu;
                }
                *last_failed_connect = None;
            }
            *toggle_settle_at = Some(Instant::now() + TOGGLE_DEBOUNCE);
            false
        }
        RpcCommand::SetMenu => {
            *desired = DesiredActivity::Menu;
            false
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
                state: format!("{} {}", loader.trim(), version.trim())
                    .trim()
                    .to_string(),
                start_ts,
            };
            false
        }
        RpcCommand::Clear => {
            *desired = DesiredActivity::None;
            false
        }
        RpcCommand::Close => {
            *enabled = false;
            true
        }
    }
}
