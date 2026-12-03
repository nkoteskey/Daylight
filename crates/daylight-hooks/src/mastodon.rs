//! The Mastodon bot (§A11 item 5).
//!
//! Mention the bot on a post with media, or in a reply to one, and it
//! answers with one short line per attachment. It:
//!
//! - reads mentions with `GET /api/v1/notifications?types[]=mention`,
//!   fetches the parent with `GET /api/v1/statuses/:id` when the mention
//!   itself carries no media, replies with `POST /api/v1/statuses`
//!   (`in_reply_to_id`), then dismisses the notification with
//!   `POST /api/v1/notifications/:id/dismiss`;
//! - downloads the best copy the server holds: the origin server's copy
//!   (`remote_url`) for remote posts, the local file (`url`) otherwise,
//!   never the preview. Mastodon re-encodes uploads and drops their
//!   metadata, so the bot says plainly that "no provenance" is expected
//!   here;
//! - is stateless: the only thing it remembers is the newest
//!   notification id, in memory. No user database, no profiles, no log
//!   of who asked about what;
//! - never quotes, attaches or re-hosts the media in a reply;
//! - ignores accounts marked as bots, so two bots can't loop.
//!
//! HTTP goes through [`MastodonApi`] and [`MediaFetcher`], so the logic
//! is tested without a network. [`RestMastodon`] is the `reqwest`
//! implementation. It has not been run against a live instance (S-45).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::fetch::{FetchError, MediaFetcher, Result};
use crate::{Inspector, State, MAX_MEDIA_BYTES};

/// Mastodon's default post length limit.
pub const MAX_REPLY_CHARS: usize = 500;

/// Most attachments checked per post (Mastodon allows four).
pub const MAX_ATTACHMENTS: usize = 4;

/// Most mentions handled per poll.
pub const MAX_MENTIONS_PER_POLL: usize = 30;

/// A Mastodon account (only the fields the bot reads).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Account {
    /// Server-local id.
    pub id: String,
    /// `user` for local accounts, `user@host` for remote ones.
    pub acct: String,
    /// The account says it is automated.
    #[serde(default)]
    pub bot: bool,
}

/// A media attachment.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Attachment {
    /// Attachment id.
    pub id: String,
    /// `image`, `gifv`, `video`, `audio` or `unknown`.
    #[serde(rename = "type")]
    pub kind: String,
    /// This server's copy.
    #[serde(default)]
    pub url: Option<String>,
    /// The origin server's copy, for remote posts.
    #[serde(default)]
    pub remote_url: Option<String>,
}

impl Attachment {
    /// The fullest copy available: the origin's, else this server's.
    /// Never the preview.
    pub fn best_url(&self) -> Option<&str> {
        self.remote_url
            .as_deref()
            .filter(|u| !u.is_empty())
            .or(self.url.as_deref().filter(|u| !u.is_empty()))
    }

    fn noun(&self) -> &'static str {
        match self.kind.as_str() {
            "image" => "Image",
            "video" | "gifv" => "Video",
            "audio" => "Audio",
            _ => "Media",
        }
    }
}

/// A status (only the fields the bot reads).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Status {
    /// Status id.
    pub id: String,
    /// Author.
    pub account: Account,
    /// The status this one replies to.
    #[serde(default)]
    pub in_reply_to_id: Option<String>,
    /// `public`, `unlisted`, `private` or `direct`.
    pub visibility: String,
    /// Attached media.
    #[serde(default)]
    pub media_attachments: Vec<Attachment>,
}

/// A notification.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Notification {
    /// Notification id (also the paging cursor).
    pub id: String,
    /// `mention`, `favourite`, ...
    #[serde(rename = "type")]
    pub kind: String,
    /// Who triggered it.
    pub account: Account,
    /// The mentioning status.
    #[serde(default)]
    pub status: Option<Status>,
}

/// A reply to post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reply {
    /// Text, starting with the requester's handle.
    pub status: String,
    /// The mention being answered.
    pub in_reply_to_id: String,
    /// Never more public than the mention, and never `public`.
    pub visibility: String,
}

/// The Mastodon REST calls the bot makes.
#[async_trait]
pub trait MastodonApi: Send + Sync {
    /// The bot's own account.
    async fn me(&self) -> Result<Account>;
    /// Mention notifications newer than `since_id`, newest first.
    async fn mentions(&self, since_id: Option<&str>) -> Result<Vec<Notification>>;
    /// One status.
    async fn status(&self, id: &str) -> Result<Status>;
    /// Post a reply. `idempotency_key` lets the server drop a duplicate.
    async fn reply(&self, reply: &Reply, idempotency_key: &str) -> Result<()>;
    /// Dismiss one notification.
    async fn dismiss(&self, notification_id: &str) -> Result<()>;
}

/// Reply visibility: match the mention, but never post publicly.
pub fn reply_visibility(mention: &str) -> &'static str {
    match mention {
        "direct" => "direct",
        "private" => "private",
        _ => "unlisted",
    }
}

/// What one attachment came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Checked; the line to show and its state.
    Checked(State, String),
    /// Could not be downloaded or checked.
    Unchecked(&'static str),
}

/// Compose the reply text from per-attachment outcomes.
pub fn compose(acct: &str, items: &[(&'static str, Outcome)]) -> String {
    let mut out = format!("@{acct} ");
    if items.is_empty() {
        out.push_str(
            "I didn't find any media on this post or the one it replies to. \
             Mention me in a reply to a post with images and I'll check them.",
        );
        return clip(out);
    }
    out.push_str("Daylight's open check of the files this server holds:\n");
    for (i, (noun, o)) in items.iter().enumerate() {
        let line = match o {
            Outcome::Checked(_, line) => line.as_str(),
            Outcome::Unchecked(why) => why,
        };
        if items.len() == 1 {
            out.push_str(&format!("{noun}: {line}\n"));
        } else {
            out.push_str(&format!("{noun} {}: {line}\n", i + 1));
        }
    }
    if items
        .iter()
        .any(|(_, o)| matches!(o, Outcome::Checked(State::NoProvenance, _)))
    {
        out.push_str(
            "Mastodon, like most platforms, removes provenance data when media is uploaded, \
             so this platform may have removed it. No provenance means unknown.",
        );
    }
    clip(out.trim_end().to_string())
}

fn clip(s: String) -> String {
    if s.chars().count() <= MAX_REPLY_CHARS {
        return s;
    }
    let mut out: String = s.chars().take(MAX_REPLY_CHARS - 1).collect();
    out.push('…');
    out
}

/// The bot: stateless apart from its paging cursor.
pub struct Bot<A, F> {
    api: A,
    fetcher: F,
    inspector: Arc<Inspector>,
    me: Option<Account>,
    since_id: Option<String>,
}

impl<A: MastodonApi, F: MediaFetcher> Bot<A, F> {
    /// A bot using these clients and this inspector.
    pub fn new(api: A, fetcher: F, inspector: Inspector) -> Self {
        Self {
            api,
            fetcher,
            inspector: Arc::new(inspector),
            me: None,
            since_id: None,
        }
    }

    /// Handle every new mention once. Returns how many were answered.
    pub async fn poll_once(&mut self) -> Result<usize> {
        if self.me.is_none() {
            self.me = Some(self.api.me().await?);
        }
        let me_id = self.me.as_ref().map(|m| m.id.clone()).unwrap_or_default();
        let mut batch = self.api.mentions(self.since_id.as_deref()).await?;
        // Oldest first, so the cursor only moves forward. Mastodon ids
        // are numeric strings: shorter is older, then bytewise.
        batch.sort_by(|a, b| a.id.len().cmp(&b.id.len()).then_with(|| a.id.cmp(&b.id)));
        batch.truncate(MAX_MENTIONS_PER_POLL);
        let mut answered = 0;
        for n in batch {
            let skip = n.kind != "mention" || n.account.bot || n.account.id == me_id;
            if !skip {
                if let Some(reply) = self.answer(&n).await? {
                    self.api.reply(&reply, &n.id).await?;
                    answered += 1;
                }
            }
            self.since_id = Some(n.id.clone());
            if let Err(e) = self.api.dismiss(&n.id).await {
                log::warn!("dismiss failed: {e}");
            }
        }
        Ok(answered)
    }

    /// The reply to one mention, or `None` if there is nothing to say.
    pub async fn answer(&self, n: &Notification) -> Result<Option<Reply>> {
        let Some(mention) = &n.status else {
            return Ok(None);
        };
        let target = if !mention.media_attachments.is_empty() {
            mention.clone()
        } else if let Some(parent) = &mention.in_reply_to_id {
            self.api.status(parent).await?
        } else {
            mention.clone()
        };
        let mut items = Vec::new();
        for a in target.media_attachments.iter().take(MAX_ATTACHMENTS) {
            items.push((a.noun(), self.check(a).await));
        }
        Ok(Some(Reply {
            status: compose(&n.account.acct, &items),
            in_reply_to_id: mention.id.clone(),
            visibility: reply_visibility(&mention.visibility).into(),
        }))
    }

    async fn check(&self, a: &Attachment) -> Outcome {
        let Some(url) = a.best_url() else {
            return Outcome::Unchecked("not available to download");
        };
        let fetched = match self.fetcher.fetch(url, MAX_MEDIA_BYTES).await {
            Ok(f) => f,
            Err(FetchError::TooLarge(_)) => return Outcome::Unchecked("too large to check"),
            Err(e) => {
                log::info!("attachment {} not fetched: {e}", a.id);
                return Outcome::Unchecked("could not be downloaded");
            }
        };
        let inspector = Arc::clone(&self.inspector);
        let result = tokio::task::spawn_blocking(move || {
            let v = inspector.inspect(&fetched.bytes, fetched.content_type.as_deref());
            (v.state, crate::text::line(&v))
        })
        .await;
        match result {
            Ok((state, line)) => Outcome::Checked(state, line),
            Err(_) => Outcome::Unchecked("could not be checked"),
        }
    }

    /// Poll forever, backing off after errors.
    pub async fn run(mut self, interval: Duration) {
        let mut wait = interval;
        loop {
            match self.poll_once().await {
                Ok(n) => {
                    if n > 0 {
                        log::info!("answered {n} mention(s)");
                    }
                    wait = interval;
                }
                Err(e) => {
                    log::warn!("poll failed: {e}");
                    wait = (wait * 2).min(Duration::from_secs(15 * 60));
                }
            }
            tokio::time::sleep(wait).await;
        }
    }
}

/// Bot settings, read from the environment.
pub struct Config {
    /// Instance base URL, e.g. `https://example.social`.
    pub instance: url::Url,
    /// Access token with `read:notifications read:statuses
    /// write:statuses write:notifications`.
    pub token: Zeroizing<String>,
    /// Seconds between polls.
    pub poll_secs: u64,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("instance", &self.instance.as_str())
            .field("token", &"<redacted>")
            .field("poll_secs", &self.poll_secs)
            .finish()
    }
}

impl Config {
    /// Environment variable holding the instance URL.
    pub const INSTANCE: &'static str = "DAYLIGHT_MASTODON_INSTANCE";
    /// Environment variable holding the access token.
    pub const TOKEN: &'static str = "DAYLIGHT_MASTODON_TOKEN";
    /// Environment variable holding the poll interval (seconds, default 30).
    pub const POLL_SECS: &'static str = "DAYLIGHT_MASTODON_POLL_SECS";

    /// Read from the environment. Error text never includes the token.
    pub fn from_env() -> std::result::Result<Self, String> {
        let raw =
            std::env::var(Self::INSTANCE).map_err(|_| format!("{} is not set", Self::INSTANCE))?;
        let instance =
            url::Url::parse(raw.trim()).map_err(|e| format!("{}: {e}", Self::INSTANCE))?;
        if instance.scheme() != "https" {
            return Err(format!("{} must be an https URL", Self::INSTANCE));
        }
        let token = Zeroizing::new(
            std::env::var(Self::TOKEN).map_err(|_| format!("{} is not set", Self::TOKEN))?,
        );
        if token.trim().is_empty() {
            return Err(format!("{} is empty", Self::TOKEN));
        }
        let poll_secs = match std::env::var(Self::POLL_SECS) {
            Ok(s) => s
                .parse::<u64>()
                .map_err(|e| format!("{}: {e}", Self::POLL_SECS))?
                .max(10),
            Err(_) => 30,
        };
        Ok(Self {
            instance,
            token,
            poll_secs,
        })
    }
}

/// The `reqwest` implementation of [`MastodonApi`]. Untested against a
/// live instance (`docs/ARCHITECTURE.md` §7 S-45).
pub struct RestMastodon {
    base: url::Url,
    token: Zeroizing<String>,
    client: reqwest::Client,
}

impl std::fmt::Debug for RestMastodon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RestMastodon")
            .field("base", &self.base.as_str())
            .field("token", &"<redacted>")
            .finish()
    }
}

fn safe_id(id: &str) -> Result<&str> {
    if !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Ok(id)
    } else {
        Err(FetchError::Decode("unexpected id".into()))
    }
}

impl RestMastodon {
    /// A client for this instance and token.
    pub fn new(config: &Config) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(concat!("daylight-mastodon-bot/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            base: config.instance.clone(),
            token: config.token.clone(),
            client,
        })
    }

    fn url(&self, path: &str) -> Result<url::Url> {
        self.base
            .join(path)
            .map_err(|e| FetchError::Decode(e.to_string()))
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> Result<reqwest::Response> {
        let resp = req.bearer_auth(self.token.as_str()).send().await?;
        if resp.status().is_success() {
            Ok(resp)
        } else {
            Err(FetchError::Status(resp.status().as_u16()))
        }
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: url::Url) -> Result<T> {
        self.send(self.client.get(url))
            .await?
            .json()
            .await
            .map_err(|e| FetchError::Decode(e.without_url().to_string()))
    }
}

#[async_trait]
impl MastodonApi for RestMastodon {
    async fn me(&self) -> Result<Account> {
        self.get_json(self.url("/api/v1/accounts/verify_credentials")?)
            .await
    }

    async fn mentions(&self, since_id: Option<&str>) -> Result<Vec<Notification>> {
        let mut url = self.url("/api/v1/notifications")?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("types[]", "mention");
            q.append_pair("limit", &MAX_MENTIONS_PER_POLL.to_string());
            if let Some(s) = since_id {
                q.append_pair("since_id", safe_id(s)?);
            }
        }
        self.get_json(url).await
    }

    async fn status(&self, id: &str) -> Result<Status> {
        self.get_json(self.url(&format!("/api/v1/statuses/{}", safe_id(id)?))?)
            .await
    }

    async fn reply(&self, reply: &Reply, idempotency_key: &str) -> Result<()> {
        let req = self
            .client
            .post(self.url("/api/v1/statuses")?)
            .header(
                "Idempotency-Key",
                format!("daylight-{}", safe_id(idempotency_key)?),
            )
            .json(reply);
        self.send(req).await.map(|_| ())
    }

    async fn dismiss(&self, notification_id: &str) -> Result<()> {
        let url = self.url(&format!(
            "/api/v1/notifications/{}/dismiss",
            safe_id(notification_id)?
        ))?;
        self.send(self.client.post(url)).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Fetched;
    use std::collections::HashMap;
    use std::sync::Mutex;

    const AI_XMP: &[u8] = b"<x:xmpmeta>Iptc4xmpExt:DigitalSourceType=\"http://cv.iptc.org/newscodes/digitalsourcetype/trainedAlgorithmicMedia\"</x:xmpmeta>";

    #[derive(Default)]
    struct FakeApi {
        notifications: Vec<Notification>,
        statuses: HashMap<String, Status>,
        replies: Mutex<Vec<(Reply, String)>>,
        dismissed: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl MastodonApi for &FakeApi {
        async fn me(&self) -> Result<Account> {
            Ok(account("1", "daylight", true))
        }
        async fn mentions(&self, since_id: Option<&str>) -> Result<Vec<Notification>> {
            let since: u64 = since_id.map_or(0, |s| s.parse().unwrap());
            Ok(self
                .notifications
                .iter()
                .filter(|n| n.id.parse::<u64>().unwrap() > since)
                .cloned()
                .collect())
        }
        async fn status(&self, id: &str) -> Result<Status> {
            self.statuses
                .get(id)
                .cloned()
                .ok_or(FetchError::Status(404))
        }
        async fn reply(&self, reply: &Reply, key: &str) -> Result<()> {
            self.replies
                .lock()
                .unwrap()
                .push((reply.clone(), key.into()));
            Ok(())
        }
        async fn dismiss(&self, id: &str) -> Result<()> {
            self.dismissed.lock().unwrap().push(id.into());
            Ok(())
        }
    }

    struct FakeFetcher(HashMap<String, Vec<u8>>, Mutex<Vec<String>>);

    #[async_trait]
    impl MediaFetcher for &FakeFetcher {
        async fn fetch(&self, url: &str, max: usize) -> Result<Fetched> {
            self.1.lock().unwrap().push(url.into());
            let b = self.0.get(url).ok_or(FetchError::Status(404))?;
            if b.len() > max {
                return Err(FetchError::TooLarge(max));
            }
            Ok(Fetched {
                bytes: b.clone(),
                content_type: None,
            })
        }
    }

    fn account(id: &str, acct: &str, bot: bool) -> Account {
        Account {
            id: id.into(),
            acct: acct.into(),
            bot,
        }
    }

    fn attachment(id: &str, url: &str, remote: Option<&str>) -> Attachment {
        Attachment {
            id: id.into(),
            kind: "image".into(),
            url: Some(url.into()),
            remote_url: remote.map(Into::into),
        }
    }

    fn status(id: &str, reply_to: Option<&str>, vis: &str, media: Vec<Attachment>) -> Status {
        Status {
            id: id.into(),
            account: account("7", "alice@elsewhere.example", false),
            in_reply_to_id: reply_to.map(Into::into),
            visibility: vis.into(),
            media_attachments: media,
        }
    }

    fn mention(id: &str, from: Account, s: Status) -> Notification {
        Notification {
            id: id.into(),
            kind: "mention".into(),
            account: from,
            status: Some(s),
        }
    }

    #[tokio::test]
    async fn answers_about_the_parent_post_using_the_origin_copy() {
        let parent = status(
            "100",
            None,
            "public",
            vec![
                attachment(
                    "a",
                    "https://local.example/a.jpg",
                    Some("https://origin.example/a.jpg"),
                ),
                attachment("b", "https://local.example/b.jpg", None),
            ],
        );
        let api = FakeApi {
            notifications: vec![mention(
                "5",
                account("9", "bob", false),
                status("101", Some("100"), "public", vec![]),
            )],
            statuses: HashMap::from([("100".to_string(), parent)]),
            ..Default::default()
        };
        let fetcher = FakeFetcher(
            HashMap::from([
                (
                    "https://origin.example/a.jpg".to_string(),
                    b"plain pixels".to_vec(),
                ),
                ("https://local.example/b.jpg".to_string(), AI_XMP.to_vec()),
            ]),
            Mutex::new(vec![]),
        );
        let mut bot = Bot::new(&api, &fetcher, Inspector::default());
        assert_eq!(bot.poll_once().await.unwrap(), 1);

        let (reply, key) = api.replies.lock().unwrap()[0].clone();
        assert_eq!(key, "5");
        assert_eq!(reply.in_reply_to_id, "101");
        assert_eq!(reply.visibility, "unlisted", "never public");
        assert!(reply.status.starts_with("@bob "));
        assert!(reply
            .status
            .contains("Image 1: No provenance found (unknown, not fake)"));
        assert!(reply.status.contains("Image 2: Declared AI"));
        assert!(reply.status.contains("may have removed it"));
        assert!(
            !reply.status.contains("https://"),
            "never re-hosts or links media"
        );
        assert!(reply.status.chars().count() <= MAX_REPLY_CHARS);
        assert_eq!(
            *fetcher.1.lock().unwrap(),
            [
                "https://origin.example/a.jpg",
                "https://local.example/b.jpg"
            ]
        );
        assert_eq!(*api.dismissed.lock().unwrap(), ["5"]);

        // The cursor moved: a second poll answers nothing.
        assert_eq!(bot.poll_once().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn skips_bots_and_itself_but_still_dismisses() {
        let s = status("1", None, "direct", vec![]);
        let api = FakeApi {
            notifications: vec![
                mention("8", account("3", "otherbot", true), s.clone()),
                mention("9", account("1", "daylight", true), s),
            ],
            ..Default::default()
        };
        let fetcher = FakeFetcher(HashMap::new(), Mutex::new(vec![]));
        let mut bot = Bot::new(&api, &fetcher, Inspector::default());
        assert_eq!(bot.poll_once().await.unwrap(), 0);
        assert_eq!(*api.dismissed.lock().unwrap(), ["8", "9"]);
    }

    #[tokio::test]
    async fn no_media_and_failed_downloads_are_said_plainly() {
        let api = FakeApi::default();
        let fetcher = FakeFetcher(HashMap::new(), Mutex::new(vec![]));
        let bot = Bot::new(&api, &fetcher, Inspector::default());

        let n = mention(
            "1",
            account("9", "bob", false),
            status("2", None, "direct", vec![]),
        );
        let r = bot.answer(&n).await.unwrap().unwrap();
        assert_eq!(r.visibility, "direct");
        assert!(r.status.contains("didn't find any media"));

        let n = mention(
            "1",
            account("9", "bob", false),
            status(
                "2",
                None,
                "private",
                vec![attachment("a", "https://x.example/gone.jpg", None)],
            ),
        );
        let r = bot.answer(&n).await.unwrap().unwrap();
        assert_eq!(r.visibility, "private");
        assert!(
            r.status.contains("Image: could not be downloaded"),
            "{}",
            r.status
        );
    }

    #[test]
    fn reply_fits_the_limit() {
        let long = Outcome::Checked(State::VerifiedOrigin, "x".repeat(400));
        let items = vec![("Image", long.clone()), ("Image", long)];
        assert_eq!(compose("bob", &items).chars().count(), MAX_REPLY_CHARS);
    }

    #[test]
    fn token_is_never_printed() {
        let c = Config {
            instance: url::Url::parse("https://example.social").unwrap(),
            token: Zeroizing::new("secret-token-value".into()),
            poll_secs: 30,
        };
        assert!(!format!("{c:?}").contains("secret-token-value"));
        let rest = RestMastodon::new(&c).unwrap();
        assert!(!format!("{rest:?}").contains("secret-token-value"));
    }

    #[test]
    fn parses_mastodon_json() {
        let n: Vec<Notification> = serde_json::from_str(
            r#"[{"id":"34975861","type":"mention","created_at":"2019-11-23T07:49:02.064Z",
                "account":{"id":"971724","username":"zsc","acct":"zsc","bot":false},
                "status":{"id":"103186126728896492","visibility":"public","in_reply_to_id":null,
                  "account":{"id":"971724","acct":"zsc"},
                  "media_attachments":[{"id":"22345792","type":"image",
                    "url":"https://files.example/original/abc.png",
                    "preview_url":"https://files.example/small/abc.png","remote_url":null}]}}]"#,
        )
        .unwrap();
        let a = &n[0].status.as_ref().unwrap().media_attachments[0];
        assert_eq!(a.best_url(), Some("https://files.example/original/abc.png"));
    }
}
