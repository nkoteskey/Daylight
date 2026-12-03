//! Records for the open discourse around a publication: challenges,
//! responses, forecasts and their resolutions.
//!
//! None of these carries a verdict. A [`Challenge`] is a signed, cited
//! objection to a specific claim; a [`Response`] is the author's signed
//! answer; a [`Forecast`] is a falsifiable statement whose author names
//! the test in advance; a [`ForecastResolution`] is the outcome as
//! recorded by the named resolver, with evidence. Clients count these and
//! link to them. Nobody scores them.

use serde::{Deserialize, Serialize};

use crate::records::{Citation, ContentRef, IdentityId, UnixMillis};

/// Current challenge record version.
pub const CHALLENGE_VERSION: u16 = 1;
/// Current response record version.
pub const RESPONSE_VERSION: u16 = 1;
/// Current forecast record version.
pub const FORECAST_VERSION: u16 = 1;
/// Current forecast-resolution record version.
pub const FORECAST_RESOLUTION_VERSION: u16 = 1;

/// A signed objection to one claim in one publication. Signed under
/// [`crate::signing::contexts::CHALLENGE`] by `challenger`.
///
/// A challenge never slashes anything and never changes a Score. It is
/// rendered on the publication's evidence panel whether or not the author
/// responds, and it counts in the author's public track record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    /// Record version, [`CHALLENGE_VERSION`].
    pub v: u16,
    /// Who files it. Any identity kind except `Source`.
    pub challenger: IdentityId,
    /// The exact signed publication version being challenged.
    pub publication: ContentRef,
    /// Index into that publication's `citations` when the objection is to
    /// a cited claim; absent for an uncited passage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim_index: Option<u32>,
    /// The passage objected to, quoted verbatim from the body.
    pub quote: String,
    /// The objection, plain text. Kept short by convention; the citations
    /// carry the weight.
    pub basis: String,
    /// What backs the objection. A challenge with no citations is valid
    /// but is displayed as uncited.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<Citation>,
    /// When filed, challenger-asserted.
    pub filed_at: UnixMillis,
}

/// The author's signed answer to a [`Challenge`]. Signed under
/// [`crate::signing::contexts::RESPONSE`] by `author`, who must be on the
/// challenged publication's byline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Response {
    /// Record version, [`RESPONSE_VERSION`].
    pub v: u16,
    /// The responding byline identity.
    pub author: IdentityId,
    /// The challenge answered.
    pub challenge: ContentRef,
    /// The publication version the challenge named.
    pub publication: ContentRef,
    /// What the author did about it.
    pub disposition: Disposition,
    /// When, author-asserted.
    pub responded_at: UnixMillis,
}

/// How an author answers a challenge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Disposition {
    /// The objection stands; a correction was published.
    Accepted {
        /// The signed publication that carries the correction (an edit
        /// with reason `correction` or `retraction`).
        correction: ContentRef,
    },
    /// The author stands by the claim.
    Disputed {
        /// Why, plain text.
        basis: String,
        /// Evidence.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        citations: Vec<Citation>,
    },
    /// Seen; neither accepted nor disputed yet.
    Acknowledged,
}

/// A falsifiable statement whose author names the test in advance.
/// Signed under [`crate::signing::contexts::FORECAST`] by `author`.
///
/// This is the one place "was it true" becomes checkable without a judge:
/// the author fixes the resolution date and source before the fact.
/// Daylight still does not score it; it shows the record and the
/// resolution side by side, and counts them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forecast {
    /// Record version, [`FORECAST_VERSION`].
    pub v: u16,
    /// Who makes the forecast.
    pub author: IdentityId,
    /// The publication it was made in, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publication: Option<ContentRef>,
    /// The statement, phrased so that it is either true or false at
    /// `resolves_at`.
    pub statement: String,
    /// When it can be checked.
    pub resolves_at: UnixMillis,
    /// Where the answer will come from.
    pub resolution_source: ResolutionSource,
    /// Who is expected to sign the resolution. Absent means the author.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolver: Option<IdentityId>,
    /// Author-stated probability in basis points (0..=10000), if given.
    /// Displayed; never aggregated by the platform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence_bps: Option<u16>,
    /// When made, author-asserted.
    pub made_at: UnixMillis,
}

/// Where a forecast's answer is expected to come from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResolutionSource {
    /// A web page that will state the outcome.
    Url {
        /// The URL.
        url: String,
    },
    /// A primary-source publisher on Daylight (a court, an agency).
    Institution {
        /// The institution's identity.
        identity: IdentityId,
    },
    /// Free text describing the test.
    Described {
        /// The description.
        description: String,
    },
}

/// The outcome of a [`Forecast`], signed by its resolver under
/// [`crate::signing::contexts::FORECAST_RESOLUTION`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForecastResolution {
    /// Record version, [`FORECAST_RESOLUTION_VERSION`].
    pub v: u16,
    /// Who resolves. Must be the forecast's named resolver, or its author
    /// when none was named.
    pub resolver: IdentityId,
    /// The forecast resolved.
    pub forecast: ContentRef,
    /// The outcome.
    pub outcome: Outcome,
    /// What shows it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<Citation>,
    /// When, resolver-asserted.
    pub resolved_at: UnixMillis,
}

/// How a forecast turned out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The statement held.
    True,
    /// The statement did not hold.
    False,
    /// The named source did not settle it.
    Ambiguous,
    /// The test became impossible (source vanished, premise dissolved).
    Void,
}

// ---------------------------------------------------------------------------
// Content claims (ADR-0016)
// ---------------------------------------------------------------------------

/// Current [`ContentClaim`] record version.
pub const CONTENT_CLAIM_VERSION: u16 = 1;

/// A signed, attributed statement about a piece of media anywhere on the
/// internet: "this is generated", "this is an authentic capture", or "I
/// dispute that claim". Signed under
/// [`crate::signing::contexts::CONTENT_CLAIM`] by `claimant`.
///
/// Evidence, never a verdict (ADR-0012): readers weigh claims by the
/// claimant's attestation stack, verified provenance outranks any claim,
/// and disputes are shown next to what they dispute. Nothing is taken
/// down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentClaim {
    /// Record version, [`CONTENT_CLAIM_VERSION`].
    pub v: u16,
    /// Who makes the claim. Any identity kind except `Source`.
    pub claimant: IdentityId,
    /// What the claim is about.
    pub subject: ContentFingerprint,
    /// The claim.
    pub assertion: ClaimAssertion,
    /// What backs it. Shown to readers in full.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<ClaimEvidence>,
    /// When made, claimant-asserted.
    pub issued_at: UnixMillis,
}

/// Keys that identify media across copies: the exact BLAKE3 of the bytes
/// and, for images, a PDQ perceptual hash so re-encoded copies match.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentFingerprint {
    /// Lowercase hex BLAKE3 of the exact bytes.
    pub blake3: String,
    /// Lowercase hex 256-bit PDQ hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdq: Option<String>,
}

/// What a [`ContentClaim`] asserts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClaimAssertion {
    /// The media is generated or AI-edited.
    Generated {
        /// Which kind of generated content.
        class: GeneratedClass,
    },
    /// The media is an authentic capture.
    AuthenticCapture,
    /// The claimant disputes another content claim.
    Dispute {
        /// The disputed signed claim.
        claim: ContentRef,
    },
}

/// Kinds of generated content a claim can assert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratedClass {
    /// Created entirely by a generative model.
    Generated,
    /// A real capture with generated elements added.
    AiComposite,
    /// Synthetic or composite media that may include generated parts.
    Synthetic,
}

/// One piece of evidence behind a claim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimEvidence {
    /// Plain-language description ("generator watermark detected by …").
    pub description: String,
    /// Supporting material, stored content-addressed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<ContentRef>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::ContentHash;

    fn cref(b: u8) -> ContentRef {
        ContentRef::local(ContentHash::from_bytes([b; 32]))
    }

    #[test]
    fn challenge_and_response_round_trip() {
        let c = Challenge {
            v: CHALLENGE_VERSION,
            challenger: IdentityId::from_bytes([2; 32]),
            publication: cref(1),
            claim_index: Some(3),
            quote: "the bridge opened in 1932".into(),
            basis: "the council minutes say 1934".into(),
            citations: vec![],
            filed_at: 10,
        };
        let json = serde_json::to_string(&c).unwrap();
        assert!(!json.contains("\"citations\""));
        let back: Challenge = serde_json::from_str(&json).unwrap();
        assert_eq!(back, c);

        let r = Response {
            v: RESPONSE_VERSION,
            author: IdentityId::from_bytes([1; 32]),
            challenge: cref(9),
            publication: cref(1),
            disposition: Disposition::Accepted {
                correction: cref(4),
            },
            responded_at: 11,
        };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["disposition"]["kind"], "accepted");
        let back: Response = serde_json::from_value(v).unwrap();
        assert_eq!(back, r);
    }

    #[test]
    fn forecast_round_trip() {
        let f = Forecast {
            v: FORECAST_VERSION,
            author: IdentityId::from_bytes([1; 32]),
            publication: None,
            statement: "the bill passes before the recess".into(),
            resolves_at: 100,
            resolution_source: ResolutionSource::Described {
                description: "the legislature's published vote record".into(),
            },
            resolver: None,
            confidence_bps: Some(7000),
            made_at: 1,
        };
        let json = serde_json::to_string(&f).unwrap();
        let back: Forecast = serde_json::from_str(&json).unwrap();
        assert_eq!(back, f);
        let res = ForecastResolution {
            v: FORECAST_RESOLUTION_VERSION,
            resolver: f.author,
            forecast: cref(7),
            outcome: Outcome::False,
            evidence: vec![],
            resolved_at: 101,
        };
        let v = serde_json::to_value(&res).unwrap();
        assert_eq!(v["outcome"], "false");
    }
}
