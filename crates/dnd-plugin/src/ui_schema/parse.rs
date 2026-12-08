//! Parsing authoring forms into a draft that survives invalid edits (EV-4.2).
//!
//! The runtime representation is JSON; YAML is an authoring convenience that this build cannot
//! support yet (no YAML crate is available offline, and a hand-written YAML parser is not
//! acceptable for a format authors are meant to read). Everything here is therefore about the JSON
//! side, which is the part every variant needs.
//!
//! Two rules the card makes explicit:
//!
//! - an invalid document must not overwrite a valid draft;
//! - diagnostics name the path, so an author can find the field.
//!
//! Round-trip preserves what an author wrote: ids, section and field order, binds, visibility,
//! options and both languages. Unknown keys are refused rather than dropped — a typo must not look
//! like a missing feature.

use serde::{Deserialize, Serialize};

use super::{FormV0, MAX_FIELDS, MAX_SECTIONS, UiSchemaError};

/// One problem with a document, located by path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Where the problem is, e.g. `sections[1].fields[0].bind`.
    pub path: String,
    /// Stable code, matching [`UiSchemaError::code`] where one applies.
    pub code: String,
    /// Short human sentence.
    pub message: String,
}

impl Diagnostic {
    fn new(path: impl Into<String>, code: &str, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            code: code.to_owned(),
            message: message.into(),
        }
    }
}

/// The last document that parsed and validated, kept so an invalid edit cannot destroy it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// The last valid form, if any has been applied yet.
    current: Option<FormV0>,
}

impl Draft {
    /// A draft with no document yet.
    #[must_use]
    pub fn empty() -> Self {
        Self { current: None }
    }

    /// The current document, which is always a valid one.
    #[must_use]
    pub fn current(&self) -> Option<&FormV0> {
        self.current.as_ref()
    }

    /// Applies an edit: either it replaces the document, or it is refused and nothing changes.
    ///
    /// The returned diagnostics are the whole reason the edit was refused; the draft keeps the
    /// previous document exactly as it was, so an author's typo never loses their work.
    pub fn apply(&mut self, text: &str) -> Result<&FormV0, Vec<Diagnostic>> {
        match parse(text) {
            Ok(form) => {
                self.current = Some(form);
                // `current` was just assigned, so the borrow below is the value we parsed.
                self.current.as_ref().ok_or_else(Vec::new)
            }
            Err(diagnostics) => Err(diagnostics),
        }
    }
}

/// Parses a JSON authoring document, reporting every problem it can find.
///
/// Shape errors stop at the first one (the document is not a form at all); semantic errors are
/// collected so an author sees the whole list at once.
pub fn parse(text: &str) -> Result<FormV0, Vec<Diagnostic>> {
    let form: FormV0 = serde_json::from_str(text).map_err(|error| {
        vec![Diagnostic::new(
            "document",
            UiSchemaError::InvalidId.code(),
            format!("the document is not a form: {error}"),
        )]
    })?;
    let mut diagnostics = Vec::new();
    validate(&form, &mut diagnostics);
    if diagnostics.is_empty() {
        Ok(form)
    } else {
        Err(diagnostics)
    }
}

/// Checks the semantic rules and appends a diagnostic for each violation.
fn validate(form: &FormV0, out: &mut Vec<Diagnostic>) {
    if form.sections.is_empty() {
        out.push(Diagnostic::new(
            "sections",
            UiSchemaError::Empty.code(),
            "a form needs at least one section",
        ));
    }
    if form.sections.len() > MAX_SECTIONS {
        out.push(Diagnostic::new(
            "sections",
            UiSchemaError::TooMany.code(),
            format!("a form holds at most {MAX_SECTIONS} sections"),
        ));
    }

    let mut total = 0_usize;
    let mut seen = std::collections::BTreeSet::new();
    for (section_index, section) in form.sections.iter().enumerate() {
        let path = format!("sections[{section_index}]");
        if !valid_id(&section.id) {
            out.push(Diagnostic::new(
                format!("{path}.id"),
                UiSchemaError::InvalidId.code(),
                "a section id is empty, too long or uses forbidden characters",
            ));
        } else if !seen.insert(section.id.clone()) {
            out.push(Diagnostic::new(
                format!("{path}.id"),
                UiSchemaError::InvalidId.code(),
                format!("`{}` is used twice", section.id),
            ));
        }
        if label_empty(&section.title) {
            out.push(Diagnostic::new(
                format!("{path}.title"),
                "ui_label_empty",
                "a section title has neither `ru` nor `en`",
            ));
        }
        total = total.saturating_add(section.fields.len());
        for (field_index, field) in section.fields.iter().enumerate() {
            let field_path = format!("{path}.fields[{field_index}]");
            if !valid_id(&field.id) {
                out.push(Diagnostic::new(
                    format!("{field_path}.id"),
                    UiSchemaError::InvalidId.code(),
                    "a field id is empty, too long or uses forbidden characters",
                ));
            } else if !seen.insert(field.id.clone()) {
                out.push(Diagnostic::new(
                    format!("{field_path}.id"),
                    UiSchemaError::InvalidId.code(),
                    format!("`{}` is used twice", field.id),
                ));
            }
            if label_empty(&field.label) {
                out.push(Diagnostic::new(
                    format!("{field_path}.label"),
                    "ui_label_empty",
                    "a field label has neither `ru` nor `en`",
                ));
            }
            for (option_index, option) in field.options.iter().enumerate() {
                if label_empty(&option.label) {
                    out.push(Diagnostic::new(
                        format!("{field_path}.options[{option_index}].label"),
                        "ui_label_empty",
                        "an option label has neither `ru` nor `en`",
                    ));
                }
            }
            if !valid_bind(&field.bind) {
                out.push(Diagnostic::new(
                    format!("{field_path}.bind"),
                    UiSchemaError::InvalidBind.code(),
                    format!("`{}` is not a plain dotted path", field.bind),
                ));
            }
        }
    }
    if total > MAX_FIELDS {
        out.push(Diagnostic::new(
            "sections",
            UiSchemaError::TooMany.code(),
            format!("a form holds at most {MAX_FIELDS} fields"),
        ));
    }
}

/// A `Label` with neither language is what a typo in `{"ru": ...}` looks like: serde's untagged
/// enum turns an unknown key into an empty localized text, so the parser has to say so.
fn label_empty(label: &super::Label) -> bool {
    label.get("en").is_empty() && label.get("ru").is_empty()
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= super::MAX_ID_BYTES
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn valid_bind(bind: &str) -> bool {
    if bind.is_empty() || bind.len() > 256 {
        return false;
    }
    let segments: Vec<&str> = bind.split('.').collect();
    segments.len() <= super::MAX_BIND_SEGMENTS
        && segments.iter().all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
}

/// Serializes a form back to JSON, preserving order, ids, binds and both languages.
pub fn to_json(form: &FormV0) -> Result<String, Vec<Diagnostic>> {
    serde_json::to_string_pretty(form).map_err(|error| {
        vec![Diagnostic::new(
            "document",
            UiSchemaError::InvalidId.code(),
            format!("the form cannot be written as JSON: {error}"),
        )]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> String {
        r#"{
          "id": "sheet.demo",
          "layout": "grid-2-col",
          "sections": [
            {"id": "stats", "title": "Stats", "fields": [
              {"id": "hp", "label": "HP", "bind": "stats.hp", "ui": "number",
               "visibility": ["all"], "options": []},
              {"id": "bg", "label": {"ru": "Происхождение", "en": "Background"},
               "bind": "background", "ui": "select",
               "visibility": ["gm", "owner"],
               "options": [{"value": "acolyte", "label": "Acolyte"}]}
            ]}
          ]
        }"#
        .to_owned()
    }

    #[test]
    fn a_valid_document_parses_and_round_trips() {
        let form = parse(&document()).unwrap();
        let text = to_json(&form).unwrap();
        let again = parse(&text).unwrap();
        assert_eq!(form, again);
        // Order, ids, bind, visibility and options all survived.
        assert_eq!(form.sections[0].fields[0].bind, "stats.hp");
        assert_eq!(form.sections[0].fields[1].visibility.len(), 2);
        assert_eq!(form.sections[0].fields[1].options[0].value, "acolyte");
    }

    #[test]
    fn an_invalid_edit_keeps_the_previous_document() {
        let mut draft = Draft::empty();
        draft.apply(&document()).unwrap();
        let before = draft.current().cloned().unwrap();

        // A typo in the bind: refused, and the valid document is untouched.
        let broken = document().replace("\"bind\": \"stats.hp\"", "\"bind\": \"stats..hp\"");
        let diagnostics = draft.apply(&broken).unwrap_err();
        assert_eq!(diagnostics[0].path, "sections[0].fields[0].bind");
        assert_eq!(diagnostics[0].code, "ui_invalid_bind");
        assert_eq!(draft.current(), Some(&before));
    }

    #[test]
    fn an_unknown_field_is_refused_rather_than_dropped() {
        let broken = document().replace(
            "\"bind\": \"stats.hp\"",
            "\"bind\": \"stats.hp\", \"bnd\": \"x\"",
        );
        let diagnostics = parse(&broken).unwrap_err();
        assert_eq!(diagnostics[0].path, "document");
        assert!(diagnostics[0].message.contains("not a form"));
    }

    #[test]
    fn every_problem_is_reported_with_its_own_path() {
        let broken = r#"{
          "id": "sheet.demo", "layout": "grid-1-col",
          "sections": [
            {"id": "s", "title": "S", "fields": [
              {"id": "a", "label": "A", "bind": "", "ui": "input",
               "visibility": ["all"], "options": []},
              {"id": "a", "label": "A2", "bind": "ok", "ui": "input",
               "visibility": ["all"], "options": []}
            ]}
          ]
        }"#;
        let diagnostics = parse(broken).unwrap_err();
        let paths: Vec<&str> = diagnostics.iter().map(|d| d.path.as_str()).collect();
        assert!(paths.contains(&"sections[0].fields[0].bind"), "{paths:?}");
        assert!(paths.contains(&"sections[0].fields[1].id"), "{paths:?}");
        assert_eq!(diagnostics.len(), 2);
    }

    #[test]
    fn an_empty_form_is_a_diagnostic_not_a_panic() {
        let diagnostics = parse(r#"{"id":"x","layout":"grid-1-col","sections":[]}"#).unwrap_err();
        assert_eq!(diagnostics[0].path, "sections");
        assert_eq!(diagnostics[0].code, "ui_empty");
    }

    #[test]
    fn a_draft_without_a_document_returns_nothing() {
        let draft = Draft::empty();
        assert!(draft.current().is_none());
    }
}
