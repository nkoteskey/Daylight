//! Daylight app shell (Tauri 2). The mobile targets build this as a library;
//! desktop calls [`run`] from `main.rs`.
//!
//! The shell is a thin delegate over `daylight_app_core::AppCore`: `setup`
//! opens the core under the app data directory (OS keystore, DevFs or
//! Autonomi storage, the embedded x0xd — ADR-0003), every command in
//! [`commands`] forwards to it, and the run loop drives the mobile
//! lifecycle the x0x skill requires (§3).
//!
//! **The real wiring (2026-09-05):** on Tauri 2 mobile, tao's
//! `Event::Resumed`/`Event::Suspended` are re-emitted to `on_window_event`
//! as `tauri::WindowEvent::Resumed`/`WindowEvent::Suspended`, not as
//! `RunEvent::Resumed` on `app.run` — that variant is only emitted from the
//! desktop `StartCause::Poll` path and never fires on iOS
//! (`tauri-runtime-wry` 2.11.4 `src/lib.rs:4178`, `:4402-4405`). So:
//! `WindowEvent::Resumed` → `on_resume` + emit `daylight://resumed`;
//! `WindowEvent::Suspended` → `on_background`; the mobile-only
//! `Focused(false)` branch stays as a secondary trigger (it is unreliable
//! under the legacy UIApplication delegate path, but idempotent to run
//! twice); `RunEvent::Exit` → `shutdown`. A 20 s watchdog in `setup` calls
//! `on_resume` again whenever the app is foregrounded but the mesh reports
//! disconnected, in case a `Resumed` event was itself missed.

#![forbid(unsafe_code)]
// The 20 s watchdog's future holds daylight-app-core futures that await
// x0x 0.59's embedded daemon; proving it `Send` for `spawn` overflows rustc's
// default depth of 128 in the iOS release build (same root cause as
// daylight-x0x's limit). 512 leaves headroom.
#![recursion_limit = "512"]

pub mod commands;
pub mod share;

use std::sync::atomic::Ordering;
use std::time::Duration;

use daylight_app_core::{AppConfig, AppCore, Keystore, Platform, Storage, X0xMode};
use tauri::Manager;

/// Credential-store service name for the identity wrapping key.
pub const KEYSTORE_SERVICE: &str = "press.daylight.app.identity";

/// Build the core configuration for this platform under `data_dir`.
fn core_config(data_dir: std::path::PathBuf) -> AppConfig {
    let platform = if cfg!(target_os = "ios") {
        Platform::Ios
    } else if cfg!(target_os = "android") {
        Platform::Android
    } else {
        Platform::Desktop
    };
    // SEAM: DevFs is the storage backend until the Autonomi lane is live
    // (docs/ARCHITECTURE.md §7 row S-1). With the `autonomi` feature the
    // backend comes from `DAYLIGHT_AUTONOMI_*` in the environment.
    #[cfg(feature = "autonomi")]
    let storage = match daylight_app_core::autonomi_config_from_env() {
        Some(cfg) => Storage::Autonomi(cfg),
        None => Storage::DevFs,
    };
    #[cfg(not(feature = "autonomi"))]
    let storage = Storage::DevFs;
    AppConfig {
        data_dir,
        keystore: Keystore::Os {
            service: KEYSTORE_SERVICE.to_string(),
        },
        storage,
        x0x: X0xMode::embedded(),
        platform,
        device_label: format!("{} device", std::env::consts::OS),
        tip_external_base: None,
    }
}

/// Install a panic hook that logs the payload and location through the log
/// sink before delegating to whatever hook was previously installed — on
/// iOS, `eprintln!`/stderr from a panic is otherwise unreadable (Fix 2).
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        log::error!("[daylight] panic: {info}");
        previous(info);
    }));
}

/// Build the log plugin: stdout + a rotated file under the app's log
/// directory (`app_log_dir()/daylight.log`), so `diagnostics_tail` and a
/// human with device console access both have something to read.
fn log_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin_log::Builder::new()
        .targets([
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                file_name: Some("daylight".into()),
            }),
            tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
        ])
        .level(log::LevelFilter::Info)
        .max_file_size(2 * 1024 * 1024)
        .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
        .build()
}

/// Build and run the Tauri application with every command registered.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    install_panic_hook();
    let app = tauri::Builder::default()
        .plugin(log_plugin())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let config = core_config(data_dir);
            // The core's own `open` runs the health-checked daemon ensure;
            // a daemon that will not start leaves reading and local
            // publishing usable and is visible in `whoami().mesh`.
            let core = tauri::async_runtime::block_on(AppCore::open(config))
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let state = commands::AppState::new(core);
            let foregrounded = state.foregrounded.clone();
            app.manage(state);

            // Watchdog (skill §3 row 4): every ~20 s while foregrounded, heal
            // the daemon if the mesh has dropped — covers a missed
            // `WindowEvent::Resumed`. Skipped while backgrounded so it never
            // undoes a quiesce.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_secs(20)).await;
                    if !foregrounded.load(Ordering::SeqCst) {
                        continue;
                    }
                    let core = handle.state::<commands::AppState>().core.clone();
                    let connected = core.mesh_connected().await;
                    if !connected {
                        if let Err(e) = core.on_resume().await {
                            log::error!("[daylight] watchdog resume: {e}");
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            #[cfg(mobile)]
            tauri::WindowEvent::Resumed => {
                let state = window.state::<commands::AppState>();
                state.foregrounded.store(true, Ordering::SeqCst);
                let core = state.core.clone();
                let handle = window.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = core.on_resume().await {
                        log::error!("[daylight] resume: {e}");
                    }
                    let _ = tauri::Emitter::emit(&handle, "daylight://resumed", ());
                });
            }
            #[cfg(mobile)]
            tauri::WindowEvent::Suspended => {
                let state = window.state::<commands::AppState>();
                state.foregrounded.store(false, Ordering::SeqCst);
                let core = state.core.clone();
                tauri::async_runtime::spawn(async move {
                    core.on_background().await;
                });
            }
            tauri::WindowEvent::Focused(false) => {
                if cfg!(any(target_os = "ios", target_os = "android")) {
                    let state = window.state::<commands::AppState>();
                    state.foregrounded.store(false, Ordering::SeqCst);
                    let core = state.core.clone();
                    tauri::async_runtime::spawn(async move {
                        core.on_background().await;
                    });
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::whoami,
            commands::create_identity,
            commands::open_feed,
            commands::remove_sample_publications,
            commands::reading_prefs,
            commands::set_reading_prefs,
            commands::add_subscription,
            commands::remove_subscription,
            commands::get_article,
            commands::check_media,
            commands::take_shared_media,
            commands::pending_shared_media,
            commands::export_bundle,
            commands::save_plain_record,
            commands::tip,
            commands::preflight,
            commands::publish,
            commands::configure_recovery,
            commands::take_recovery_shares,
            commands::list_inbox,
            commands::open_submission,
            commands::reply_channel,
            commands::burn_channel,
            commands::export_channel,
            commands::panic,
            commands::list_attestations,
            commands::skip_layer,
            commands::request_attestation,
            commands::list_endorsement_requests,
            commands::endorse,
            commands::list_challenges_to_me,
            commands::file_challenge,
            commands::respond,
            commands::forecasts,
            commands::outlet_console,
            commands::issue_endorsement,
            commands::revoke_endorsement,
            commands::list_devices,
            commands::revoke_device,
            commands::rotate_key,
            commands::diagnostics_tail,
            commands::stage_media,
            commands::file_content_claim,
            commands::share_claim_batch,
            commands::import_claim_batch,
            commands::identity_ledger,
            commands::bill,
            commands::bill_version_diff,
            commands::civic_list,
            commands::civic_refresh,
            commands::witness_publication,
            commands::witness_mode,
            commands::set_witness_mode,
            commands::revocation_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Daylight app");

    app.run(|handle, event| {
        // `RunEvent::Resumed` is dead on mobile (desktop-only `StartCause::
        // Poll` path, see the module doc); the mobile resume path lives in
        // `on_window_event` above. Desktop's own boot already ran the
        // ensure in `setup`, so only `Exit` is handled here.
        // "Check this" (NORTH_STAR §A11 item 4): the Share Extension opens
        // `daylight://check?id=<uuid>`. tao's iOS app/scene delegate
        // (`application:openURL:options:`, `scene:openURLContexts:`, and
        // the cold-launch connection options) re-emits it as
        // `RunEvent::Opened`, so a custom scheme registered in Info.plist
        // (`CFBundleURLTypes`, gen/apple/project.yml) needs no deep-link
        // plugin. The id is validated here and forwarded; the frontend also
        // polls `pending_shared_media` in case this fires before it listens.
        #[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
        if let tauri::RunEvent::Opened { urls } = &event {
            for url in urls {
                if let Some(id) = share::id_from_url(url) {
                    let _ = tauri::Emitter::emit(handle, "daylight://share", id);
                }
            }
        }
        if let tauri::RunEvent::Exit = event {
            let core = handle.state::<commands::AppState>().core.clone();
            tauri::async_runtime::block_on(async move {
                if let Err(e) = core.shutdown().await {
                    log::error!("[daylight] shutdown: {e}");
                }
            });
        }
    });
}
