//! Inspector rows and public token fields, including the shared in-place policy.

use std::collections::BTreeSet;

use dnd_protocol::{TokenDto, TokenField};

use super::super::Viewer;
use crate::state::GameState;
/// The inspector rows one token shows this recipient (ADR-0061), in inspector order.
///
/// The campaign policy opens the default set, the token's override adds and closes fields, and a
/// `conceal` always wins over a `reveal` of the same source. An active effect's `reveal` is added
/// last and cannot be closed: a spell that reveals a field shows it until the effect expires.
#[must_use]
pub fn token_fields(state: &GameState, token: &TokenDto, viewer: Viewer) -> Vec<TokenField> {
    if viewer.sees_everything() {
        return TokenField::ALL.to_vec();
    }
    let mut open: BTreeSet<TokenField> = BTreeSet::new();
    let add = |open: &mut BTreeSet<TokenField>, policy: &dnd_protocol::TokenInspectorPolicy| {
        open.extend(policy.reveal.iter().copied());
        for field in &policy.conceal {
            open.remove(field);
        }
    };
    add(&mut open, &state.campaign.token_inspector);
    if let Some(override_policy) = &token.inspector {
        add(&mut open, override_policy);
    }
    for effect in state.effects.values().filter(|e| e.token == token.id) {
        open.extend(effect.reveal.iter().copied());
    }
    TokenField::ALL
        .iter()
        .filter(|field| open.contains(field))
        .copied()
        .collect()
}

/// The token as players receive it: the GM's override is not theirs to read (ADR-0061), and a
/// hidden picture leaves the token drawn by its initial (ADR-0063).
#[must_use]
pub fn public_token(state: &GameState, token: &TokenDto) -> TokenDto {
    let mut public = token.clone();
    apply_public_token(state, &mut public);
    public
}

/// Both public_token and the already-cloned players state use the same field policy.
pub(super) fn apply_public_token(state: &GameState, token: &mut TokenDto) {
    token.inspector = None;
    if !state.campaign.visibility.icon_public() {
        token.asset_id = None;
    }
}
