#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::Cell;
use std::fmt::Write;

use dnd_db::{CampaignDb, LocalUser};
use dnd_protocol::{Role, UserId};

use super::{context, derive};

fn seed() -> [u8; 32] {
    let mut seed = [0u8; 32];
    for (i, byte) in seed.iter_mut().enumerate() {
        *byte = i as u8;
    }
    seed
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").unwrap();
    }
    out
}

fn gm() -> LocalUser {
    LocalUser {
        id: UserId::new_v7(),
        name: "GM".into(),
        role: Role::Gm,
    }
}

async fn campaign(dir: &std::path::Path) -> CampaignDb {
    CampaignDb::create(&dir.join("campaign.sqlite"), "Entropy", &gm(), 0)
        .await
        .unwrap()
}

#[test]
fn derivation_is_deterministic_for_the_same_seed_and_context() {
    let first = derive(&seed(), &context("intent-1", &[7u8; 32], &"a".repeat(64)));
    let second = derive(&seed(), &context("intent-1", &[7u8; 32], &"a".repeat(64)));
    assert_eq!(first.attempt(), second.attempt());
    assert_eq!(first.pad(), second.pad());
}

#[test]
fn changing_any_identity_field_changes_the_material() {
    let base = context("intent-1", &[7u8; 32], &"a".repeat(64));
    let fixed = derive(&seed(), &base);
    for other in [
        context("intent-2", &[7u8; 32], &"a".repeat(64)),
        context("intent-1", &[8u8; 32], &"a".repeat(64)),
        context("intent-1", &[7u8; 32], &"b".repeat(64)),
    ] {
        assert_ne!(fixed.pad(), derive(&seed(), &other).pad());
    }
    let mut other_seed = seed();
    other_seed[0] ^= 0xff;
    assert_ne!(fixed.pad(), derive(&other_seed, &base).pad());
}

#[test]
fn the_pad_is_the_full_256_bytes_from_eight_blocks() {
    let derived = derive(&seed(), &context("intent", &[1u8; 32], &"c".repeat(64)));
    assert_eq!(derived.pad().len(), 256);
    assert!(derived.pad().iter().any(|byte| *byte != 0));
}

#[test]
fn known_seed_and_context_match_the_golden_vector() {
    let derived = derive(
        &seed(),
        &context("golden-intent", &[0u8; 32], &"0".repeat(64)),
    );
    assert_eq!(derived.attempt(), 7790772824182958688);
    assert_eq!(
        hex(derived.pad()),
        "d755bbc72d4f3bfdf973e4515d3cefd6a7bf9af189f9336a0b245ef6c4ccb40565f4460f5cf6f5897bdebb13b52ffced54e7cd1c558adbd801af7d0f335a1a74cfb7cfcc6a3d5649da3487e2b1959cbadee9bea454f79722ee60b57bce033b3a128c4023517988d004d73440e1bfce4e740556a4a71b35d947230de4637302ca70dfc11b3029811dfc88227de9a911e6b9443390446b1c1e00a373b967c22ababc17b59dd62c7bff58e56fb017fc5372c2854fba0b0200ca7b09484e20c8cdccb70876dac05632fa58296b8667e972d6f716cc8d8685c43bbdfa9a86df46b58e4afa992a0c8e53c5e3cd35b0a7f1ccdddb3bf73acb0699355c9660d93f5f8c6b"
    );
}

#[tokio::test]
async fn a_failing_fill_returns_entropy_unavailable_and_writes_no_seed() {
    let dir = tempfile::tempdir().unwrap();
    let db = campaign(dir.path()).await;
    let error = crate::acquire_seed(&db, |_buf: &mut [u8; 32]| Err::<(), ()>(()))
        .await
        .unwrap_err();
    assert_eq!(error.code(), "entropy_unavailable");
    assert!(db.plugin_entropy_seed().await.unwrap().is_none());
}

#[tokio::test]
async fn an_existing_seed_is_returned_without_calling_the_fill() {
    let dir = tempfile::tempdir().unwrap();
    let db = campaign(dir.path()).await;
    let stored = db.init_plugin_entropy_seed([9u8; 32]).await.unwrap();
    let called = Cell::new(false);
    let seed = crate::acquire_seed(&db, |buf: &mut [u8; 32]| {
        called.set(true);
        *buf = [0u8; 32];
        Ok::<(), ()>(())
    })
    .await
    .unwrap();
    assert!(
        !called.get(),
        "the OS is never consulted when a seed exists"
    );
    assert_eq!(seed, stored);
}
