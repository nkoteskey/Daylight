//! Live round trip against a real Autonomi network. Ignored by default:
//! it needs peers, a funded wallet, and minutes of wall clock.
//!
//! ```text
//! DAYLIGHT_AUTONOMI_PEERS=/ip4/127.0.0.1/udp/<port>/quic-v1 \
//! DAYLIGHT_AUTONOMI_WALLET_KEY=0x… \
//! cargo test -p daylight-storage --features autonomi --test autonomi_live -- --ignored --nocapture
//! ```
//!
//! `DAYLIGHT_AUTONOMI_NETWORK=alpha` (with a Sepolia-funded key) works the
//! same way. Without `DAYLIGHT_AUTONOMI_PEERS` or a network setting the
//! test returns early rather than reaching for mainnet.

#![cfg(feature = "autonomi")]

use std::sync::Arc;

use daylight_protocol::AutonomiAddress;
use daylight_storage::{
    fetch_verified, AutonomiConfig, AutonomiNetwork, AutonomiStore, ContentStore, PointerIndex,
    PointerOwnerKey, StorageError, WalletPayer,
};

#[tokio::test]
#[ignore = "needs DAYLIGHT_AUTONOMI_PEERS (or =alpha) and a funded DAYLIGHT_AUTONOMI_WALLET_KEY"]
async fn live_put_get_pointer_round_trip() {
    let config = AutonomiConfig::from_env().expect("config");
    if !matches!(
        config.network,
        AutonomiNetwork::Local(_) | AutonomiNetwork::Alpha
    ) {
        eprintln!("no DAYLIGHT_AUTONOMI_PEERS / non-mainnet network set; skipping");
        return;
    }
    let can_pay = config.can_pay();
    let store = AutonomiStore::connect(&config).await.expect("connect");
    eprintln!("connected: {store:?}");

    // Reads need nothing: an unknown address is NotFound, not a crash.
    let missing = ContentStore::get(&store, &AutonomiAddress("ee".repeat(32))).await;
    assert!(
        matches!(
            missing,
            Err(StorageError::NotFound(_)) | Err(StorageError::Backend(_))
        ),
        "{missing:?}"
    );

    if !can_pay {
        eprintln!("no wallet key; read path verified only");
        return;
    }

    let payer = store.client().evm_network().clone();
    let key = config.wallet_private_key.as_ref().expect("key");
    let payer = WalletPayer::from_private_key(payer, key).expect("wallet");
    eprintln!(
        "payer {} balances {:?}",
        payer.address(),
        payer.balances().await
    );

    let owner = PointerOwnerKey::random();
    let store = store
        .with_payer(Arc::new(payer))
        .with_pointer_owner(owner.clone());
    assert!(store.can_put() && store.can_set_pointers());

    let body = format!("daylight live test {}", std::process::id()).into_bytes();
    eprintln!("cost estimate: {:?}", store.put_cost(&body).await);
    let r = store.put(&body).await.expect("put");
    assert_ne!(
        r.address.as_ref().unwrap().0,
        r.hash.to_hex(),
        "address != hash"
    );
    assert_eq!(fetch_verified(&store, &r).await.expect("fetch"), body);
    eprintln!(
        "replication_depth = {:?}",
        store.replication_depth(r.address.as_ref().unwrap()).await
    );

    // Pointer: absent, then set, then read back by a public-key-only reader.
    assert!(PointerIndex::get(&store, "live", "head")
        .await
        .unwrap()
        .is_none());
    PointerIndex::set(&store, "live", "head", &r)
        .await
        .expect("set");
    assert_eq!(
        PointerIndex::get(&store, "live", "head").await.unwrap(),
        Some(r.clone())
    );

    let reader = AutonomiStore::from_client(store.client().clone())
        .with_pointer_owner(PointerOwnerKey::Public(owner.public_key()));
    assert_eq!(
        PointerIndex::get(&reader, "live", "head").await.unwrap(),
        Some(r.clone())
    );

    // Move it (free update) and read again.
    let r2 = store.put(b"second body").await.expect("put 2");
    PointerIndex::set(&store, "live", "head", &r2)
        .await
        .expect("set 2");
    assert_eq!(
        PointerIndex::get(&reader, "live", "head").await.unwrap(),
        Some(r2)
    );
}
