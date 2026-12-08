//! Plugin blueprints and campaign instances (EV-3.2, ADR-0062/0067).
//!
//! ADR-0062 already allows free-form items, campaign templates, duplication and owner edits. A
//! plugin blueprint is **not** a replacement for those: it is an immutable template that carries
//! provenance (which package, which version, which content hash) and produces independent
//! instances. This module states the rules that keep the two worlds compatible:
//!
//! - a blueprint is immutable once installed; changing its fields is a new blueprint, not an edit;
//! - a created instance is independent: editing it never touches the blueprint or a sibling;
//! - losing the blueprint (uninstall, upgrade, missing package) never deletes or mutates an
//!   instance — it only makes the provenance unresolvable, which is reported, not repaired;
//! - free-form items without a blueprint keep working as before.
//!
//! Pure: no storage, no clock, no I/O.

use std::collections::BTreeSet;

use dnd_protocol::{CharacterId, ItemId, Role};

/// Which package a blueprint came from, pinned by content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintProvenance {
    /// Package id, e.g. `system-srd5`.
    pub plugin_id: String,
    /// Package version the blueprint was read from.
    pub plugin_version: String,
    /// Lowercase hex SHA-256 of the package archive.
    pub archive_sha256: String,
    /// Blueprint type inside the package.
    pub type_id: String,
}

/// A blueprint as a campaign sees it: identity plus provenance, never a live package handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blueprint {
    /// Stable identity of the blueprint inside the campaign.
    pub id: ItemId,
    /// Display name.
    pub name: String,
    /// Where it came from.
    pub provenance: BlueprintProvenance,
}

/// A campaign instance, as created from a blueprint (or standing alone).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instance {
    /// The instance's own identity; never reused by duplication.
    pub id: ItemId,
    /// The blueprint it was created from, if any. `None` is a free-form item.
    pub template: Option<ItemId>,
    /// Owner character, if it belongs to someone.
    pub owner: Option<CharacterId>,
    /// Campaign state id; `None` means the campaign's default state.
    pub state: Option<String>,
}

/// Why an action over blueprints and instances was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProvenanceError {
    /// The role may not create instances from blueprints.
    ForbiddenRole,
    /// A blueprint must carry a complete, pinned provenance.
    IncompleteProvenance,
    /// The package identity must be a lowercase archive hash.
    InvalidArchive,
    /// The blueprint id is not known to the campaign.
    UnknownBlueprint,
    /// An instance cannot point at itself as a template.
    SelfTemplate,
    /// Duplicating would reuse an existing instance id.
    DuplicateId,
}

impl ProvenanceError {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ForbiddenRole => "blueprint_forbidden_role",
            Self::IncompleteProvenance => "blueprint_incomplete_provenance",
            Self::InvalidArchive => "blueprint_invalid_archive",
            Self::UnknownBlueprint => "blueprint_unknown",
            Self::SelfTemplate => "blueprint_self_template",
            Self::DuplicateId => "blueprint_duplicate_id",
        }
    }
}

/// Who may create an instance from a blueprint.
///
/// Creation is a table action: GM and Co-GM may. Players and spectators may not — giving
/// themselves an item is not a player capability, and the source document's "all instances from
/// GM" is the rule this encodes.
#[must_use]
pub fn may_create_from_blueprint(role: Role) -> bool {
    role.is_game_master()
}

/// Validates a blueprint before it is stored.
pub fn check_blueprint(blueprint: &Blueprint) -> Result<(), ProvenanceError> {
    if blueprint.provenance.plugin_id.is_empty()
        || blueprint.provenance.plugin_version.is_empty()
        || blueprint.provenance.type_id.is_empty()
    {
        return Err(ProvenanceError::IncompleteProvenance);
    }
    let hash = &blueprint.provenance.archive_sha256;
    if hash.len() != 64
        || !hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ProvenanceError::InvalidArchive);
    }
    Ok(())
}

/// Creates an independent instance from `blueprint`.
///
/// The result references the blueprint by id and copies nothing mutable: the instance's state is
/// its own from the first moment.
pub fn create_instance(
    blueprint: &Blueprint,
    id: ItemId,
    owner: Option<CharacterId>,
    state: Option<String>,
    role: Role,
) -> Result<Instance, ProvenanceError> {
    if !may_create_from_blueprint(role) {
        return Err(ProvenanceError::ForbiddenRole);
    }
    check_blueprint(blueprint)?;
    Ok(Instance {
        id,
        template: Some(blueprint.id),
        owner,
        state,
    })
}

/// Duplicates an instance as a new, independent one.
///
/// The copy keeps the template reference (so provenance is not lost) but never the id: two
/// instances that share an id would be one instance.
pub fn duplicate_instance(
    source: &Instance,
    id: ItemId,
    existing: &BTreeSet<ItemId>,
    role: Role,
) -> Result<Instance, ProvenanceError> {
    if !may_create_from_blueprint(role) {
        return Err(ProvenanceError::ForbiddenRole);
    }
    if id == source.id || existing.contains(&id) {
        return Err(ProvenanceError::DuplicateId);
    }
    if source.template == Some(id) {
        return Err(ProvenanceError::SelfTemplate);
    }
    Ok(Instance {
        id,
        template: source.template,
        owner: source.owner,
        state: source.state.clone(),
    })
}

/// What an instance becomes when its blueprint is no longer resolvable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrphanedInstance {
    /// The instance, unchanged.
    pub instance: Instance,
    /// Whether the blueprint is still known to the campaign.
    pub template_resolvable: bool,
    /// True when the instance must still be readable and editable.
    pub keeps_working: bool,
}

/// Resolves an instance against the campaign's blueprints.
///
/// Uninstall, upgrade or a missing package only makes `template_resolvable` false. The instance
/// keeps its id, owner, state and template reference: losing the source must not lose the data
/// (ADR-0062), and a silent "repair" that clears the template would erase provenance.
#[must_use]
pub fn resolve_instance(instance: &Instance, blueprints: &BTreeSet<ItemId>) -> OrphanedInstance {
    let resolvable = instance
        .template
        .is_none_or(|template| blueprints.contains(&template));
    OrphanedInstance {
        instance: instance.clone(),
        template_resolvable: resolvable,
        keeps_working: true,
    }
}

#[cfg(test)]
mod tests;
