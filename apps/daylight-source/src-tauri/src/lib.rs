//! Tauri 2 shell for `apps/daylight-source` (ADR-0008).
//!
//! The shell owns nothing but a window, the command table in [`commands`]
//! and one [`SourceCore`] built at startup from the app's data directory.
//! Everything a command does — parse an invite, strip metadata, seal,
//! queue, write to the dead-drop slot, wipe — lives in
//! `crates/daylight-source-core` over `crates/daylight-intake`. No daemon
//! is started: the dead-drop transport (ADR-0009 option c) needs none.
//!
//! SEAM (shell default store): without the `autonomi` cargo feature the
//! slots live on a `DevFs` store under the app data directory — a directory
//! on the source's own device that no reporter can poll. Development only.
//! With the feature, the store is Autonomi per `DAYLIGHT_AUTONOMI_*`; writes
//! there still need the reporter-pre-funded slots of `daylight-intake` seam
//! 2, so until F-4 wires those every submit reports `queued`. Trigger: F-4.

#![forbid(unsafe_code)]

pub mod commands;

use std::path::Path;

use daylight_source_core::{SourceConfig, SourceCore, StorageConfig};
use tauri::Manager;

/// Where the dead-drop slots live for this build. See the crate docs.
fn storage_config(data_dir: &Path) -> StorageConfig {
    #[cfg(feature = "autonomi")]
    {
        let _ = data_dir; // the network store has no local root
        let config = daylight_source_core::AutonomiConfig::from_env()
            .unwrap_or_else(|_| daylight_source_core::AutonomiConfig::mainnet());
        StorageConfig::Autonomi(config)
    }
    #[cfg(not(feature = "autonomi"))]
    {
        StorageConfig::DevFs(data_dir.join("store"))
    }
}

/// Install a panic hook that logs the payload and location through the log
/// sink before delegating to whatever hook was previously installed (Fix 2:
/// zero on-device diagnostics without this).
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("[daylight-source] panic: {info}");
        previous(info);
    }));
}

/// The log plugin: stdout + a rotated file under the app's log directory.
/// No UI surfaces this app's log (calm-pass rule); it exists for a founder
/// pulling the device console after an incident.
fn log_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_log::Builder::new()
        .targets([
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                file_name: Some("daylight-source".into()),
            }),
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
        ])
        .level(log::LevelFilter::Info)
        .max_file_size(2 * 1024 * 1024)
        .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
        .build()
}

/// Builds and runs the application. Shared by desktop (`main.rs`) and the
/// mobile entry points Tauri generates.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_hook();
    tauri::Builder::default()
        .plugin(log_plugin())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let config = SourceConfig {
                storage: storage_config(&data_dir),
                data_dir,
            };
            // `open` only touches the network for the Autonomi store, and a
            // failed connection is not fatal: the app opens offline.
            let core = tauri::async_runtime::block_on(SourceCore::open(config))?;
            app.manage(core);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::acknowledge_hiding,
            commands::scan_invite,
            commands::parse_invite,
            commands::seal_submission,
            commands::submit_envelope,
            commands::queue_list,
            commands::queue_flush,
            commands::wipe_everything,
            commands::set_passcodes,
            commands::check_passcode,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Daylight source app");
}
