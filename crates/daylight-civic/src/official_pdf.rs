//! A government's own signature on an official PDF: rung 1 of the proof
//! ladder in `docs/CIVIC_GLOBAL_PLAN.md`.
//!
//! The U.S. Government Publishing Office signs the bill PDFs it serves
//! on govinfo.gov (a detached PKCS#7 / CMS signature inside the PDF,
//! certified by DigiCert). [`verify_pdf_signature`] checks, as received:
//!
//! 1. the signature covers the whole file except its own hex slot (a
//!    file changed after signing is refused);
//! 2. the SHA-256 of the covered bytes equals the signed `messageDigest`;
//! 3. the RSA signature over the signed attributes verifies under the
//!    signer's certificate;
//! 4. each certificate up the chain is signed by the next and valid at the
//!    signing time, ending at a pinned root ([`GPO_ROOTS`]).
//!
//! Daylight only *checks* this classical signature, as it checks C2PA; it
//! never signs with a classical key. Revocation (CRL, OCSP) is not checked:
//! `docs/ARCHITECTURE.md` §7, S-57. No I/O here.

use daylight_protocol::UnixMillis;
use ring::digest::{digest, SHA256};
use ring::signature::{UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256};
use x509_parser::prelude::{FromDer, X509Certificate};
use x509_parser::time::ASN1Time;

/// DigiCert Assured ID Root CA, DER, as published at
/// `https://cacerts.digicert.com/DigiCertAssuredIDRootCA.crt` (SHA-256
/// `3e9099b5…3dc6325c`). GPO's signing certificate chains to it through
/// DigiCert Document Signing CA.
pub const DIGICERT_ASSURED_ID_ROOT_CA: &[u8] = include_bytes!("digicert_assured_id_root_ca.der");

/// The roots a US federal bill PDF may chain to.
pub const GPO_ROOTS: &[&[u8]] = &[DIGICERT_ASSURED_ID_ROOT_CA];

/// Who signed an official PDF, in the certificate's own words.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialSignature {
    /// The signer's organisation (`U.S. Government Publishing Office`).
    pub signer: String,
    /// The signer's unit, when named (`Superintendent of Documents`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The certificate authority that certified the signer.
    pub certified_by: String,
    /// When the signer says it signed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_at: Option<UnixMillis>,
}

/// A version's official PDF, kept through `daylight-storage`, with the
/// government signature it carried when fetched.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialCopy {
    /// Where the PDF was fetched from.
    pub pdf_url: String,
    /// The stored PDF bytes.
    pub pdf: daylight_protocol::ContentRef,
    /// The signature that verified on those bytes.
    pub signature: OfficialSignature,
}

/// Why a PDF signature was not accepted.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PdfSignatureError {
    /// No signature in the file.
    #[error("the file carries no signature")]
    NotSigned,
    /// The signature does not cover the whole file.
    #[error("the file was changed after it was signed, or the signature covers only part of it")]
    NotCovered,
    /// The signature data could not be read.
    #[error("the signature could not be read: {0}")]
    Malformed(&'static str),
    /// The file's bytes are not the bytes that were signed.
    #[error("the file's contents do not match what was signed")]
    DigestMismatch,
    /// The signature does not verify under the signer's certificate.
    #[error("the signature does not check out")]
    BadSignature,
    /// The certificate chain does not reach a pinned root, or a link fails.
    #[error("the signer's certificate does not lead to a trusted root")]
    Untrusted,
    /// A certificate was not valid when the file was signed.
    #[error("a certificate was not valid when the file was signed")]
    Expired,
}

type Res<T> = Result<T, PdfSignatureError>;

const OID_SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
const OID_MESSAGE_DIGEST: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04];
const OID_SIGNING_TIME: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x05];
const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];

// ------------------------------------------------------------ BER reader

/// One BER element: tag, contents and the whole encoding.
#[derive(Clone, Copy)]
struct Tlv<'a> {
    tag: u8,
    body: &'a [u8],
    raw: &'a [u8],
    definite: bool,
}

const MAX_DEPTH: usize = 32;

/// Read one element from the front of `input`. Indefinite lengths are
/// followed to their end-of-contents marker.
fn read(input: &[u8], depth: usize) -> Res<(Tlv<'_>, &[u8])> {
    let bad = PdfSignatureError::Malformed("bad encoding");
    if depth > MAX_DEPTH || input.len() < 2 {
        return Err(bad);
    }
    let tag = input[0];
    if tag & 0x1f == 0x1f {
        return Err(PdfSignatureError::Malformed("long tags are not used here"));
    }
    let first = input[1];
    let (hdr, len, definite) = if first < 0x80 {
        (2, Some(first as usize), true)
    } else if first == 0x80 {
        (2, None, false)
    } else {
        let n = (first & 0x7f) as usize;
        if n > 4 || input.len() < 2 + n {
            return Err(bad);
        }
        let len = input[2..2 + n]
            .iter()
            .fold(0usize, |acc, b| (acc << 8) | *b as usize);
        (2 + n, Some(len), true)
    };
    match len {
        Some(len) => {
            let end = hdr.checked_add(len).ok_or(bad)?;
            if end > input.len() {
                return Err(PdfSignatureError::Malformed("bad encoding"));
            }
            let t = Tlv {
                tag,
                body: &input[hdr..end],
                raw: &input[..end],
                definite,
            };
            Ok((t, &input[end..]))
        }
        None => {
            if tag & 0x20 == 0 {
                return Err(bad);
            }
            let mut rest = &input[hdr..];
            loop {
                if rest.len() >= 2 && rest[0] == 0 && rest[1] == 0 {
                    let body_len = input.len() - hdr - rest.len();
                    let end = hdr + body_len + 2;
                    let t = Tlv {
                        tag,
                        body: &input[hdr..hdr + body_len],
                        raw: &input[..end],
                        definite,
                    };
                    return Ok((t, &input[end..]));
                }
                let (_, r) = read(rest, depth + 1)?;
                rest = r;
            }
        }
    }
}

fn children(body: &[u8]) -> Res<Vec<Tlv<'_>>> {
    let mut out = Vec::new();
    let mut rest = body;
    while !rest.is_empty() {
        if rest.len() >= 2 && rest[0] == 0 && rest[1] == 0 {
            break;
        }
        let (t, r) = read(rest, 1)?;
        out.push(t);
        rest = r;
    }
    Ok(out)
}

fn expect<'a>(t: Option<&Tlv<'a>>, tag: u8, what: &'static str) -> Res<Tlv<'a>> {
    match t {
        Some(t) if t.tag == tag => Ok(*t),
        _ => Err(PdfSignatureError::Malformed(what)),
    }
}

/// The value of an OCTET STRING, primitive or constructed.
fn octets(t: &Tlv) -> Res<Vec<u8>> {
    match t.tag {
        0x04 => Ok(t.body.to_vec()),
        0x24 => {
            let mut out = Vec::new();
            for c in children(t.body)? {
                out.extend(octets(&c)?);
            }
            Ok(out)
        }
        _ => Err(PdfSignatureError::Malformed("expected an octet string")),
    }
}

// ------------------------------------------------------------ PDF slot

/// The signed byte ranges and the hex signature slot of the signature
/// that covers the whole file.
fn signed_parts(pdf: &[u8]) -> Res<(Vec<u8>, Vec<u8>)> {
    let key = b"/ByteRange";
    let mut found = false;
    let mut pos = 0;
    while let Some(i) = find(&pdf[pos..], key) {
        found = true;
        let start = pos + i + key.len();
        pos = start;
        let Some(open) = find(&pdf[start..], b"[") else {
            continue;
        };
        let Some(close) = find(&pdf[start + open..], b"]") else {
            continue;
        };
        let inner = &pdf[start + open + 1..start + open + close];
        let nums: Vec<usize> = std::str::from_utf8(inner)
            .unwrap_or("")
            .split_ascii_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        let [a, b, c, d] = nums[..] else { continue };
        if a != 0 || c.checked_add(d) != Some(pdf.len()) || b > c || c > pdf.len() {
            continue;
        }
        let slot = &pdf[b..c];
        let hex: Vec<u8> = slot
            .iter()
            .copied()
            .filter(|ch| !ch.is_ascii_whitespace() && *ch != b'<' && *ch != b'>')
            .collect();
        if slot.first() != Some(&b'<') || slot.last() != Some(&b'>') || !hex.len().is_multiple_of(2)
        {
            return Err(PdfSignatureError::Malformed("signature slot"));
        }
        let mut sig = Vec::with_capacity(hex.len() / 2);
        for pair in hex.chunks(2) {
            let s = std::str::from_utf8(pair).map_err(|_| PdfSignatureError::Malformed("hex"))?;
            sig.push(u8::from_str_radix(s, 16).map_err(|_| PdfSignatureError::Malformed("hex"))?);
        }
        let mut covered = Vec::with_capacity(b + d);
        covered.extend_from_slice(&pdf[..b]);
        covered.extend_from_slice(&pdf[c..]);
        return Ok((covered, sig));
    }
    Err(if found {
        PdfSignatureError::NotCovered
    } else {
        PdfSignatureError::NotSigned
    })
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

// ------------------------------------------------------------ helpers

/// `YYMMDDHHMMSSZ` (UTCTime) or `YYYYMMDDHHMMSSZ` (GeneralizedTime).
fn parse_time(t: &Tlv) -> Option<UnixMillis> {
    let s = std::str::from_utf8(t.body).ok()?;
    let s = s.strip_suffix('Z')?;
    let full = match t.tag {
        0x17 => {
            let yy: u32 = s.get(..2)?.parse().ok()?;
            format!("{}{s}", if yy < 50 { "20" } else { "19" })
        }
        0x18 => s.to_string(),
        _ => return None,
    };
    let dt = chrono::NaiveDateTime::parse_from_str(full.get(..14)?, "%Y%m%d%H%M%S").ok()?;
    Some(dt.and_utc().timestamp_millis().max(0) as UnixMillis)
}

fn strip_zeros(b: &[u8]) -> &[u8] {
    let i = b.iter().position(|x| *x != 0).unwrap_or(b.len());
    &b[i..]
}

fn org(cert: &X509Certificate) -> Option<String> {
    cert.subject()
        .iter_organization()
        .next()
        .and_then(|a| a.as_str().ok())
        .map(str::to_string)
}

fn common_name(cert: &X509Certificate) -> Option<String> {
    cert.subject()
        .iter_common_name()
        .next()
        .and_then(|a| a.as_str().ok())
        .map(str::to_string)
}

// ------------------------------------------------------------ verify

/// Check the signature that covers the whole of `pdf` against `roots`
/// (DER certificates; [`GPO_ROOTS`] for US federal bills).
pub fn verify_pdf_signature(pdf: &[u8], roots: &[&[u8]]) -> Res<OfficialSignature> {
    let (covered, sig_der) = signed_parts(pdf)?;

    // ContentInfo → SignedData.
    let (ci, _) = read(&sig_der, 0)?;
    let ci = children(ci.body)?;
    let oid = expect(ci.first(), 0x06, "content type")?;
    if oid.body != OID_SIGNED_DATA {
        return Err(PdfSignatureError::Malformed("not signed data"));
    }
    let wrapped = expect(ci.get(1), 0xa0, "signed data")?;
    let (sd, _) = read(wrapped.body, 1)?;
    let sd = children(sd.body)?;
    let certs_t = sd
        .iter()
        .find(|t| t.tag == 0xa0)
        .ok_or(PdfSignatureError::Malformed("no certificates"))?;
    let signer_infos = sd
        .iter()
        .rev()
        .find(|t| t.tag == 0x31)
        .ok_or(PdfSignatureError::Malformed("no signer"))?;

    let cert_raw: Vec<&[u8]> = children(certs_t.body)?
        .into_iter()
        .filter(|t| t.tag == 0x30 && t.definite)
        .map(|t| t.raw)
        .collect();
    let mut certs = Vec::new();
    for raw in &cert_raw {
        let (_, c) = X509Certificate::from_der(raw)
            .map_err(|_| PdfSignatureError::Malformed("certificate"))?;
        certs.push(c);
    }

    // SignerInfo.
    let si = children(signer_infos.body)?;
    let si = expect(si.first(), 0x30, "signer info")?;
    let si = children(si.body)?;
    let sid = expect(si.get(1), 0x30, "signer id")?;
    let sid = children(sid.body)?;
    let serial = expect(sid.get(1), 0x02, "signer serial")?;
    let digest_alg = expect(si.get(2), 0x30, "digest algorithm")?;
    let digest_oid = expect(children(digest_alg.body)?.first(), 0x06, "digest algorithm")?;
    if digest_oid.body != OID_SHA256 {
        return Err(PdfSignatureError::Malformed("digest is not SHA-256"));
    }
    let attrs = expect(si.get(3), 0xa0, "signed attributes")?;
    if !attrs.definite {
        return Err(PdfSignatureError::Malformed(
            "signed attributes are not DER",
        ));
    }
    let signature = si
        .iter()
        .skip(4)
        .find(|t| t.tag == 0x04 || t.tag == 0x24)
        .ok_or(PdfSignatureError::Malformed("no signature value"))?;
    let signature = octets(signature)?;

    let mut message_digest = None;
    let mut signed_at = None;
    for attr in children(attrs.body)? {
        let parts = children(attr.body)?;
        let (Some(oid), Some(values)) = (parts.first(), parts.get(1)) else {
            continue;
        };
        let value = children(values.body)?.into_iter().next();
        if oid.body == OID_MESSAGE_DIGEST {
            message_digest = value.map(|v| octets(&v)).transpose()?;
        } else if oid.body == OID_SIGNING_TIME {
            signed_at = value.as_ref().and_then(parse_time);
        }
    }
    let message_digest = message_digest.ok_or(PdfSignatureError::Malformed("no message digest"))?;
    if digest(&SHA256, &covered).as_ref() != message_digest.as_slice() {
        return Err(PdfSignatureError::DigestMismatch);
    }

    // The signer's signature over the signed attributes, re-tagged as a SET.
    let signer = certs
        .iter()
        .find(|c| strip_zeros(c.raw_serial()) == strip_zeros(serial.body))
        .ok_or(PdfSignatureError::Malformed("signer certificate missing"))?;
    let mut signed_attrs = attrs.raw.to_vec();
    signed_attrs[0] = 0x31;
    UnparsedPublicKey::new(
        &RSA_PKCS1_2048_8192_SHA256,
        signer.public_key().subject_public_key.data.as_ref(),
    )
    .verify(&signed_attrs, &signature)
    .map_err(|_| PdfSignatureError::BadSignature)?;

    // The chain, signer → … → a pinned root, each valid at signing time.
    let mut root_certs = Vec::new();
    for r in roots {
        let (_, c) = X509Certificate::from_der(r).map_err(|_| PdfSignatureError::Untrusted)?;
        root_certs.push(c);
    }
    let when = signed_at
        .and_then(|ms| ASN1Time::from_timestamp((ms / 1000) as i64).ok())
        .unwrap_or_else(ASN1Time::now);
    let mut current = signer;
    let mut certified_by = None;
    for _ in 0..6 {
        if !current.validity().is_valid_at(when) {
            return Err(PdfSignatureError::Expired);
        }
        if let Some(root) = root_certs
            .iter()
            .find(|r| r.subject().as_raw() == current.issuer().as_raw())
        {
            current
                .verify_signature(Some(root.public_key()))
                .map_err(|_| PdfSignatureError::Untrusted)?;
            if !root.validity().is_valid_at(when) {
                return Err(PdfSignatureError::Expired);
            }
            return Ok(OfficialSignature {
                signer: org(signer).ok_or(PdfSignatureError::Malformed("signer name"))?,
                unit: signer
                    .subject()
                    .iter_organizational_unit()
                    .next()
                    .and_then(|a| a.as_str().ok())
                    .map(str::to_string),
                certified_by: certified_by
                    .or_else(|| common_name(root))
                    .unwrap_or_default(),
                signed_at,
            });
        }
        let issuer = certs
            .iter()
            .find(|c| {
                c.subject().as_raw() == current.issuer().as_raw()
                    && c.subject().as_raw() != c.issuer().as_raw()
            })
            .ok_or(PdfSignatureError::Untrusted)?;
        if !issuer.is_ca() {
            return Err(PdfSignatureError::Untrusted);
        }
        current
            .verify_signature(Some(issuer.public_key()))
            .map_err(|_| PdfSignatureError::Untrusted)?;
        if certified_by.is_none() {
            certified_by = common_name(issuer);
        }
        current = issuer;
    }
    Err(PdfSignatureError::Untrusted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");

    fn pdf() -> Vec<u8> {
        std::fs::read(format!("{FX}govinfo_BILLS-119hr26ih.pdf")).unwrap()
    }

    #[test]
    fn pinned_root_is_digicerts_published_copy() {
        assert_eq!(
            hex::encode(digest(&SHA256, DIGICERT_ASSURED_ID_ROOT_CA)),
            "3e9099b5015e8f486c00bcea9d111ee721faba355a89bcf1df69561e3dc6325c"
        );
    }

    #[test]
    fn gpo_bill_pdf_verifies() {
        let s = verify_pdf_signature(&pdf(), GPO_ROOTS).unwrap();
        assert_eq!(s.signer, "U.S. Government Publishing Office");
        assert_eq!(s.unit.as_deref(), Some("Superintendent of Documents"));
        assert_eq!(s.certified_by, "DigiCert Document Signing CA");
        assert!(s.signed_at.is_some());
    }

    #[test]
    fn any_change_or_unknown_root_is_refused() {
        // A changed byte inside the signed range.
        let mut p = pdf();
        let i = p.len() / 4;
        p[i] ^= 0x01;
        assert_eq!(
            verify_pdf_signature(&p, GPO_ROOTS),
            Err(PdfSignatureError::DigestMismatch)
        );
        // Bytes appended after signing (an incremental update).
        let mut p = pdf();
        p.extend_from_slice(b"\n% appended\n");
        assert_eq!(
            verify_pdf_signature(&p, GPO_ROOTS),
            Err(PdfSignatureError::NotCovered)
        );
        // No pinned root.
        assert_eq!(
            verify_pdf_signature(&pdf(), &[]),
            Err(PdfSignatureError::Untrusted)
        );
        // Not signed at all.
        assert_eq!(
            verify_pdf_signature(b"%PDF-1.4\nhello\n%%EOF", GPO_ROOTS),
            Err(PdfSignatureError::NotSigned)
        );
        // Garbage in the slot.
        assert!(verify_pdf_signature(b"/ByteRange [0 1 4 0]<zz>", GPO_ROOTS).is_err());
    }
}
