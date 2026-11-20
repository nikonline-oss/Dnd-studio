//! Recipient identity, roles and public chat policy.

use dnd_protocol::{CharacterDto, ChatMessageDto, ChatVisibility, Role};

/// Whether `role` sees the full state.
#[must_use]
pub fn sees_everything(role: Role) -> bool {
    matches!(role, Role::Gm | Role::CoGm)
}

/// Whether players may read a chat message.
#[must_use]
pub fn chat_visible_to_players(message: &ChatMessageDto) -> bool {
    message.visibility == ChatVisibility::All
}

/// A recipient of a personal view: the role and, when the caller knows it, the user (ADR-0054).
///
/// The pair is one value on purpose. `snapshot_for(role, …)` used to mean "this role in general",
/// which for a player silently dropped owner-specific data; with a [`Viewer`] the caller states
/// whether it has a specific person in mind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewer {
    role: Role,
    user: Option<dnd_protocol::UserId>,
}

impl Viewer {
    #[must_use]
    pub fn gm() -> Self {
        Self {
            role: Role::Gm,
            user: None,
        }
    }

    #[must_use]
    pub fn co_gm() -> Self {
        Self {
            role: Role::CoGm,
            user: None,
        }
    }

    #[must_use]
    pub fn player(user: dnd_protocol::UserId) -> Self {
        Self {
            role: Role::Player,
            user: Some(user),
        }
    }

    #[must_use]
    pub fn spectator(user: dnd_protocol::UserId) -> Self {
        Self {
            role: Role::Spectator,
            user: Some(user),
        }
    }

    /// The role alone, when no specific person is known.
    #[must_use]
    pub fn of(role: Role, user: Option<dnd_protocol::UserId>) -> Self {
        Self { role, user }
    }

    #[must_use]
    pub fn role(&self) -> Role {
        self.role
    }

    #[must_use]
    pub fn user(&self) -> Option<dnd_protocol::UserId> {
        self.user
    }

    #[must_use]
    pub fn sees_everything(&self) -> bool {
        sees_everything(self.role)
    }

    /// Whether this recipient holds the character's full sheet: GM roles always, a player for a
    /// character they own. A spectator gets the public sheet even if it is recorded as the
    /// owner — the session role, not ownership alone, decides what a view may carry (ADR-0054).
    #[must_use]
    pub fn owns(&self, character: &CharacterDto) -> bool {
        self.sees_everything()
            || (self.role == Role::Player && self.user.is_some() && character.owner == self.user)
    }
}
