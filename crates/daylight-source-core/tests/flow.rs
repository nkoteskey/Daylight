//! End-to-end over a `DevFsStore` shared as "the network" between the
//! reporter side (`daylight_intake::DropBox` with a throwaway identity)
//! and the source core, plus the offline, restart and duress paths. After
//! every step the whole `data_dir` is scanned for plaintext.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use daylight_identity::{four_word_address, Identity};
use daylight_intake::{DropBox, Invite, InvitePayload};
use daylight_protocol::{AutonomiAddress, ContentRef, IdentityKind, SignedRecord};
use daylight_source_core::wire::{
    Attachment, PasscodeCheck, Passcodes, StrippedKind, Submission, SubmitOutcome,
};
use daylight_source_core::{SourceConfig, SourceCore, SourceError, StorageConfig};
use daylight_storage::{ContentStore, DevFsStore, PointerIndex};

const SECRET_TEXT: &str = "the memo is in the second drawer of the corner office";
const IMAGE_MARKER: &[u8] = b"IMAGE-BODY-MARKER-7f3a";

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn seg(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut v = vec![0xFF, marker];
    v.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    v.extend_from_slice(payload);
    v
}

/// A structurally valid JPEG carrying EXIF (with a GPS marker string) and XMP.
fn jpeg_with_metadata() -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8];
    j.extend(seg(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0"));
    j.extend(seg(0xE1, b"Exif\0\0MM\0*\0\0\0\x08GPS-LAT-HERE"));
    j.extend(seg(
        0xE1,
        b"http://ns.adobe.com/xap/1.0/\0<x:xmpmeta>serial=123</x:xmpmeta>",
    ));
    j.extend(seg(0xDB, &[0u8; 65]));
    j.extend(seg(0xC0, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0]));
    j.extend(seg(0xC4, &[0u8; 17]));
    j.extend(seg(0xDA, &[1, 1, 0, 0, 63, 0]));
    j.extend_from_slice(IMAGE_MARKER);
    j.extend_from_slice(&[0xFF, 0xD9]);
    j
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

fn read_tree(dir: &Path, out: &mut Vec<(std::path::PathBuf, Vec<u8>)>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            read_tree(&p, out);
        } else if let Ok(b) = std::fs::read(&p) {
            out.push((p, b));
        }
    }
}

/// Every byte under `dir`, in every encoding this stack emits, must be
/// free of the plaintext.
fn assert_no_plaintext(dir: &Path) {
    let b64 = |b: &[u8]| daylight_identity::keys::b64_encode(b);
    let mut files = Vec::new();
    read_tree(dir, &mut files);
    for (path, bytes) in files {
        for needle in [
            SECRET_TEXT.as_bytes().to_vec(),
            b"second drawer".to_vec(),
            b64(SECRET_TEXT.as_bytes()).into_bytes(),
            IMAGE_MARKER.to_vec(),
            b64(IMAGE_MARKER).into_bytes(),
            b"GPS-LAT-HERE".to_vec(),
            b64(b"GPS-LAT-HERE").into_bytes(),
            b"serial=123".to_vec(),
            b"evidence.jpg".to_vec(),
        ] {
            assert!(
                !contains(&bytes, &needle),
                "{} contains plaintext {:?}",
                path.display(),
                String::from_utf8_lossy(&needle)
            );
        }
    }
}

fn payload(invite: &SignedRecord<Invite>) -> String {
    invite.to_qr_payload().unwrap()
}

fn submission() -> Submission {
    Submission {
        text: SECRET_TEXT.into(),
        attachments: vec![
            Attachment {
                name: "evidence.jpg".into(),
                mime: "image/jpeg".into(),
                bytes: jpeg_with_metadata(),
            },
            Attachment {
                name: "notes.pdf".into(),
                mime: "application/pdf".into(),
                bytes: b"%PDF-1.7 not really".to_vec(),
            },
        ],
    }
}

/// A store that can be made to fail every call, wrapping a real one.
struct FlakyStore {
    inner: DevFsStore,
    down: AtomicBool,
}

impl FlakyStore {
    fn check(&self) -> daylight_storage::Result<()> {
        if self.down.load(Ordering::Relaxed) {
            Err(daylight_storage::StorageError::Backend(
                "no route to host".into(),
            ))
        } else {
            Ok(())
        }
    }
}

#[async_trait]
impl ContentStore for FlakyStore {
    async fn put(&self, bytes: &[u8]) -> daylight_storage::Result<ContentRef> {
        self.check()?;
        self.inner.put(bytes).await
    }
    async fn get(&self, address: &AutonomiAddress) -> daylight_storage::Result<Vec<u8>> {
        self.check()?;
        ContentStore::get(&self.inner, address).await
    }
}

#[async_trait]
impl PointerIndex for FlakyStore {
    async fn set(
        &self,
        namespace: &str,
        key: &str,
        target: &ContentRef,
    ) -> daylight_storage::Result<()> {
        self.check()?;
        self.inner.set(namespace, key, target).await
    }
    async fn get(
        &self,
        namespace: &str,
        key: &str,
    ) -> daylight_storage::Result<Option<ContentRef>> {
        self.check()?;
        PointerIndex::get(&self.inner, namespace, key).await
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn reporter_invites_source_seals_submits_reporter_reads() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("source-app");
    let config = SourceConfig::dev_fs_under(&data_dir);
    let StorageConfig::DevFs(store_dir) = &config.storage else {
        panic!("dev_fs_under yields DevFs");
    };
    let store_dir = store_dir.clone();

    // Reporter side, on its own machine, sharing only "the network".
    let reporter = Identity::create("R", IdentityKind::Reporter, 1).unwrap();
    let net = DevFsStore::open(&store_dir).unwrap();
    let (mut set, invites) = DropBox::create(&net, &reporter, 2, 1_757_062_800_000)
        .await
        .unwrap();

    let core = SourceCore::open(config).await.unwrap();
    let state = core.app_state().unwrap();
    assert!(!state.understood && !state.locked && !state.duress_set);
    assert_eq!(state.queued, 0);
    assert!(state.online);

    core.acknowledge_hiding().unwrap();
    assert!(core.app_state().unwrap().understood);

    // The scanner is the shell's.
    let err = core.scan_invite().unwrap_err();
    assert!(matches!(err, SourceError::ScannerUnavailable));
    assert_eq!(
        err.to_string(),
        "scanner not available in core; the shell supplies the payload"
    );

    // Parse: verified, and described by fingerprint + four words.
    let summary = core.parse_invite(&payload(&invites[0])).unwrap();
    assert_eq!(summary.fingerprint, reporter.id().fingerprint());
    assert_eq!(summary.recipient, four_word_address(&reporter.id()));
    assert_eq!(summary.slot, set.slots[0].token);
    assert_eq!(summary.issued_at, "2025-09-05T09:00:00Z");
    assert!(summary.store_hint.is_none());
    assert!(core.parse_invite("not-an-invite").is_err());
    // A forged invite is refused at parse.
    let impostor = Identity::create("X", IdentityKind::Reporter, 1).unwrap();
    let forged = impostor
        .sign(
            &daylight_protocol::SigningContext::new(daylight_intake::INVITE_CONTEXT).unwrap(),
            invites[0].record.clone(),
        )
        .unwrap();
    assert!(core.parse_invite(&payload(&forged)).is_err());

    // Seal: metadata stripped, honest report, queued as ciphertext.
    let sealed = core
        .seal_submission(&payload(&invites[0]), submission())
        .unwrap();
    assert!(sealed.bytes > 1_000);
    assert_eq!(sealed.stripped.len(), 2);
    assert_eq!(sealed.stripped[0].name, "evidence.jpg");
    assert_eq!(
        sealed.stripped[0].removed,
        vec![StrippedKind::Exif, StrippedKind::Xmp]
    );
    assert_eq!(sealed.stripped[1].name, "notes.pdf");
    assert!(
        sealed.stripped[1].removed.is_empty(),
        "pdf is passed through"
    );
    assert_eq!(core.app_state().unwrap().queued, 1);
    let list = core.queue_list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, sealed.id);
    assert_eq!(list[0].bytes, sealed.bytes);
    assert_no_plaintext(&data_dir);

    // Submit: written to the slot, gone from the queue.
    assert_eq!(
        core.submit_envelope(&sealed.id).await.unwrap(),
        SubmitOutcome::Sent
    );
    assert_eq!(core.app_state().unwrap().queued, 0);
    assert!(core.queue_list().unwrap().is_empty());
    assert!(matches!(
        core.submit_envelope(&sealed.id).await,
        Err(SourceError::NotFound(_))
    ));
    assert!(matches!(
        core.submit_envelope("nope").await,
        Err(SourceError::NotFound(_))
    ));
    assert_no_plaintext(&data_dir);

    // Reporter polls and reads the text and the stripped image.
    let got = DropBox::poll(&net, &reporter, &mut set, 2).await.unwrap();
    assert_eq!(got.len(), 1);
    let sub = got[0].submission().unwrap();
    assert_eq!(sub.text, SECRET_TEXT);
    assert_eq!(sub.attachments.len(), 2);
    let img = &sub.attachments[0].bytes;
    assert!(contains(img, IMAGE_MARKER), "image body intact");
    assert!(!contains(img, b"GPS-LAT-HERE"), "EXIF gone");
    assert!(!contains(img, b"serial=123"), "XMP gone");
    assert_eq!(sub.attachments[1].bytes, b"%PDF-1.7 not really");
    assert_eq!(set.open_slots().count(), 1);

    // A malformed image is refused and nothing is queued.
    let mut bad = submission();
    bad.attachments[0].bytes = vec![0xFF, 0xD8, 0x00, 0x01];
    let err = core
        .seal_submission(&payload(&invites[1]), bad)
        .unwrap_err();
    assert!(err.to_string().contains("evidence.jpg"), "{err}");
    assert_eq!(core.app_state().unwrap().queued, 0);
    assert_no_plaintext(&data_dir);
}

#[tokio::test]
async fn offline_queues_then_flush_after_reconnect_delivers() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("source-app");
    let store_dir = tmp.path().join("network");
    let reporter = Identity::create("R", IdentityKind::Reporter, 1).unwrap();
    let net = DevFsStore::open(&store_dir).unwrap();
    let (mut set, invites) = DropBox::create(&net, &reporter, 3, 5).await.unwrap();

    let flaky = Arc::new(FlakyStore {
        inner: DevFsStore::open(&store_dir).unwrap(),
        down: AtomicBool::new(true),
    });
    let core = SourceCore::open(SourceConfig {
        data_dir: data_dir.clone(),
        storage: StorageConfig::Custom(flaky.clone()),
    })
    .await
    .unwrap();

    // Airplane mode: seal, submit → queued; flush → nothing moves.
    let a = core
        .seal_submission(&payload(&invites[0]), submission())
        .unwrap();
    assert_eq!(
        core.submit_envelope(&a.id).await.unwrap(),
        SubmitOutcome::Queued
    );
    assert!(!core.app_state().unwrap().online);
    let b = core
        .seal_submission(
            &payload(&invites[1]),
            Submission {
                text: SECRET_TEXT.into(),
                attachments: vec![],
            },
        )
        .unwrap();
    assert_eq!(core.queue_list().unwrap().len(), 2);
    let r = core.queue_flush().await.unwrap();
    assert_eq!((r.sent, r.remaining), (0, 2));
    assert_no_plaintext(&data_dir);
    assert!(DropBox::poll(&net, &reporter, &mut set, 6)
        .await
        .unwrap()
        .is_empty());

    // Simulate the app being closed and reopened: the queue is on disk,
    // the memory copies are gone, `submit_envelope` still works.
    drop(core);
    let core = SourceCore::open(SourceConfig {
        data_dir: data_dir.clone(),
        storage: StorageConfig::Custom(flaky.clone()),
    })
    .await
    .unwrap();
    assert_eq!(core.app_state().unwrap().queued, 2);
    assert_eq!(
        core.submit_envelope(&a.id).await.unwrap(),
        SubmitOutcome::Queued
    );

    // Reconnect. With no memory copy (new session) a single submit goes
    // through `OfflineQueue::flush`, which delivers everything queued.
    flaky.down.store(false, Ordering::Relaxed);
    assert_eq!(
        core.submit_envelope(&a.id).await.unwrap(),
        SubmitOutcome::Sent
    );
    assert_eq!(core.app_state().unwrap().queued, 0);
    let r = core.queue_flush().await.unwrap();
    assert_eq!((r.sent, r.remaining), (0, 0));
    assert!(core.app_state().unwrap().online);
    assert!(matches!(
        core.submit_envelope(&b.id).await,
        Err(SourceError::NotFound(_))
    ));
    assert_no_plaintext(&data_dir);

    let got = DropBox::poll(&net, &reporter, &mut set, 7).await.unwrap();
    assert_eq!(got.len(), 2);
    for r in &got {
        assert_eq!(r.submission().unwrap().text, SECRET_TEXT);
    }
}

#[tokio::test]
async fn duress_passcode_wipes_queue_state_and_memory() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("source-app");
    let reporter = Identity::create("R", IdentityKind::Reporter, 1).unwrap();
    let net = DevFsStore::open(data_dir.join("store")).unwrap();
    let (_set, invites) = DropBox::create(&net, &reporter, 1, 5).await.unwrap();
    let core = SourceCore::open(SourceConfig::dev_fs_under(&data_dir))
        .await
        .unwrap();

    // No passcode: nothing opens.
    assert_eq!(core.check_passcode("1234").unwrap(), PasscodeCheck::Wrong);

    // Passcode only.
    core.set_passcodes(Passcodes {
        passcode: Some("1234".into()),
        duress: None,
    })
    .unwrap();
    let s = core.app_state().unwrap();
    assert!(s.locked && !s.duress_set);
    assert_eq!(core.check_passcode("1234").unwrap(), PasscodeCheck::Open);
    assert_eq!(core.check_passcode("0000").unwrap(), PasscodeCheck::Wrong);

    // Both; equal ones refused.
    assert!(core
        .set_passcodes(Passcodes {
            passcode: Some("1234".into()),
            duress: Some("1234".into()),
        })
        .is_err());
    core.set_passcodes(Passcodes {
        passcode: Some("1234".into()),
        duress: Some("0000".into()),
    })
    .unwrap();
    core.acknowledge_hiding().unwrap();
    let s = core.app_state().unwrap();
    assert!(s.locked && s.duress_set && s.understood);
    // The file holds hex-encoded salted hashes, so a bare four-digit
    // needle can land inside random hex by chance (~1% of runs). A
    // plaintext passcode would be a JSON string value, so check for the
    // quoted form.
    let on_disk = std::fs::read_to_string(data_dir.join("passcodes.json")).unwrap();
    assert!(
        !on_disk.contains("\"1234\"") && !on_disk.contains("\"0000\""),
        "passcodes stored in plaintext: {on_disk}"
    );

    let sealed = core
        .seal_submission(&payload(&invites[0]), submission())
        .unwrap();
    assert_eq!(core.app_state().unwrap().queued, 1);
    assert_eq!(core.check_passcode("1234").unwrap(), PasscodeCheck::Open);
    assert_eq!(
        core.app_state().unwrap().queued,
        1,
        "normal code keeps everything"
    );
    assert_eq!(core.check_passcode("9999").unwrap(), PasscodeCheck::Wrong);
    assert_eq!(
        core.app_state().unwrap().queued,
        1,
        "wrong code keeps everything"
    );

    // Duress.
    assert_eq!(core.check_passcode("0000").unwrap(), PasscodeCheck::Wiped);
    assert!(!data_dir.join("queue").exists());
    assert!(!data_dir.join("passcodes.json").exists());
    assert!(!data_dir.join("state.json").exists());
    let s = core.app_state().unwrap();
    assert!(!s.locked && !s.duress_set && !s.understood);
    assert_eq!(s.queued, 0);
    assert!(matches!(
        core.submit_envelope(&sealed.id).await,
        Err(SourceError::NotFound(_))
    ));
    assert_eq!(core.check_passcode("1234").unwrap(), PasscodeCheck::Wrong);
    assert_eq!(core.check_passcode("0000").unwrap(), PasscodeCheck::Wrong);
    assert_no_plaintext(&data_dir);

    // The app keeps working after a wipe.
    core.acknowledge_hiding().unwrap();
    assert!(core.parse_invite(&payload(&invites[0])).is_ok());
    let again = core
        .seal_submission(&payload(&invites[0]), submission())
        .unwrap();
    assert_eq!(core.queue_list().unwrap()[0].id, again.id);
    core.set_passcodes(Passcodes {
        passcode: None,
        duress: Some("ignored".into()),
    })
    .unwrap();
    assert!(!core.app_state().unwrap().locked);
    core.wipe_everything().unwrap();
    assert_eq!(core.app_state().unwrap().queued, 0);
    assert_no_plaintext(&data_dir);
}

#[test]
fn queue_state_is_a_private_dir() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("app");
        let rt = tokio::runtime::Runtime::new().unwrap();
        let core = rt
            .block_on(SourceCore::open(SourceConfig::dev_fs_under(&data_dir)))
            .unwrap();
        core.acknowledge_hiding().unwrap();
        // The queue dir exists from `open`, before anything is sealed.
        assert!(data_dir.join("queue").is_dir());
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&data_dir), 0o700);
        assert_eq!(mode(&data_dir.join("state.json")), 0o600);
        assert_eq!(mode(&data_dir.join("queue")), 0o700);
    }
}
