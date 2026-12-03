//! `daylight` — the command line.
//!
//! This is both the reference Markdown integration ("write in your
//! editor, `daylight publish article.md`") and the offline verifier the
//! score contract promises (`daylight verify`, `daylight score`,
//! `daylight bundle verify`).
//!
//! State lives under `--data-dir` (default: the platform data dir +
//! `daylight`): the identity keystore, the content store (`store/`) and
//! the local record index (`index/`, one JSON file per verified record).
//! The store is the dev filesystem backend until the Autonomi backend
//! lands; the identity wrapping key is a file unless built with
//! `--features os-keystore`.
//!
//! Every record this command writes goes to the store first and is then
//! ingested into the index; every record it reads is verified before it
//! is shown. Nothing here computes a verdict: `record` prints counts and
//! hashes, `coverage` prints a list, `score` prints five checked facts.

#![forbid(unsafe_code)]

mod bill;
mod bill_sync;

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use daylight_identity::{
    now_millis, FileWrappingKey, Identity, IdentityStore, WrappingKeyProvider,
};
use daylight_protocol::{
    Citation, CitationKind, CitationTarget, ContentHash, ContentRef, Disposition, EditReason,
    IdentityId, IdentityKind, MediaRole, Outcome, PublicationKind, ResolutionSource,
};
use daylight_publish::bundle::{export_bundle, verify_bundle};
use daylight_publish::discourse::{
    file_challenge, make_forecast, resolve_forecast, respond, ChallengeInput, ForecastInput,
    ResolutionInput, ResponseInput,
};
use daylight_publish::index::RecordIndex;
use daylight_publish::{
    fetch, history, publish, superseded_by, verify_with, MediaInput, NoC2paVerifier, PublishRequest,
};
use daylight_score::IdentityEvidence;
use daylight_storage::{fetch_verified, ContentStore, DevFsStore};

#[derive(Parser)]
#[command(
    name = "daylight",
    version,
    about = "Provenance-first publishing: sign, store, verify, score."
)]
struct Cli {
    /// Data directory (identity + local store + record index).
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Manage the local identity.
    Identity {
        #[command(subcommand)]
        cmd: IdentityCmd,
    },
    /// Publish a Markdown file as a signed publication.
    Publish {
        /// Markdown file. The first `# Heading` is the title unless --title is given.
        file: PathBuf,
        /// Title override.
        #[arg(long)]
        title: Option<String>,
        /// BCP-47 language tag.
        #[arg(long, default_value = "en")]
        language: String,
        /// Content hash of the version this edits.
        #[arg(long)]
        edits: Option<String>,
        /// Why (required with --edits).
        #[arg(long, value_enum)]
        reason: Option<Reason>,
        /// Reader-facing edit note.
        #[arg(long, default_value = "")]
        note: String,
        /// What kind of publication this is.
        #[arg(long, value_enum, default_value = "article")]
        kind: KindArg,
        /// For --kind primary-source: the document itself (attached with role `primary`).
        #[arg(long)]
        document: Option<PathBuf>,
        /// For --kind primary-source: document type (`ruling`, `filing`, `dataset`, …).
        #[arg(long)]
        document_type: Option<String>,
        /// For --kind primary-source: the institution's own reference (docket, DOI, bill number).
        #[arg(long)]
        official_ref: Option<String>,
        /// MIME type of --document.
        #[arg(long, default_value = "application/pdf")]
        document_mime: String,
        /// Required: affirm that nothing in this publication was produced by
        /// a generative AI model. Signed into the record (ADR-0015).
        #[arg(long)]
        no_generated_content: bool,
        #[command(flatten)]
        cite: CiteArgs,
    },
    /// Civic layer (ADR-0020): fetch bills from Congress.gov, detect
    /// early-warning alerts, count verified constituents, score a bill,
    /// parse roll calls, link FEC records, write press kits.
    Bill(bill::BillArgs),
    /// Print a signed record (publication, challenge, response, forecast, …) as JSON, after verifying it.
    Get {
        /// Content hash.
        hash: String,
    },
    /// Verify a publication and print the verification report.
    Verify {
        /// Content hash.
        hash: String,
    },
    /// Compute the Daylight Score.
    Score {
        /// Content hash.
        hash: String,
    },
    /// List every version of a publication's thread, newest first.
    History {
        /// Content hash of any version.
        hash: String,
    },
    /// List every version reachable from a hash: earlier versions through
    /// the edit chain and later ones through the supersedes pointers, oldest
    /// first. Works from any version, not only the root.
    Versions {
        /// Content hash of any version.
        hash: String,
    },
    /// File a signed challenge against one claim in one publication version.
    Challenge {
        /// Content hash of the exact version challenged.
        hash: String,
        /// The passage objected to, quoted verbatim.
        #[arg(long)]
        quote: String,
        /// The objection.
        #[arg(long)]
        basis: String,
        /// Index into the publication's citations, when objecting to a cited claim.
        #[arg(long)]
        claim_index: Option<u32>,
        #[command(flatten)]
        cite: CiteArgs,
    },
    /// Respond to a challenge as a byline identity.
    Respond {
        /// Content hash of the challenge.
        hash: String,
        /// Accept: hash of the correction (an edit with reason correction or retraction).
        #[arg(long, conflicts_with_all = ["dispute", "acknowledge"])]
        accept: Option<String>,
        /// Dispute, with this basis.
        #[arg(long, conflicts_with_all = ["accept", "acknowledge"])]
        dispute: Option<String>,
        /// Acknowledge only.
        #[arg(long, conflicts_with_all = ["accept", "dispute"])]
        acknowledge: bool,
        #[command(flatten)]
        cite: CiteArgs,
    },
    /// Make a falsifiable forecast, naming the test in advance.
    Forecast {
        /// The statement, phrased to be true or false at --resolves-at.
        #[arg(long)]
        statement: String,
        /// When it can be checked, milliseconds since the Unix epoch.
        #[arg(long)]
        resolves_at: u64,
        /// A web page that will state the outcome.
        #[arg(long, group = "source")]
        source_url: Option<String>,
        /// A primary-source publisher on Daylight (identity hex) that will state it.
        #[arg(long, group = "source")]
        source_institution: Option<String>,
        /// A description of the test.
        #[arg(long, group = "source")]
        source_description: Option<String>,
        /// Who signs the resolution (identity hex). Default: you.
        #[arg(long)]
        resolver: Option<String>,
        /// Your probability in basis points (0..=10000).
        #[arg(long)]
        confidence_bps: Option<u16>,
        /// The publication the forecast was made in.
        #[arg(long)]
        publication: Option<String>,
    },
    /// Resolve a forecast as its named resolver.
    Resolve {
        /// Content hash of the forecast.
        hash: String,
        /// The outcome.
        #[arg(long, value_enum)]
        outcome: OutcomeArg,
        #[command(flatten)]
        cite: CiteArgs,
    },
    /// Print an identity's track record: counts and links, never a score.
    Record {
        /// Identity id, 64 hex.
        identity: String,
    },
    /// List every indexed publication citing a content hash ("how others covered this").
    Coverage {
        /// Content hash of a publication, asset, or archived copy.
        hash: String,
    },
    /// Export or verify a single-file publication bundle.
    Bundle {
        #[command(subcommand)]
        cmd: BundleCmd,
    },
    /// Ingest a signed record (JSON file) into the local index after verifying it.
    Ingest {
        /// JSON file holding one signed record.
        file: PathBuf,
    },
}

#[derive(Subcommand)]
enum BundleCmd {
    /// Export a bundle for a publication.
    Export {
        /// Content hash of the publication.
        hash: String,
        /// Output file.
        #[arg(short, long)]
        output: PathBuf,
        /// Further records to include (challenges, responses, identity documents), by hash.
        #[arg(long = "with")]
        with: Vec<String>,
    },
    /// Verify a bundle offline and print the report.
    Verify {
        /// Bundle file.
        file: PathBuf,
    },
}

#[derive(Subcommand)]
enum IdentityCmd {
    /// Create the local identity.
    Init {
        /// Display name.
        #[arg(long)]
        name: String,
        /// Kind.
        #[arg(long, value_enum, default_value = "reporter")]
        kind: Kind,
    },
    /// Show the local identity.
    Show,
    /// Print the signed identity document as JSON (for others to ingest).
    Export,
}

/// `--cite claim=target[=kind]`, repeatable.
#[derive(Args, Default)]
struct CiteArgs {
    /// Citation: `claim=target[=kind]`. Target is a 64-hex content hash (a
    /// Daylight publication or stored asset) or a URL. Kind is one of
    /// direct-primary, archival, secondary, quote-attribution, data-source;
    /// default: direct-primary for a signed primary source or asset,
    /// secondary otherwise.
    #[arg(long = "cite", value_name = "CLAIM=TARGET[=KIND]")]
    cite: Vec<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Reporter,
    Outlet,
    Institution,
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    Article,
    PrimarySource,
}

#[derive(Clone, Copy, ValueEnum)]
enum Reason {
    Correction,
    Update,
    Retraction,
    Rollback,
    Style,
}

#[derive(Clone, Copy, ValueEnum)]
enum OutcomeArg {
    True,
    False,
    Ambiguous,
    Void,
}

fn data_dir(cli: &Cli) -> PathBuf {
    cli.data_dir.clone().unwrap_or_else(|| {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("daylight")
    })
}

fn identity_store(dir: &Path) -> IdentityStore<Box<dyn WrappingKeyProvider>> {
    let provider: Box<dyn WrappingKeyProvider> = {
        #[cfg(feature = "os-keystore")]
        {
            Box::new(daylight_identity::OsWrappingKey::new(
                "org.daylight.identity",
            ))
        }
        #[cfg(not(feature = "os-keystore"))]
        {
            Box::new(FileWrappingKey::new(dir.join("identity")))
        }
    };
    IdentityStore::new(dir.join("identity"), "daylight-identity", provider)
}

pub(crate) fn load_identity(dir: &Path) -> Result<Identity> {
    identity_store(dir)
        .load()?
        .ok_or_else(|| anyhow!("no identity yet; run `daylight identity init --name <name>`"))
}

fn parse_hash(hash: &str) -> Result<ContentHash> {
    ContentHash::from_hex(hash.trim()).map_err(|_| anyhow!("expected a 64-hex content hash"))
}

fn parse_ref(hash: &str) -> Result<ContentRef> {
    let h = parse_hash(hash)?;
    Ok(ContentRef {
        hash: h,
        address: Some(daylight_protocol::AutonomiAddress(h.to_hex())),
    })
}

fn parse_identity(s: &str) -> Result<IdentityId> {
    IdentityId::from_hex(s.trim()).map_err(|_| anyhow!("expected a 64-hex identity id"))
}

/// The local state one command works against.
struct Local {
    dir: PathBuf,
    store: DevFsStore,
    index: RecordIndex,
}

impl Local {
    fn open(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
        let store = DevFsStore::open(dir.join("store"))?;
        let index = RecordIndex::open(dir.join("index"))?;
        Ok(Self { dir, store, index })
    }

    /// Index a record that was just stored.
    fn ingest<T: serde::Serialize>(
        &mut self,
        record: &daylight_protocol::SignedRecord<T>,
    ) -> Result<()> {
        self.index.ingest(&record.canonical_bytes()?)?;
        Ok(())
    }

    async fn citations(&self, args: &CiteArgs) -> Result<Vec<Citation>> {
        let mut out = Vec::with_capacity(args.cite.len());
        for c in &args.cite {
            out.push(self.parse_citation(c).await?);
        }
        Ok(out)
    }

    async fn parse_citation(&self, spec: &str) -> Result<Citation> {
        let (claim, rest) = spec
            .split_once('=')
            .ok_or_else(|| anyhow!("--cite expects claim=target[=kind], got {spec:?}"))?;
        let (target, explicit) = match rest.rsplit_once('=') {
            Some((t, k)) if parse_citation_kind(k).is_ok() => (t, parse_citation_kind(k).ok()),
            _ => (rest, None),
        };
        if let Ok(r) = parse_ref(target) {
            // A stored publication, or a stored asset.
            if let Ok(f) = fetch(&self.store, &r).await {
                let default = match f.record.record.kind {
                    PublicationKind::PrimarySource { .. } => CitationKind::DirectPrimary,
                    PublicationKind::Article => CitationKind::Secondary,
                };
                return Ok(Citation {
                    claim: claim.to_string(),
                    target: CitationTarget::Publication { content: r },
                    kind: explicit.unwrap_or(default),
                });
            }
            if fetch_verified(&self.store, &r).await.is_ok() {
                return Ok(Citation {
                    claim: claim.to_string(),
                    target: CitationTarget::Asset {
                        content: r,
                        mime: None,
                    },
                    kind: explicit.unwrap_or(CitationKind::DirectPrimary),
                });
            }
            bail!("citation target {target} is not in the local store");
        }
        if target.starts_with("http://") || target.starts_with("https://") {
            return Ok(Citation {
                claim: claim.to_string(),
                target: CitationTarget::Url {
                    url: target.to_string(),
                    archived: None,
                },
                kind: explicit.unwrap_or(CitationKind::Secondary),
            });
        }
        bail!("citation target must be a 64-hex content hash or a URL, got {target:?}")
    }
}

fn parse_citation_kind(s: &str) -> Result<CitationKind> {
    Ok(match s {
        "direct-primary" => CitationKind::DirectPrimary,
        "archival" => CitationKind::Archival,
        "secondary" => CitationKind::Secondary,
        "quote-attribution" => CitationKind::QuoteAttribution,
        "data-source" => CitationKind::DataSource,
        other => bail!("unknown citation kind {other:?}"),
    })
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut local = Local::open(data_dir(&cli))?;

    match cli.cmd {
        Cmd::Bill(args) => bill::run(args, &local.dir).await?,
        Cmd::Identity {
            cmd: IdentityCmd::Init { name, kind },
        } => {
            let st = identity_store(&local.dir);
            if st.exists() {
                return Err(anyhow!(
                    "an identity already exists in {}",
                    local.dir.display()
                ));
            }
            let kind = match kind {
                Kind::Reporter => IdentityKind::Reporter,
                Kind::Outlet => IdentityKind::Outlet,
                Kind::Institution => IdentityKind::Institution,
            };
            let id = Identity::create(&name, kind, now_millis())?;
            st.save(&id)?;
            // Store the document so bundles can carry it (`bundle export --with`).
            local.store.put(&id.document().canonical_bytes()?).await?;
            local.ingest(id.document())?;
            print_identity(&id);
        }
        Cmd::Identity {
            cmd: IdentityCmd::Show,
        } => print_identity(&load_identity(&local.dir)?),
        Cmd::Identity {
            cmd: IdentityCmd::Export,
        } => {
            let id = load_identity(&local.dir)?;
            println!("{}", String::from_utf8(id.document().canonical_bytes()?)?);
        }
        Cmd::Publish {
            file,
            title,
            language,
            edits,
            reason,
            note,
            kind,
            document,
            document_type,
            official_ref,
            document_mime,
            no_generated_content,
            cite,
        } => {
            if !no_generated_content {
                return Err(anyhow!(
                    "publishing requires --no-generated-content: Daylight publishes no \
                     AI-generated text, images, audio or video (ADR-0015)"
                ));
            }
            let author = load_identity(&local.dir)?;
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("read {}", file.display()))?;
            let (title, body) = split_title(&text, title)?;
            let edit = match (edits, reason) {
                (Some(h), Some(r)) => Some((parse_ref(&h)?, reason_of(r), note)),
                (Some(_), None) => return Err(anyhow!("--edits requires --reason")),
                (None, _) => None,
            };
            let citations = local.citations(&cite).await?;
            let mut media = Vec::new();
            let kind = match kind {
                KindArg::Article => {
                    if document.is_some() || document_type.is_some() || official_ref.is_some() {
                        bail!("--document, --document-type and --official-ref need --kind primary-source");
                    }
                    PublicationKind::Article
                }
                KindArg::PrimarySource => {
                    let doc = document.ok_or_else(|| {
                        anyhow!("--kind primary-source requires --document <file>")
                    })?;
                    let document_type = document_type.ok_or_else(|| {
                        anyhow!("--kind primary-source requires --document-type <type>")
                    })?;
                    let bytes =
                        std::fs::read(&doc).with_context(|| format!("read {}", doc.display()))?;
                    media.push(MediaInput {
                        apple_credential: None,
                        attest: None,
                        reference: None,
                        bytes,
                        mime: document_mime,
                        role: MediaRole::Primary,
                        caption: Some(
                            doc.file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        ),
                        c2pa_manifest: None,
                    });
                    PublicationKind::PrimarySource {
                        document_type,
                        official_reference: official_ref,
                    }
                }
            };
            let req = PublishRequest {
                authorship: Some(daylight_protocol::AuthorshipDeclaration::v1()),
                title,
                summary: None,
                body_markdown: body,
                language,
                media,
                citations,
                co_bylines: vec![],
                edit,
                tip_split: None,
                kind,
            };
            let p = publish(&local.store, &author, req, now_millis()).await?;
            local.ingest(&p.record)?;
            println!("published {}", p.content.hash);
            println!("thread    {}", p.thread_root);
            if let Some(e) = &p.record.record.edit {
                println!("supersedes {}", e.previous.hash);
            }
        }
        Cmd::Get { hash } => {
            let bytes = fetch_verified(&local.store, &parse_ref(&hash)?).await?;
            let parsed = daylight_publish::signed::parse_any(&bytes)?;
            println!("{}", serde_json::to_string_pretty(&parsed.raw)?);
        }
        Cmd::Verify { hash } => {
            let f = fetch(&local.store, &parse_ref(&hash)?).await?;
            let report = verify_with(
                &local.store,
                &f,
                &NoC2paVerifier,
                IdentityEvidence::default(),
                Some(&local.index),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Cmd::Score { hash } => {
            let f = fetch(&local.store, &parse_ref(&hash)?).await?;
            let report = verify_with(
                &local.store,
                &f,
                &NoC2paVerifier,
                IdentityEvidence::default(),
                Some(&local.index),
            )
            .await?;
            print_score(&daylight_score::compute(&report));
        }
        Cmd::History { hash } => {
            let f = fetch(&local.store, &parse_ref(&hash)?).await?;
            for v in history(&local.store, &f).await? {
                print_version(&v);
            }
        }
        Cmd::Versions { hash } => {
            let f = fetch(&local.store, &parse_ref(&hash)?).await?;
            let mut all = history(&local.store, &f).await?;
            all.reverse();
            let mut cur = f.content.clone();
            let mut hops = 0;
            while let Some(next) = superseded_by(&local.store, &cur).await? {
                hops += 1;
                if hops > daylight_publish::MAX_CHAIN_HOPS {
                    bail!("supersedes chain too long or cyclic");
                }
                let n = fetch(&local.store, &next).await?;
                cur = n.content.clone();
                all.push(n);
            }
            for v in &all {
                print_version(v);
            }
        }
        Cmd::Challenge {
            hash,
            quote,
            basis,
            claim_index,
            cite,
        } => {
            let me = load_identity(&local.dir)?;
            let citations = local.citations(&cite).await?;
            let c = file_challenge(
                &local.store,
                &me,
                ChallengeInput {
                    publication: parse_ref(&hash)?,
                    claim_index,
                    quote,
                    basis,
                    citations,
                    filed_at: now_millis(),
                },
            )
            .await?;
            local.ingest(&c.record)?;
            println!("challenge {}", c.content.hash);
        }
        Cmd::Respond {
            hash,
            accept,
            dispute,
            acknowledge,
            cite,
        } => {
            let me = load_identity(&local.dir)?;
            let disposition = match (accept, dispute, acknowledge) {
                (Some(correction), _, _) => Disposition::Accepted {
                    correction: parse_ref(&correction)?,
                },
                (_, Some(basis), _) => Disposition::Disputed {
                    basis,
                    citations: local.citations(&cite).await?,
                },
                (_, _, true) => Disposition::Acknowledged,
                _ => {
                    bail!("respond needs one of --accept <hash>, --dispute <basis>, --acknowledge")
                }
            };
            let r = respond(
                &local.store,
                &me,
                ResponseInput {
                    challenge: parse_ref(&hash)?,
                    disposition,
                    responded_at: now_millis(),
                },
            )
            .await?;
            local.ingest(&r.record)?;
            println!("response {}", r.content.hash);
        }
        Cmd::Forecast {
            statement,
            resolves_at,
            source_url,
            source_institution,
            source_description,
            resolver,
            confidence_bps,
            publication,
        } => {
            let me = load_identity(&local.dir)?;
            let resolution_source = match (source_url, source_institution, source_description) {
                (Some(url), _, _) => ResolutionSource::Url { url },
                (_, Some(id), _) => ResolutionSource::Institution {
                    identity: parse_identity(&id)?,
                },
                (_, _, Some(description)) => ResolutionSource::Described { description },
                _ => bail!(
                    "forecast needs one of --source-url, --source-institution, --source-description"
                ),
            };
            let f = make_forecast(
                &local.store,
                &me,
                ForecastInput {
                    publication: publication.as_deref().map(parse_ref).transpose()?,
                    statement,
                    resolves_at,
                    resolution_source,
                    resolver: resolver.as_deref().map(parse_identity).transpose()?,
                    confidence_bps,
                    made_at: now_millis(),
                },
            )
            .await?;
            local.ingest(&f.record)?;
            println!("forecast {}", f.content.hash);
        }
        Cmd::Resolve {
            hash,
            outcome,
            cite,
        } => {
            let me = load_identity(&local.dir)?;
            let evidence = local.citations(&cite).await?;
            let r = resolve_forecast(
                &local.store,
                &me,
                ResolutionInput {
                    forecast: parse_ref(&hash)?,
                    outcome: match outcome {
                        OutcomeArg::True => Outcome::True,
                        OutcomeArg::False => Outcome::False,
                        OutcomeArg::Ambiguous => Outcome::Ambiguous,
                        OutcomeArg::Void => Outcome::Void,
                    },
                    evidence,
                    resolved_at: now_millis(),
                },
            )
            .await?;
            local.ingest(&r.record)?;
            println!("resolution {}", r.content.hash);
        }
        Cmd::Record { identity } => {
            let tr = local.index.track_record(&parse_identity(&identity)?);
            println!("{}", serde_json::to_string_pretty(&tr)?);
        }
        Cmd::Coverage { hash } => {
            for e in local.index.coverage(&parse_hash(&hash)?) {
                let p = &e.record.record;
                println!(
                    "{}  {}  {}  by {}",
                    e.hash, p.published_at, p.title, p.author
                );
            }
        }
        Cmd::Ingest { file } => {
            let bytes = std::fs::read(&file).with_context(|| format!("read {}", file.display()))?;
            // Records are public; keep the canonical bytes in the store
            // too so verification by hash works locally, whatever the
            // whitespace of the file (`daylight get` pretty-prints).
            let parsed = daylight_publish::signed::parse_any(&bytes)?;
            let canonical = daylight_protocol::canonical::canonicalize_value(&parsed.raw)?;
            let r = local.store.put(&canonical).await?;
            let i = local.index.ingest_value(parsed.raw)?;
            println!(
                "ingested {:?} {} by {}{}",
                i.kind,
                r.hash,
                i.signer,
                if i.fresh { "" } else { " (already held)" }
            );
        }
        Cmd::Bundle {
            cmd: BundleCmd::Export { hash, output, with },
        } => {
            let extra: Vec<ContentRef> =
                with.iter().map(|h| parse_ref(h)).collect::<Result<_>>()?;
            let b = export_bundle(&local.store, &parse_ref(&hash)?, &extra).await?;
            let bytes = b.to_json()?;
            std::fs::write(&output, &bytes)
                .with_context(|| format!("write {}", output.display()))?;
            println!(
                "bundle {}  {} records  {} blobs  {} bytes  → {}",
                b.root,
                b.records.len(),
                b.blobs.len(),
                bytes.len(),
                output.display()
            );
        }
        Cmd::Bundle {
            cmd: BundleCmd::Verify { file },
        } => {
            let bytes = std::fs::read(&file).with_context(|| format!("read {}", file.display()))?;
            let report = verify_bundle(&bytes)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            eprintln!(
                "{}: root {} · {}",
                if report.ok { "ok" } else { "FAILED" },
                report.root,
                score_line(&report.score)
            );
            if !report.ok {
                std::process::exit(1);
            }
        }
    }
    Ok(())
}

fn print_identity(id: &Identity) {
    let r = id.reference();
    let d = &id.document().record;
    println!("id            {}", r.id);
    println!("fingerprint   {}", r.fingerprint);
    println!("address       {}", r.four_word_address);
    println!("name          {}", d.display_name);
    println!("kind          {:?}", d.kind);
}

fn print_score(s: &daylight_protocol::Score) {
    println!("{}", score_line(s));
}

fn score_line(s: &daylight_protocol::Score) -> String {
    format!(
        "{} / 100 · capture {}, storage {}, identity {}, edits {}, citations {}",
        s.aggregate(),
        s.capture,
        s.storage,
        s.identity,
        s.edits,
        s.citations
    )
}

fn print_version(v: &daylight_publish::Fetched) {
    let p = &v.record.record;
    let what = match &p.edit {
        Some(e) => format!("{:?}: {}", e.reason, e.note),
        None => "first publication".into(),
    };
    println!(
        "{}  {}  {}  {}",
        v.content.hash, p.published_at, p.title, what
    );
}

fn split_title(text: &str, title: Option<String>) -> Result<(String, String)> {
    if let Some(t) = title {
        return Ok((t, text.to_string()));
    }
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("").trim();
    if let Some(t) = first.strip_prefix("# ") {
        let body: String = lines.collect::<Vec<_>>().join("\n");
        return Ok((t.trim().to_string(), body.trim_start().to_string()));
    }
    Err(anyhow!(
        "no `# Title` heading on the first line; pass --title"
    ))
}

fn reason_of(r: Reason) -> EditReason {
    match r {
        Reason::Correction => EditReason::Correction,
        Reason::Update => EditReason::Update,
        Reason::Retraction => EditReason::Retraction,
        Reason::Rollback => EditReason::Rollback,
        Reason::Style => EditReason::Style,
    }
}
