//! IPTC digital source type — the shared vocabulary C2PA, IPTC photo
//! metadata (XMP) and most platforms use to say how media was made.
//!
//! Vocabulary: <https://cv.iptc.org/newscodes/digitalsourcetype/>.
//!
//! [`SourceTypeScanner`] finds these codes anywhere in the file bytes:
//! in an XMP packet (`Iptc4xmpExt:DigitalSourceType`) or inside a C2PA
//! manifest's actions assertion (stored as CBOR text). It reads
//! declarations; it does not validate C2PA signatures (that is
//! `daylight-c2pa`). An AI declaration is honored even unsigned: the
//! only party it can mislead is the one who made it.

use serde::{Deserialize, Serialize};

use crate::{Adapter, Finding, MediaInput, Strength};

const PREFIX: &str = "cv.iptc.org/newscodes/digitalsourcetype/";

/// Codes from the IPTC digital source type vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DigitalSourceType {
    /// Captured by a digital camera or recorder.
    DigitalCapture,
    /// Multi-frame capture merged on device (HDR, night mode).
    ComputationalCapture,
    /// Digitized from film negative.
    NegativeFilm,
    /// Digitized from a transparency.
    PositiveFilm,
    /// Digitized from a print.
    Print,
    /// Captured, then edited by a person.
    HumanEdits,
    /// Composite of several captures.
    CompositeCapture,
    /// Captured, then enhanced by non-generative algorithms.
    AlgorithmicallyEnhanced,
    /// Rendered from data (charts, maps).
    DataDrivenMedia,
    /// Made by a person with digital tools.
    DigitalArt,
    /// Recorded from a virtual environment.
    VirtualRecording,
    /// Composite that includes synthetic elements.
    CompositeSynthetic,
    /// Created by a generative model.
    TrainedAlgorithmicMedia,
    /// A capture with generated elements added.
    CompositeWithTrainedAlgorithmicMedia,
    /// Created by an algorithm without a trained model (CGI).
    AlgorithmicMedia,
    /// A screenshot.
    ScreenCapture,
}

/// What a source type means for Daylight's policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceClass {
    /// Captured from the real world (including ordinary in-camera
    /// processing and human edits).
    Captured,
    /// Created entirely by a generative model.
    Generated,
    /// A real capture with generated elements added.
    AiComposite,
    /// Synthetic or composite media that may include generated parts.
    Synthetic,
    /// Made by algorithm or by hand without a generative model (CGI,
    /// data visualization, digital art).
    NonGenerativeArtwork,
}

impl DigitalSourceType {
    const ALL: [(&'static str, DigitalSourceType); 16] = [
        // Longer codes first so prefix matches can't shadow them.
        (
            "compositeWithTrainedAlgorithmicMedia",
            Self::CompositeWithTrainedAlgorithmicMedia,
        ),
        ("trainedAlgorithmicMedia", Self::TrainedAlgorithmicMedia),
        ("algorithmicallyEnhanced", Self::AlgorithmicallyEnhanced),
        ("algorithmicMedia", Self::AlgorithmicMedia),
        ("computationalCapture", Self::ComputationalCapture),
        ("compositeSynthetic", Self::CompositeSynthetic),
        ("compositeCapture", Self::CompositeCapture),
        ("digitalCapture", Self::DigitalCapture),
        ("negativeFilm", Self::NegativeFilm),
        ("positiveFilm", Self::PositiveFilm),
        ("print", Self::Print),
        ("humanEdits", Self::HumanEdits),
        ("dataDrivenMedia", Self::DataDrivenMedia),
        ("digitalArt", Self::DigitalArt),
        ("virtualRecording", Self::VirtualRecording),
        ("screenCapture", Self::ScreenCapture),
    ];

    /// The IPTC code, e.g. `trainedAlgorithmicMedia`.
    pub fn code(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, t)| *t == self)
            .map(|(c, _)| *c)
            .expect("every variant is listed")
    }

    /// Parse an IPTC code.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().find(|(c, _)| *c == code).map(|(_, t)| *t)
    }

    /// What the source type means for Daylight's policy.
    pub fn class(self) -> SourceClass {
        use DigitalSourceType::*;
        match self {
            TrainedAlgorithmicMedia => SourceClass::Generated,
            CompositeWithTrainedAlgorithmicMedia => SourceClass::AiComposite,
            CompositeSynthetic => SourceClass::Synthetic,
            AlgorithmicMedia | DigitalArt | DataDrivenMedia | VirtualRecording => {
                SourceClass::NonGenerativeArtwork
            }
            DigitalCapture
            | ComputationalCapture
            | NegativeFilm
            | PositiveFilm
            | Print
            | HumanEdits
            | CompositeCapture
            | AlgorithmicallyEnhanced
            | ScreenCapture => SourceClass::Captured,
        }
    }
}

/// Every digital source type code present in `bytes`, deduplicated, in
/// order of first appearance.
pub fn scan(bytes: &[u8]) -> Vec<DigitalSourceType> {
    let needle = PREFIX.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(pos) = find(&bytes[i..], needle) {
        let start = i + pos + needle.len();
        let end = bytes[start..]
            .iter()
            .position(|b| !b.is_ascii_alphabetic())
            .map_or(bytes.len(), |n| start + n);
        if let Ok(code) = std::str::from_utf8(&bytes[start..end]) {
            if let Some(t) = DigitalSourceType::from_code(code) {
                if !found.contains(&t) {
                    found.push(t);
                }
            }
        }
        i = end.max(start);
    }
    found
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Adapter reading IPTC / C2PA digital source type declarations.
pub struct SourceTypeScanner;

impl Adapter for SourceTypeScanner {
    fn name(&self) -> &'static str {
        "iptc-digital-source-type"
    }

    fn inspect(&self, media: MediaInput<'_>) -> Vec<Finding> {
        scan(media.bytes)
            .into_iter()
            .map(|t| match t.class() {
                SourceClass::Captured => Finding::DeclaresOrigin {
                    scheme: self.name().into(),
                    detail: t.code().into(),
                },
                class => Finding::DeclaresAi {
                    scheme: self.name().into(),
                    class,
                    strength: Strength::Declared,
                    detail: t.code().into(),
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uri(code: &str) -> String {
        format!("http://cv.iptc.org/newscodes/digitalsourcetype/{code}")
    }

    #[test]
    fn every_code_round_trips() {
        for (code, t) in DigitalSourceType::ALL {
            assert_eq!(DigitalSourceType::from_code(code), Some(t));
            assert_eq!(t.code(), code);
        }
    }

    #[test]
    fn finds_codes_in_xmp_and_cbor_text() {
        let mut bytes = b"\xff\xd8junk".to_vec();
        bytes.extend(
            format!(
                "<rdf:li>{}</rdf:li>",
                uri("compositeWithTrainedAlgorithmicMedia")
            )
            .bytes(),
        );
        bytes.extend(b"\x00\x78\x40");
        bytes.extend(uri("digitalCapture").bytes());
        bytes.extend(b"\x00");
        assert_eq!(
            scan(&bytes),
            [
                DigitalSourceType::CompositeWithTrainedAlgorithmicMedia,
                DigitalSourceType::DigitalCapture
            ]
        );
    }

    #[test]
    fn unknown_codes_and_plain_bytes_are_ignored() {
        assert!(scan(uri("somethingNew").as_bytes()).is_empty());
        assert!(scan(b"no metadata here").is_empty());
    }

    #[test]
    fn classes_follow_policy() {
        use DigitalSourceType::*;
        assert_eq!(TrainedAlgorithmicMedia.class(), SourceClass::Generated);
        assert_eq!(
            CompositeWithTrainedAlgorithmicMedia.class(),
            SourceClass::AiComposite
        );
        assert_eq!(CompositeSynthetic.class(), SourceClass::Synthetic);
        assert_eq!(ComputationalCapture.class(), SourceClass::Captured);
        assert_eq!(DigitalArt.class(), SourceClass::NonGenerativeArtwork);
    }

    #[test]
    fn adapter_reports_ai_and_origin_declarations() {
        let bytes = format!(
            "{} {}",
            uri("trainedAlgorithmicMedia"),
            uri("digitalCapture")
        );
        let f = SourceTypeScanner.inspect(MediaInput {
            bytes: bytes.as_bytes(),
            mime: None,
        });
        assert!(matches!(
            &f[0],
            Finding::DeclaresAi {
                class: SourceClass::Generated,
                ..
            }
        ));
        assert!(matches!(&f[1], Finding::DeclaresOrigin { .. }));
    }
}
