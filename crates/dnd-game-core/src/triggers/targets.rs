//! Resolve trigger resource targets, deduplicating characters across their eligible tokens.
use super::Firing;
use crate::GameState;
use dnd_protocol::{CharacterDto, ResourceTarget, TokenDto, TokenId};

/// Distinct target characters with one qualifying token each.
pub(super) fn target_pairs(
    work: &GameState,
    target: ResourceTarget,
    firing: &Firing,
    activator: Option<&CharacterDto>,
) -> Vec<(CharacterDto, Option<TokenId>)> {
    if matches!(target, ResourceTarget::Activator) {
        return activator
            .map(|character| (character.clone(), firing.token))
            .into_iter()
            .collect();
    }
    let Some(map_id) = firing.map_id else {
        return Vec::new();
    };
    let anchor = match target {
        ResourceTarget::Zone { id } => work.zones.get(&id),
        _ => None,
    };
    let inside = |token: &TokenDto| match target {
        ResourceTarget::Zone { .. } => anchor.is_some_and(|anchor| {
            work.zones
                .values()
                .filter(|z| z.map_id == map_id && z.name.trim() == anchor.name.trim())
                .any(|z| z.shape.contains(token.x, token.y))
        }),
        ResourceTarget::Map => true,
        ResourceTarget::Activator => unreachable!("handled above"),
    };
    let mut pairs = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for token in work.tokens.values().filter(|token| token.map_id == map_id) {
        if !inside(token) {
            continue;
        }
        let Some(character_id) = token.character_id else {
            continue;
        };
        if !seen.insert(character_id) {
            continue;
        }
        let Some(character) = work.characters.get(&character_id) else {
            continue;
        };
        pairs.push((character.clone(), Some(token.id)));
    }
    pairs
}
