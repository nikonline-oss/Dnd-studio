//! Scene boundaries and the `event.void` window (ADR-0065, EV-2.5).
//!
//! This is the whole rule, in one place: a plain undo needs an open scene window and a GM role;
//! a retroactive undo past the boundary needs `GM` specifically; the boundary event itself is
//! never undoable; and a campaign with no scene markers fails closed instead of opening its whole
//! history for undo.
//!
//! Pure: no I/O, no clock, no storage. The journal search for dependent events and the actual
//! projection rebuild belong to EV-2.4; this module only decides whether a request is allowed and
//! why not.

use dnd_protocol::{Role, Seq};

/// Why a void request was refused. The code is stable and safe to match on in clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoidRefusal {
    /// The actor's role may never undo anything.
    ForbiddenRole,
    /// Only `GM` may undo before the last scene boundary.
    RetroactiveRequiresGm,
    /// The campaign has no scene marker, so the plain window cannot be established.
    NoSceneMarker,
    /// The target is before or at the last boundary and no retroactive flag was given.
    OutsideWindow,
    /// The target is the scene boundary itself.
    BoundaryItself,
    /// A later accepted event depends on the target.
    DependentEvents,
    /// The event does not exist.
    UnknownTarget,
}

impl VoidRefusal {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::ForbiddenRole => "forbidden_role",
            Self::RetroactiveRequiresGm => "retroactive_requires_gm",
            Self::NoSceneMarker => "no_scene_marker",
            Self::OutsideWindow => "outside_window",
            Self::BoundaryItself => "boundary_itself",
            Self::DependentEvents => "dependent_events",
            Self::UnknownTarget => "unknown_target",
        }
    }
}

/// The last explicit scene boundary, if the campaign ever set one.
///
/// A boundary is an ordinary sequence number marking where a scene ended; it is not a combat end
/// and not a pause, and it is never itself undoable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneBoundary {
    seq: Option<Seq>,
}

impl SceneBoundary {
    /// A campaign that has never closed a scene.
    #[must_use]
    pub const fn none() -> Self {
        Self { seq: None }
    }

    /// A campaign whose last scene closed at `seq`.
    #[must_use]
    pub const fn at(seq: Seq) -> Self {
        Self { seq: Some(seq) }
    }

    /// The boundary sequence number, if any.
    #[must_use]
    pub fn seq(self) -> Option<Seq> {
        self.seq
    }

    /// Whether this campaign can establish a plain undo window at all.
    #[must_use]
    pub fn is_marked(self) -> bool {
        self.seq.is_some()
    }
}

/// One undo request, as the policy sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoidRequest {
    /// The role of the participant asking.
    pub role: Role,
    /// The event the actor wants to undo.
    pub target: Seq,
    /// The actor explicitly asked to cross the scene boundary.
    pub retroactive: bool,
    /// Whether a later accepted event depends on the target.
    pub has_dependents: bool,
    /// Whether the target exists at all.
    pub target_exists: bool,
}

/// The policy verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoidDecision {
    /// The request may proceed; the caller still has to write and project it.
    Allowed,
    /// The request is refused for the given reason.
    Refused(VoidRefusal),
}

impl VoidDecision {
    /// Whether the request may proceed.
    #[must_use]
    pub fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed)
    }

    /// The refusal code, if refused.
    #[must_use]
    pub fn refusal(self) -> Option<VoidRefusal> {
        match self {
            Self::Allowed => None,
            Self::Refused(reason) => Some(reason),
        }
    }
}

/// Applies the whole rule to one request.
///
/// The checks run in a fixed order so that a caller sees the most specific reason:
/// role, then target existence, then dependents, then the boundary itself, then the window.
#[must_use]
pub fn evaluate(request: VoidRequest, boundary: SceneBoundary) -> VoidDecision {
    // A player or spectator may never undo, whatever else is true, so the role comes first:
    // a player must not learn from a refusal whether a hidden target exists.
    if !request.role.is_game_master() {
        return VoidDecision::Refused(VoidRefusal::ForbiddenRole);
    }
    if !request.has_dependents && !request.target_exists {
        return VoidDecision::Refused(VoidRefusal::UnknownTarget);
    }
    if request.has_dependents {
        return VoidDecision::Refused(VoidRefusal::DependentEvents);
    }
    let Some(last_end) = boundary.seq() else {
        // No marker at all: the window cannot be established. Only a GM may cross history.
        return if request.retroactive && request.role == Role::Gm {
            VoidDecision::Allowed
        } else {
            VoidDecision::Refused(VoidRefusal::NoSceneMarker)
        };
    };
    if request.target == last_end {
        return VoidDecision::Refused(VoidRefusal::BoundaryItself);
    }
    let in_window = request.target > last_end;
    if in_window {
        // Inside the open scene both GM and Co-GM may undo.
        return VoidDecision::Allowed;
    }
    // Before the boundary: only a GM, and only when the actor said so explicitly.
    if !request.retroactive {
        return VoidDecision::Refused(VoidRefusal::OutsideWindow);
    }
    if request.role == Role::Gm {
        VoidDecision::Allowed
    } else {
        VoidDecision::Refused(VoidRefusal::RetroactiveRequiresGm)
    }
}

/// Who may place a scene boundary. Co-GM may close a scene; players and spectators may not.
#[must_use]
pub fn may_close_scene(role: Role) -> bool {
    role.is_game_master()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use dnd_protocol::Role;

    use super::{SceneBoundary, VoidDecision, VoidRefusal, VoidRequest, evaluate, may_close_scene};

    fn seq(value: i64) -> dnd_protocol::Seq {
        dnd_protocol::Seq(value)
    }

    fn request(role: Role, target: i64, retroactive: bool) -> VoidRequest {
        VoidRequest {
            role,
            target: seq(target),
            retroactive,
            has_dependents: false,
            target_exists: true,
        }
    }

    #[test]
    fn the_window_is_open_after_the_last_boundary() {
        let boundary = SceneBoundary::at(seq(10));
        for role in [Role::Gm, Role::CoGm] {
            assert!(evaluate(request(role, 12, false), boundary).is_allowed());
        }
    }

    #[test]
    fn the_boundary_itself_is_never_undoable() {
        let boundary = SceneBoundary::at(seq(10));
        for retroactive in [false, true] {
            assert_eq!(
                evaluate(request(Role::Gm, 10, retroactive), boundary),
                VoidDecision::Refused(VoidRefusal::BoundaryItself)
            );
        }
    }

    #[test]
    fn before_the_boundary_a_gm_crosses_only_explicitly() {
        let boundary = SceneBoundary::at(seq(10));
        assert_eq!(
            evaluate(request(Role::Gm, 8, false), boundary),
            VoidDecision::Refused(VoidRefusal::OutsideWindow)
        );
        assert!(evaluate(request(Role::Gm, 8, true), boundary).is_allowed());
    }

    #[test]
    fn a_co_gm_never_crosses_the_boundary() {
        let boundary = SceneBoundary::at(seq(10));
        assert_eq!(
            evaluate(request(Role::CoGm, 8, true), boundary),
            VoidDecision::Refused(VoidRefusal::RetroactiveRequiresGm)
        );
    }

    #[test]
    fn players_and_spectators_are_refused_first() {
        for role in [Role::Player, Role::Spectator] {
            for boundary in [SceneBoundary::none(), SceneBoundary::at(seq(10))] {
                for retroactive in [false, true] {
                    assert_eq!(
                        evaluate(request(role, 12, retroactive), boundary),
                        VoidDecision::Refused(VoidRefusal::ForbiddenRole)
                    );
                }
            }
        }
    }

    #[test]
    fn a_campaign_without_markers_fails_closed() {
        let boundary = SceneBoundary::none();
        // The plain path cannot establish a window, even for a GM.
        assert_eq!(
            evaluate(request(Role::Gm, 500, false), boundary),
            VoidDecision::Refused(VoidRefusal::NoSceneMarker)
        );
        assert_eq!(
            evaluate(request(Role::CoGm, 500, false), boundary),
            VoidDecision::Refused(VoidRefusal::NoSceneMarker)
        );
        // History remains reachable, but only for a GM who says so explicitly.
        assert!(evaluate(request(Role::Gm, 500, true), boundary).is_allowed());
        assert_eq!(
            evaluate(request(Role::CoGm, 500, true), boundary),
            VoidDecision::Refused(VoidRefusal::NoSceneMarker)
        );
    }

    #[test]
    fn dependents_block_the_undo_before_any_window_logic() {
        let boundary = SceneBoundary::at(seq(10));
        let mut blocked = request(Role::Gm, 12, false);
        blocked.has_dependents = true;
        assert_eq!(
            evaluate(blocked, boundary),
            VoidDecision::Refused(VoidRefusal::DependentEvents)
        );
    }

    #[test]
    fn an_unknown_target_is_reported_as_such() {
        let boundary = SceneBoundary::at(seq(10));
        let mut missing = request(Role::Gm, 12, false);
        missing.target_exists = false;
        assert_eq!(
            evaluate(missing, boundary),
            VoidDecision::Refused(VoidRefusal::UnknownTarget)
        );
    }

    #[test]
    fn repeated_evaluation_is_stable() {
        let boundary = SceneBoundary::at(seq(10));
        let ask = request(Role::Gm, 12, false);
        assert_eq!(evaluate(ask, boundary), evaluate(ask, boundary));
        assert_eq!(evaluate(ask, boundary), VoidDecision::Allowed);
    }

    #[test]
    fn game_masters_close_scenes() {
        assert!(may_close_scene(Role::Gm));
        assert!(may_close_scene(Role::CoGm));
        assert!(!may_close_scene(Role::Player));
        assert!(!may_close_scene(Role::Spectator));
    }
}
