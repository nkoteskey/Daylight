//! Downloading media, capped and paced.
//!
//! Both hooks fetch media over HTTPS through [`MediaFetcher`], so their
//! logic is testable without a network. [`HttpFetcher`] is the `reqwest`
//! implementation: HTTPS only, no loopback or private-network hosts,
//! a size cap enforced while streaming, and a minimum gap between
//! downloads so a burst of mentions can't hammer an origin server.

use std::net::IpAddr;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use thiserror::Error;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::MAX_MEDIA_BYTES;

/// Errors from fetching media or talking to a platform API.
#[derive(Debug, Error)]
pub enum FetchError {
    /// The URL is not allowed (not HTTPS, or a local / private host).
    #[error("refused url: {0}")]
    Refused(String),
    /// The body is larger than the cap.
    #[error("too large: more than {0} bytes")]
    TooLarge(usize),
    /// The server answered with an error status.
    #[error("http status {0}")]
    Status(u16),
    /// Network or protocol failure.
    #[error("http: {0}")]
    Http(String),
    /// The response did not parse.
    #[error("decode: {0}")]
    Decode(String),
}

impl From<reqwest::Error> for FetchError {
    fn from(e: reqwest::Error) -> Self {
        // reqwest's Display can include the URL, never a header, so no
        // access token can leak through here.
        FetchError::Http(e.without_url().to_string())
    }
}

/// Result alias for fetching.
pub type Result<T> = std::result::Result<T, FetchError>;

/// Media bytes plus the server's content type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// The body.
    pub bytes: Vec<u8>,
    /// `Content-Type` without parameters, if sent.
    pub content_type: Option<String>,
}

/// Something that downloads media.
#[async_trait]
pub trait MediaFetcher: Send + Sync {
    /// Download `url`, failing if the body exceeds `max_bytes`.
    async fn fetch(&self, url: &str, max_bytes: usize) -> Result<Fetched>;
}

/// Check that a URL is HTTPS and not aimed at this machine or a private
/// network (a small SSRF guard; DNS rebinding is not covered, see
/// `docs/ARCHITECTURE.md` §7 S-47).
pub fn check_url(raw: &str) -> Result<url::Url> {
    let u = url::Url::parse(raw).map_err(|e| FetchError::Refused(e.to_string()))?;
    if u.scheme() != "https" {
        return Err(FetchError::Refused("only https is fetched".into()));
    }
    let host = u
        .host()
        .ok_or_else(|| FetchError::Refused("no host".into()))?;
    let local = match host {
        url::Host::Domain(d) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            d == "localhost" || d.ends_with(".localhost") || d.ends_with(".local")
        }
        url::Host::Ipv4(ip) => !is_public(IpAddr::V4(ip)),
        url::Host::Ipv6(ip) => !is_public(IpAddr::V6(ip)),
    };
    if local {
        return Err(FetchError::Refused("local or private host".into()));
    }
    Ok(u)
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            !(v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_documentation()
                || v4.octets()[0] == 100 && (v4.octets()[1] & 0xc0) == 64)
        }
        IpAddr::V6(v6) => {
            let seg0 = v6.segments()[0];
            !(v6.is_loopback()
                || v6.is_unspecified()
                || (seg0 & 0xfe00) == 0xfc00
                || (seg0 & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .is_some_and(|v4| !is_public(IpAddr::V4(v4))))
        }
    }
}

/// `reqwest` media fetcher with a size cap and a minimum gap between
/// downloads.
pub struct HttpFetcher {
    client: reqwest::Client,
    min_gap: Duration,
    last: Mutex<Option<Instant>>,
}

impl HttpFetcher {
    /// A fetcher that waits at least `min_gap` between downloads.
    pub fn new(min_gap: Duration) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("daylight-hooks/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= 5 {
                    attempt.error("too many redirects")
                } else if check_url(attempt.url().as_str()).is_err() {
                    attempt.error("redirect to a refused url")
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self {
            client,
            min_gap,
            last: Mutex::new(None),
        })
    }

    async fn pace(&self) {
        let mut last = self.last.lock().await;
        if let Some(t) = *last {
            let next = t + self.min_gap;
            if next > Instant::now() {
                tokio::time::sleep_until(next).await;
            }
        }
        *last = Some(Instant::now());
    }
}

#[async_trait]
impl MediaFetcher for HttpFetcher {
    async fn fetch(&self, url: &str, max_bytes: usize) -> Result<Fetched> {
        let url = check_url(url)?;
        let max_bytes = max_bytes.min(MAX_MEDIA_BYTES);
        self.pace().await;
        let resp = self.client.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(FetchError::Status(resp.status().as_u16()));
        }
        if resp.content_length().is_some_and(|n| n > max_bytes as u64) {
            return Err(FetchError::TooLarge(max_bytes));
        }
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(';').next().unwrap_or(v).trim().to_ascii_lowercase());
        let mut bytes = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if bytes.len() + chunk.len() > max_bytes {
                return Err(FetchError::TooLarge(max_bytes));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(Fetched {
            bytes,
            content_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_public_https_urls_are_fetched() {
        assert!(check_url("https://files.example.social/a.jpg").is_ok());
        for bad in [
            "http://files.example.social/a.jpg",
            "https://localhost/a.jpg",
            "https://127.0.0.1/a.jpg",
            "https://10.0.0.8/a.jpg",
            "https://192.168.1.1/a.jpg",
            "https://169.254.169.254/latest",
            "https://100.64.0.1/a",
            "https://[::1]/a.jpg",
            "https://[fd00::1]/a.jpg",
            "https://[::ffff:127.0.0.1]/a.jpg",
            "file:///etc/passwd",
            "not a url",
        ] {
            assert!(check_url(bad).is_err(), "{bad}");
        }
    }
}
