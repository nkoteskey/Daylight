//! Tauri build script: runs `tauri-build` codegen (capabilities, icons,
//! `mobile`/`desktop` cfg flags) before `src/lib.rs` compiles.

fn main() {
    tauri_build::build()
}
