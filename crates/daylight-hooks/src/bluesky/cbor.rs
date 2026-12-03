//! The DAG-CBOR subset atproto labels need.
//!
//! DAG-CBOR is deterministic CBOR: shortest-form integer and length
//! headers, definite lengths only, no floats here, and map keys (text
//! only) sorted by encoded length first, then bytewise. That ordering is
//! what makes a label's bytes, and therefore its signature, reproducible
//! by any verifier. CID links (tag 42) are not needed for labels and are
//! not supported.

/// A DAG-CBOR value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cbor {
    /// A signed integer.
    Int(i64),
    /// `true` / `false`.
    Bool(bool),
    /// UTF-8 text.
    Text(String),
    /// A byte string.
    Bytes(Vec<u8>),
    /// An array.
    Array(Vec<Cbor>),
    /// A map with text keys. Encoding sorts the keys; duplicate keys are
    /// a caller bug and panic in debug builds.
    Map(Vec<(String, Cbor)>),
}

impl Cbor {
    /// Text value.
    pub fn text(s: impl Into<String>) -> Self {
        Cbor::Text(s.into())
    }

    /// Encode as DAG-CBOR.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Cbor::Int(n) if *n >= 0 => header(out, 0, *n as u64),
            // Major type 1 encodes -1 - n.
            Cbor::Int(n) => header(out, 1, (-1 - *n) as u64),
            Cbor::Bool(false) => out.push(0xf4),
            Cbor::Bool(true) => out.push(0xf5),
            Cbor::Text(s) => {
                header(out, 3, s.len() as u64);
                out.extend_from_slice(s.as_bytes());
            }
            Cbor::Bytes(b) => {
                header(out, 2, b.len() as u64);
                out.extend_from_slice(b);
            }
            Cbor::Array(items) => {
                header(out, 4, items.len() as u64);
                for i in items {
                    i.write(out);
                }
            }
            Cbor::Map(entries) => {
                let mut sorted: Vec<&(String, Cbor)> = entries.iter().collect();
                sorted.sort_by(|a, b| {
                    a.0.len()
                        .cmp(&b.0.len())
                        .then_with(|| a.0.as_bytes().cmp(b.0.as_bytes()))
                });
                debug_assert!(
                    sorted.windows(2).all(|w| w[0].0 != w[1].0),
                    "duplicate map key"
                );
                header(out, 5, sorted.len() as u64);
                for (k, v) in sorted {
                    header(out, 3, k.len() as u64);
                    out.extend_from_slice(k.as_bytes());
                    v.write(out);
                }
            }
        }
    }
}

/// Shortest-form CBOR header for a major type and argument.
fn header(out: &mut Vec<u8>, major: u8, n: u64) {
    let m = major << 5;
    if n < 24 {
        out.push(m | n as u8);
    } else if n <= u8::MAX as u64 {
        out.extend_from_slice(&[m | 24, n as u8]);
    } else if n <= u16::MAX as u64 {
        out.push(m | 25);
        out.extend_from_slice(&(n as u16).to_be_bytes());
    } else if n <= u32::MAX as u64 {
        out.push(m | 26);
        out.extend_from_slice(&(n as u32).to_be_bytes());
    } else {
        out.push(m | 27);
        out.extend_from_slice(&n.to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_use_the_shortest_form() {
        assert_eq!(Cbor::Int(0).encode(), [0x00]);
        assert_eq!(Cbor::Int(23).encode(), [0x17]);
        assert_eq!(Cbor::Int(24).encode(), [0x18, 0x18]);
        assert_eq!(Cbor::Int(1000).encode(), [0x19, 0x03, 0xe8]);
        assert_eq!(
            Cbor::Int(1_000_000).encode(),
            [0x1a, 0x00, 0x0f, 0x42, 0x40]
        );
        assert_eq!(Cbor::Int(-1).encode(), [0x20]);
        assert_eq!(Cbor::Int(-100).encode(), [0x38, 0x63]);
    }

    #[test]
    fn map_keys_sort_by_length_then_bytes() {
        // RFC 8949 §4.2.3 / DAG-CBOR: "b" < "aa" (shorter first), then
        // "aa" < "ab" (bytewise).
        let m = Cbor::Map(vec![
            ("ab".into(), Cbor::Int(3)),
            ("aa".into(), Cbor::Int(2)),
            ("b".into(), Cbor::Int(1)),
        ]);
        assert_eq!(
            m.encode(),
            [0xa3, 0x61, b'b', 0x01, 0x62, b'a', b'a', 0x02, 0x62, b'a', b'b', 0x03]
        );
    }

    #[test]
    fn strings_bytes_bools_arrays() {
        assert_eq!(Cbor::text("").encode(), [0x60]);
        assert_eq!(Cbor::text("a").encode(), [0x61, b'a']);
        let long = "x".repeat(24);
        let enc = Cbor::text(long.clone()).encode();
        assert_eq!(&enc[..2], [0x78, 24]);
        assert_eq!(Cbor::Bytes(vec![1, 2]).encode(), [0x42, 1, 2]);
        assert_eq!(Cbor::Bool(true).encode(), [0xf5]);
        assert_eq!(Cbor::Bool(false).encode(), [0xf4]);
        assert_eq!(
            Cbor::Array(vec![Cbor::Int(1), Cbor::Int(2)]).encode(),
            [0x82, 0x01, 0x02]
        );
    }
}
