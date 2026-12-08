//! The v0 adapter maps what it can and names what it cannot (EV-4.1).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use dnd_plugin::ui_schema::{
    FieldUi, FieldV0, FieldVisibility, FormLayout, FormV0, MAX_FIELDS, MAX_SECTIONS, OptionV0,
    SectionV0, UiSchemaError,
};
use dnd_plugin::{Label, LayoutNode, LocalizedText, Widget};

fn label(text: &str) -> Label {
    Label::Text(text.to_owned())
}

fn field(id: &str, bind: &str, ui: FieldUi) -> FieldV0 {
    FieldV0 {
        id: id.to_owned(),
        label: label(id),
        bind: bind.to_owned(),
        ui,
        visibility: vec![FieldVisibility::All],
        options: Vec::new(),
    }
}

fn form(sections: Vec<SectionV0>) -> FormV0 {
    FormV0 {
        id: "sheet.test".to_owned(),
        layout: FormLayout::Grid2Col,
        sections,
    }
}

fn section(id: &str, fields: Vec<FieldV0>) -> SectionV0 {
    SectionV0 {
        id: id.to_owned(),
        title: label(id),
        fields,
    }
}

#[test]
fn every_supported_widget_maps_to_its_runtime_widget() {
    let cases = [
        (FieldUi::Input, Widget::Text),
        (FieldUi::Number, Widget::Number),
        (FieldUi::Select, Widget::Select),
        (FieldUi::Checkbox, Widget::Checkbox),
        (FieldUi::Textarea, Widget::Textarea),
    ];
    for (ui, expected) in cases {
        let layout = form(vec![section("s", vec![field("f", "stats.hp", ui)])])
            .to_layout()
            .unwrap();
        let LayoutNode::Grid { columns, children } = layout else {
            panic!("a form is one grid");
        };
        assert_eq!(columns, 2);
        let LayoutNode::Section { children, .. } = &children[0] else {
            panic!("sections become section nodes");
        };
        let LayoutNode::Field { widget, path, .. } = &children[0] else {
            panic!("fields become field nodes");
        };
        assert_eq!(widget, &Some(expected));
        assert_eq!(path, "stats.hp");
    }
}

#[test]
fn a_one_column_form_is_a_one_column_grid() {
    let mut form = form(vec![section("s", vec![field("f", "hp", FieldUi::Number)])]);
    form.layout = FormLayout::Grid1Col;
    let LayoutNode::Grid { columns, .. } = form.to_layout().unwrap() else {
        panic!("a form is one grid");
    };
    assert_eq!(columns, 1);
}

#[test]
fn both_languages_survive_the_adaptation() {
    let mut field = field("f", "hp", FieldUi::Number);
    field.label = Label::Localized(LocalizedText {
        ru: Some("Хиты".to_owned()),
        en: Some("Hit points".to_owned()),
    });
    let layout = form(vec![section("s", vec![field])]).to_layout().unwrap();
    let LayoutNode::Grid { children, .. } = layout else {
        panic!();
    };
    let LayoutNode::Section { children, .. } = &children[0] else {
        panic!();
    };
    let LayoutNode::Field { label, .. } = &children[0] else {
        panic!();
    };
    assert_eq!(label.get("ru"), "Хиты");
    assert_eq!(label.get("en"), "Hit points");
}

#[test]
fn an_array_tags_field_is_refused_by_name() {
    let error = form(vec![section(
        "s",
        vec![field("tags", "tags", FieldUi::ArrayTags)],
    )])
    .to_layout()
    .unwrap_err();
    assert_eq!(error, UiSchemaError::UnsupportedWidget);
    assert_eq!(error.code(), "ui_widget_unsupported");
}

#[test]
fn a_readonly_field_is_refused_by_name() {
    let error = form(vec![section(
        "s",
        vec![field("ro", "hp", FieldUi::Readonly)],
    )])
    .to_layout()
    .unwrap_err();
    assert_eq!(error.code(), "ui_readonly_unsupported");
}

#[test]
fn select_options_are_refused_because_the_layout_cannot_carry_them() {
    let mut select = field("choice", "background", FieldUi::Select);
    select.options = vec![OptionV0 {
        value: "acolyte".to_owned(),
        label: label("Acolyte"),
    }];
    let error = form(vec![section("s", vec![select])])
        .to_layout()
        .unwrap_err();
    assert_eq!(error.code(), "ui_options_unsupported");
}

#[test]
fn a_gm_only_field_is_refused_in_the_layout_and_points_at_the_sheet_schema() {
    let mut hidden = field("secret", "secret", FieldUi::Input);
    hidden.visibility = vec![FieldVisibility::Gm];
    let error = form(vec![section("s", vec![hidden])])
        .to_layout()
        .unwrap_err();
    assert_eq!(error, UiSchemaError::VisibilityUnsupported);
    assert_eq!(error.code(), "ui_visibility_unsupported");
}

#[test]
fn ids_must_be_unique_across_sections_and_fields() {
    let duplicate = form(vec![
        section("stats", vec![field("hp", "hp", FieldUi::Number)]),
        section("stats", vec![field("ac", "ac", FieldUi::Number)]),
    ]);
    assert_eq!(duplicate.to_layout().unwrap_err(), UiSchemaError::InvalidId);

    let field_twice = form(vec![section(
        "stats",
        vec![
            field("hp", "hp", FieldUi::Number),
            field("hp", "hp_max", FieldUi::Number),
        ],
    )]);
    assert_eq!(
        field_twice.to_layout().unwrap_err(),
        UiSchemaError::InvalidId
    );
}

#[test]
fn binds_must_be_plain_dotted_paths() {
    for bad in ["", "a..b", ".a", "a.", "a b", "a/b", "a.b.c.d.e.f.g.h.i"] {
        let form = form(vec![section("s", vec![field("f", bad, FieldUi::Number)])]);
        assert_eq!(
            form.to_layout().unwrap_err(),
            UiSchemaError::InvalidBind,
            "{bad}"
        );
    }
}

#[test]
fn limits_are_enforced() {
    let empty = form(Vec::new());
    assert_eq!(empty.to_layout().unwrap_err(), UiSchemaError::Empty);

    let too_many_sections = form(
        (0..=MAX_SECTIONS)
            .map(|index| section(&format!("s{index}"), Vec::new()))
            .collect(),
    );
    assert_eq!(
        too_many_sections.to_layout().unwrap_err(),
        UiSchemaError::TooMany
    );

    let fields: Vec<FieldV0> = (0..=MAX_FIELDS)
        .map(|index| field(&format!("f{index}"), "hp", FieldUi::Number))
        .collect();
    let too_many_fields = form(vec![section("s", fields)]);
    assert_eq!(
        too_many_fields.to_layout().unwrap_err(),
        UiSchemaError::TooMany
    );
}

#[test]
fn a_form_is_not_a_runtime_package_and_old_packages_stay_valid() {
    // The adapter is additive: it produces the same `LayoutNode` the loader already accepts, so
    // packages written against the declarative schema are untouched.
    let layout = form(vec![section(
        "stats",
        vec![field("hp", "stats.hp", FieldUi::Number)],
    )])
    .to_layout()
    .unwrap();
    let json = serde_json::to_value(&layout).unwrap();
    let back: LayoutNode = serde_json::from_value(json).unwrap();
    assert_eq!(back, layout);

    // And a shipped package still loads exactly as before.
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/system-generic-d6");
    let bytes = dnd_plugin::pack_directory(&dir).unwrap();
    let package = dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::DEFAULT);
    assert!(package.is_ok(), "a shipped package must still load");
}

#[test]
fn a_stored_fixture_round_trips_without_losing_semantics() {
    // The fixture is what an author writes: two sections, both languages, ordered options.
    let text = std::fs::read_to_string(format!(
        "{}/tests/fixtures/ui-schema/character-form.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let form = dnd_plugin::ui_schema::parse::parse(&text).unwrap();

    // Order is the author's order, not sorted.
    let ids: Vec<&str> = form.sections.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["stats", "notes"]);
    let fields: Vec<&str> = form.sections[0]
        .fields
        .iter()
        .map(|f| f.id.as_str())
        .collect();
    assert_eq!(fields, ["hp", "bg"]);

    // Options keep their order and their second language.
    let options = &form.sections[0].fields[1].options;
    assert_eq!(options.len(), 2);
    assert_eq!(options[0].value, "acolyte");
    assert_eq!(options[1].label.get("ru"), "Солдат");
    assert_eq!(options[1].label.get("en"), "Soldier");

    // Round-trip through JSON reproduces the same model, and re-serializing is stable.
    let once = dnd_plugin::ui_schema::parse::to_json(&form).unwrap();
    let again = dnd_plugin::ui_schema::parse::parse(&once).unwrap();
    assert_eq!(form, again);
    assert_eq!(dnd_plugin::ui_schema::parse::to_json(&again).unwrap(), once);

    // Options survive the round-trip, and the layout adapter still refuses them by name: the
    // document is valid as an authoring form, but the runtime layout has no carrier yet.
    assert_eq!(
        form.to_layout().unwrap_err().code(),
        "ui_options_unsupported"
    );
}

#[test]
fn a_draft_survives_a_sequence_of_bad_edits() {
    let text = std::fs::read_to_string(format!(
        "{}/tests/fixtures/ui-schema/character-form.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let mut draft = dnd_plugin::ui_schema::parse::Draft::empty();
    draft.apply(&text).unwrap();
    let good = draft.current().cloned().unwrap();

    for bad in [
        text.replace("\"bind\": \"stats.hp\"", "\"bind\": \"stats..hp\""),
        text.replace("\"layout\": \"grid-2-col\"", "\"layout\": \"grid-9-col\""),
        text.replace("\"id\": \"notes\"", "\"id\": \"stats\""),
        String::from("{}"),
    ] {
        assert!(draft.apply(&bad).is_err(), "a bad edit must be refused");
        assert_eq!(draft.current(), Some(&good), "the valid draft is kept");
    }
}
