//! With `--features embedded`: a core boots x0xd in-process, mints an
//! identity, enrols this device and publishes the pair to the
//! `self_keyed` directory; the lifecycle (background → resume) keeps the
//! same agent. Kept out of the default run: the daemon takes seconds.
#![cfg(feature = "embedded")]

use daylight_app_core::wire::CreateIdentityInput;
use daylight_app_core::{AppConfig, AppCore, EmbeddedSettings, X0xMode};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn embedded_core_enrols_this_device_in_the_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cfg = AppConfig::dev(tmp.path().join("app"));
    cfg.x0x = X0xMode::Embedded(EmbeddedSettings {
        instance: "t".into(),
        offline: true,
        network_id: Some("daylight.test".into()),
    });
    cfg.device_label = "test laptop".into();
    let core = AppCore::open(cfg).await.expect("open with embedded daemon");

    let who = core.whoami().await.unwrap();
    assert!(who.mesh.connected, "daemon answered /health");
    assert!(who.identity.is_none());

    let created = core
        .create_identity(CreateIdentityInput {
            display_name: "Anika Sharma".into(),
            kind: "reporter".into(),
        })
        .await
        .expect("create identity");

    let entries = core.directory_entries().await.expect("directory");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].identity().to_hex(), created.identity_id);
    let own = core
        .mesh_client()
        .await
        .unwrap()
        .agent()
        .await
        .unwrap()
        .agent_id;
    assert_eq!(entries[0].agent_id.0, own);
    assert_eq!(entries[0].enrollment.record.label, "test laptop");

    let devices = core.list_devices().await.unwrap();
    assert_eq!(devices.len(), 1);
    assert!(devices[0].this_device);
    assert_eq!(devices[0].agent_id, own);

    // Background quiesces the daemon; resume brings it back on the same
    // instance with the same agent id and re-publishes the directory entry.
    assert!(core.on_background().await, "an embedded daemon was stopped");
    assert!(!core.whoami().await.unwrap().mesh.connected);
    core.on_resume().await.expect("resume");
    let who = core.whoami().await.unwrap();
    assert!(who.mesh.connected);
    let again = core
        .mesh_client()
        .await
        .unwrap()
        .agent()
        .await
        .unwrap()
        .agent_id;
    assert_eq!(
        again, own,
        "relaunch on the same instance keeps the agent id"
    );
    assert_eq!(core.directory_entries().await.unwrap().len(), 1);

    core.shutdown().await.unwrap();
}
