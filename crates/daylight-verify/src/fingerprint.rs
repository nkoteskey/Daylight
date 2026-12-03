//! Content fingerprints used as registry keys.
//!
//! - **Exact:** BLAKE3 of the bytes. Matches only identical files.
//! - **Perceptual (images):** PDQ, Meta's open perceptual hash. Matches
//!   the same image after re-encoding, resizing or light edits, which
//!   is what happens when platforms strip metadata and re-compress.
//!   Two PDQ hashes match when their Hamming distance is at most
//!   [`PDQ_MATCH_DISTANCE`].

use serde::{Deserialize, Serialize};

/// Meta's recommended PDQ match threshold (out of 256 bits).
pub const PDQ_MATCH_DISTANCE: u32 = 31;

/// Below this PDQ quality score the hash is unreliable (flat or tiny
/// images) and is not used for matching.
pub const PDQ_MIN_QUALITY: f32 = 0.5;

/// Exact and perceptual keys for one piece of media.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fingerprint {
    /// Hex BLAKE3 of the exact bytes.
    pub blake3: String,
    /// Hex 256-bit PDQ hash, for decodable images with enough detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdq: Option<String>,
}

impl Fingerprint {
    /// Fingerprint these bytes.
    pub fn of(bytes: &[u8]) -> Self {
        Self {
            blake3: blake3::hash(bytes).to_hex().to_string(),
            pdq: pdq_hex(bytes),
        }
    }

    /// Same content: identical bytes, or perceptually matching images.
    pub fn matches(&self, other: &Fingerprint) -> bool {
        if self.blake3 == other.blake3 {
            return true;
        }
        match (&self.pdq, &other.pdq) {
            (Some(a), Some(b)) => hamming_hex(a, b).is_some_and(|d| d <= PDQ_MATCH_DISTANCE),
            _ => false,
        }
    }
}

/// Hamming distance between two equal-length hex strings.
pub fn hamming_hex(a: &str, b: &str) -> Option<u32> {
    let (a, b) = (hex::decode(a).ok()?, hex::decode(b).ok()?);
    (a.len() == b.len()).then(|| a.iter().zip(&b).map(|(x, y)| (x ^ y).count_ones()).sum())
}

#[cfg(feature = "perceptual")]
fn pdq_hex(bytes: &[u8]) -> Option<String> {
    let img = pdqhash::image::load_from_memory(bytes).ok()?;
    let (hash, quality) = pdqhash::generate_pdq(&img)?;
    (quality >= PDQ_MIN_QUALITY).then(|| hex::encode(hash))
}

#[cfg(not(feature = "perceptual"))]
fn pdq_hex(_bytes: &[u8]) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_bytes_match_exactly() {
        let a = Fingerprint::of(b"same");
        assert!(a.matches(&Fingerprint::of(b"same")));
        assert!(!a.matches(&Fingerprint::of(b"different")));
        assert_eq!(a.pdq, None, "not an image");
    }

    #[test]
    fn hamming_distance() {
        assert_eq!(hamming_hex("ff00", "0f00"), Some(4));
        assert_eq!(hamming_hex("ff", "ff00"), None);
        assert_eq!(hamming_hex("zz", "00"), None);
    }

    #[cfg(feature = "perceptual")]
    #[test]
    fn reencoded_image_matches_perceptually() {
        use pdqhash::image::{DynamicImage, ImageOutputFormat, Rgb, RgbImage};

        // Smooth, photo-like content: a lit disc on a gradient sky.
        let img = RgbImage::from_fn(320, 240, |x, y| {
            let (fx, fy) = (x as f32, y as f32);
            let d = ((fx - 200.0).powi(2) + (fy - 90.0).powi(2)).sqrt();
            let sun = (255.0 - d * 3.0).max(0.0);
            let sky = 40.0 + fy * 0.6;
            let ground = if fy > 170.0 + (fx / 25.0).sin() * 8.0 {
                60.0
            } else {
                0.0
            };
            Rgb([
                (sky + sun).min(255.0) as u8,
                (sky * 0.8 + sun * 0.7 - ground).clamp(0.0, 255.0) as u8,
                (120.0 - sun * 0.3 + ground).clamp(0.0, 255.0) as u8,
            ])
        });
        let dynimg = DynamicImage::ImageRgb8(img);
        let mut png = Vec::new();
        dynimg.write_to(&mut png, ImageOutputFormat::Png).unwrap();
        let mut jpeg = Vec::new();
        dynimg
            .write_to(&mut jpeg, ImageOutputFormat::Jpeg(60))
            .unwrap();

        let a = Fingerprint::of(&png);
        let b = Fingerprint::of(&jpeg);
        assert_ne!(a.blake3, b.blake3);
        assert!(a.pdq.is_some() && b.pdq.is_some());
        let d = hamming_hex(a.pdq.as_ref().unwrap(), b.pdq.as_ref().unwrap()).unwrap();
        assert!(
            a.matches(&b),
            "PNG and JPEG copies should match (distance {d})"
        );

        // A different image does not match.
        let other = DynamicImage::ImageRgb8(RgbImage::from_fn(320, 240, |x, y| {
            let v = if (x / 40 + y / 40) % 2 == 0 { 230 } else { 20 };
            Rgb([v, v, v])
        }));
        let mut other_png = Vec::new();
        other
            .write_to(&mut other_png, ImageOutputFormat::Png)
            .unwrap();
        assert!(!a.matches(&Fingerprint::of(&other_png)));
    }
}
