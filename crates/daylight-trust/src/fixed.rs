//! Fixed-point arithmetic shared by the stack evaluator and the
//! propagation pass.
//!
//! Every strength and every propagated number in this crate is an integer
//! count of `1 / SCALE` units. Integer arithmetic is what makes the
//! propagation reproducible bit-for-bit on every machine (ADR-0004's
//! "integer-only numbers" rule, applied to computation rather than to
//! records). `f64` appears only at the edge, when a value is handed to
//! `daylight-score` (whose `LayerStrength` is `f64`) or to a display.

use serde::{Deserialize, Serialize};

/// A fixed-point fraction in `0..=SCALE`.
pub type Fixed = u64;

/// One whole unit: `1.0` is `SCALE`, so twelve decimal digits of fraction
/// are carried exactly.
pub const SCALE: Fixed = 1_000_000_000_000;

/// `a × b` for two fractions, truncating toward zero.
pub fn mul(a: Fixed, b: Fixed) -> Fixed {
    ((u128::from(a) * u128::from(b)) / u128::from(SCALE)) as Fixed
}

/// `num / den` as a fraction, clamped to `0..=SCALE`; `den == 0` gives 0.
pub fn ratio(num: u64, den: u64) -> Fixed {
    if den == 0 {
        return 0;
    }
    let v = (u128::from(num) * u128::from(SCALE)) / u128::from(den);
    v.min(u128::from(SCALE)) as Fixed
}

/// Convert to `f64` for `daylight-score` and display. Exact for every
/// value in `0..=SCALE` (they all fit in 53 bits).
pub fn to_f64(x: Fixed) -> f64 {
    x as f64 / SCALE as f64
}

/// A fraction with its wire form spelled out, so a reader of the JSON
/// knows what the integer means without consulting this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Scaled(pub Fixed);

impl Scaled {
    /// As `f64`.
    pub fn to_f64(self) -> f64 {
        to_f64(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_and_ratio() {
        assert_eq!(mul(SCALE, SCALE), SCALE);
        assert_eq!(mul(SCALE / 2, SCALE / 2), SCALE / 4);
        assert_eq!(ratio(1, 2), SCALE / 2);
        assert_eq!(ratio(3, 2), SCALE);
        assert_eq!(ratio(1, 0), 0);
        assert_eq!(to_f64(SCALE / 4), 0.25);
    }
}
