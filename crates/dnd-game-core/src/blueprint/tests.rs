//! The compatibility rules ADR-0062 promised, checked one by one.

use std::collections::BTreeSet;

use dnd_protocol::{CharacterId, ItemId, Role, Uuid};

use super::{
    Blueprint, BlueprintProvenance, Instance, ProvenanceError, check_blueprint, create_instance,
    duplicate_instance, may_create_from_blueprint, resolve_instance,
};

fn id(value: u128) -> ItemId {
    ItemId(Uuid::from_u128(value))
}

fn blueprint(archive: &str) -> Blueprint {
    Blueprint {
        id: id(1),
        name: "Longsword".to_owned(),
        provenance: BlueprintProvenance {
            plugin_id: "system-srd5".to_owned(),
            plugin_version: "0.13.0".to_owned(),
            archive_sha256: archive.to_owned(),
            type_id: "weapon.longsword".to_owned(),
        },
    }
}

fn hash() -> String {
    "ab".repeat(32)
}

#[test]
fn only_game_masters_create_instances() {
    assert!(may_create_from_blueprint(Role::Gm));
    assert!(may_create_from_blueprint(Role::CoGm));
    assert!(!may_create_from_blueprint(Role::Player));
    assert!(!may_create_from_blueprint(Role::Spectator));

    let sword = blueprint(&hash());
    for role in [Role::Player, Role::Spectator] {
        let error = create_instance(&sword, id(2), None, None, role).unwrap_err();
        assert_eq!(error, ProvenanceError::ForbiddenRole);
        assert_eq!(error.code(), "blueprint_forbidden_role");
    }
}

#[test]
fn a_blueprint_needs_complete_pinned_provenance() {
    assert!(check_blueprint(&blueprint(&hash())).is_ok());

    let mut no_type = blueprint(&hash());
    no_type.provenance.type_id.clear();
    assert_eq!(
        check_blueprint(&no_type).unwrap_err(),
        ProvenanceError::IncompleteProvenance
    );

    for bad in ["", "abc", &"A".repeat(64), &"g".repeat(64)] {
        assert_eq!(
            check_blueprint(&blueprint(bad)).unwrap_err(),
            ProvenanceError::InvalidArchive,
            "{bad}"
        );
    }
}

#[test]
fn an_instance_is_independent_from_its_blueprint_and_siblings() {
    let sword = blueprint(&hash());
    let first = create_instance(&sword, id(2), None, None, Role::Gm).unwrap();
    let second = create_instance(&sword, id(3), None, None, Role::Gm).unwrap();

    assert_ne!(first.id, second.id);
    assert_eq!(first.template, second.template);
    // Editing one instance changes only that value; the other and the blueprint are untouched.
    let mut edited = first.clone();
    edited.state = Some("broken".to_owned());
    assert_eq!(first.state, None);
    assert_eq!(second.state, None);
    assert_eq!(edited.template, Some(sword.id));

    // A copy is a new identity that still remembers where it came from.
    let copy = duplicate_instance(&first, id(4), &BTreeSet::new(), Role::Gm).unwrap();
    assert_ne!(copy.id, first.id);
    assert_eq!(copy.template, first.template);
}

#[test]
fn a_copy_cannot_reuse_an_id() {
    let sword = blueprint(&hash());
    let instance = create_instance(&sword, id(2), None, None, Role::Gm).unwrap();
    let existing = BTreeSet::from([id(5)]);
    assert_eq!(
        duplicate_instance(&instance, id(2), &existing, Role::Gm).unwrap_err(),
        ProvenanceError::DuplicateId
    );
    assert_eq!(
        duplicate_instance(&instance, id(5), &existing, Role::Gm).unwrap_err(),
        ProvenanceError::DuplicateId
    );
    assert_eq!(
        duplicate_instance(&instance, id(6), &existing, Role::Player).unwrap_err(),
        ProvenanceError::ForbiddenRole
    );
}

#[test]
fn uninstall_upgrade_or_a_missing_package_never_loses_an_instance() {
    let sword = blueprint(&hash());
    let instance = create_instance(
        &sword,
        id(2),
        Some(CharacterId(Uuid::from_u128(9))),
        Some("equipped".to_owned()),
        Role::Gm,
    )
    .unwrap();

    // Blueprint still installed.
    let present = resolve_instance(&instance, &BTreeSet::from([sword.id]));
    assert!(present.template_resolvable);
    assert!(present.keeps_working);

    // Package uninstalled or upgraded: the blueprint is gone, the instance is not.
    let gone = resolve_instance(&instance, &BTreeSet::new());
    assert!(!gone.template_resolvable);
    assert!(gone.keeps_working);
    assert_eq!(
        gone.instance, instance,
        "the instance is returned unchanged"
    );
    assert_eq!(gone.instance.template, Some(sword.id), "provenance is kept");
    assert_eq!(gone.instance.owner, instance.owner);
    assert_eq!(gone.instance.state.as_deref(), Some("equipped"));
}

#[test]
fn a_free_form_item_needs_no_blueprint_and_still_resolves() {
    let free = Instance {
        id: id(7),
        template: None,
        owner: None,
        state: None,
    };
    let resolved = resolve_instance(&free, &BTreeSet::new());
    assert!(resolved.template_resolvable);
    assert!(resolved.keeps_working);
    assert_eq!(resolved.instance, free);
}
