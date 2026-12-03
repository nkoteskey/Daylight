//! WebAssembly bindings for the Daylight verification engine.
//!
//! Exposes one engine with every adapter that runs without network
//! access: IPTC digital source type, full C2PA validation, and
//! perceptual fingerprints. Results are JSON strings so any JavaScript
//! caller can use them without generated types.

#![forbid(unsafe_code)]

use daylight_c2pa::C2paAdapter;
use daylight_verify::{Engine, MediaInput};
use wasm_bindgen::prelude::*;

fn engine() -> Engine {
    Engine::default().with(C2paAdapter::default())
}

/// Inspect media bytes. Returns a JSON `Report`:
/// `{ verdict, findings, fingerprint }`.
#[wasm_bindgen]
pub fn inspect(bytes: &[u8], mime: Option<String>) -> String {
    inspect_json(bytes, mime.as_deref())
}

/// Names of the adapters this build runs, as a JSON array.
#[wasm_bindgen]
pub fn adapters() -> String {
    serde_json::to_string(&engine().adapter_names()).expect("names serialize")
}

/// Engine version, for bug reports.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Non-wasm entry point shared with tests.
pub fn inspect_json(bytes: &[u8], mime: Option<&str>) -> String {
    let report = engine().inspect(MediaInput { bytes, mime });
    serde_json::to_string(&report).expect("report serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_declared_ai_as_json() {
        let bytes =
            b"<x:xmpmeta>http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia</x:xmpmeta>";
        let json: serde_json::Value = serde_json::from_str(&inspect_json(bytes, None)).unwrap();
        assert_eq!(json["verdict"], "declared_ai");
        assert!(json["fingerprint"]["blake3"].is_string());
    }

    #[test]
    fn lists_adapters() {
        assert_eq!(adapters(), r#"["iptc-digital-source-type","c2pa"]"#);
    }
}
