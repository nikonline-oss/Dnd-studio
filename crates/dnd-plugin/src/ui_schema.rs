//! Authoring UI Schema v0 and its adapter to the existing [`LayoutNode`] (EV-4.1).
//!
//! The decision this module records: v0 is an **authoring** format. It is not a second runtime
//! layout and it does not replace the declarative packages already shipped. A form is converted to
//! the `LayoutNode` the client already renders, and anything the runtime cannot express is refused
//! by name instead of being silently dropped.
//!
//! Refused on purpose, with the reason recorded in `docs/ui-schema.md`:
//!
//! - `array-tags` — no runtime widget exists yet;
//! - `readonly` — `LayoutNode::Field` has no read-only flag, and a computed value is the existing
//!   way to show a derived number;
//! - non-empty `options` — the runtime layout carries no option list;
//! - any visibility other than `all` — publication is decided by the sheet schema
//!   (`visible_to_players`, ADR-0049), not by a layout node.
//!
//! Everything here is pure: no I/O, no defaults invented, no silent coercion.

pub mod parse;

use serde::{Deserialize, Serialize};

use crate::model::{Label, LayoutNode, Widget};

/// Most sections one form may carry.
pub const MAX_SECTIONS: usize = 32;
/// Most fields across all sections.
pub const MAX_FIELDS: usize = 512;
/// Longest `id`, in bytes.
pub const MAX_ID_BYTES: usize = 128;
/// Deepest `bind` path.
pub const MAX_BIND_SEGMENTS: usize = 8;

/// Form layout, as the source document names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FormLayout {
    #[serde(rename = "grid-1-col")]
    Grid1Col,
    #[serde(rename = "grid-2-col")]
    Grid2Col,
}

impl FormLayout {
    const fn columns(self) -> u8 {
        match self {
            Self::Grid1Col => 1,
            Self::Grid2Col => 2,
        }
    }
}

/// Widget names an author may write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FieldUi {
    Input,
    Number,
    Select,
    Checkbox,
    Textarea,
    /// Refused: no runtime widget.
    ArrayTags,
    /// Refused: no runtime read-only field.
    Readonly,
}

/// Who may see a field, in authoring terms.
///
/// Only `all` is representable today; the rest is refused rather than ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldVisibility {
    All,
    Gm,
    Owner,
}

/// One option of a select.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionV0 {
    /// Value stored in the sheet.
    pub value: String,
    /// Text shown to the author and the player.
    pub label: Label,
}

/// One field of a section.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldV0 {
    pub id: String,
    pub label: Label,
    /// Dotted path into the sheet data.
    pub bind: String,
    pub ui: FieldUi,
    #[serde(default = "all_visibility")]
    pub visibility: Vec<FieldVisibility>,
    #[serde(default)]
    pub options: Vec<OptionV0>,
}

fn all_visibility() -> Vec<FieldVisibility> {
    vec![FieldVisibility::All]
}

/// One section of a form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionV0 {
    pub id: String,
    pub title: Label,
    pub fields: Vec<FieldV0>,
}

/// An authoring form.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormV0 {
    pub id: String,
    pub layout: FormLayout,
    pub sections: Vec<SectionV0>,
}

/// Why a form could not become a runtime layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSchemaError {
    /// A section or field id is empty, too long or duplicated.
    InvalidId,
    /// The bind path is empty, too deep or uses a forbidden segment.
    InvalidBind,
    /// Too many sections or fields.
    TooMany,
    /// The widget has no runtime counterpart (array-tags).
    UnsupportedWidget,
    /// A read-only field has no runtime representation.
    ReadonlyUnsupported,
    /// Select options cannot be carried by the runtime layout.
    OptionsUnsupported,
    /// Only `all` visibility is representable in a layout node.
    VisibilityUnsupported,
    /// A form with no sections would render nothing.
    Empty,
}

impl UiSchemaError {
    /// Stable machine-readable code.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidId => "ui_invalid_id",
            Self::InvalidBind => "ui_invalid_bind",
            Self::TooMany => "ui_too_many",
            Self::UnsupportedWidget => "ui_widget_unsupported",
            Self::ReadonlyUnsupported => "ui_readonly_unsupported",
            Self::OptionsUnsupported => "ui_options_unsupported",
            Self::VisibilityUnsupported => "ui_visibility_unsupported",
            Self::Empty => "ui_empty",
        }
    }
}

impl FormV0 {
    /// Converts the form into the runtime layout, refusing what it cannot express.
    pub fn to_layout(&self) -> Result<LayoutNode, UiSchemaError> {
        if !valid_id(&self.id) {
            return Err(UiSchemaError::InvalidId);
        }
        if self.sections.is_empty() {
            return Err(UiSchemaError::Empty);
        }
        if self.sections.len() > MAX_SECTIONS {
            return Err(UiSchemaError::TooMany);
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut total = 0_usize;
        let mut children = Vec::with_capacity(self.sections.len());
        for section in &self.sections {
            if !valid_id(&section.id) || !seen.insert(section.id.clone()) {
                return Err(UiSchemaError::InvalidId);
            }
            total = total.saturating_add(section.fields.len());
            if total > MAX_FIELDS {
                return Err(UiSchemaError::TooMany);
            }
            let mut fields = Vec::with_capacity(section.fields.len());
            for field in &section.fields {
                if !valid_id(&field.id) || !seen.insert(field.id.clone()) {
                    return Err(UiSchemaError::InvalidId);
                }
                fields.push(field.to_node()?);
            }
            children.push(LayoutNode::Section {
                label: Some(section.title.clone()),
                children: fields,
            });
        }
        Ok(LayoutNode::Grid {
            columns: self.layout.columns(),
            children,
        })
    }
}

impl FieldV0 {
    fn to_node(&self) -> Result<LayoutNode, UiSchemaError> {
        let widget = match self.ui {
            FieldUi::Input => Widget::Text,
            FieldUi::Number => Widget::Number,
            FieldUi::Select => Widget::Select,
            FieldUi::Checkbox => Widget::Checkbox,
            FieldUi::Textarea => Widget::Textarea,
            FieldUi::ArrayTags => return Err(UiSchemaError::UnsupportedWidget),
            FieldUi::Readonly => return Err(UiSchemaError::ReadonlyUnsupported),
        };
        if self.visibility != [FieldVisibility::All] {
            return Err(UiSchemaError::VisibilityUnsupported);
        }
        if !self.options.is_empty() {
            return Err(UiSchemaError::OptionsUnsupported);
        }
        if !valid_bind(&self.bind) {
            return Err(UiSchemaError::InvalidBind);
        }
        Ok(LayoutNode::Field {
            path: self.bind.clone(),
            label: self.label.clone(),
            widget: Some(widget),
        })
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_BYTES
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn valid_bind(bind: &str) -> bool {
    if bind.is_empty() {
        return false;
    }
    let segments: Vec<&str> = bind.split('.').collect();
    segments.len() <= MAX_BIND_SEGMENTS
        && segments.iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}
