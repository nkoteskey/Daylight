//! Desktop entry point. Every command the frontend's `TauriBackend`
//! (src/backend/TauriBackend.ts) invokes is defined in `commands.rs` and
//! registered in `lib.rs`; the mobile targets use the same library entry.

#![forbid(unsafe_code)]
// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    daylight_app_lib::run()
}
