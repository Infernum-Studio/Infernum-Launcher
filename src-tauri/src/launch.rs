use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use theseus::prelude::*;
use tokio_util::sync::CancellationToken;

use crate::accounts::{AccountKind, microsoft};
use crate::error::{AppError, AppResult};
use crate::events::{self, EventStatus};
use crate::game_process::{self, SavedGame};
use crate::progress::{Reporter, Step};
use crate::state::{AppState, GameHandle, RunningGame};
use crate::{
    access, discord_auth, discord_rpc, integrity, java, mod_status, pack_sync, playtime,
    private_mods, reports, settings,
};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StartedPayload<'a> {
    event_id: &'a str,
    process_id: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ExitedPayload<'a> {
    event_id: &'a str,
    code: Option<i32>,
    crashed: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CrashedPayload<'a> {
    event_id: &'a str,
    log_path: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct QuarantinedPayload<'a> {
    event_id: &'a str,
    folder: String,
    files: &'a [integrity::QuarantinedFile],
}

const RESTORED_POLL: Duration = Duration::from_secs(2);
const MOD_STATUS_POLL: Duration = Duration::from_secs(10);

fn check_cancel(cancel: &CancellationToken) -> AppResult<()> {
    if cancel.is_cancelled() {
        Err(AppError::cancelled())
    } else {
        Ok(())
    }
}

pub async fn play(app: AppHandle, event_id: String) -> AppResult<()> {
    let state = app.state::<AppState>();
    let _guard = state
        .launch_lock
        .try_lock()
        .map_err(|_| AppError::new("already_running", "a launch is already in progress"))?;
    restore(&app).await;
    if state.running().is_some() {
        return Err(AppError::new(
            "already_running",
            "the game is already running",
        ));
    }
    let cancel = state.new_launch_token();
    let reporter = Reporter::new(app.clone(), &event_id);
    reporter.step(Step::Checking);

    events::check_supported(&state.paths).await?;
    let event = events::get(&state.paths, &event_id).await?;
    match event.status {
        EventStatus::Ended => return Err(AppError::new("event_ended", "this event has ended")),
        EventStatus::Hidden => return Err(AppError::new("event_not_found", "unknown event")),
        EventStatus::Testing | EventStatus::Live => {}
    }
    let settings = state.settings.read().await.clone();
    let account = settings
        .active_account
        .as_ref()
        .and_then(|id| settings.accounts.iter().find(|a| &a.id == id))
        .cloned()
        .ok_or_else(|| AppError::new("no_account", "no active account"))?;
    let session = access::check(&state, &event).await?;
    check_cancel(&cancel)?;

    state.theseus().await?;
    let pack = pack_sync::load_pack(&state.paths, &event, &reporter, &cancel).await?;
    check_cancel(&cancel)?;
    let versions = pack_sync::resolve_versions(&event, &pack.versions()?)?;
    let major = java::required_major(&state.paths, &versions.minecraft).await?;
    let java_exe = java::ensure(&state.paths, major, &reporter, &cancel).await?;
    check_cancel(&cancel)?;
    let mut outcome = pack_sync::sync(&state.paths, &event, &pack, &reporter, &cancel).await?;
    check_cancel(&cancel)?;
    let private = private_mods::sync(
        &state.paths,
        &event,
        &outcome.game_dir,
        &outcome.allowed_mods,
        session.as_ref().map(|s| s.token.as_str()),
        &reporter,
        &cancel,
    )
    .await;
    if let (Err(err), Some(session)) = (&private, &session)
        && err.code == "login_required"
    {
        discord_auth::forget_rejected(&state.paths, &session.token).await;
    }
    outcome.allowed_mods.extend(private?);
    check_cancel(&cancel)?;

    reporter.step(Step::Integrity);
    if let Some(report) = integrity::enforce(
        &outcome.game_dir,
        &outcome.allowed_mods,
        &state.paths.quarantine_dir(&event.id),
    )
    .await?
    {
        let _ = app.emit(
            "integrity://quarantined",
            QuarantinedPayload {
                event_id: &event.id,
                folder: report.folder.to_string_lossy().into_owned(),
                files: &report.files,
            },
        );
        if settings.log_reports {
            let (event_id, game_dir) = (event.id.clone(), outcome.game_dir.clone());
            let players = report_players(&settings);
            tauri::async_runtime::spawn(async move {
                reports::send(
                    event_id,
                    reports::Reason::Quarantine,
                    &game_dir,
                    report.files,
                    players,
                )
                .await
            });
        }
    }

    check_cancel(&cancel)?;
    reporter.step(Step::Launching);
    apply_launch_overrides(&outcome.instance_id, &settings, &java_exe).await?;
    mod_status::clear(&outcome.game_dir).await;
    let quick_play = theseus::instance::QuickPlayType::None;
    let launched_at = chrono::Utc::now();
    let process = match account.kind {
        AccountKind::Offline => {
            theseus::instance::run_with_credentials(
                &outcome.instance_id,
                &account.offline_credentials(),
                quick_play,
            )
            .await?
        }
        AccountKind::Microsoft => {
            microsoft::prepare_launch(&account.id).await?;
            theseus::instance::run(&outcome.instance_id, quick_play).await?
        }
    };
    let since = launched_at.timestamp().max(0) as u64;
    let java = game_process::find_launched_java(since);
    match java {
        Some(java) => {
            let saved = SavedGame {
                event_id: event.id.clone(),
                account_id: Some(account.id.clone()),
                instance_id: outcome.instance_id.clone(),
                game_dir: outcome.game_dir.clone(),
                process: java,
            };
            game_process::save(&state.paths, &saved).await;
        }
        None => {
            log::warn!("no se puedo encontrr el proceso del juego, el launcher no lo encontrará")
        }
    }
    state.set_running(Some(RunningGame {
        event_id: event.id.clone(),
        account_id: Some(account.id.clone()),
        handle: GameHandle::Spawned {
            uuid: process.uuid,
            java,
            launched_at: since,
        },
        kill_requested: false,
        place: None,
    }));
    discord_rpc::refresh(&state).await;
    let _ = app.emit(
        "launch://started",
        StartedPayload {
            event_id: &event.id,
            process_id: process.uuid.to_string(),
        },
    );
    if settings.close_on_launch
        && let Some(window) = app.get_webview_window("main")
    {
        let _ = window.hide();
    }

    tauri::async_runtime::spawn(monitor(app.clone(), outcome.game_dir, launched_at));
    Ok(())
}

pub async fn restore(app: &AppHandle) {
    let state = app.state::<AppState>();
    state
        .restored
        .get_or_init(|| async {
            let Some(saved) = game_process::load(&state.paths).await else {
                return;
            };
            if state.running().is_some() || !saved.process.is_alive() {
                let status = mod_status::read(&saved.game_dir, Some(saved.process.pid)).await;
                if let Some(seconds) = status.and_then(|s| s.total_seconds)
                    && let Some(account) = &saved.account_id
                {
                    playtime::set(&state.paths, account, &saved.event_id, seconds).await;
                }
                game_process::clear(&state.paths).await;
                return;
            }
            log::info!("el juego de {} aun esta abierto", saved.event_id);
            let started = chrono::DateTime::from_timestamp(saved.process.start_time as i64, 0)
                .unwrap_or_else(chrono::Utc::now);
            state.set_running(Some(RunningGame {
                event_id: saved.event_id,
                account_id: saved.account_id,
                handle: GameHandle::Restored(saved.process),
                kill_requested: false,
                place: None,
            }));
            discord_rpc::refresh(&state).await;
            tauri::async_runtime::spawn(monitor(app.clone(), saved.game_dir, started));
        })
        .await;
}

async fn read_mod_status(app: &AppHandle, running: &RunningGame, game_dir: &Path) {
    let state = app.state::<AppState>();
    let status = mod_status::read(game_dir, running.handle.pid()).await;
    if state.set_place(status.map(|s| s.place)) {
        discord_rpc::refresh(&state).await;
    }
    if let Some(seconds) = status.and_then(|s| s.total_seconds)
        && let Some(account) = &running.account_id
        && playtime::set(&state.paths, account, &running.event_id, seconds).await
    {
        let _ = app.emit("playtime://updated", playtime::totals(&state.paths).await);
    }
}

async fn game_exit(running: &RunningGame) {
    match running.handle {
        GameHandle::Spawned { uuid, .. } => {
            if let Err(err) = theseus::process::wait_for(uuid).await {
                log::error!("could not wait for the game: {err}");
            }
        }
        GameHandle::Restored(process) => {
            while process.is_alive() {
                tokio::time::sleep(RESTORED_POLL).await;
            }
        }
    }
}

async fn apply_launch_overrides(
    instance_id: &str,
    settings: &settings::Settings,
    java_exe: &Path,
) -> AppResult<()> {
    let mut args = vec![format!("-Xms{}M", settings.ram_mb / 2)];
    args.extend(settings::validate_jvm_args(&settings.jvm_args).unwrap_or_default());
    theseus::instance::edit(
        instance_id,
        EditInstance {
            launch_overrides: Some(InstanceLaunchOverridesPatch {
                java_path: Some(Some(java_exe.to_string_lossy().into_owned())),
                extra_launch_args: Some(Some(args)),
                memory: Some(Some(MemorySettings {
                    maximum: settings.ram_mb,
                })),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await?;
    Ok(())
}

async fn monitor(app: AppHandle, game_dir: PathBuf, started: chrono::DateTime<chrono::Utc>) {
    let state = app.state::<AppState>();
    let Some(running) = state.running() else {
        return;
    };
    let mut exit = std::pin::pin!(game_exit(&running));
    loop {
        tokio::select! {
            _ = &mut exit => break,
            _ = tokio::time::sleep(MOD_STATUS_POLL) => {
                read_mod_status(&app, &running, &game_dir).await;
            }
        }
    }

    read_mod_status(&app, &running, &game_dir).await;

    let mut status = None;
    for _ in 0..10 {
        status = read_exit_status(&game_dir.join("logs").join("launcher_log.txt")).await;
        if status.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let kill_requested = state.running().is_some_and(|r| r.kill_requested);
    state.set_running(None);
    discord_rpc::refresh(&state).await;
    game_process::clear(&state.paths).await;

    let code = status.as_ref().and_then(|s| s.code);
    let new_crash_report = has_crash_report_since(&game_dir, started).await;
    let crashed =
        !kill_requested && (new_crash_report || status.as_ref().is_some_and(|s| !s.success));
    match status.as_ref().and_then(|s| s.code) {
        Some(code) if crashed => log::warn!("game crashed (exit code {code})"),
        Some(code) => log::info!("game exited with code {code}"),
        None if crashed => log::warn!("game crashed (no exit code)"),
        None => log::info!("game exited"),
    }

    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
    }
    let _ = app.emit(
        "launch://exited",
        ExitedPayload {
            event_id: &running.event_id,
            code,
            crashed,
        },
    );
    if crashed {
        let _ = app.emit(
            "launch://crashed",
            CrashedPayload {
                event_id: &running.event_id,
                log_path: game_dir
                    .join("logs")
                    .join("latest.log")
                    .to_string_lossy()
                    .into_owned(),
            },
        );
        let settings = state.settings.read().await.clone();
        if settings.log_reports {
            reports::send(
                running.event_id.clone(),
                reports::Reason::Crash,
                &game_dir,
                Vec::new(),
                report_players(&settings),
            )
            .await;
        }
    }
}

fn report_players(settings: &settings::Settings) -> Vec<(String, String)> {
    settings
        .accounts
        .iter()
        .map(|a| (a.name.clone(), a.id.clone()))
        .collect()
}

#[derive(Debug, PartialEq)]
struct ExitStatus {
    code: Option<i32>,
    success: bool,
}

fn parse_exit_status(log_tail: &str) -> Option<ExitStatus> {
    let current = log_tail
        .rfind("# Minecraft launcher log started")
        .map_or(log_tail, |i| &log_tail[i..]);
    let line = current
        .lines()
        .rev()
        .find(|l| l.starts_with("# Process exited with status:"))?;
    let status = line
        .trim_start_matches("# Process exited with status:")
        .trim();
    let code = ["exit status:", "exit code:"]
        .iter()
        .find_map(|p| status.strip_prefix(p))
        .and_then(|n| n.trim().parse::<i32>().ok());
    Some(ExitStatus {
        code,
        success: code == Some(0),
    })
}

async fn read_exit_status(path: &Path) -> Option<ExitStatus> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};
    let mut file = tokio::fs::File::open(path).await.ok()?;
    let len = file.metadata().await.ok()?.len();
    file.seek(std::io::SeekFrom::Start(len.saturating_sub(4096)))
        .await
        .ok()?;
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).await.ok()?;
    parse_exit_status(&String::from_utf8_lossy(&buf))
}

async fn has_crash_report_since(game_dir: &Path, since: chrono::DateTime<chrono::Utc>) -> bool {
    let Ok(mut entries) = tokio::fs::read_dir(game_dir.join("crash-reports")).await else {
        return false;
    };
    let since: std::time::SystemTime = since.into();
    while let Ok(Some(entry)) = entries.next_entry().await {
        if let Ok(meta) = entry.metadata().await
            && meta.modified().is_ok_and(|m| m >= since)
        {
            return true;
        }
    }
    false
}

pub async fn kill(state: &AppState) -> AppResult<()> {
    let Some(mut running) = state.running() else {
        return Ok(());
    };
    running.kill_requested = true;
    state.set_running(Some(running.clone()));
    // No se usa theseus::instance::kill porque mantiene el lock de la lista de procesos
    // mientras espera a que el juego cierre y bloquea su propio monitor y el nuestro
    let process = match running.handle {
        // Solo hijos java del launcher
        GameHandle::Spawned {
            java, launched_at, ..
        } => java.or_else(|| game_process::find_launched_java(launched_at)),
        GameHandle::Restored(process) => Some(process),
    };
    match process {
        Some(process) if process.kill() => {}
        Some(process) => log::warn!("no se pudo detener el proceso {}", process.pid),
        None => log::warn!("no se encontró el proceso del juego para detenerlo"),
    }
    Ok(())
}

pub async fn cancel(state: &AppState) -> AppResult<()> {
    state.cancel_launch();
    if state.theseus().await.is_ok() {
        for job in theseus::install::list_jobs(false).await? {
            if job.can_cancel
                && let Ok(id) = job.job_id.parse()
            {
                let _ = theseus::install::cancel_job(id).await;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exit_status_lines() {
        let log = "stuff\n# Process exited with status: exit status: 0\n";
        assert_eq!(
            parse_exit_status(log),
            Some(ExitStatus {
                code: Some(0),
                success: true
            })
        );
        let log = "a\n# Process exited with status: exit code: 1\n";
        assert_eq!(
            parse_exit_status(log),
            Some(ExitStatus {
                code: Some(1),
                success: false
            })
        );
        let log = "# Process exited with status: signal: 9 (SIGKILL)";
        assert_eq!(
            parse_exit_status(log),
            Some(ExitStatus {
                code: None,
                success: false
            })
        );
        assert_eq!(parse_exit_status("no status here"), None);
        let log =
            "# Process exited with status: exit status: 0\n# Minecraft launcher log started at x\n";
        assert_eq!(
            parse_exit_status(log),
            None,
            "a previous run's status is ignored"
        );
    }
}
