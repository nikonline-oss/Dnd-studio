//! Ordered definition checks; shared predicates keep their exact local policies.

use dnd_protocol::*;

mod actions;
mod damage;
mod definitions;
mod evaluation;
mod movement;
mod policies;

pub(crate) use evaluation::check_evaluation;

struct Checks<'a> {
    rules: &'a SystemRulesDto,
}
impl Checks<'_> {
    fn feature(&self, s: &str) -> bool {
        self.rules.features.iter().any(|f| f.id == s)
    }
    fn resource(&self, s: &str) -> bool {
        self.rules.resources.iter().any(|r| r.id == s)
    }
}
fn ident(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn expr(s: &str) -> bool {
    s.len() <= 1024 && (s.is_empty() || dnd_expr::Expr::parse(s).is_ok())
}
fn dice(s: &str) -> bool {
    s.len() <= 256 && dnd_dice::Expr::parse(s).is_ok()
}

pub(crate) fn validate(rules: &SystemRulesDto) -> Result<(), RejectReason> {
    crate::sheet_actions::validate(rules)?;
    let checks = Checks { rules };
    definitions::shape(rules)?;
    movement::condition(&checks)?;
    policies::interruptions(&checks)?;
    policies::budgets(&checks)?;
    policies::maintained(&checks)?;
    damage::profiles(&checks)?;
    actions::validate(&checks)?;
    movement::hooks(&checks)?;
    definitions::panel(&checks)?;
    Ok(())
}
