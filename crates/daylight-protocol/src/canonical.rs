//! RFC 8785 (JSON Canonicalization Scheme) encoding of protocol records.
//!
//! Every signature and every content hash in Daylight is computed over the
//! canonical JSON of a record. Canonical JSON was chosen over postcard /
//! CBOR because the reference integrations (Google Docs add-on, Notion
//! export, Markdown CLI) are written in other languages and must be able
//! to produce byte-identical signing input; JCS is a small, published
//! algorithm with implementations everywhere.
//!
//! ## Restrictions on top of RFC 8785
//!
//! Daylight records never contain non-integer numbers. The canonicalizer
//! rejects any number that is not an integer within the IEEE-754 safe
//! range (|n| ≤ 2^53), so no implementation has to reproduce ES6 number
//! formatting for fractional values. Timestamps are integer milliseconds;
//! scores are integers; money is integer micro-units.
//!
//! ## Key ordering
//!
//! RFC 8785 §3.2.3 orders object members by the UTF-16 code units of the
//! member name, not by UTF-8 bytes. The two orders differ for names mixing
//! supplementary-plane characters with U+E000..U+FFFF. This module
//! implements the UTF-16 order exactly.
//!
//! ## String escaping
//!
//! RFC 8785 §3.2.2.2 requires `\b \t \n \f \r \" \\`, and `\u00XX` with
//! lowercase hex for other control characters; `/` and non-ASCII are
//! emitted verbatim. `serde_json`'s escaping matches this, so strings are
//! written with `serde_json`'s writer and covered by tests.

use serde::Serialize;
use serde_json::Value;
use thiserror::Error;

/// Errors from canonicalization.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CanonicalError {
    /// A number in the record is not an integer in the safe range.
    #[error("non-integer or unsafe number in record: {0}")]
    UnsafeNumber(String),

    /// Serialization to a JSON value failed.
    #[error("serialize: {0}")]
    Serialize(String),
}

/// Largest integer magnitude representable exactly in an IEEE-754 double
/// (2^53). Numbers beyond this are rejected so every JSON implementation
/// round-trips the value identically.
pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_992;

/// Canonical JSON bytes of any serializable record.
pub fn to_canonical_bytes<T: Serialize>(record: &T) -> Result<Vec<u8>, CanonicalError> {
    let value =
        serde_json::to_value(record).map_err(|e| CanonicalError::Serialize(e.to_string()))?;
    let mut out = Vec::with_capacity(256);
    write_value(&value, &mut out)?;
    Ok(out)
}

/// Canonical JSON of an already-parsed value.
pub fn canonicalize_value(value: &Value) -> Result<Vec<u8>, CanonicalError> {
    let mut out = Vec::with_capacity(256);
    write_value(value, &mut out)?;
    Ok(out)
}

fn write_value(value: &Value, out: &mut Vec<u8>) -> Result<(), CanonicalError> {
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(n) => write_number(n, out)?,
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push(b'[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(item, out)?;
            }
            out.push(b']');
        }
        Value::Object(map) => {
            let mut members: Vec<(&String, &Value)> = map.iter().collect();
            members.sort_by(|(a, _), (b, _)| utf16_cmp(a, b));
            out.push(b'{');
            for (i, (key, val)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_string(key, out);
                out.push(b':');
                write_value(val, out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

fn write_number(n: &serde_json::Number, out: &mut Vec<u8>) -> Result<(), CanonicalError> {
    if let Some(i) = n.as_i64() {
        if i.unsigned_abs() > MAX_SAFE_INTEGER {
            return Err(CanonicalError::UnsafeNumber(n.to_string()));
        }
        out.extend_from_slice(i.to_string().as_bytes());
        return Ok(());
    }
    if let Some(u) = n.as_u64() {
        if u > MAX_SAFE_INTEGER {
            return Err(CanonicalError::UnsafeNumber(n.to_string()));
        }
        out.extend_from_slice(u.to_string().as_bytes());
        return Ok(());
    }
    // A float: accept only if it is integral and safe; emit as an integer
    // (RFC 8785 prints 1.0 as "1").
    if let Some(f) = n.as_f64() {
        if f.is_finite() && f.fract() == 0.0 && f.abs() <= MAX_SAFE_INTEGER as f64 {
            out.extend_from_slice((f as i64).to_string().as_bytes());
            return Ok(());
        }
    }
    Err(CanonicalError::UnsafeNumber(n.to_string()))
}

fn write_string(s: &str, out: &mut Vec<u8>) {
    // serde_json's escaping is RFC 8785 conformant: short escapes for
    // \b \t \n \f \r \" \\, lowercase \u00xx for other controls, and
    // everything else (including '/' and non-ASCII) verbatim.
    let encoded = serde_json::to_string(s).expect("string serialization is infallible");
    out.extend_from_slice(encoded.as_bytes());
}

/// Compare two strings by their UTF-16 code unit sequences (RFC 8785 §3.2.3).
fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn canon(v: Value) -> String {
        String::from_utf8(canonicalize_value(&v).unwrap()).unwrap()
    }

    #[test]
    fn sorts_keys_and_strips_whitespace() {
        let v = json!({"z": 1, "a": {"y": [1, 2, {"b": null, "a": true}], "x": "s"}});
        assert_eq!(
            canon(v),
            r#"{"a":{"x":"s","y":[1,2,{"a":true,"b":null}]},"z":1}"#
        );
    }

    #[test]
    fn rfc8785_key_order_is_utf16_not_utf8() {
        // RFC 8785 §3.2.3 example: U+1F600 (surrogate pair d83d de00) sorts
        // BEFORE U+FF01 in UTF-16 order even though its UTF-8 bytes are larger.
        let v = json!({"\u{ff01}": 1, "\u{1f600}": 2, "a": 3});
        assert_eq!(canon(v), "{\"a\":3,\"\u{1f600}\":2,\"\u{ff01}\":1}");
    }

    #[test]
    fn rfc8785_appendix_style_escapes() {
        let v = json!({"s": "\u{0008}\t\n\u{000c}\r\"\\/\u{0001}é€😀"});
        assert_eq!(canon(v), "{\"s\":\"\\b\\t\\n\\f\\r\\\"\\\\/\\u0001é€😀\"}");
    }

    #[test]
    fn integers_only() {
        assert_eq!(
            canon(json!({"n": 42, "m": -7, "z": 0})),
            r#"{"m":-7,"n":42,"z":0}"#
        );
        assert_eq!(canon(json!({"n": 1.0})), r#"{"n":1}"#);
        assert!(matches!(
            canonicalize_value(&json!({"n": 1.5})),
            Err(CanonicalError::UnsafeNumber(_))
        ));
        assert!(matches!(
            canonicalize_value(&json!({"n": 9_007_199_254_740_993_u64})),
            Err(CanonicalError::UnsafeNumber(_))
        ));
    }

    #[test]
    fn struct_round_trip_is_deterministic() {
        #[derive(Serialize)]
        struct R {
            b: u32,
            a: Vec<&'static str>,
        }
        let r = R {
            b: 2,
            a: vec!["x", "y"],
        };
        let one = to_canonical_bytes(&r).unwrap();
        let two = to_canonical_bytes(&r).unwrap();
        assert_eq!(one, two);
        assert_eq!(String::from_utf8(one).unwrap(), r#"{"a":["x","y"],"b":2}"#);
    }
}
