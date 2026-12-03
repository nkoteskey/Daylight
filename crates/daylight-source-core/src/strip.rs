//! On-device metadata stripping for the two image containers a phone
//! produces most: JPEG and PNG. Everything else passes through unchanged
//! and is reported as untouched. Closes `daylight-intake` pre-production
//! seam 1 for those two formats.
//!
//! Detection is by magic bytes, never by the picker's MIME type (a `.jpg`
//! that is really HEIC must not be reported as stripped).
//!
//! ## JPEG (`FF D8 …`)
//!
//! The file is walked segment by segment. Dropped:
//!
//! | Segment | Payload prefix | Reported as |
//! |---|---|---|
//! | APP1 (`FF E1`) | `Exif\0\0` | [`StrippedKind::Exif`] |
//! | APP1 (`FF E1`) | `http://ns.adobe.com/xap/1.0/\0` | [`StrippedKind::Xmp`] |
//! | APP1 (`FF E1`) | `http://ns.adobe.com/xmp/extension/\0` (extended XMP) | [`StrippedKind::Xmp`] |
//! | APP13 (`FF ED`) | any (Photoshop IRB / IPTC) | detail only |
//! | COM (`FF FE`) | any | detail only |
//! | bytes after EOI | any (vendor trailers) | detail only |
//!
//! Kept verbatim, in order: SOI, APP0 (JFIF), APP2 (ICC — not identifying
//! and needed for colour), APP14 (Adobe — needed to decode CMYK), any
//! other APPn, DQT, every SOF, DHT, DRI, every SOS with its entropy-coded
//! data (restart markers and `FF 00` stuffing included), EOI. Progressive
//! files (several SOS) are handled. A file that is not well-formed JPEG
//! (bad marker, truncated segment) is refused rather than passed through,
//! because passing it through could leak what the caller was promised
//! would be removed.
//!
//! ## PNG (8-byte signature)
//!
//! Chunks are walked. Dropped: `eXIf` (reported as EXIF), `iTXt` whose
//! keyword is `XML:com.adobe.xmp` (reported as XMP), every other `tEXt`,
//! `zTXt`, `iTXt` and `tIME` (detail only), and anything after `IEND`.
//! Kept: everything else, including `iCCP`, `pHYs`, `gAMA`, APNG chunks.
//! Malformed (bad signature handled as "not PNG"; a chunk that overruns
//! the file) is refused.
//!
//! ## Everything else
//!
//! Returned unchanged with `handled == false` and an empty `removed`.
//! HEIC/HEIF, WebP, TIFF, audio, PDF and Office documents are the next
//! formats to add (`SEAM` in [`strip`]).

use daylight_intake::{Attachment, IntakeError, MetadataStripper};

use crate::wire::{StrippedKind, StrippedReport};

/// The outcome of stripping one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stripped {
    /// The bytes to send.
    pub bytes: Vec<u8>,
    /// True when the container was recognised and walked. False means
    /// `bytes` is the input, untouched, and nothing can be claimed.
    pub handled: bool,
    /// Kinds removed, deduplicated, in the wire vocabulary.
    pub removed: Vec<StrippedKind>,
    /// Human-readable notes on what was cut (segment / chunk names,
    /// trailer sizes). For logs and tests; never crosses the IPC.
    pub detail: Vec<String>,
}

impl Stripped {
    fn untouched(bytes: &[u8]) -> Self {
        Self {
            bytes: bytes.to_vec(),
            handled: false,
            removed: Vec::new(),
            detail: Vec::new(),
        }
    }

    fn note(&mut self, kind: Option<StrippedKind>, what: impl Into<String>) {
        if let Some(k) = kind {
            if !self.removed.contains(&k) {
                self.removed.push(k);
            }
        }
        self.detail.push(what.into());
    }
}

/// Why a recognised container could not be stripped.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StripError {
    /// A JPEG that does not parse as a sequence of marker segments.
    #[error("malformed JPEG at offset {offset}: {what}")]
    Jpeg {
        /// Byte offset of the problem.
        offset: usize,
        /// What was expected.
        what: &'static str,
    },
    /// A PNG whose chunk table overruns the file.
    #[error("malformed PNG at offset {offset}: {what}")]
    Png {
        /// Byte offset of the problem.
        offset: usize,
        /// What was expected.
        what: &'static str,
    },
}

const JPEG_SOI: [u8; 2] = [0xFF, 0xD8];
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Strip metadata from `bytes`, whatever they are. Recognised containers
/// are rewritten; anything else is returned untouched and marked
/// `handled: false`.
///
/// SEAM (source-core stripper coverage): only JPEG and PNG are handled.
/// Production target: HEIC/HEIF (ISOBMFF `meta`/`Exif` items), WebP
/// (`EXIF`/`XMP ` RIFF chunks), TIFF, MP4/MOV `udta`, audio tags, PDF
/// info/XMP, OOXML core properties. Trigger: F-4 calm-pass before the
/// copy "metadata stripped on your device before send" is shown for those
/// types. Until then the surface shows an empty `removed` for them.
pub fn strip(bytes: &[u8]) -> Result<Stripped, StripError> {
    if bytes.starts_with(&JPEG_SOI) {
        strip_jpeg(bytes)
    } else if bytes.starts_with(&PNG_SIGNATURE) {
        strip_png(bytes)
    } else {
        Ok(Stripped::untouched(bytes))
    }
}

// ---------------------------------------------------------------------------
// JPEG
// ---------------------------------------------------------------------------

const APP1: u8 = 0xE1;
const APP13: u8 = 0xED;
const COM: u8 = 0xFE;
const SOS: u8 = 0xDA;
const EOI: u8 = 0xD9;

const EXIF_PREFIX: &[u8] = b"Exif\0\0";
const XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const XMP_EXT_PREFIX: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";

/// A marker that carries no length word.
fn is_standalone(marker: u8) -> bool {
    matches!(marker, 0x01 | 0xD0..=0xD8)
}

/// Rewrite a JPEG without its metadata segments. See the module docs.
pub fn strip_jpeg(data: &[u8]) -> Result<Stripped, StripError> {
    let jpeg = |offset, what| StripError::Jpeg { offset, what };
    if !data.starts_with(&JPEG_SOI) {
        return Err(jpeg(0, "SOI"));
    }
    let mut out = Vec::with_capacity(data.len());
    let mut report = Stripped {
        bytes: Vec::new(),
        handled: true,
        removed: Vec::new(),
        detail: Vec::new(),
    };
    out.extend_from_slice(&JPEG_SOI);
    let mut pos = 2;
    while pos < data.len() {
        if data[pos] != 0xFF {
            return Err(jpeg(pos, "marker prefix 0xFF"));
        }
        // Fill bytes: any number of 0xFF before the marker code.
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        let Some(&marker) = data.get(pos) else {
            return Err(jpeg(pos, "marker code"));
        };
        pos += 1;
        if marker == 0x00 {
            return Err(jpeg(pos - 1, "marker code, found stuffed 0x00"));
        }
        if marker == EOI {
            out.extend_from_slice(&[0xFF, EOI]);
            let trailer = data.len() - pos;
            if trailer > 0 {
                report.note(None, format!("{trailer} trailer bytes after EOI"));
            }
            break;
        }
        if is_standalone(marker) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }
        let len_at = pos;
        let Some(len_bytes) = data.get(len_at..len_at + 2) else {
            return Err(jpeg(len_at, "segment length"));
        };
        let len = u16::from_be_bytes([len_bytes[0], len_bytes[1]]) as usize;
        if len < 2 {
            return Err(jpeg(len_at, "segment length >= 2"));
        }
        let end = len_at + len;
        if end > data.len() {
            return Err(jpeg(len_at, "segment within file"));
        }
        let payload = &data[len_at + 2..end];
        let drop_as: Option<(Option<StrippedKind>, String)> = match marker {
            APP1 if payload.starts_with(EXIF_PREFIX) => {
                Some((Some(StrippedKind::Exif), "APP1/Exif".into()))
            }
            APP1 if payload.starts_with(XMP_PREFIX) => {
                Some((Some(StrippedKind::Xmp), "APP1/XMP".into()))
            }
            APP1 if payload.starts_with(XMP_EXT_PREFIX) => {
                Some((Some(StrippedKind::Xmp), "APP1/XMP-extended".into()))
            }
            APP13 => Some((None, "APP13/Photoshop-IPTC".into())),
            COM => Some((None, "COM".into())),
            _ => None,
        };
        if let Some((kind, what)) = drop_as {
            report.note(kind, what);
        } else {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&data[len_at..end]);
        }
        pos = end;
        if marker == SOS {
            // Entropy-coded data runs until the next real marker: 0xFF
            // followed by anything but 0x00 (stuffing), 0xFF (fill) or a
            // restart marker.
            let scan_end = entropy_end(data, pos);
            out.extend_from_slice(&data[pos..scan_end]);
            pos = scan_end;
        }
    }
    report.bytes = out;
    Ok(report)
}

/// Index of the first byte of the next marker after entropy-coded data
/// starting at `from`, or `data.len()`.
fn entropy_end(data: &[u8], from: usize) -> usize {
    let mut i = from;
    while i + 1 < data.len() {
        if data[i] == 0xFF {
            let next = data[i + 1];
            if next != 0x00 && next != 0xFF && !(0xD0..=0xD7).contains(&next) {
                return i;
            }
        }
        i += 1;
    }
    data.len()
}

// ---------------------------------------------------------------------------
// PNG
// ---------------------------------------------------------------------------

const XMP_KEYWORD: &[u8] = b"XML:com.adobe.xmp";

/// Rewrite a PNG without its metadata chunks. See the module docs.
pub fn strip_png(data: &[u8]) -> Result<Stripped, StripError> {
    let png = |offset, what| StripError::Png { offset, what };
    if !data.starts_with(&PNG_SIGNATURE) {
        return Err(png(0, "PNG signature"));
    }
    let mut out = Vec::with_capacity(data.len());
    let mut report = Stripped {
        bytes: Vec::new(),
        handled: true,
        removed: Vec::new(),
        detail: Vec::new(),
    };
    out.extend_from_slice(&PNG_SIGNATURE);
    let mut pos = PNG_SIGNATURE.len();
    while pos < data.len() {
        let Some(head) = data.get(pos..pos + 8) else {
            return Err(png(pos, "chunk header"));
        };
        let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let ctype = [head[4], head[5], head[6], head[7]];
        let total = 12 + len;
        if pos + total > data.len() {
            return Err(png(pos, "chunk within file"));
        }
        let chunk = &data[pos..pos + total];
        let body = &chunk[8..8 + len];
        let drop_as: Option<(Option<StrippedKind>, String)> = match &ctype {
            b"eXIf" => Some((Some(StrippedKind::Exif), "eXIf".into())),
            b"iTXt" => {
                let keyword = body.split(|&b| b == 0).next().unwrap_or(&[]);
                if keyword == XMP_KEYWORD {
                    Some((Some(StrippedKind::Xmp), "iTXt/XML:com.adobe.xmp".into()))
                } else {
                    Some((None, format!("iTXt/{}", String::from_utf8_lossy(keyword))))
                }
            }
            b"tEXt" | b"zTXt" => {
                let keyword = body.split(|&b| b == 0).next().unwrap_or(&[]);
                Some((
                    None,
                    format!(
                        "{}/{}",
                        String::from_utf8_lossy(&ctype),
                        String::from_utf8_lossy(keyword)
                    ),
                ))
            }
            b"tIME" => Some((None, "tIME".into())),
            _ => None,
        };
        if let Some((kind, what)) = drop_as {
            report.note(kind, what);
        } else {
            out.extend_from_slice(chunk);
        }
        pos += total;
        if &ctype == b"IEND" {
            let trailer = data.len() - pos;
            if trailer > 0 {
                report.note(None, format!("{trailer} trailer bytes after IEND"));
            }
            break;
        }
    }
    report.bytes = out;
    Ok(report)
}

// ---------------------------------------------------------------------------
// The intake-facing stripper
// ---------------------------------------------------------------------------

/// A [`MetadataStripper`] that runs [`strip`] on every attachment and
/// records a [`StrippedReport`] per attachment into a shared log, so the
/// core can hand the surface an honest report after `Sender::seal`.
#[derive(Debug, Default)]
pub struct RecordingStripper {
    log: std::sync::Arc<std::sync::Mutex<Vec<StrippedReport>>>,
}

impl RecordingStripper {
    /// New stripper with an empty log.
    pub fn new() -> Self {
        Self::default()
    }

    /// A handle to the log that survives handing the stripper to a
    /// `Sender`.
    pub fn log(&self) -> ReportLog {
        ReportLog(self.log.clone())
    }
}

/// The reports a [`RecordingStripper`] wrote, one per attachment in order.
#[derive(Debug, Clone)]
pub struct ReportLog(std::sync::Arc<std::sync::Mutex<Vec<StrippedReport>>>);

impl ReportLog {
    /// Take every report written so far.
    pub fn take(&self) -> Vec<StrippedReport> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl MetadataStripper for RecordingStripper {
    fn strip(&self, attachment: Attachment) -> daylight_intake::Result<Attachment> {
        let stripped = strip(&attachment.bytes).map_err(|e| {
            IntakeError::Invalid(format!(
                "attachment {:?}: {e}; remove it or re-export it before sending",
                attachment.name
            ))
        })?;
        self.log
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(StrippedReport {
                name: attachment.name.clone(),
                removed: stripped.removed,
            });
        Ok(Attachment {
            name: attachment.name.clone(),
            mime: attachment.mime.clone(),
            bytes: stripped.bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(marker: u8, payload: &[u8]) -> Vec<u8> {
        let len = (payload.len() + 2) as u16;
        let mut v = vec![0xFF, marker];
        v.extend_from_slice(&len.to_be_bytes());
        v.extend_from_slice(payload);
        v
    }

    /// A tiny but structurally complete baseline JPEG with the metadata
    /// segments a phone camera writes.
    fn synthetic_jpeg(with_meta: bool) -> Vec<u8> {
        let mut j = JPEG_SOI.to_vec();
        j.extend(seg(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
        if with_meta {
            j.extend(seg(APP1, b"Exif\0\0MM\0*\0\0\0\x08GPS-LAT-HERE"));
            j.extend(seg(
                APP1,
                b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>serial=123</x:xmpmeta>",
            ));
            j.extend(seg(APP13, b"Photoshop 3.0\08BIM\x04\x04iptc-byline"));
            j.extend(seg(COM, b"shot on my phone"));
        }
        j.extend(seg(0xDB, &[0u8; 65])); // DQT
        j.extend(seg(0xC0, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0])); // SOF0
        j.extend(seg(0xC4, &[0u8; 17])); // DHT
        j.extend(seg(0xDD, &[0, 4])); // DRI
        j.extend(seg(SOS, &[1, 1, 0, 0, 63, 0]));
        // Entropy-coded data with a stuffed 0xFF and a restart marker.
        j.extend_from_slice(&[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD0, 0x56, 0x78]);
        j.extend_from_slice(&[0xFF, EOI]);
        if with_meta {
            j.extend_from_slice(b"SEFT-vendor-trailer");
        }
        j
    }

    #[test]
    fn jpeg_drops_exif_xmp_app13_com_and_trailer_keeps_image() {
        let dirty = synthetic_jpeg(true);
        let clean = synthetic_jpeg(false);
        let s = strip(&dirty).unwrap();
        assert!(s.handled);
        assert_eq!(s.bytes, clean, "image segments must be byte-identical");
        assert_eq!(s.removed, vec![StrippedKind::Exif, StrippedKind::Xmp]);
        assert!(s.detail.iter().any(|d| d == "APP13/Photoshop-IPTC"));
        assert!(s.detail.iter().any(|d| d == "COM"));
        assert!(s.detail.iter().any(|d| d.contains("trailer")));
        for needle in [
            &b"GPS-LAT-HERE"[..],
            b"serial=123",
            b"iptc-byline",
            b"shot on my phone",
            b"SEFT",
        ] {
            assert!(
                !s.bytes.windows(needle.len()).any(|w| w == needle),
                "{:?} survived",
                String::from_utf8_lossy(needle)
            );
        }
        // Idempotent and nothing to report on a clean file.
        let again = strip(&s.bytes).unwrap();
        assert_eq!(again.bytes, s.bytes);
        assert!(again.removed.is_empty());
        assert!(again.detail.is_empty());
    }

    #[test]
    fn jpeg_keeps_icc_and_unknown_app1_and_progressive_scans() {
        let mut j = JPEG_SOI.to_vec();
        j.extend(seg(0xE2, b"ICC_PROFILE\0\x01\x01colour"));
        j.extend(seg(APP1, b"not-exif-not-xmp"));
        j.extend(seg(0xC2, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0])); // SOF2 progressive
        j.extend(seg(SOS, &[1, 1, 0, 0, 0, 0]));
        j.extend_from_slice(&[0xAA, 0xBB]);
        j.extend(seg(0xC4, &[0u8; 17])); // DHT between scans
        j.extend(seg(SOS, &[1, 1, 0, 1, 5, 0]));
        j.extend_from_slice(&[0xCC, 0xFF, 0x00]);
        j.extend_from_slice(&[0xFF, EOI]);
        let s = strip(&j).unwrap();
        assert_eq!(s.bytes, j);
        assert!(s.removed.is_empty());
    }

    #[test]
    fn malformed_jpeg_is_refused_not_passed_through() {
        let mut j = JPEG_SOI.to_vec();
        j.extend(seg(APP1, b"Exif\0\0secret"));
        j.truncate(j.len() - 3); // segment overruns the file
        assert!(matches!(strip(&j), Err(StripError::Jpeg { .. })));
        let bad_marker = [0xFF, 0xD8, 0x12, 0x34];
        assert!(matches!(strip(&bad_marker), Err(StripError::Jpeg { .. })));
    }

    fn chunk(ctype: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = (body.len() as u32).to_be_bytes().to_vec();
        v.extend_from_slice(ctype);
        v.extend_from_slice(body);
        v.extend_from_slice(&[0, 0, 0, 0]); // CRC not checked here
        v
    }

    fn synthetic_png(with_meta: bool) -> Vec<u8> {
        let mut p = PNG_SIGNATURE.to_vec();
        p.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        if with_meta {
            p.extend(chunk(b"tEXt", b"Author\0Jane Source"));
            p.extend(chunk(b"eXIf", b"MM\0*\0\0\0\x08gps-here"));
            p.extend(chunk(b"iTXt", b"XML:com.adobe.xmp\0\0\0\0\0<x:xmpmeta/>"));
            p.extend(chunk(b"zTXt", b"Comment\0\0x"));
            p.extend(chunk(b"tIME", &[7, 0xEA, 9, 5, 12, 0, 0]));
        }
        p.extend(chunk(b"pHYs", &[0, 0, 0x0B, 0x13, 0, 0, 0x0B, 0x13, 1]));
        p.extend(chunk(b"IDAT", &[0x78, 0x9C, 0x63, 0x60, 0, 0, 0, 2, 0, 1]));
        p.extend(chunk(b"IEND", &[]));
        if with_meta {
            p.extend_from_slice(b"trailing junk");
        }
        p
    }

    #[test]
    fn png_drops_text_exif_xmp_time_and_trailer_keeps_image() {
        let s = strip(&synthetic_png(true)).unwrap();
        assert!(s.handled);
        assert_eq!(s.bytes, synthetic_png(false));
        assert_eq!(s.removed, vec![StrippedKind::Exif, StrippedKind::Xmp]);
        assert!(s.detail.iter().any(|d| d == "tEXt/Author"));
        assert!(s.detail.iter().any(|d| d == "zTXt/Comment"));
        assert!(s.detail.iter().any(|d| d == "tIME"));
        assert!(s.detail.iter().any(|d| d.contains("trailer")));
        for needle in [&b"Jane Source"[..], b"gps-here", b"xmpmeta", b"junk"] {
            assert!(!s.bytes.windows(needle.len()).any(|w| w == needle));
        }
        assert!(matches!(
            strip(&synthetic_png(true)[..30]),
            Err(StripError::Png { .. })
        ));
    }

    #[test]
    fn unknown_types_pass_through_unhandled() {
        for bytes in [
            &b"%PDF-1.7 /Author (Jane)"[..],
            b"RIFF\0\0\0\0WEBPVP8 ",
            b"\0\0\0\x18ftypheic",
            b"plain text",
            b"",
        ] {
            let s = strip(bytes).unwrap();
            assert!(!s.handled);
            assert_eq!(s.bytes, bytes);
            assert!(s.removed.is_empty());
        }
    }

    #[test]
    fn recording_stripper_reports_per_attachment_in_order() {
        let stripper = RecordingStripper::new();
        let log = stripper.log();
        let a = stripper
            .strip(Attachment {
                name: "photo.jpg".into(),
                mime: "image/jpeg".into(),
                bytes: synthetic_jpeg(true),
            })
            .unwrap();
        assert_eq!(a.bytes, synthetic_jpeg(false));
        assert_eq!(a.name, "photo.jpg");
        stripper
            .strip(Attachment {
                name: "notes.pdf".into(),
                mime: "application/pdf".into(),
                bytes: b"%PDF-1.7".to_vec(),
            })
            .unwrap();
        let err = stripper
            .strip(Attachment {
                name: "broken.jpg".into(),
                mime: "image/jpeg".into(),
                bytes: vec![0xFF, 0xD8, 0x00],
            })
            .unwrap_err();
        assert!(err.to_string().contains("broken.jpg"), "{err}");
        let reports = log.take();
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].name, "photo.jpg");
        assert_eq!(
            reports[0].removed,
            vec![StrippedKind::Exif, StrippedKind::Xmp]
        );
        assert_eq!(reports[1].name, "notes.pdf");
        assert!(reports[1].removed.is_empty());
        assert!(log.take().is_empty());
    }
}
