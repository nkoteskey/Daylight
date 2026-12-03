//! `daylight bill …` — the civic layer's command surface (ADR-0020).
//!
//! This file is the **only** place in the civic layer that talks to the
//! open web (Congress.gov API v3, congress.gov bill text, the House
//! Clerk, senate.gov, api.open.fec.gov). Everything it fetches is
//! hashed, stored through `daylight-storage`, and carries its source
//! URL, so downstream consumers read the pinned record, never the web
//! (open owner question, Conflict 19).
//!
//! - `daylight bill sync [--congress 119] [--limit 25]` (the scheduled fetcher, `bill_sync`)
//! - `daylight bill fetch 119 hr 1 [--with-text] [--sign] [--out r.json]`
//! - `daylight bill alerts --next r.json [--prev old.json]`
//! - `daylight bill count --record r.json --district TX-19 --stances s.json --attestations a.json --trusted-issuer <id>…`
//! - `daylight bill score --record r.json`
//! - `daylight bill votes --url <roll-call XML> [--lis-crosswalk map.json]`
//! - `daylight bill fec --bioguide A000375 --name Arrington --state TX --district 19`
//! - `daylight bill presskit --record r.json [--counts c.json] [--ledger l.json] [--out kit.md]`

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use clap::{Args, Subcommand};
use daylight_civic::alerts::detect_alerts;
use daylight_civic::bill::{BillId, BillRecord, BillType, BillVersion};
use daylight_civic::congress::{
    html_to_text, parse_actions, parse_amendments, parse_bill_detail, parse_cosponsors,
    parse_text_versions, Endpoints,
};
use daylight_civic::constituent::{
    count_district, CountPolicy, DistrictAttestation, DistrictCount, DistrictId, Stance,
};
use daylight_civic::funding::{
    crosswalk, fec_search_url, fec_totals_url, parse_fec_candidate_search, parse_fec_totals,
};
use daylight_civic::press_kit::press_kit;
use daylight_civic::response::LedgerRow;
use daylight_civic::score::{compute_bill_score, pillar_facts, BillScoreInputs};
use daylight_civic::votes::{parse_roll_call, to_vote_records};
use daylight_identity::now_millis;
use daylight_protocol::{IdentityId, SignedRecord};
use daylight_storage::{ContentStore, DevFsStore};

/// `daylight bill` arguments.
#[derive(Debug, Args)]
pub struct BillArgs {
    #[command(subcommand)]
    cmd: BillCmd,
}

#[derive(Debug, Subcommand)]
enum BillCmd {
    /// The scheduled civic fetcher: keep the newest bills (by latest
    /// official action) fetched, stored and signed by the Daylight Civic
    /// identity. Meant to run on a timer (`scripts/civic-sync/`).
    Sync(crate::bill_sync::SyncArgs),
    /// Fetch a bill from Congress.gov (detail, cosponsors, actions,
    /// amendments, text versions) and print the `BillRecord` as JSON.
    Fetch(FetchArgs),
    /// Compare two fetched records and print the early-warning alerts.
    Alerts(AlertsArgs),
    /// Count verified constituents for a bill + district from signed
    /// stances and district attestations (ML-DSA-65 verified).
    Count(CountArgs),
    /// Compute the bill Daylight Score for a fetched record.
    Score(ScoreArgs),
    /// Fetch and parse a House Clerk or Senate roll-call XML into vote
    /// records (how they voted).
    Votes(VotesArgs),
    /// Link a member to their FEC candidate record and print the cycle
    /// totals as one-number-one-source figures.
    Fec(FecArgs),
    /// Write the sourced story packet (Markdown + citations) for local
    /// reporters from a record, counts, and ledger rows.
    Presskit(PresskitArgs),
}

#[derive(Debug, Args)]
struct FetchArgs {
    /// Congress number, e.g. 119.
    congress: u16,
    /// Bill type: hr, s, hjres, sjres, hconres, sconres, hres, sres.
    bill_type: String,
    /// Bill number.
    number: u32,
    /// Congress.gov API key. Falls back to `$CONGRESS_GOV_API_KEY`.
    #[arg(long, env = "CONGRESS_GOV_API_KEY", hide_env_values = true)]
    api_key: String,
    /// Also fetch each version's formatted text, hash it, and store the
    /// bytes in the local content store.
    #[arg(long)]
    with_text: bool,
    /// Sign each fetched version with the local identity.
    #[arg(long)]
    sign: bool,
    /// Write the record here instead of stdout.
    #[arg(long, value_name = "PATH")]
    out: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct AlertsArgs {
    /// Previously fetched record (omit on first sighting).
    #[arg(long, value_name = "PATH")]
    prev: Option<PathBuf>,
    /// Freshly fetched record.
    #[arg(long, value_name = "PATH")]
    next: PathBuf,
}

#[derive(Debug, Args)]
struct CountArgs {
    #[arg(long, value_name = "PATH")]
    record: PathBuf,
    /// District, e.g. `TX-19` or `VT` (statewide).
    #[arg(long)]
    district: String,
    /// JSON array of `SignedRecord<Stance>`.
    #[arg(long, value_name = "PATH")]
    stances: PathBuf,
    /// JSON array of `SignedRecord<DistrictAttestation>`.
    #[arg(long, value_name = "PATH")]
    attestations: PathBuf,
    /// Issuer identity ids (64-hex) whose attestations count. Repeatable.
    #[arg(long = "trusted-issuer", value_name = "IDENTITY_ID")]
    trusted_issuers: Vec<String>,
}

#[derive(Debug, Args)]
struct ScoreArgs {
    #[arg(long, value_name = "PATH")]
    record: PathBuf,
}

#[derive(Debug, Args)]
struct VotesArgs {
    /// Roll-call XML URL (clerk.house.gov/evs/… or senate.gov/…/roll_call_votes/…).
    #[arg(long)]
    url: String,
    /// JSON object mapping Senate LIS ids to bioguide ids (Senate only).
    #[arg(long, value_name = "PATH")]
    lis_crosswalk: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct FecArgs {
    #[arg(long)]
    bioguide: String,
    /// Name as the FEC lists it (`Arrington, Jodey` or just `Arrington`).
    #[arg(long)]
    name: String,
    #[arg(long)]
    state: String,
    /// House district; omit for senators.
    #[arg(long)]
    district: Option<u8>,
    #[arg(long, default_value_t = 2026)]
    cycle: u16,
    /// FEC API key. Falls back to `$FEC_API_KEY`, then `DEMO_KEY`.
    #[arg(
        long,
        env = "FEC_API_KEY",
        hide_env_values = true,
        default_value = "DEMO_KEY"
    )]
    api_key: String,
}

#[derive(Debug, Args)]
struct PresskitArgs {
    #[arg(long, value_name = "PATH")]
    record: PathBuf,
    /// JSON array of `DistrictCount`.
    #[arg(long, value_name = "PATH")]
    counts: Option<PathBuf>,
    /// JSON array of `LedgerRow`.
    #[arg(long, value_name = "PATH")]
    ledger: Option<PathBuf>,
    /// Write the Markdown draft here (default: stdout). Publish it with
    /// `daylight publish <PATH> --no-generated-content --cite …`.
    #[arg(long, value_name = "PATH")]
    out: Option<PathBuf>,
}

/// Run a `daylight bill` subcommand against `data_dir`.
pub async fn run(args: BillArgs, data_dir: &Path) -> Result<()> {
    match args.cmd {
        BillCmd::Sync(a) => crate::bill_sync::run(a, data_dir).await,
        BillCmd::Fetch(a) => fetch(a, data_dir).await,
        BillCmd::Alerts(a) => alerts(a),
        BillCmd::Count(a) => count(a),
        BillCmd::Score(a) => score(a),
        BillCmd::Votes(a) => votes(a).await,
        BillCmd::Fec(a) => fec(a).await,
        BillCmd::Presskit(a) => presskit(a),
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = std::fs::read(path).with_context(|| format!("read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("parse {}", path.display()))
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn http_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("daylight-cli (civic layer; https://github.com/nkoteskey/daylight)")
        .build()?)
}

async fn get(http: &reqwest::Client, url: &str) -> Result<String> {
    let resp = http
        .get(url)
        .send()
        .await
        .with_context(|| format!("GET {url}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .await
        .with_context(|| format!("GET {url}: read body"))?;
    if !status.is_success() {
        return Err(anyhow!(
            "GET {url}: status {status}: {}",
            body.chars().take(300).collect::<String>()
        ));
    }
    Ok(body)
}

async fn fetch(a: FetchArgs, data_dir: &Path) -> Result<()> {
    let bill_type = BillType::parse(&a.bill_type)
        .ok_or_else(|| anyhow!("unknown bill type {:?}", a.bill_type))?;
    let id = BillId::new(a.congress, bill_type, a.number);
    let ep = Endpoints::for_bill(&id);
    let key = |u: &str| format!("{u}&api_key={}", a.api_key);
    let http = http_client()?;

    let now = now_millis();
    let mut record: BillRecord = parse_bill_detail(&get(&http, &key(&ep.detail)).await?, now)?;
    record.cosponsors = parse_cosponsors(&get(&http, &key(&ep.cosponsors)).await?)?;
    record.actions = parse_actions(&id, &get(&http, &key(&ep.actions)).await?)?;
    record.amendments = parse_amendments(&get(&http, &key(&ep.amendments)).await?)?;
    let refs = parse_text_versions(&get(&http, &key(&ep.text)).await?)?;

    if a.with_text {
        let store = DevFsStore::open(data_dir.join("store"))?;
        let identity = if a.sign {
            Some(crate::load_identity(data_dir)?)
        } else {
            None
        };
        for r in &refs {
            let Some(url) = &r.formatted_text_url else {
                continue;
            };
            let html = get(&http, url).await?;
            let mut v = BillVersion::new(
                r.label.clone(),
                r.code.clone(),
                r.date,
                html_to_text(&html),
                url.clone(),
                now_millis(),
            );
            v.content = Some(store.put(v.text.as_bytes()).await?);
            if let Some(identity) = &identity {
                let signed = identity.sign(&BillVersion::context(), v.record(identity.id()))?;
                v.attach_signature(signed)?;
            }
            record.versions.push(v);
        }
    }

    match a.out {
        Some(path) => {
            std::fs::write(&path, serde_json::to_string_pretty(&record)?)
                .with_context(|| format!("write {}", path.display()))?;
            eprintln!(
                "{}: {} actions, {} amendments, {} versions{} → {}",
                record.id,
                record.actions.len(),
                record.amendments.len(),
                record.versions.len(),
                if a.with_text {
                    " (text hashed + stored)"
                } else {
                    ""
                },
                path.display()
            );
            Ok(())
        }
        None => print_json(&record),
    }
}

fn alerts(a: AlertsArgs) -> Result<()> {
    let prev: Option<BillRecord> = match &a.prev {
        Some(p) => Some(read_json(p)?),
        None => None,
    };
    let next: BillRecord = read_json(&a.next)?;
    print_json(&detect_alerts(prev.as_ref(), &next))
}

fn count(a: CountArgs) -> Result<()> {
    let record: BillRecord = read_json(&a.record)?;
    let district =
        DistrictId::parse(&a.district).ok_or_else(|| anyhow!("bad district {:?}", a.district))?;
    let stances: Vec<SignedRecord<Stance>> = read_json(&a.stances)?;
    let attestations: Vec<SignedRecord<DistrictAttestation>> = read_json(&a.attestations)?;
    let trusted_issuers = a
        .trusted_issuers
        .iter()
        .map(|s| IdentityId::from_hex(s.trim()).map_err(|_| anyhow!("bad identity id {s:?}")))
        .collect::<Result<Vec<_>>>()?;
    let policy = CountPolicy {
        trusted_issuers,
        now: now_millis(),
    };
    let c = count_district(record.id, &district, &stances, &attestations, &policy);
    eprintln!("{}", c.headline());
    print_json(&c)
}

fn score(a: ScoreArgs) -> Result<()> {
    let record: BillRecord = read_json(&a.record)?;
    let inputs = BillScoreInputs {
        record: &record,
        funding_links: &[],
    };
    let s = compute_bill_score(&inputs);
    eprintln!(
        "{} / 100 · capture {}, storage {}, ident {}, edits {}, cite {}",
        s.aggregate(),
        s.capture,
        s.storage,
        s.identity,
        s.edits,
        s.citations
    );
    print_json(&serde_json::json!({ "score": s, "facts": pillar_facts(&inputs) }))
}

async fn votes(a: VotesArgs) -> Result<()> {
    let http = http_client()?;
    let xml = get(&http, &a.url).await?;
    let rc = parse_roll_call(&xml, &a.url)?;
    let lis: HashMap<String, String> = match &a.lis_crosswalk {
        Some(p) => read_json(p)?,
        None => HashMap::new(),
    };
    let (records, unresolved) = to_vote_records(&rc, &lis);
    let (yea, nay, present, nv) = rc.tally();
    eprintln!(
        "{:?} roll call {} on {}: {} — yea {yea}, nay {nay}, present {present}, not voting {nv}; {} vote records, {unresolved} unresolved",
        rc.chamber,
        rc.number,
        rc.date,
        rc.question,
        records.len()
    );
    print_json(
        &serde_json::json!({ "roll_call": rc, "vote_records": records, "unresolved": unresolved }),
    )
}

async fn fec(a: FecArgs) -> Result<()> {
    let http = http_client()?;
    let office = if a.district.is_some() { 'H' } else { 'S' };
    let search = get(
        &http,
        &format!(
            "{}&api_key={}",
            fec_search_url(&a.name, office, &a.state),
            a.api_key
        ),
    )
    .await?;
    let candidates = parse_fec_candidate_search(&search)?;
    let Some(link) = crosswalk(
        &a.bioguide,
        &a.state,
        a.district,
        office,
        &candidates,
        a.cycle,
    ) else {
        return Err(anyhow!(
            "no unambiguous FEC candidate for {} {} {:?} among {} search results; refusing to guess",
            a.name,
            a.state,
            a.district,
            candidates.len()
        ));
    };
    let totals = get(
        &http,
        &format!(
            "{}&api_key={}",
            fec_totals_url(&link.fec_candidate_id, a.cycle),
            a.api_key
        ),
    )
    .await?;
    let today = chrono_date_today();
    let figures = parse_fec_totals(&totals, &a.bioguide, &link.fec_candidate_id, today)?;
    eprintln!(
        "{} → {} ({} figures, {} cycle)",
        a.bioguide,
        link.fec_candidate_id,
        figures.len(),
        a.cycle
    );
    print_json(&serde_json::json!({ "link": link, "figures": figures }))
}

fn chrono_date_today() -> chrono::NaiveDate {
    chrono::DateTime::from_timestamp_millis(now_millis() as i64)
        .map(|d| d.date_naive())
        .unwrap_or_default()
}

fn presskit(a: PresskitArgs) -> Result<()> {
    let record: BillRecord = read_json(&a.record)?;
    let counts: Vec<DistrictCount> = match &a.counts {
        Some(p) => read_json(p)?,
        None => vec![],
    };
    let ledger: Vec<LedgerRow> = match &a.ledger {
        Some(p) => read_json(p)?,
        None => vec![],
    };
    let alerts = detect_alerts(None, &record);
    let kit = press_kit(&record, &counts, &ledger, &alerts);
    if !kit.violations.is_empty() {
        eprintln!(
            "hostile-reader violations in generated copy: {:?}",
            kit.violations
        );
    }
    match a.out {
        Some(path) => {
            std::fs::write(&path, &kit.markdown)
                .with_context(|| format!("write {}", path.display()))?;
            let cites = path.with_extension("citations.json");
            std::fs::write(&cites, serde_json::to_string_pretty(&kit.citations)?)
                .with_context(|| format!("write {}", cites.display()))?;
            eprintln!(
                "{} ({} citations → {}). Publish with: daylight publish {} --no-generated-content",
                path.display(),
                kit.citations.len(),
                cites.display(),
                path.display()
            );
            Ok(())
        }
        None => {
            println!("{}", kit.markdown);
            Ok(())
        }
    }
}
