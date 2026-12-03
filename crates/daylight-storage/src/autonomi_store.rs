//! # The Autonomi backend
//!
//! [`AutonomiStore`] implements [`ContentStore`] and [`PointerIndex`] over
//! the real network through the `autonomi` client crate (pinned exactly in
//! `Cargo.toml`). It is compiled only with the `autonomi` cargo feature;
//! the default workspace build never links the libp2p / EVM stack.
//!
//! ## What each backend actually guarantees
//!
//! | Property | `DevFsStore` | `AutonomiStore` |
//! |---|---|---|
//! | Durability | one directory on one disk | permanent, paid once, replicated by the network's close group |
//! | Address | `blake3(bytes)` hex | the network's XorName hex — **not** `blake3(bytes)` |
//! | Integrity | only what [`fetch_verified`] checks | the same — plus the network's own self-encryption checks |
//! | Cost of `put` | free | a real token payment from the caller's wallet, every time |
//! | Cost of `get` | free | free; no identity, wallet or funds needed |
//! | Pointer `set` | free local file | one small paid chunk (the `ContentRef` JSON) + a free owner-signed Pointer update |
//! | Pointer owner | nobody | a BLS key; only its holder can move the pointer, anyone with the public key can read it |
//! | Replication depth | unknowable | a lower bound, see [`AutonomiStore::replication_depth`] |
//! | Availability | whenever the disk is | whenever the network is; connect takes seconds |
//!
//! Both keep ADR-0005's contract: every byte passes through this crate's
//! traits, `ContentRef.hash` is BLAKE3 of the bytes, `ContentRef.address`
//! is wherever the backend put them.
//!
//! ## API mapping
//!
//! | Trait call | Client call(s) |
//! |---|---|
//! | `ContentStore::put` | `Client::data_put_public(bytes, PaymentOption)` → `DataAddress` (self-encrypted; the address is the data-map chunk's XorName) |
//! | `ContentStore::get` | `Client::data_get_public(&DataAddress)` |
//! | `PointerIndex::set` | `Client::chunk_put(Chunk(JSON(ContentRef)))` then `Client::pointer_create` (first time, paid) or `Client::pointer_update_from` (free) on the key derived for `namespace/key` |
//! | `PointerIndex::get` | `Client::pointer_get(PointerAddress(derived pubkey))` → `PointerTarget::ChunkAddress` → `Client::chunk_get` → JSON → `ContentRef` |
//! | `replication_depth` | `Network::get_record_and_holders(addr, Quorum::All)` → number of holders that answered |
//!
//! Scratchpads were considered for the pointer index and rejected: a
//! Scratchpad's payload is encrypted to the owner key, so a reader would
//! need the *secret* to resolve a pointer. Daylight's pointers (an
//! identity's latest document, an article thread's head) must be readable
//! by anyone, so the index is Pointer → immutable chunk holding the
//! `ContentRef` JSON.
//!
//! ## Pointer keys
//!
//! Autonomi Pointers are BLS-signed and live at the owner's public key, one
//! Pointer per key. Daylight's identity key is ML-DSA-65 (ADR-0002), so the
//! pointer owner is a **separate BLS key**, supplied by the caller as a
//! [`PointerOwnerKey`]: either the secret (writer) or only the public key
//! (reader). For every `namespace/key` a child key is derived with
//! `derive_child(blake3::derive_key("…pointer index v1", len(ns) ‖ ns ‖ "/" ‖ key))`;
//! the same derivation on the public key gives the address a reader needs.
//! Nothing about the ML-DSA identity is involved; binding the BLS owner key
//! to a Daylight identity is a record-level concern (an `IdentityDocument`
//! field), not this crate's.
//!
//! ## Payment
//!
//! Writes need a [`Payer`]. The only production payer is [`WalletPayer`],
//! an EVM wallet holding the network's token plus gas; tests stub the trait.
//! A store built without a payer is read-only and every write returns
//! [`StorageError::Backend`] saying so. Every `put` and the first `set` of
//! each pointer is a paid mainnet store (ADR-0005: a per-record economic
//! decision, never a high-frequency shadow write).
//!
//! ## Seams
//!
//! - `replication_depth` is a lower bound from one read, not a pin count;
//!   the client exposes no "how many nodes hold this" query. Storage pillar
//!   seam S-6 in `docs/ARCHITECTURE.md` §7 stays open until it does.
//! - Small writes: the client's self-encryption needs at least three bytes;
//!   `put` of fewer bytes fails at the backend.
//! - The live test (`tests/autonomi_live.rs`) is `#[ignore]`d; nothing
//!   network-facing here is exercised by CI.
//!
//! ## Live testing
//!
//! ```text
//! DAYLIGHT_AUTONOMI_PEERS=/ip4/127.0.0.1/udp/<port>/quic-v1 \
//! DAYLIGHT_AUTONOMI_WALLET_KEY=0x… \
//! cargo test -p daylight-storage --features autonomi --test autonomi_live -- --ignored
//! ```
//!
//! On a local network the EVM side is picked up the way the client itself
//! does it (`EVM_NETWORK` / `RPC_URL` / `PAYMENT_TOKEN_ADDRESS` /
//! `DATA_PAYMENTS_ADDRESS`, or the `evm_testnet_data.csv` a local testnet
//! writes); with none of those the store still connects and reads.

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use async_trait::async_trait;
use autonomi::chunk::{Chunk, ChunkAddress};
use autonomi::client::payment::PaymentOption;
use autonomi::client::GetError;
use autonomi::data::DataAddress;
use autonomi::networking::{NetworkAddress, Quorum};
use autonomi::pointer::{PointerAddress, PointerError, PointerTarget};
use autonomi::{
    Bytes, Client, Multiaddr, Network as EvmNetwork, PublicKey, SecretKey, Wallet, XorName,
};
use daylight_protocol::{AutonomiAddress, ContentHash, ContentRef};
use zeroize::Zeroizing;

use crate::{ContentStore, PointerIndex, Result, StorageError};

/// Domain-separation context for deriving a per-pointer child key from
/// the owner key. Changing it moves every pointer; it is part of the
/// on-network layout.
const POINTER_INDEX_CONTEXT: &str = "daylight-storage autonomi pointer index v1";

/// Domain-separation context for turning a caller-supplied 32-byte seed
/// into a BLS owner secret key.
const POINTER_OWNER_SEED_CONTEXT: &str = "daylight-storage autonomi pointer owner v1";

/// The fixed parent for seed-derived owner keys: scalar `0x0101…01`, which
/// is below the BLS12-381 group order and therefore always decodes (pinned
/// by `base_key_decodes`). The child is `hash_to_scalar(index) · parent`,
/// so the seed is the only secret material. The fallback only keeps the
/// function total; it is unreachable.
fn base_secret_key() -> SecretKey {
    SecretKey::from_bytes([1u8; 32]).unwrap_or_else(|_| SecretKey::random())
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

/// Which Autonomi network to join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutonomiNetwork {
    /// Production network, Arbitrum One payments.
    Mainnet,
    /// The public alpha network (Arbitrum Sepolia test payments).
    Alpha,
    /// A local network reached through the given bootstrap multiaddrs. An
    /// empty list means "use the local bootstrap cache" (what `ant` and
    /// `Client::init_local` do).
    Local(Vec<String>),
}

impl AutonomiNetwork {
    /// True for the local variant (test networks, free tokens).
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local(_))
    }
}

impl fmt::Display for AutonomiNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mainnet => f.write_str("mainnet"),
            Self::Alpha => f.write_str("alpha"),
            Self::Local(peers) if peers.is_empty() => f.write_str("local"),
            Self::Local(peers) => write!(f, "local:{}", peers.join(",")),
        }
    }
}

/// Parse failure for [`AutonomiNetwork`] / [`AutonomiConfig`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("autonomi config: {0}")]
pub struct ConfigError(String);

impl FromStr for AutonomiNetwork {
    type Err = ConfigError;

    /// `mainnet` | `alpha` | `local` | `local:<multiaddr>[,<multiaddr>…]`.
    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let s = s.trim();
        match s.to_ascii_lowercase().as_str() {
            "mainnet" | "main" | "" => Ok(Self::Mainnet),
            "alpha" | "alphanet" => Ok(Self::Alpha),
            "local" => Ok(Self::Local(Vec::new())),
            lower if lower.starts_with("local:") => {
                Ok(Self::Local(split_peers(&s["local:".len()..])?))
            }
            other => Err(ConfigError(format!(
                "unknown network {other:?} (expected mainnet | alpha | local[:<multiaddrs>])"
            ))),
        }
    }
}

/// Split a comma/whitespace separated multiaddr list and check each
/// entry parses. Returns them as strings so config stays plain data.
fn split_peers(s: &str) -> std::result::Result<Vec<String>, ConfigError> {
    s.split(|c: char| c == ',' || c.is_whitespace())
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            Multiaddr::from_str(p)
                .map(|_| p.to_string())
                .map_err(|e| ConfigError(format!("bad multiaddr {p:?}: {e}")))
        })
        .collect()
}

/// How to reach the network and (optionally) who pays for writes.
#[derive(Clone)]
pub struct AutonomiConfig {
    /// Network to join.
    pub network: AutonomiNetwork,
    /// Hex EVM private key (with or without `0x`) of the wallet that pays
    /// for writes. `None` = read-only store. Zeroized on drop and never
    /// printed.
    pub wallet_private_key: Option<Zeroizing<String>>,
}

impl fmt::Debug for AutonomiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutonomiConfig")
            .field("network", &self.network)
            .field(
                "wallet_private_key",
                &self.wallet_private_key.as_ref().map(|_| "<redacted>"),
            )
            .finish()
    }
}

impl AutonomiConfig {
    /// Read-only mainnet.
    pub fn mainnet() -> Self {
        Self {
            network: AutonomiNetwork::Mainnet,
            wallet_private_key: None,
        }
    }

    /// Attach a paying wallet.
    pub fn with_wallet_private_key(mut self, key: impl Into<String>) -> Self {
        self.wallet_private_key = Some(Zeroizing::new(key.into()));
        self
    }

    /// Build from the three raw values the environment supplies —
    /// `DAYLIGHT_AUTONOMI_NETWORK`, `DAYLIGHT_AUTONOMI_PEERS`,
    /// `DAYLIGHT_AUTONOMI_WALLET_KEY`. Pure, so it is unit-testable.
    ///
    /// Peers, when present, force [`AutonomiNetwork::Local`] with those
    /// peers (they override a `network` of `mainnet`/`alpha`, which would
    /// be a contradiction). Missing network = mainnet.
    pub fn from_values(
        network: Option<&str>,
        peers: Option<&str>,
        wallet_private_key: Option<String>,
    ) -> std::result::Result<Self, ConfigError> {
        let mut net = AutonomiNetwork::from_str(network.unwrap_or("mainnet"))?;
        if let Some(p) = peers.map(str::trim).filter(|p| !p.is_empty()) {
            let listed = split_peers(p)?;
            net = match net {
                AutonomiNetwork::Local(mut existing) => {
                    existing.extend(listed);
                    AutonomiNetwork::Local(existing)
                }
                _ => AutonomiNetwork::Local(listed),
            };
        }
        let wallet_private_key = wallet_private_key
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .map(Zeroizing::new);
        Ok(Self {
            network: net,
            wallet_private_key,
        })
    }

    /// [`Self::from_values`] over the process environment.
    pub fn from_env() -> std::result::Result<Self, ConfigError> {
        let network = std::env::var("DAYLIGHT_AUTONOMI_NETWORK").ok();
        let peers = std::env::var("DAYLIGHT_AUTONOMI_PEERS").ok();
        let key = std::env::var("DAYLIGHT_AUTONOMI_WALLET_KEY").ok();
        Self::from_values(network.as_deref(), peers.as_deref(), key)
    }

    /// True when a wallet key is configured (writes possible).
    pub fn can_pay(&self) -> bool {
        self.wallet_private_key.is_some()
    }
}

// ---------------------------------------------------------------------------
// Payment
// ---------------------------------------------------------------------------

/// Who pays for a write. Supplied by the caller; the store never holds a
/// key it was not given. Tests stub this.
pub trait Payer: Send + Sync {
    /// A payment option for one write. Called per write.
    fn payment_option(&self) -> PaymentOption;
    /// Human label for logs and errors — an address, never a key.
    fn label(&self) -> String;
}

/// A [`Payer`] backed by an EVM wallet that holds the network token and
/// gas. This is the only production payer.
pub struct WalletPayer {
    wallet: Wallet,
}

impl WalletPayer {
    /// From a hex private key (`0x` optional) on the given EVM network.
    pub fn from_private_key(evm: EvmNetwork, private_key: &str) -> Result<Self> {
        let key = private_key.trim();
        let key = key.strip_prefix("0x").unwrap_or(key);
        let wallet = Wallet::new_from_private_key(evm, key)
            .map_err(|e| StorageError::Backend(format!("wallet key: {e}")))?;
        Ok(Self { wallet })
    }

    /// A fresh random wallet with no funds. Useful for tests that need a
    /// payer shape but never reach the network.
    pub fn random(evm: EvmNetwork) -> Self {
        Self {
            wallet: Wallet::new_with_random_wallet(evm),
        }
    }

    /// Wrap an existing wallet.
    pub fn from_wallet(wallet: Wallet) -> Self {
        Self { wallet }
    }

    /// The wallet's EVM address (`0x…`).
    pub fn address(&self) -> String {
        format!("{:?}", self.wallet.address())
    }

    /// Token and gas balances as decimal strings in the chain's smallest
    /// units (atto-tokens, wei). A network call; both must be positive
    /// for a write to succeed.
    pub async fn balances(&self) -> Result<(String, String)> {
        let tokens = self
            .wallet
            .balance_of_tokens()
            .await
            .map_err(|e| StorageError::Backend(format!("token balance: {e}")))?;
        let gas = self
            .wallet
            .balance_of_gas_tokens()
            .await
            .map_err(|e| StorageError::Backend(format!("gas balance: {e}")))?;
        Ok((tokens.to_string(), gas.to_string()))
    }

    /// The underlying wallet.
    pub fn wallet(&self) -> &Wallet {
        &self.wallet
    }
}

impl Payer for WalletPayer {
    fn payment_option(&self) -> PaymentOption {
        PaymentOption::from(&self.wallet)
    }
    fn label(&self) -> String {
        self.address()
    }
}

// ---------------------------------------------------------------------------
// Pointer owner key
// ---------------------------------------------------------------------------

/// The BLS key that owns this store's pointers: the secret for a writer,
/// only the public key for a reader. See the module docs for why this is
/// not the ML-DSA identity key.
#[derive(Clone)]
pub enum PointerOwnerKey {
    /// Can create and move pointers.
    Secret(SecretKey),
    /// Can only resolve them.
    Public(PublicKey),
}

impl fmt::Debug for PointerOwnerKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "PointerOwnerKey({}, pk={})",
            match self {
                Self::Secret(_) => "secret",
                Self::Public(_) => "public",
            },
            self.public_key().to_hex()
        )
    }
}

impl PointerOwnerKey {
    /// A random owner key. Anything written under it is unreachable once
    /// the key is lost, so persist it.
    pub fn random() -> Self {
        Self::Secret(SecretKey::random())
    }

    /// Derive the owner secret deterministically from 32 seed bytes (for
    /// example a value unwrapped from the Daylight keystore). The seed is
    /// first domain-separated with `blake3::derive_key`, then mapped to a
    /// BLS scalar by the library's own `derive_child` hash-to-field (a raw
    /// 256-bit hash is a valid 255-bit scalar only about half the time, so
    /// it is never used directly). Same seed, same key, on every machine.
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let index = blake3::derive_key(POINTER_OWNER_SEED_CONTEXT, seed);
        Self::Secret(base_secret_key().derive_child(&index))
    }

    /// From a hex-encoded BLS secret key.
    pub fn from_secret_hex(hex: &str) -> Result<Self> {
        SecretKey::from_hex(hex.trim())
            .map(Self::Secret)
            .map_err(|e| StorageError::Backend(format!("pointer owner secret: {e}")))
    }

    /// Read-only, from a hex-encoded BLS public key.
    pub fn from_public_hex(hex: &str) -> Result<Self> {
        PublicKey::from_hex(hex.trim())
            .map(Self::Public)
            .map_err(|e| StorageError::Backend(format!("pointer owner public key: {e}")))
    }

    /// The owner public key — what a reader needs. Share this, not the seed.
    pub fn public_key(&self) -> PublicKey {
        match self {
            Self::Secret(sk) => sk.public_key(),
            Self::Public(pk) => *pk,
        }
    }

    /// Hex of [`Self::public_key`].
    pub fn public_hex(&self) -> String {
        self.public_key().to_hex()
    }

    /// True when this key can write.
    pub fn can_write(&self) -> bool {
        matches!(self, Self::Secret(_))
    }

    /// The derivation index for `namespace/key`: `blake3::derive_key` under
    /// the pointer-index context over `len(namespace) ‖ namespace ‖ "/" ‖
    /// key`. The length prefix makes the split unambiguous, so `a/b` + `c`
    /// and `a` + `b/c` are different pointers.
    pub fn derivation_index(namespace: &str, key: &str) -> [u8; 32] {
        let mut material = Vec::with_capacity(8 + namespace.len() + 1 + key.len());
        material.extend_from_slice(&(namespace.len() as u64).to_le_bytes());
        material.extend_from_slice(namespace.as_bytes());
        material.push(b'/');
        material.extend_from_slice(key.as_bytes());
        blake3::derive_key(POINTER_INDEX_CONTEXT, &material)
    }

    /// The child secret for `namespace/key`, if this key can write.
    pub fn derive_secret(&self, namespace: &str, key: &str) -> Option<SecretKey> {
        match self {
            Self::Secret(sk) => Some(sk.derive_child(&Self::derivation_index(namespace, key))),
            Self::Public(_) => None,
        }
    }

    /// The child public key for `namespace/key` (works for both variants).
    pub fn derive_public(&self, namespace: &str, key: &str) -> PublicKey {
        self.public_key()
            .derive_child(&Self::derivation_index(namespace, key))
    }

    /// Where the pointer for `namespace/key` lives on the network.
    pub fn pointer_address(&self, namespace: &str, key: &str) -> PointerAddress {
        PointerAddress::new(self.derive_public(namespace, key))
    }
}

// ---------------------------------------------------------------------------
// Address helpers
// ---------------------------------------------------------------------------

/// Parse a Daylight address (64 hex chars) into the network's XorName.
pub fn xorname_of(address: &AutonomiAddress) -> Result<XorName> {
    let bytes = hex::decode(address.0.trim())
        .map_err(|e| StorageError::Backend(format!("address {:?}: {e}", address.0)))?;
    let arr: [u8; 32] = bytes.try_into().map_err(|b: Vec<u8>| {
        StorageError::Backend(format!(
            "address {:?}: expected 32 bytes, got {}",
            address.0,
            b.len()
        ))
    })?;
    Ok(XorName(arr))
}

/// The Daylight address of a network XorName (lowercase hex).
pub fn address_of(name: &XorName) -> AutonomiAddress {
    AutonomiAddress(hex::encode(name.0))
}

fn data_address(address: &AutonomiAddress) -> Result<DataAddress> {
    xorname_of(address).map(DataAddress::new)
}

fn backend(context: &str, e: impl fmt::Display) -> StorageError {
    StorageError::Backend(format!("autonomi {context}: {e}"))
}

fn map_get_error(address: &AutonomiAddress, e: GetError) -> StorageError {
    match e {
        GetError::RecordNotFound => StorageError::NotFound(address.clone()),
        other => backend("get", other),
    }
}

// ---------------------------------------------------------------------------
// The store
// ---------------------------------------------------------------------------

/// [`ContentStore`] + [`PointerIndex`] on the Autonomi network. Reads need
/// nothing; writes need a [`Payer`] and, for pointers, a secret
/// [`PointerOwnerKey`]. Cheap to clone (the client is a handle).
#[derive(Clone)]
pub struct AutonomiStore {
    client: Client,
    payer: Option<Arc<dyn Payer>>,
    pointer_owner: Option<PointerOwnerKey>,
}

impl fmt::Debug for AutonomiStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AutonomiStore")
            .field("evm_network", &self.client.evm_network().identifier())
            .field("payer", &self.payer.as_ref().map(|p| p.label()))
            .field("pointer_owner", &self.pointer_owner)
            .finish()
    }
}

impl AutonomiStore {
    /// Connect per `config`. Blocks until the client has enough peers
    /// (seconds on a healthy link). A wallet key in the config becomes a
    /// [`WalletPayer`] on the matching EVM network; no pointer owner is
    /// set — add one with [`Self::with_pointer_owner`].
    pub async fn connect(config: &AutonomiConfig) -> Result<Self> {
        let client = match &config.network {
            AutonomiNetwork::Mainnet => Client::init().await,
            AutonomiNetwork::Alpha => Client::init_alpha().await,
            AutonomiNetwork::Local(peers) if peers.is_empty() => Client::init_local().await,
            AutonomiNetwork::Local(peers) => {
                let parsed = peers
                    .iter()
                    .map(|p| {
                        Multiaddr::from_str(p)
                            .map_err(|e| StorageError::Backend(format!("peer {p:?}: {e}")))
                    })
                    .collect::<Result<Vec<_>>>()?;
                Client::init_with_peers(parsed).await
            }
        }
        .map_err(|e| backend(&format!("connect {}", config.network), e))?;

        let mut store = Self::from_client(client);
        if let Some(key) = &config.wallet_private_key {
            let evm = store.client.evm_network().clone();
            store.payer = Some(Arc::new(WalletPayer::from_private_key(evm, key)?));
        }
        Ok(store)
    }

    /// Wrap an already-connected client. Read-only until a payer and a
    /// pointer owner are attached.
    pub fn from_client(client: Client) -> Self {
        Self {
            client,
            payer: None,
            pointer_owner: None,
        }
    }

    /// Attach the payer for writes.
    pub fn with_payer(mut self, payer: Arc<dyn Payer>) -> Self {
        self.payer = Some(payer);
        self
    }

    /// Attach the pointer owner key (secret to write, public to read).
    pub fn with_pointer_owner(mut self, owner: PointerOwnerKey) -> Self {
        self.pointer_owner = Some(owner);
        self
    }

    /// The underlying client.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// The EVM network the client pays on.
    pub fn evm_network(&self) -> &EvmNetwork {
        self.client.evm_network()
    }

    /// True when `put` can succeed (a payer is attached).
    pub fn can_put(&self) -> bool {
        self.payer.is_some()
    }

    /// True when pointer `set` can succeed (payer + secret owner key).
    pub fn can_set_pointers(&self) -> bool {
        self.payer.is_some() && self.pointer_owner.as_ref().is_some_and(|o| o.can_write())
    }

    /// The pointer owner, if any.
    pub fn pointer_owner(&self) -> Option<&PointerOwnerKey> {
        self.pointer_owner.as_ref()
    }

    fn payer(&self) -> Result<&dyn Payer> {
        self.payer.as_deref().ok_or_else(|| {
            StorageError::Backend("autonomi: read-only store, no payer attached".into())
        })
    }

    /// Estimated cost, in atto-tokens, of storing `bytes`. A network call
    /// (quotes), free. Lets a publisher decide before paying.
    pub async fn put_cost(&self, bytes: &[u8]) -> Result<String> {
        self.client
            .data_cost(Bytes::copy_from_slice(bytes))
            .await
            .map(|c| c.to_string())
            .map_err(|e| backend("cost", e))
    }

    /// How many nodes handed us the record at `address` when asked with
    /// `Quorum::All`. **A lower bound from one read, not a pin count**: the
    /// client (0.10.x) exposes no "how many replicas exist" query, and the
    /// holders list only contains peers that answered before the quorum
    /// closed. For a `put` address this counts holders of the data-map
    /// chunk, not of every content chunk. `None` when the address does not
    /// parse, the record was not found, or the network errored — the
    /// Storage pillar must treat `None` as "unknown", never as zero. Seam
    /// S-6 in `docs/ARCHITECTURE.md` §7.
    pub async fn replication_depth(&self, address: &AutonomiAddress) -> Option<u32> {
        let name = xorname_of(address).ok()?;
        let addr = NetworkAddress::from(ChunkAddress::new(name));
        match self
            .client
            .network()
            .get_record_and_holders(addr, Quorum::All)
            .await
        {
            Ok((Some(_), holders)) => Some(u32::try_from(holders.len()).unwrap_or(u32::MAX)),
            Ok((None, _)) | Err(_) => None,
        }
    }
}

#[async_trait]
impl ContentStore for AutonomiStore {
    /// A paid, permanent, public store. Idempotent in effect: the same
    /// bytes self-encrypt to the same chunks and the same address; nodes
    /// that already hold a chunk quote zero for it.
    async fn put(&self, bytes: &[u8]) -> Result<ContentRef> {
        let payer = self.payer()?;
        let hash = ContentHash::of(bytes);
        let (_cost, addr) = self
            .client
            .data_put_public(Bytes::copy_from_slice(bytes), payer.payment_option())
            .await
            .map_err(|e| backend(&format!("put (payer {})", payer.label()), e))?;
        Ok(ContentRef {
            hash,
            address: Some(address_of(addr.xorname())),
        })
    }

    async fn get(&self, address: &AutonomiAddress) -> Result<Vec<u8>> {
        let addr = data_address(address)?;
        self.client
            .data_get_public(&addr)
            .await
            .map(|b| b.to_vec())
            .map_err(|e| map_get_error(address, e))
    }
}

/// The pointer payload is the `ContentRef` as JSON in an immutable chunk.
fn encode_pointer_payload(target: &ContentRef) -> Result<Bytes> {
    serde_json::to_vec(target)
        .map(Bytes::from)
        .map_err(|e| backend("encode pointer payload", e))
}

fn decode_pointer_payload(bytes: &[u8]) -> Result<ContentRef> {
    serde_json::from_slice(bytes).map_err(|e| backend("decode pointer payload", e))
}

#[async_trait]
impl PointerIndex for AutonomiStore {
    /// Stores the `ContentRef` JSON as one paid chunk, then creates (paid,
    /// first time) or updates (free) the owner-signed Pointer for
    /// `namespace/key` to point at it.
    async fn set(&self, namespace: &str, key: &str, target: &ContentRef) -> Result<()> {
        let payer = self.payer()?;
        let owner = self.pointer_owner.as_ref().ok_or_else(|| {
            StorageError::Backend("autonomi: no pointer owner key attached".into())
        })?;
        let sk = owner.derive_secret(namespace, key).ok_or_else(|| {
            StorageError::Backend("autonomi: pointer owner is public-only, cannot set".into())
        })?;

        let chunk = Chunk::new(encode_pointer_payload(target)?);
        let (_cost, chunk_addr) = self
            .client
            .chunk_put(&chunk, payer.payment_option())
            .await
            .map_err(|e| backend("pointer payload put", e))?;
        let new_target = PointerTarget::ChunkAddress(chunk_addr);

        let address = PointerAddress::new(sk.public_key());
        match self.client.pointer_get(&address).await {
            Ok(current) => {
                if current.target() == &new_target {
                    return Ok(());
                }
                self.client
                    .pointer_update_from(&current, &sk, new_target)
                    .await
                    .map(|_| ())
                    .map_err(|e| backend("pointer update", e))
            }
            Err(PointerError::GetError(GetError::RecordNotFound)) => self
                .client
                .pointer_create(&sk, new_target, payer.payment_option())
                .await
                .map(|_| ())
                .map_err(|e| backend("pointer create", e)),
            Err(e) => Err(backend("pointer read before update", e)),
        }
    }

    /// Resolves the Pointer at the derived address (public key is
    /// enough), fetches the chunk it names, decodes the `ContentRef`.
    async fn get(&self, namespace: &str, key: &str) -> Result<Option<ContentRef>> {
        let owner = self.pointer_owner.as_ref().ok_or_else(|| {
            StorageError::Backend("autonomi: no pointer owner key attached".into())
        })?;
        let address = owner.pointer_address(namespace, key);
        let pointer = match self.client.pointer_get(&address).await {
            Ok(p) => p,
            Err(PointerError::GetError(GetError::RecordNotFound)) => return Ok(None),
            Err(e) => return Err(backend("pointer get", e)),
        };
        let chunk_addr = match pointer.target() {
            PointerTarget::ChunkAddress(a) => *a,
            other => {
                return Err(StorageError::Backend(format!(
                    "autonomi pointer {namespace}/{key} targets {other:?}, expected a chunk"
                )))
            }
        };
        let chunk = self
            .client
            .chunk_get(&chunk_addr)
            .await
            .map_err(|e| map_get_error(&address_of(chunk_addr.xorname()), e))?;
        decode_pointer_payload(chunk.value()).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- config ---------------------------------------------------------

    #[test]
    fn network_parses() {
        assert_eq!(
            AutonomiNetwork::from_str("mainnet").unwrap(),
            AutonomiNetwork::Mainnet
        );
        assert_eq!(
            AutonomiNetwork::from_str(" Alpha ").unwrap(),
            AutonomiNetwork::Alpha
        );
        assert_eq!(
            AutonomiNetwork::from_str("local").unwrap(),
            AutonomiNetwork::Local(vec![])
        );
        let peers = "local:/ip4/127.0.0.1/udp/4001/quic-v1,/ip4/10.0.0.2/udp/4001/quic-v1";
        assert_eq!(
            AutonomiNetwork::from_str(peers).unwrap(),
            AutonomiNetwork::Local(vec![
                "/ip4/127.0.0.1/udp/4001/quic-v1".into(),
                "/ip4/10.0.0.2/udp/4001/quic-v1".into()
            ])
        );
        assert!(AutonomiNetwork::from_str("local:not a multiaddr").is_err());
        assert!(AutonomiNetwork::from_str("testnet").is_err());
    }

    #[test]
    fn network_display_round_trips() {
        for n in [
            AutonomiNetwork::Mainnet,
            AutonomiNetwork::Alpha,
            AutonomiNetwork::Local(vec![]),
            AutonomiNetwork::Local(vec!["/ip4/127.0.0.1/udp/4001/quic-v1".into()]),
        ] {
            assert_eq!(AutonomiNetwork::from_str(&n.to_string()).unwrap(), n);
        }
    }

    #[test]
    fn config_from_values() {
        let c = AutonomiConfig::from_values(None, None, None).unwrap();
        assert_eq!(c.network, AutonomiNetwork::Mainnet);
        assert!(!c.can_pay());

        // Peers force local even when network says mainnet.
        let c = AutonomiConfig::from_values(
            Some("mainnet"),
            Some("/ip4/127.0.0.1/udp/4001/quic-v1"),
            Some("  ".into()),
        )
        .unwrap();
        assert_eq!(
            c.network,
            AutonomiNetwork::Local(vec!["/ip4/127.0.0.1/udp/4001/quic-v1".into()])
        );
        assert!(!c.can_pay(), "blank key is no key");

        let c = AutonomiConfig::from_values(Some("alpha"), None, Some("0xabc".into())).unwrap();
        assert_eq!(c.network, AutonomiNetwork::Alpha);
        assert!(c.can_pay());
        let dbg = format!("{c:?}");
        assert!(dbg.contains("redacted") && !dbg.contains("abc"), "{dbg}");
    }

    // --- addresses ------------------------------------------------------

    #[test]
    fn address_round_trip() {
        let name = XorName([7u8; 32]);
        let a = address_of(&name);
        assert_eq!(a.0.len(), 64);
        assert_eq!(xorname_of(&a).unwrap(), name);
        assert_eq!(data_address(&a).unwrap().to_hex(), a.0);
        // The client's own hex agrees with ours.
        assert_eq!(DataAddress::from_hex(&a.0).unwrap().xorname(), &name);

        assert!(xorname_of(&AutonomiAddress("zz".repeat(32))).is_err());
        assert!(xorname_of(&AutonomiAddress("ab".repeat(31))).is_err());
    }

    #[test]
    fn address_is_not_the_hash() {
        // A ContentRef must carry both; the Autonomi address of some bytes
        // is a network XorName, never assumed equal to blake3(bytes).
        let bytes = b"daylight";
        let hash = ContentHash::of(bytes);
        let r = ContentRef {
            hash,
            address: Some(address_of(&XorName([9u8; 32]))),
        };
        assert_ne!(r.address.as_ref().unwrap().0, hash.to_hex());
        let decoded = decode_pointer_payload(&encode_pointer_payload(&r).unwrap()).unwrap();
        assert_eq!(decoded, r);
    }

    // --- pointer keys ---------------------------------------------------

    #[test]
    fn owner_from_seed_is_deterministic_and_seed_sensitive() {
        let a = PointerOwnerKey::from_seed(&[1u8; 32]);
        let b = PointerOwnerKey::from_seed(&[1u8; 32]);
        let c = PointerOwnerKey::from_seed(&[2u8; 32]);
        assert_eq!(a.public_key(), b.public_key());
        assert_ne!(a.public_key(), c.public_key());
        assert!(a.can_write());
        assert!(!format!("{a:?}").contains("secret_hex"));
    }

    #[test]
    fn base_key_decodes() {
        assert!(SecretKey::from_bytes([1u8; 32]).is_ok());
        assert_eq!(base_secret_key().to_bytes(), [1u8; 32]);
    }

    #[test]
    fn derived_secret_and_public_agree() {
        let owner = PointerOwnerKey::from_seed(&[3u8; 32]);
        let reader = PointerOwnerKey::Public(owner.public_key());
        assert!(!reader.can_write());
        assert!(reader.derive_secret("identity", "abc").is_none());

        let sk = owner.derive_secret("identity", "abc").unwrap();
        assert_eq!(sk.public_key(), owner.derive_public("identity", "abc"));
        assert_eq!(
            owner.pointer_address("identity", "abc"),
            reader.pointer_address("identity", "abc")
        );
        // Different names, different keys; namespace/key split matters.
        assert_ne!(
            owner.derive_public("identity", "abc"),
            owner.derive_public("thread", "abc")
        );
        assert_ne!(
            owner.derive_public("a/b", "c"),
            owner.derive_public("a", "b/c"),
            "the length prefix keeps the split unambiguous"
        );
    }

    #[test]
    fn derivation_index_is_blake3_of_the_name() {
        let idx = PointerOwnerKey::derivation_index("ns", "k");
        let mut material = 2u64.to_le_bytes().to_vec();
        material.extend_from_slice(b"ns/k");
        assert_eq!(idx, blake3::derive_key(POINTER_INDEX_CONTEXT, &material));
        assert_ne!(idx, PointerOwnerKey::derivation_index("ns", "k2"));
    }

    #[test]
    fn owner_hex_round_trip() {
        let owner = PointerOwnerKey::random();
        let pk_hex = owner.public_hex();
        let reader = PointerOwnerKey::from_public_hex(&pk_hex).unwrap();
        assert_eq!(reader.public_key(), owner.public_key());
        if let PointerOwnerKey::Secret(sk) = &owner {
            let again = PointerOwnerKey::from_secret_hex(&sk.to_hex()).unwrap();
            assert_eq!(again.public_key(), owner.public_key());
        }
        assert!(PointerOwnerKey::from_public_hex("nope").is_err());
        assert!(PointerOwnerKey::from_secret_hex("nope").is_err());
    }

    // --- payer ----------------------------------------------------------

    struct StubPayer;
    impl Payer for StubPayer {
        fn payment_option(&self) -> PaymentOption {
            PaymentOption::from(Wallet::new_with_random_wallet(EvmNetwork::default()))
        }
        fn label(&self) -> String {
            "stub".into()
        }
    }

    #[test]
    fn payers_are_object_safe_and_labelled() {
        let stub: Arc<dyn Payer> = Arc::new(StubPayer);
        assert_eq!(stub.label(), "stub");
        let _ = stub.payment_option();

        let w = WalletPayer::random(EvmNetwork::default());
        assert!(w.address().starts_with("0x"));
        assert_eq!(w.label(), w.address());
        let _ = w.payment_option();

        assert!(WalletPayer::from_private_key(EvmNetwork::default(), "not a key").is_err());
        let fresh = Wallet::random_private_key();
        let w2 = WalletPayer::from_private_key(EvmNetwork::default(), &fresh).unwrap();
        let w3 =
            WalletPayer::from_private_key(EvmNetwork::default(), &format!("0x{fresh}")).unwrap();
        assert_eq!(w2.address(), w3.address());
    }

    #[test]
    fn get_error_mapping() {
        let a = AutonomiAddress("00".repeat(32));
        assert!(matches!(
            map_get_error(&a, GetError::RecordNotFound),
            StorageError::NotFound(_)
        ));
        assert!(matches!(
            map_get_error(&a, GetError::Configuration("x".into())),
            StorageError::Backend(_)
        ));
    }
}
